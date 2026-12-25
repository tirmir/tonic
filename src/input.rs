//! Unified note input: on-screen keyboard, computer keyboard and MIDI devices.

use eframe::egui::{self, Key};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// `midi` value used for a rhythm tap (Space bar or the TAP pad).
pub const TAP: u8 = 255;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Source {
    Mouse,
    Pc,
    Midi,
}

#[derive(Clone, Copy, Debug)]
pub struct NoteEvt {
    pub midi: u8,
    pub down: bool,
    pub vel: f32,
    pub at: Instant,
    pub src: Source,
}

impl NoteEvt {
    pub fn is_tap(&self) -> bool {
        self.midi == TAP
    }
}

pub const PC_LABELS: [&str; 18] = ["A", "W", "S", "E", "D", "F", "T", "G", "Y", "H", "U", "J", "K", "O", "L", "P", ";", "'"];

const PC_KEYS: [Key; 18] = [
    Key::A,
    Key::W,
    Key::S,
    Key::E,
    Key::D,
    Key::F,
    Key::T,
    Key::G,
    Key::Y,
    Key::H,
    Key::U,
    Key::J,
    Key::K,
    Key::O,
    Key::L,
    Key::P,
    Key::Semicolon,
    Key::Quote,
];

/// A change of the combined pedal state (any channel down = down).
#[derive(Clone, Copy, Debug)]
pub struct PedalEvt {
    pub down: bool,
    pub at: Instant,
    /// Made by the P key standing in for a pedal.
    pub stand_in: bool,
}

/// Pedal events waiting to be read; old ones are dropped beyond this.
const PEDAL_QUEUE: usize = 256;

type PedalQueue = Arc<Mutex<Vec<PedalEvt>>>;

fn push_pedal(q: &PedalQueue, down: bool, stand_in: bool) {
    if let Ok(mut q) = q.lock() {
        if q.len() >= PEDAL_QUEUE {
            q.remove(0);
        }
        q.push(PedalEvt { down, at: Instant::now(), stand_in });
    }
}

pub struct Input {
    queue: Arc<Mutex<Vec<NoteEvt>>>,
    pub midi_names: Arc<Mutex<Vec<String>>>,
    /// MIDI note number for the "A" key.
    pub pc_base: i32,
    pc_down: HashMap<Key, u8>,
    held: [u8; 128],
    pub sustain_pedal: Arc<Mutex<u16>>,
    pedal_queue: PedalQueue,
    /// While set, the P key acts as the pedal instead of playing its note.
    pub pedal_key: bool,
    /// The P key is currently holding the stand-in pedal down.
    pub stand_in: bool,
}

impl Input {
    pub fn new(ctx: &egui::Context) -> Input {
        let queue: Arc<Mutex<Vec<NoteEvt>>> = Arc::new(Mutex::new(Vec::new()));
        let names = Arc::new(Mutex::new(Vec::new()));
        let pedal = Arc::new(Mutex::new(0u16));
        let pedal_queue: PedalQueue = Default::default();
        spawn_midi_scanner(queue.clone(), names.clone(), pedal.clone(), pedal_queue.clone(), ctx.clone());
        Input { queue, midi_names: names, pc_base: 60, pc_down: HashMap::new(), held: [0; 128], sustain_pedal: pedal, pedal_queue, pedal_key: false, stand_in: false }
    }

    /// Take the pedal changes since the last call.
    pub fn drain_pedal(&self) -> Vec<PedalEvt> {
        self.pedal_queue.lock().map(|mut q| std::mem::take(&mut *q)).unwrap_or_default()
    }

    /// Is the pedal (or its stand-in) down right now?
    pub fn pedal_down(&self) -> bool {
        self.stand_in || self.sustain_pedal.lock().map(|p| *p != 0).unwrap_or(false)
    }

    fn set_stand_in(&mut self, down: bool) {
        if self.stand_in != down {
            self.stand_in = down;
            push_pedal(&self.pedal_queue, down, true);
        }
    }

    pub fn push(&self, midi: u8, down: bool, vel: f32, src: Source) {
        if let Ok(mut q) = self.queue.lock() {
            q.push(NoteEvt { midi, down, vel, at: Instant::now(), src });
        }
    }

    pub fn is_held(&self, midi: u8) -> bool {
        self.held[midi as usize & 127] > 0
    }

    pub fn held_notes(&self) -> Vec<u8> {
        (0..128u8).filter(|&m| self.held[m as usize] > 0).collect()
    }

    pub fn midi_status(&self) -> String {
        let n = self.midi_names.lock().map(|v| v.clone()).unwrap_or_default();
        if n.is_empty() {
            "NO MIDI".to_string()
        } else {
            n.join(" + ")
        }
    }

    pub fn shift_octave(&mut self, d: i32) {
        self.pc_base = (self.pc_base + 12 * d).clamp(24, 96);
    }

    /// Read computer-keyboard events from egui into the queue.
    pub fn poll_keys(&mut self, ctx: &egui::Context) {
        if !self.pedal_key || !ctx.input(|i| i.focused) {
            self.set_stand_in(false);
        }
        // a focused text box owns the keyboard: no notes, taps or octave shifts, and any note
        // still held from before focus moved is released so it cannot get stuck
        if ctx.egui_wants_keyboard_input() {
            let keys: Vec<Key> = self.pc_down.keys().cloned().collect();
            for k in keys {
                if let Some(m) = self.pc_down.remove(&k) {
                    self.push(m, false, 0.0, Source::Pc);
                }
            }
            return;
        }
        let events = ctx.input(|i| i.events.clone());
        for e in events {
            if let egui::Event::Key { key, pressed, repeat, modifiers, .. } = e {
                if modifiers.command || modifiers.mac_cmd || modifiers.ctrl || modifiers.alt {
                    continue;
                }
                if key == Key::Space {
                    if pressed && !repeat {
                        self.push(TAP, true, 1.0, Source::Pc);
                    }
                    continue;
                }
                if self.pedal_key && key == Key::P && !self.pc_down.contains_key(&key) {
                    if !repeat {
                        self.set_stand_in(pressed);
                    }
                    continue;
                }
                if let Some(off) = PC_KEYS.iter().position(|&k| k == key) {
                    if pressed {
                        if repeat || self.pc_down.contains_key(&key) {
                            continue;
                        }
                        let m = (self.pc_base + off as i32).clamp(0, 127) as u8;
                        self.pc_down.insert(key, m);
                        self.push(m, true, 0.75, Source::Pc);
                    } else if let Some(m) = self.pc_down.remove(&key) {
                        self.push(m, false, 0.0, Source::Pc);
                    }
                } else if pressed && !repeat {
                    match key {
                        Key::Z => self.shift_octave(-1),
                        Key::X => self.shift_octave(1),
                        _ => {}
                    }
                }
            }
        }
        // release keys if the window lost focus
        if !ctx.input(|i| i.focused) {
            let keys: Vec<Key> = self.pc_down.keys().cloned().collect();
            for k in keys {
                if let Some(m) = self.pc_down.remove(&k) {
                    self.push(m, false, 0.0, Source::Pc);
                }
            }
        }
    }

    /// Take everything queued since the last call, updating held-key state.
    pub fn drain(&mut self) -> Vec<NoteEvt> {
        let v: Vec<NoteEvt> = match self.queue.lock() {
            Ok(mut q) => std::mem::take(&mut *q),
            Err(_) => Vec::new(),
        };
        for e in &v {
            if e.midi < 128 {
                let h = &mut self.held[e.midi as usize];
                if e.down {
                    *h = h.saturating_add(1);
                } else {
                    *h = h.saturating_sub(1);
                }
            }
        }
        v
    }

    pub fn clear_held(&mut self) {
        self.held = [0; 128];
    }
}

fn spawn_midi_scanner(
    queue: Arc<Mutex<Vec<NoteEvt>>>,
    names: Arc<Mutex<Vec<String>>>,
    pedal: Arc<Mutex<u16>>,
    pedal_queue: PedalQueue,
    ctx: egui::Context,
) {
    std::thread::spawn(move || {
        let mut conns: HashMap<String, midir::MidiInputConnection<()>> = HashMap::new();
        loop {
            if let Ok(probe) = midir::MidiInput::new("Tonic scan") {
                let ports = probe.ports();
                let mut present: Vec<String> = Vec::new();
                for p in &ports {
                    if let Ok(name) = probe.port_name(p) {
                        present.push(name);
                    }
                }
                // drop vanished
                let before = conns.len();
                conns.retain(|k, _| present.contains(k));
                if conns.len() != before {
                    if let Ok(mut p) = pedal.lock() {
                        if *p != 0 {
                            push_pedal(&pedal_queue, false, false);
                        }
                        *p = 0; // port gone: release any held pedal
                    }
                }
                for p in &ports {
                    let Ok(name) = probe.port_name(p) else { continue };
                    if conns.contains_key(&name) {
                        continue;
                    }
                    if let Ok(mut inp) = midir::MidiInput::new("Tonic in") {
                        inp.ignore(midir::Ignore::All);
                        let q = queue.clone();
                        let ped = pedal.clone();
                        let pq = pedal_queue.clone();
                        let c = ctx.clone();
                        let res = inp.connect(
                            p,
                            "tonic-in",
                            move |_t, msg, _| {
                                handle_midi(msg, &q, &ped, &pq);
                                c.request_repaint();
                            },
                            (),
                        );
                        if let Ok(conn) = res {
                            conns.insert(name, conn);
                        }
                    }
                }
                if let Ok(mut n) = names.lock() {
                    let mut v: Vec<String> = conns.keys().cloned().collect();
                    v.sort();
                    *n = v;
                }
            }
            std::thread::sleep(Duration::from_secs(3));
        }
    });
}

/// Per-channel CC64 state as a bitmask (bit n = channel n pedal down).
/// Some keyboards (e.g. Yamaha PSR-E373) send the pedal on several channels,
/// so the pedal counts as down when ANY channel has it down.
fn handle_midi(msg: &[u8], queue: &Arc<Mutex<Vec<NoteEvt>>>, pedal: &Arc<Mutex<u16>>, pedal_queue: &PedalQueue) {
    let now = Instant::now();
    let mut i = 0;
    let mut running: u8 = 0;
    while i < msg.len() {
        let b = msg[i];
        let status;
        if b & 0x80 != 0 {
            if b >= 0xF8 {
                i += 1; // realtime, no data
                continue;
            }
            if b == 0xF0 {
                // sysex: skip to end
                while i < msg.len() && msg[i] != 0xF7 {
                    i += 1;
                }
                i += 1;
                running = 0;
                continue;
            }
            if b >= 0xF0 {
                // other system common: skip status and its data bytes
                i += 1;
                while i < msg.len() && msg[i] & 0x80 == 0 {
                    i += 1;
                }
                running = 0;
                continue;
            }
            status = b;
            running = b;
            i += 1;
        } else if running != 0 {
            status = running;
        } else {
            i += 1;
            continue;
        }
        let kind = status & 0xF0;
        let need = if kind == 0xC0 || kind == 0xD0 { 1 } else { 2 };
        if i + need > msg.len() || msg[i..i + need].iter().any(|x| x & 0x80 != 0) {
            // truncated/garbled: drop the byte and resync
            i += 1;
            continue;
        }
        let d1 = msg[i];
        let d2 = if need == 2 { msg[i + 1] } else { 0 };
        i += need;
        match kind {
            0x90 if d2 > 0 => {
                if let Ok(mut q) = queue.lock() {
                    q.push(NoteEvt { midi: d1, down: true, vel: d2 as f32 / 127.0, at: now, src: Source::Midi });
                }
            }
            0x90 | 0x80 => {
                if let Ok(mut q) = queue.lock() {
                    q.push(NoteEvt { midi: d1, down: false, vel: 0.0, at: now, src: Source::Midi });
                }
            }
            0xB0 if d1 == 64 => {
                if let Ok(mut p) = pedal.lock() {
                    let bit = 1u16 << (status & 0x0F);
                    let was = *p != 0;
                    if d2 >= 64 {
                        *p |= bit;
                    } else {
                        *p &= !bit;
                    }
                    // one event per press or lift, however many channels repeat it
                    if was != (*p != 0) {
                        push_pedal(pedal_queue, !was, false);
                    }
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod midi_tests {
    use super::*;

    fn setup() -> (Arc<Mutex<Vec<NoteEvt>>>, Arc<Mutex<u16>>) {
        (Arc::new(Mutex::new(Vec::new())), Arc::new(Mutex::new(0)))
    }
    fn feed(msgs: &[&[u8]], q: &Arc<Mutex<Vec<NoteEvt>>>, p: &Arc<Mutex<u16>>) {
        for m in msgs {
            handle_midi(m, q, p, &Default::default());
        }
    }
    fn down(p: &Arc<Mutex<u16>>) -> bool {
        *p.lock().unwrap() != 0
    }

    #[test]
    fn psr_e373_pedal_down_then_up() {
        let (q, p) = setup();
        feed(&[&[0xB0, 0x40, 0x7F], &[0xB1, 0x40, 0x7F], &[0xB2, 0x40, 0x00]], &q, &p);
        assert!(down(&p));
        feed(&[&[0xB0, 0x40, 0x00], &[0xB1, 0x40, 0x00], &[0xB2, 0x40, 0x00]], &q, &p);
        assert!(!down(&p));
    }

    #[test]
    fn single_channel_keyboard() {
        let (q, p) = setup();
        feed(&[&[0xB0, 64, 127]], &q, &p);
        assert!(down(&p));
        feed(&[&[0xB0, 64, 0]], &q, &p);
        assert!(!down(&p));
        feed(&[&[0xB3, 64, 64]], &q, &p);
        assert!(down(&p));
        feed(&[&[0xB3, 64, 63]], &q, &p);
        assert!(!down(&p));
    }

    #[test]
    fn multi_message_buffer() {
        let (q, p) = setup();
        handle_midi(&[0x90, 60, 100, 0xB0, 64, 127], &q, &p, &Default::default());
        assert!(down(&p));
        let qq = q.lock().unwrap();
        assert_eq!(qq.len(), 1);
        assert_eq!(qq[0].midi, 60);
        assert!(qq[0].down);
    }

    #[test]
    fn running_status_and_note_off() {
        let (q, p) = setup();
        handle_midi(&[0x90, 60, 100, 62, 90, 60, 0, 0x80, 62, 0], &q, &p, &Default::default());
        let qq = q.lock().unwrap();
        let v: Vec<(u8, bool)> = qq.iter().map(|e| (e.midi, e.down)).collect();
        assert_eq!(v, vec![(60, true), (62, true), (60, false), (62, false)]);
    }

    #[test]
    fn ignores_other_messages_and_truncation() {
        let (q, p) = setup();
        handle_midi(&[0xF8, 0xC0, 5, 0x90, 60], &q, &p, &Default::default());
        assert!(q.lock().unwrap().is_empty());
        assert!(!down(&p));
    }

    #[test]
    fn combined_channels_give_one_pedal_event_each_way() {
        let (q, p) = setup();
        let pq: PedalQueue = Default::default();
        // PSR-E373: channels 1 to 3 per movement, channel 3 always 0
        for m in [[0xB0, 64, 127], [0xB1, 64, 127], [0xB2, 64, 0]] {
            handle_midi(&m, &q, &p, &pq);
        }
        for m in [[0xB0, 64, 0], [0xB1, 64, 0], [0xB2, 64, 0]] {
            handle_midi(&m, &q, &p, &pq);
        }
        let v: Vec<bool> = pq.lock().unwrap().iter().map(|e| e.down).collect();
        assert_eq!(v, vec![true, false]);
        assert!(!down(&p));
        assert!(q.lock().unwrap().is_empty());
    }

    #[test]
    fn pedal_queue_is_bounded() {
        let pq: PedalQueue = Default::default();
        for i in 0..(PEDAL_QUEUE + 50) {
            push_pedal(&pq, i % 2 == 0, false);
        }
        assert_eq!(pq.lock().unwrap().len(), PEDAL_QUEUE);
    }
}
