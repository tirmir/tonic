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

pub struct Input {
    queue: Arc<Mutex<Vec<NoteEvt>>>,
    pub midi_names: Arc<Mutex<Vec<String>>>,
    /// MIDI note number for the "A" key.
    pub pc_base: i32,
    pc_down: HashMap<Key, u8>,
    held: [u8; 128],
    pub sustain_pedal: Arc<Mutex<bool>>,
}

impl Input {
    pub fn new(ctx: &egui::Context) -> Input {
        let queue: Arc<Mutex<Vec<NoteEvt>>> = Arc::new(Mutex::new(Vec::new()));
        let names = Arc::new(Mutex::new(Vec::new()));
        let pedal = Arc::new(Mutex::new(false));
        spawn_midi_scanner(queue.clone(), names.clone(), pedal.clone(), ctx.clone());
        Input { queue, midi_names: names, pc_base: 60, pc_down: HashMap::new(), held: [0; 128], sustain_pedal: pedal }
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
    pedal: Arc<Mutex<bool>>,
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
                conns.retain(|k, _| present.contains(k));
                for p in &ports {
                    let Ok(name) = probe.port_name(p) else { continue };
                    if conns.contains_key(&name) {
                        continue;
                    }
                    if let Ok(mut inp) = midir::MidiInput::new("Tonic in") {
                        inp.ignore(midir::Ignore::All);
                        let q = queue.clone();
                        let ped = pedal.clone();
                        let c = ctx.clone();
                        let res = inp.connect(
                            p,
                            "tonic-in",
                            move |_t, msg, _| {
                                handle_midi(msg, &q, &ped);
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

fn handle_midi(msg: &[u8], queue: &Arc<Mutex<Vec<NoteEvt>>>, pedal: &Arc<Mutex<bool>>) {
    if msg.len() < 2 {
        return;
    }
    let status = msg[0] & 0xF0;
    let d1 = msg[1];
    let d2 = msg.get(2).copied().unwrap_or(0);
    let now = Instant::now();
    let mut push = |midi: u8, down: bool, vel: f32| {
        if let Ok(mut q) = queue.lock() {
            q.push(NoteEvt { midi, down, vel, at: now, src: Source::Midi });
        }
    };
    match status {
        0x90 if d2 > 0 => push(d1, true, d2 as f32 / 127.0),
        0x90 | 0x80 => push(d1, false, 0.0),
        0xB0 if d1 == 64 => {
            if let Ok(mut p) = pedal.lock() {
                *p = d2 >= 64;
            }
        }
        _ => {}
    }
}
