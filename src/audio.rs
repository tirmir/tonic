//! Polyphonic synthesized piano, sequencer and metronome on a cpal output stream.

use crate::sampler::{self, SampleSet};
use crate::score::Onset;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU8, Ordering};
use std::sync::{mpsc, Arc};

#[derive(Clone, Copy, Debug)]
pub enum Action {
    On(u8, f32),
    Off(u8),
    /// metronome click (true = accent)
    Click(bool),
    /// woodblock tap used when listening to rhythms
    Tap,
    /// report onset index to the UI
    Mark(i32),
    End,
}

enum Cmd {
    On(u8, f32),
    Off(u8),
    AllOff,
    Sustain(bool),
    Volume(f32),
    Seq(Vec<(f64, Action)>),
    Backing(Vec<(f64, Action)>),
    StopSeq,
    MetroStart(f64, u32),
    MetroStop,
    Tap,
    SetSamples(Arc<SampleSet>),
    Sampled(bool),
}

/// State of the sampled-piano loader.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SamplerState {
    Idle,
    Loading,
    Ready,
    /// No sample folder (or no readable files) found.
    None,
}

pub struct Shared {
    seq_index: AtomicI32,
    seq_active: AtomicBool,
    metro_count: AtomicU32,
    metro_beat: AtomicU32,
    metro_on: AtomicBool,
    sampler_state: AtomicU8,
    sampler_done: AtomicU32,
    sampler_total: AtomicU32,
    sampler_layers: AtomicU32,
    sampler_zones: AtomicU32,
}

impl Shared {
    fn new() -> Shared {
        Shared {
            seq_index: AtomicI32::new(-1),
            seq_active: AtomicBool::new(false),
            metro_count: AtomicU32::new(0),
            metro_beat: AtomicU32::new(0),
            metro_on: AtomicBool::new(false),
            sampler_state: AtomicU8::new(0),
            sampler_done: AtomicU32::new(0),
            sampler_total: AtomicU32::new(0),
            sampler_layers: AtomicU32::new(0),
            sampler_zones: AtomicU32::new(0),
        }
    }
}

pub struct Audio {
    tx: mpsc::Sender<Cmd>,
    shared: Arc<Shared>,
    _stream: Option<cpal::Stream>,
    pub ok: bool,
}

impl Audio {
    pub fn new() -> Audio {
        let (tx, rx) = mpsc::channel();
        let shared = Arc::new(Shared::new());
        let stream = Self::start_stream(rx, shared.clone());
        let ok = stream.is_some();
        Audio { tx, shared, _stream: stream, ok }
    }

    /// Look for a sample folder and decode it on a background thread (once).
    pub fn start_sample_loading(&self) {
        if self.shared.sampler_state.compare_exchange(0, 1, Ordering::SeqCst, Ordering::SeqCst).is_err() {
            return;
        }
        let tx = self.tx.clone();
        let sh = self.shared.clone();
        std::thread::spawn(move || {
            let Some(dir) = sampler::find_dir() else {
                sh.sampler_state.store(3, Ordering::SeqCst);
                return;
            };
            let prog = |d: u32, t: u32| {
                sh.sampler_done.store(d, Ordering::Relaxed);
                sh.sampler_total.store(t, Ordering::Relaxed);
            };
            match sampler::load_dir(&dir, &prog) {
                Ok(set) => {
                    sh.sampler_layers.store(set.layers.len() as u32, Ordering::Relaxed);
                    sh.sampler_zones.store(set.zones.len() as u32, Ordering::Relaxed);
                    let _ = tx.send(Cmd::SetSamples(Arc::new(set)));
                    sh.sampler_state.store(2, Ordering::SeqCst);
                }
                Err(e) => {
                    eprintln!("Tonic: sample library not loaded: {e}");
                    sh.sampler_state.store(3, Ordering::SeqCst);
                }
            }
        });
    }
    pub fn sampler_state(&self) -> SamplerState {
        match self.shared.sampler_state.load(Ordering::SeqCst) {
            1 => SamplerState::Loading,
            2 => SamplerState::Ready,
            3 => SamplerState::None,
            _ => SamplerState::Idle,
        }
    }
    /// (files decoded, files total)
    pub fn sampler_progress(&self) -> (u32, u32) {
        (self.shared.sampler_done.load(Ordering::Relaxed), self.shared.sampler_total.load(Ordering::Relaxed))
    }
    /// (samples, velocity layers) of the loaded library.
    pub fn sampler_info(&self) -> (u32, u32) {
        (self.shared.sampler_zones.load(Ordering::Relaxed), self.shared.sampler_layers.load(Ordering::Relaxed))
    }
    /// Play from the sample library when it is loaded; otherwise the synth.
    pub fn set_sampled(&self, on: bool) {
        let _ = self.tx.send(Cmd::Sampled(on));
    }

    fn start_stream(rx: mpsc::Receiver<Cmd>, shared: Arc<Shared>) -> Option<cpal::Stream> {
        let host = cpal::default_host();
        let device = host.default_output_device()?;
        let supported = device.default_output_config().ok()?;
        if supported.sample_format() != cpal::SampleFormat::F32 {
            eprintln!("Tonic: unsupported audio sample format {:?}", supported.sample_format());
            return None;
        }
        let config: cpal::StreamConfig = supported.into();
        let channels = config.channels as usize;
        let sr = config.sample_rate as f32;
        let mut engine = Engine::new(sr, rx, shared);
        let stream = device
            .build_output_stream(
                config,
                move |data: &mut [f32], _| engine.render_guarded(data, channels),
                |e| eprintln!("Tonic audio error: {e}"),
                None,
            )
            .ok()?;
        stream.play().ok()?;
        Some(stream)
    }

    pub fn note_on(&self, midi: u8, vel: f32) {
        let _ = self.tx.send(Cmd::On(midi, vel));
    }
    pub fn note_off(&self, midi: u8) {
        let _ = self.tx.send(Cmd::Off(midi));
    }
    pub fn all_off(&self) {
        let _ = self.tx.send(Cmd::AllOff);
    }
    pub fn set_sustain(&self, on: bool) {
        let _ = self.tx.send(Cmd::Sustain(on));
    }
    pub fn set_volume(&self, v: f32) {
        let _ = self.tx.send(Cmd::Volume(v));
    }

    /// Replace the running sequence (if any) with these (seconds, action) events.
    pub fn play_events(&self, events: Vec<(f64, Action)>) {
        let _ = self.tx.send(Cmd::Seq(events));
    }
    pub fn stop(&self) {
        let _ = self.tx.send(Cmd::StopSeq);
    }

    /// Accompaniment for wait mode: add note events to the sequence without releasing the notes
    /// already sounding. Notes queued earlier that have not started yet are dropped.
    pub fn back_up(&self, events: Vec<(f64, Action)>) {
        let _ = self.tx.send(Cmd::Backing(events));
    }

    pub fn play_chord(&self, notes: &[u8], vel: f32, dur: f64) {
        let mut ev: Vec<(f64, Action)> = notes.iter().map(|&n| (0.0, Action::On(n, vel))).collect();
        ev.extend(notes.iter().map(|&n| (dur, Action::Off(n))));
        ev.push((dur + 0.05, Action::End));
        self.play_events(ev);
    }

    /// Play notes one after another.
    pub fn play_line(&self, notes: &[u8], vel: f32, step: f64) {
        let mut ev = Vec::new();
        for (i, &n) in notes.iter().enumerate() {
            let t = i as f64 * step;
            ev.push((t, Action::Mark(i as i32)));
            ev.push((t, Action::On(n, vel)));
            ev.push((t + step * 0.92, Action::Off(n)));
        }
        ev.push((notes.len() as f64 * step, Action::End));
        self.play_events(ev);
    }

    pub fn seq_index(&self) -> Option<usize> {
        let i = self.shared.seq_index.load(Ordering::Relaxed);
        if i >= 0 && self.seq_active() {
            Some(i as usize)
        } else {
            None
        }
    }
    pub fn seq_active(&self) -> bool {
        self.shared.seq_active.load(Ordering::Relaxed)
    }

    pub fn metronome_start(&self, secs_per_beat: f64, per_bar: u32) {
        let _ = self.tx.send(Cmd::MetroStart(secs_per_beat, per_bar.max(1)));
    }
    /// A woodblock tap right now (used for rhythm tapping feedback).
    pub fn tap(&self) {
        let _ = self.tx.send(Cmd::Tap);
    }
    pub fn metronome_stop(&self) {
        let _ = self.tx.send(Cmd::MetroStop);
    }
    /// (tick counter, beat index within the bar, running)
    pub fn metro_state(&self) -> (u32, u32, bool) {
        (
            self.shared.metro_count.load(Ordering::Relaxed),
            self.shared.metro_beat.load(Ordering::Relaxed),
            self.shared.metro_on.load(Ordering::Relaxed),
        )
    }
}

/// The queue after adding accompaniment at sample `pos`: of the old events only the note-offs
/// survive (so sounding notes still end), except for keys that are about to be struck again.
/// `new` is timed relative to `pos`.
fn merge_backing(pending: &[(u64, Action)], pos: u64, new: &[(u64, Action)]) -> Vec<(u64, Action)> {
    let struck = |m: u8| new.iter().any(|(_, a)| matches!(a, Action::On(n, _) if *n == m));
    let mut ev: Vec<(u64, Action)> = pending.iter().filter(|(_, a)| matches!(a, Action::Off(m) if !struck(*m))).copied().collect();
    ev.extend(new.iter().map(|&(t, a)| (pos + t, a)));
    ev.sort_by_key(|e| e.0);
    ev
}

/// Convert score onsets into timed events. `bpm` is quarter notes per minute.
pub fn onsets_to_events(onsets: &[Onset], bpm: f32, vel: f32) -> Vec<(f64, Action)> {
    let spb = 60.0 / bpm as f64;
    let mut ev = Vec::new();
    let mut end = 0.0f64;
    for (i, o) in onsets.iter().enumerate() {
        let t = o.start as f64 * spb;
        ev.push((t, Action::Mark(i as i32)));
        for &(m, b) in &o.notes {
            ev.push((t, Action::On(m, vel)));
            let off = t + b as f64 * spb * 0.93;
            ev.push((off, Action::Off(m)));
            end = end.max(t + b as f64 * spb);
        }
    }
    ev.push((end + 0.1, Action::End));
    ev
}

// ---------------------------------------------------------------------------

const MAX_PARTIALS: usize = 12;
const BASE_AMPS: [f32; MAX_PARTIALS] = [1.0, 0.72, 0.5, 0.34, 0.24, 0.2, 0.12, 0.1, 0.07, 0.05, 0.04, 0.03];

#[derive(Clone, Copy, Default)]
struct Partial {
    re: f32,
    im: f32,
    c: f32,
    s: f32,
    amp: f32,
    e1: f32,
    e2: f32,
    d1: f32,
    d2: f32,
}

struct Voice {
    midi: u8,
    p: [Partial; MAX_PARTIALS],
    n: usize,
    age: u32,
    held: bool,
    sustained: bool,
    from_seq: bool,
    releasing: bool,
    rel: f32,
    rel_decay: f32,
    att: f32,
    att_rate: f32,
    noise_env: f32,
    noise_decay: f32,
    noise_lp: f32,
    gain: f32,
    pan_l: f32,
    pan_r: f32,
    noise_amt: f32,
}

impl Voice {
    fn new(midi: u8, vel: f32, sr: f32, from_seq: bool) -> Voice {
        let m = midi as f32;
        let f0 = 440.0 * 2f32.powf((m - 69.0) / 12.0);
        let b = 0.00012 * 2f32.powf((m - 60.0) / 18.0);
        let tau2 = (3.2 * 2f32.powf(-(m - 60.0) / 24.0)).clamp(0.5, 6.0);
        let tau1 = (0.55 * 2f32.powf(-(m - 60.0) / 36.0)).clamp(0.15, 0.9);
        let mut p = [Partial::default(); MAX_PARTIALS];
        let mut n = 0;
        for k in 1..=MAX_PARTIALS {
            let kf = k as f32;
            let f = kf * f0 * (1.0 + b * kf * kf).sqrt();
            if f > 0.45 * sr || f > 9000.0 {
                break;
            }
            let w = 2.0 * std::f32::consts::PI * f / sr;
            let t1 = tau1 / (1.0 + 0.5 * (kf - 1.0));
            let t2 = tau2 / (1.0 + 0.45 * (kf - 1.0));
            // slightly detune alternate partials for a livelier tone
            p[n] = Partial {
                re: 1.0,
                im: 0.0,
                c: w.cos(),
                s: w.sin(),
                amp: BASE_AMPS[k - 1] * vel.powf((kf - 1.0) * 0.18),
                e1: 1.0,
                e2: 1.0,
                d1: (-1.0 / (t1 * sr)).exp(),
                d2: (-1.0 / (t2 * sr)).exp(),
            };
            n += 1;
        }
        let tau_rel = (0.35 - (m - 36.0) * 0.003).clamp(0.08, 0.35);
        let pan = ((m - 60.0) / 48.0).clamp(-1.0, 1.0) * 0.35;
        Voice {
            midi,
            p,
            n,
            age: 0,
            held: true,
            sustained: false,
            from_seq,
            releasing: false,
            rel: 1.0,
            rel_decay: (-1.0 / (tau_rel * sr)).exp(),
            att: 0.0,
            att_rate: 1.0 - (-1.0 / (0.0025 * sr)).exp(),
            noise_env: 1.0,
            noise_decay: (-1.0 / (0.012 * sr)).exp(),
            noise_lp: 0.0,
            gain: 0.13 * (0.15 + 0.85 * vel.powf(0.9)),
            pan_l: (0.5 * (1.0 - pan)).sqrt(),
            pan_r: (0.5 * (1.0 + pan)).sqrt(),
            noise_amt: 0.5 * vel.powf(1.3) * (1.0 - ((m - 36.0) / 100.0).clamp(0.0, 0.6)),
        }
    }

    fn release(&mut self) {
        self.held = false;
        self.sustained = false;
        self.releasing = true;
    }

    #[inline]
    fn sample(&mut self, noise: f32) -> f32 {
        let mut sum = 0.0;
        for p in self.p[..self.n].iter_mut() {
            let nr = p.re * p.c - p.im * p.s;
            let ni = p.re * p.s + p.im * p.c;
            p.re = nr;
            p.im = ni;
            sum += ni * p.amp * (0.62 * p.e1 + 0.38 * p.e2);
            p.e1 *= p.d1;
            p.e2 *= p.d2;
        }
        self.att += (1.0 - self.att) * self.att_rate;
        self.noise_lp += (noise - self.noise_lp) * 0.25;
        let nz = self.noise_lp * self.noise_env * self.noise_amt;
        self.noise_env *= self.noise_decay;
        if self.releasing {
            self.rel *= self.rel_decay;
        }
        self.age += 1;
        (sum * self.att + nz * 0.6) * self.gain * self.rel
    }

    fn finished(&self) -> bool {
        self.rel < 0.0008 || self.p[0].e2 < 0.0004 || self.age > 48000 * 20
    }
}

const MAX_SVOICES: usize = 24;
/// Source frames over which the end of a recording is faded, so that it does not click.
const END_FADE_FRAMES: f64 = 256.0;

/// One playing sample, resampled on the fly (linear interpolation).
struct SVoice {
    midi: u8,
    data: Arc<Vec<i16>>,
    frames: usize,
    pos: f64,
    step: f64,
    gain: f32,
    age: u32,
    held: bool,
    sustained: bool,
    from_seq: bool,
    releasing: bool,
    rel: f32,
    rel_decay: f32,
    att: f32,
    att_rate: f32,
}

impl SVoice {
    fn new(set: &SampleSet, midi: u8, vel: f32, sr: f32, from_seq: bool) -> Option<SVoice> {
        let (zi, ratio) = set.pick(midi, vel)?;
        let z = &set.zones[zi];
        let m = midi as f32;
        let tau_rel = (0.32 - (m - 36.0) * 0.0025).clamp(0.08, 0.32);
        Some(SVoice {
            midi,
            data: z.data.clone(),
            frames: z.frames(),
            pos: 0.0,
            step: ratio * z.sr as f64 / sr as f64,
            gain: 0.42 * (0.7 + 0.3 * vel),
            age: 0,
            held: true,
            sustained: false,
            from_seq,
            releasing: false,
            rel: 1.0,
            rel_decay: (-1.0 / (tau_rel * sr)).exp(),
            att: 0.0,
            att_rate: 1.0 - (-1.0 / (0.0015 * sr)).exp(),
        })
    }

    fn release(&mut self) {
        self.held = false;
        self.sustained = false;
        self.releasing = true;
    }

    #[inline]
    fn sample(&mut self) -> (f32, f32) {
        let i = self.pos as usize;
        // a voice is only removed at the end of the block, so it may be asked for more
        if i >= self.frames {
            return (0.0, 0.0);
        }
        let end = ((self.frames as f64 - self.pos) / END_FADE_FRAMES).min(1.0) as f32;
        let f = (self.pos - i as f64) as f32;
        let j = (i + 1).min(self.frames - 1);
        let d = &self.data;
        let l = d[i * 2] as f32 + (d[j * 2] as f32 - d[i * 2] as f32) * f;
        let r = d[i * 2 + 1] as f32 + (d[j * 2 + 1] as f32 - d[i * 2 + 1] as f32) * f;
        self.pos += self.step;
        self.att += (1.0 - self.att) * self.att_rate;
        if self.releasing {
            self.rel *= self.rel_decay;
        }
        self.age += 1;
        let g = self.gain * self.att * self.rel * end * (1.0 / 32768.0);
        (l * g, r * g)
    }

    fn finished(&self) -> bool {
        self.pos as usize + 1 >= self.frames || self.rel < 0.0008
    }
}

struct Click {
    ph1: f32,
    ph2: f32,
    w1: f32,
    w2: f32,
    amp: f32,
    env: f32,
    decay: f32,
    nlp: f32,
}

struct SeqState {
    ev: Vec<(u64, Action)>,
    next: usize,
    pos: u64,
}

struct Metro {
    interval: u64,
    until: u64,
    beat: u32,
    per_bar: u32,
}

struct Engine {
    sr: f32,
    rx: mpsc::Receiver<Cmd>,
    shared: Arc<Shared>,
    voices: Vec<Voice>,
    svoices: Vec<SVoice>,
    samples: Option<Arc<SampleSet>>,
    use_samples: bool,
    clicks: Vec<Click>,
    sustain: bool,
    vol: f32,
    seq: Option<SeqState>,
    metro: Option<Metro>,
    rng: u32,
}

impl Engine {
    fn new(sr: f32, rx: mpsc::Receiver<Cmd>, shared: Arc<Shared>) -> Engine {
        Engine {
            sr,
            rx,
            shared,
            voices: Vec::with_capacity(32),
            svoices: Vec::with_capacity(MAX_SVOICES + 2),
            samples: None,
            use_samples: false,
            clicks: Vec::with_capacity(16),
            sustain: false,
            vol: 0.8,
            seq: None,
            metro: None,
            rng: 0x1234_5678,
        }
    }

    fn rand(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        (x as f32 / u32::MAX as f32) * 2.0 - 1.0
    }

    fn sampled_note_on(&mut self, midi: u8, vel: f32, from_seq: bool) -> bool {
        let Some(set) = self.samples.clone() else { return false };
        let Some(v) = SVoice::new(&set, midi, vel, self.sr, from_seq) else { return false };
        for o in self.svoices.iter_mut() {
            if o.midi == midi && o.from_seq == from_seq && (o.held || o.sustained) {
                o.release();
            }
        }
        if self.svoices.len() >= MAX_SVOICES {
            let idx = self
                .svoices
                .iter()
                .enumerate()
                .filter(|(_, v)| v.releasing)
                .max_by_key(|(_, v)| v.age)
                .map(|(i, _)| i)
                .or_else(|| self.svoices.iter().enumerate().max_by_key(|(_, v)| v.age).map(|(i, _)| i));
            if let Some(i) = idx {
                self.svoices.swap_remove(i);
            }
        }
        self.svoices.push(v);
        true
    }

    fn note_on(&mut self, midi: u8, vel: f32, from_seq: bool) {
        if self.use_samples && self.sampled_note_on(midi, vel.clamp(0.05, 1.0), from_seq) {
            return;
        }
        // retrigger: release an existing voice of the same origin and note
        for v in self.voices.iter_mut() {
            if v.midi == midi && v.from_seq == from_seq && (v.held || v.sustained) {
                v.release();
            }
        }
        if self.voices.len() >= 28 {
            // steal the oldest releasing voice, otherwise the oldest
            let idx = self
                .voices
                .iter()
                .enumerate()
                .filter(|(_, v)| v.releasing)
                .max_by_key(|(_, v)| v.age)
                .map(|(i, _)| i)
                .or_else(|| self.voices.iter().enumerate().max_by_key(|(_, v)| v.age).map(|(i, _)| i));
            if let Some(i) = idx {
                self.voices.swap_remove(i);
            }
        }
        self.voices.push(Voice::new(midi, vel.clamp(0.05, 1.0), self.sr, from_seq));
    }

    fn note_off(&mut self, midi: u8, from_seq: bool) {
        let sustain = self.sustain && !from_seq;
        for v in self.voices.iter_mut() {
            if v.midi == midi && v.from_seq == from_seq && v.held {
                if sustain {
                    v.held = false;
                    v.sustained = true;
                } else {
                    v.release();
                }
            }
        }
        for v in self.svoices.iter_mut() {
            if v.midi == midi && v.from_seq == from_seq && v.held {
                if sustain {
                    v.held = false;
                    v.sustained = true;
                } else {
                    v.release();
                }
            }
        }
    }

    fn add_click(&mut self, f1: f32, f2: f32, amp: f32, decay_s: f32) {
        let w = |f: f32| 2.0 * std::f32::consts::PI * f / self.sr;
        let c = Click {
            ph1: 0.0,
            ph2: 0.0,
            w1: w(f1),
            w2: w(f2),
            amp,
            env: 1.0,
            decay: (-1.0 / (decay_s * self.sr)).exp(),
            nlp: 0.0,
        };
        if self.clicks.len() > 16 {
            self.clicks.remove(0);
        }
        self.clicks.push(c);
    }

    fn apply(&mut self, a: Action) {
        match a {
            Action::On(m, v) => self.note_on(m, v, true),
            Action::Off(m) => self.note_off(m, true),
            Action::Click(acc) => {
                if acc {
                    self.add_click(1750.0, 2950.0, 0.5, 0.022);
                } else {
                    self.add_click(1180.0, 1980.0, 0.36, 0.018);
                }
            }
            Action::Tap => self.add_click(760.0, 1330.0, 0.6, 0.05),
            Action::Mark(i) => self.shared.seq_index.store(i, Ordering::Relaxed),
            Action::End => {
                self.shared.seq_active.store(false, Ordering::Relaxed);
                self.shared.seq_index.store(-1, Ordering::Relaxed);
            }
        }
    }

    fn stop_seq(&mut self) {
        for v in self.voices.iter_mut() {
            if v.from_seq && (v.held || v.sustained) {
                v.release();
            }
        }
        for v in self.svoices.iter_mut() {
            if v.from_seq && (v.held || v.sustained) {
                v.release();
            }
        }
        self.seq = None;
        self.shared.seq_active.store(false, Ordering::Relaxed);
        self.shared.seq_index.store(-1, Ordering::Relaxed);
    }

    fn handle(&mut self, c: Cmd) {
        match c {
            Cmd::On(m, v) => self.note_on(m, v, false),
            Cmd::Off(m) => self.note_off(m, false),
            Cmd::AllOff => {
                for v in self.voices.iter_mut() {
                    v.release();
                }
                for v in self.svoices.iter_mut() {
                    v.release();
                }
            }
            Cmd::SetSamples(set) => self.samples = Some(set),
            Cmd::Sampled(on) => self.use_samples = on,
            Cmd::Sustain(on) => {
                self.sustain = on;
                if !on {
                    for v in self.voices.iter_mut() {
                        if v.sustained {
                            v.release();
                        }
                    }
                    for v in self.svoices.iter_mut() {
                        if v.sustained {
                            v.release();
                        }
                    }
                }
            }
            Cmd::Volume(v) => self.vol = v.clamp(0.0, 1.0),
            Cmd::Seq(events) => {
                self.stop_seq();
                let sr = self.sr as f64;
                let mut ev: Vec<(u64, Action)> = events.into_iter().map(|(t, a)| ((t.max(0.0) * sr) as u64, a)).collect();
                ev.sort_by_key(|e| e.0);
                self.shared.seq_active.store(true, Ordering::Relaxed);
                self.shared.seq_index.store(-1, Ordering::Relaxed);
                self.seq = Some(SeqState { ev, next: 0, pos: 0 });
            }
            Cmd::Backing(events) => {
                let sr = self.sr as f64;
                let new: Vec<(u64, Action)> = events.into_iter().map(|(t, a)| ((t.max(0.0) * sr) as u64, a)).collect();
                let (pos, pending) = match self.seq.take() {
                    Some(s) => (s.pos, s.ev[s.next..].to_vec()),
                    None => (0, vec![]),
                };
                self.shared.seq_active.store(true, Ordering::Relaxed);
                self.shared.seq_index.store(-1, Ordering::Relaxed);
                self.seq = Some(SeqState { ev: merge_backing(&pending, pos, &new), next: 0, pos });
            }
            Cmd::StopSeq => self.stop_seq(),
            Cmd::MetroStart(secs, per_bar) => {
                self.metro = Some(Metro { interval: (secs * self.sr as f64) as u64, until: 0, beat: 0, per_bar });
                self.shared.metro_on.store(true, Ordering::Relaxed);
            }
            Cmd::Tap => self.apply(Action::Tap),
            Cmd::MetroStop => {
                self.metro = None;
                self.shared.metro_on.store(false, Ordering::Relaxed);
            }
        }
    }

    fn tick_scheduler(&mut self) {
        loop {
            let a = match &mut self.seq {
                Some(s) if s.next < s.ev.len() && s.ev[s.next].0 <= s.pos => {
                    let a = s.ev[s.next].1;
                    s.next += 1;
                    Some(a)
                }
                _ => None,
            };
            match a {
                Some(a) => self.apply(a),
                None => break,
            }
        }
        if let Some(s) = &mut self.seq {
            s.pos += 1;
            if s.next >= s.ev.len() {
                self.seq = None;
                self.shared.seq_active.store(false, Ordering::Relaxed);
            }
        }
        let mut click = None;
        if let Some(m) = &mut self.metro {
            if m.until == 0 {
                click = Some(m.beat == 0);
                self.shared.metro_beat.store(m.beat, Ordering::Relaxed);
                self.shared.metro_count.fetch_add(1, Ordering::Relaxed);
                m.beat = (m.beat + 1) % m.per_bar;
                m.until = m.interval;
            }
            m.until = m.until.saturating_sub(1);
        }
        if let Some(acc) = click {
            self.apply(Action::Click(acc));
        }
    }

    /// `render`, but a panic gives a silent block instead of aborting the app (it cannot unwind
    /// through CoreAudio).
    fn render_guarded(&mut self, out: &mut [f32], channels: usize) {
        if catch_unwind(AssertUnwindSafe(|| self.render(out, channels))).is_err() {
            out.fill(0.0);
            self.reset_sound();
            eprintln!("Tonic: audio engine panicked; all sound stopped");
        }
    }

    /// Drop everything that is sounding or scheduled, so that a bad state is not rendered again.
    fn reset_sound(&mut self) {
        self.voices.clear();
        self.svoices.clear();
        self.clicks.clear();
        self.seq = None;
        self.metro = None;
        self.shared.seq_active.store(false, Ordering::Relaxed);
        self.shared.seq_index.store(-1, Ordering::Relaxed);
        self.shared.metro_on.store(false, Ordering::Relaxed);
    }

    fn render(&mut self, out: &mut [f32], channels: usize) {
        while let Ok(c) = self.rx.try_recv() {
            self.handle(c);
        }
        let vol = self.vol * self.vol * 1.3;
        for frame in out.chunks_mut(channels) {
            self.tick_scheduler();
            let noise = self.rand();
            let (mut l, mut r) = (0.0f32, 0.0f32);
            for v in self.voices.iter_mut() {
                let s = v.sample(noise);
                l += s * v.pan_l;
                r += s * v.pan_r;
            }
            for v in self.svoices.iter_mut() {
                let (a, b) = v.sample();
                l += a;
                r += b;
            }
            for c in self.clicks.iter_mut() {
                let n = (noise * 0.5 + c.nlp * 0.5) * 0.35;
                c.nlp = noise;
                let s = ((c.ph1).sin() * 0.65 + (c.ph2).sin() * 0.35 + n) * c.env * c.amp;
                c.ph1 += c.w1;
                c.ph2 += c.w2;
                c.env *= c.decay;
                l += s;
                r += s;
            }
            // soft saturation
            let l = (l * vol * 1.2).tanh() * 0.9;
            let r = (r * vol * 1.2).tanh() * 0.9;
            match channels {
                1 => frame[0] = (l + r) * 0.5,
                _ => {
                    frame[0] = l;
                    frame[1] = r;
                    for x in frame.iter_mut().skip(2) {
                        *x = 0.0;
                    }
                }
            }
        }
        self.voices.retain(|v| !v.finished());
        self.svoices.retain(|v| !v.finished());
        self.clicks.retain(|c| c.env > 0.002);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backing_keeps_note_offs_and_drops_unplayed_notes() {
        let pending = [(50, Action::Off(48)), (60, Action::On(55, 0.7)), (90, Action::Off(55)), (95, Action::Off(60))];
        let new = [(0, Action::On(60, 0.7)), (30, Action::Off(60))];
        let ev = merge_backing(&pending, 40, &new);
        let got: Vec<(u64, String)> = ev.iter().map(|(t, a)| (*t, format!("{a:?}"))).collect();
        assert_eq!(got, [(40, "On(60, 0.7)".to_string()), (50, "Off(48)".into()), (70, "Off(60)".into()), (90, "Off(55)".into())]);
    }

    /// A sampled engine holding one recording of middle C, `frames` long.
    fn sampled_engine(frames: usize) -> (mpsc::Sender<Cmd>, Engine) {
        let (tx, rx) = mpsc::channel();
        let data: Vec<i16> = (0..frames * 2).map(|i| if i % 4 < 2 { 12000 } else { -12000 }).collect();
        let zone = sampler::Zone { midi: 60, layer: 1, sr: 48000, data: Arc::new(data) };
        tx.send(Cmd::SetSamples(Arc::new(SampleSet { zones: vec![zone], layers: vec![1] }))).unwrap();
        tx.send(Cmd::Sampled(true)).unwrap();
        (tx, Engine::new(48000.0, rx, Arc::new(Shared::new())))
    }

    /// Render stereo blocks of 512 frames until well past `frames`, checking every value.
    fn render_past(engine: &mut Engine, frames: usize) -> f32 {
        let mut peak = 0.0f32;
        for _ in 0..frames / 512 + 3 {
            let mut out = [f32::NAN; 1024];
            engine.render(&mut out, 2);
            assert!(out.iter().all(|x| x.is_finite()));
            peak = out.iter().fold(peak, |p, x| p.max(x.abs()));
        }
        peak
    }

    fn play_to_the_end(frames: usize, midi: u8, pedal: bool) {
        let (tx, mut engine) = sampled_engine(frames);
        tx.send(Cmd::Sustain(pedal)).unwrap();
        tx.send(Cmd::On(midi, 0.8)).unwrap();
        if pedal {
            tx.send(Cmd::Off(midi)).unwrap();
        }
        let peak = render_past(&mut engine, frames);
        // a very short recording is all fade
        assert!(frames < 256 || peak > 0.01, "the note should be heard, peak {peak}");
        assert!(engine.svoices.is_empty(), "the finished voice should be removed");
    }

    #[test]
    fn held_sample_ends_mid_block() {
        play_to_the_end(700, 60, false);
    }

    #[test]
    fn pedalled_sample_ends_mid_block() {
        play_to_the_end(700, 60, true);
    }

    #[test]
    fn pitched_up_sample_ends_mid_block() {
        play_to_the_end(1500, 67, false);
        play_to_the_end(1500, 84, false);
    }

    #[test]
    fn one_frame_and_empty_samples_do_not_panic() {
        play_to_the_end(1, 60, false);
        play_to_the_end(0, 60, false);
    }

    #[test]
    fn sample_lengths_around_a_block() {
        for frames in [2, 511, 512, 513, 1025] {
            play_to_the_end(frames, 60, false);
        }
    }

    #[test]
    fn a_panic_while_rendering_is_silenced_and_recovered_from() {
        let (tx, mut engine) = sampled_engine(4000);
        tx.send(Cmd::On(60, 0.8)).unwrap();
        tx.send(Cmd::Seq(vec![(1.0, Action::End)])).unwrap();
        tx.send(Cmd::MetroStart(0.5, 4)).unwrap();
        let mut out = [0.0f32; 1024];
        engine.render_guarded(&mut out, 2);

        // a voice claiming more frames than it has data panics part of the way through a block
        engine.svoices[0].data = Arc::new(vec![1000; 200]);
        out = [0.5; 1024];
        engine.render_guarded(&mut out, 2);
        assert!(out.iter().all(|&x| x == 0.0));
        assert!(engine.voices.is_empty() && engine.svoices.is_empty() && engine.clicks.is_empty());
        assert!(engine.seq.is_none() && engine.metro.is_none());
        assert!(!engine.shared.seq_active.load(Ordering::Relaxed));
        assert!(!engine.shared.metro_on.load(Ordering::Relaxed));
        assert_eq!(engine.shared.seq_index.load(Ordering::Relaxed), -1);

        tx.send(Cmd::On(60, 0.8)).unwrap();
        engine.render_guarded(&mut out, 2);
        assert!(out.iter().any(|&x| x.abs() > 0.01), "later notes should still play");
    }
}
