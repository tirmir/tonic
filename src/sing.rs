//! The sing-along player: play the chords with a count-in and click while the app plays the
//! melody softly (traditional tunes) and you sing. Chords are scored with `perf`; an optional
//! microphone meter (`mic` + `pitch`) shows how close the singing is.

use crate::audio::{Action, Audio};
use crate::changes::{self, Voicing};
use crate::input::NoteEvt;
use crate::lyrics::{self, Lyrics, Seg};
use crate::mic::Mic;
use crate::perf;
use crate::pitch::{self, Tally};
use crate::sargam;
use crate::score::Score;
use crate::singplay::{self, At, SongDef};
use crate::singsongs::{Group, SectSpan, SingSong, Slot};
use crate::transpose;
use crate::staff_view::{self, StaffOpts};
use crate::theme::{self, caption, caption_col, pal, Pill, PillKind};
use crate::waterfall::{self, WfData};
use eframe::egui::{self, Align2, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// How early (in beats) a note still counts for the chord that is about to start.
const EARLY: f32 = 0.35;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pattern {
    Block,
    RootFifth,
    Arpeggio,
    /// The chord on every beat.
    Pulse,
    /// The bass note on the strong beats, the chord between them.
    BassThenChord,
}

impl Pattern {
    fn label(self) -> &'static str {
        match self {
            Pattern::Block => "BLOCK",
            Pattern::RootFifth => "ROOT · FIFTH · CHORD",
            Pattern::Arpeggio => "ARPEGGIO",
            Pattern::Pulse => "PULSE",
            Pattern::BassThenChord => "BASS, THEN CHORD",
        }
    }
    fn guide(self) -> &'static str {
        match self {
            Pattern::Block => "PLAY ALL THE CHORD NOTES TOGETHER ON THE FIRST BEAT, AND LET THEM RING",
            Pattern::RootFifth => "ROOT ON BEAT 1, THE FIFTH ON BEAT 2, THEN THE WHOLE CHORD ON THE NEXT BEAT",
            Pattern::Arpeggio => "ROLL THE CHORD UP ONE NOTE AT A TIME, STARTING ON THE ROOT ON BEAT 1",
            Pattern::Pulse => "THE CHORD ON EVERY BEAT, LIGHTLY",
            Pattern::BassThenChord => "THE BASS NOTE ON THE STRONG BEAT, THE CHORD ON THE BEATS AFTER IT",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hands {
    Left,
    Both,
    /// The singer's way: one bass note on the left, the chord on the right.
    BassChord,
}

/// The SING & PLAY step the player was opened for.
struct Coach {
    at: At,
    def: SongDef,
    /// Which section the step practises.
    section: Option<usize>,
    /// (passed, what to say) after a pass of the finish test.
    result: Option<(bool, String)>,
    /// What the learner said about their singing.
    said: Option<bool>,
    /// Passes heard since the step was opened.
    played: bool,
}

/// What the player asks the app to do.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum CoachAct {
    /// The step is done.
    Done(At),
    /// The singer lost the thread.
    Lost(At),
    /// Move on to the next step.
    Next(At),
    /// Open the key finder.
    Range,
}

/// Immutable per-song data, shared cheaply with the UI code.
struct Data {
    song: &'static SingSong,
    slots: Vec<Slot>,
    spans: Vec<SectSpan>,
    bars: Vec<(f32, f32)>,
    total: f32,
    melody: Option<Score>,
    /// (start, beats, midi) of every melody note.
    mel_notes: Vec<(f32, f32, u8)>,
    sargam_txt: Vec<String>,
    letter_txt: Vec<String>,
    full: Score,
    full_starts: Vec<f32>,
    sa: Option<i32>,
    /// Sa with its proper spelling, e.g. "D♭".
    sa_name: Option<String>,
    /// The right hand's keys and fingers for each slot: one shape per chord.
    right: Vec<Voicing>,
}

impl Data {
    /// Flats or sharps around chord `i`: the chord itself, else the song's other chords, else
    /// the melody's key.
    fn flats(&self, i: usize) -> bool {
        let of = |s: &Slot| crate::music::flats_of(&s.chord.spelled());
        self.slots.get(i).and_then(of).or_else(|| self.slots.iter().find_map(of)).or_else(|| self.melody.as_ref().and_then(Score::prefers_flats)).unwrap_or(false)
    }
}

#[derive(Clone, Default)]
struct SlotSt {
    seen: u16,
    keys: Vec<u8>,
    wrong: u32,
    first: Option<f64>,
}

#[derive(Clone, Copy)]
struct Clock {
    t0: Instant,
    count_in: f64,
    bpm: f32,
    lo: f32,
    len: Option<f32>,
    pass: u32,
}

#[derive(Clone, Copy)]
struct ListenClock {
    t0: Instant,
    beat0: f32,
    bpm: f32,
    len: Option<f32>,
}

enum Pos {
    Idle,
    Count(u32),
    At(f32),
}

pub struct SingRun {
    d: Rc<Data>,
    /// Semitones the song is moved by.
    shift: i8,
    shift_changed: bool,
    /// The SING & PLAY view: no staff, both hands.
    simple: bool,
    coach: Option<Coach>,
    acts: Vec<CoachAct>,
    /// FIT MY VOICE is open.
    fit_open: bool,
    /// Chords the path has taught, when new ones should be shown before the run.
    known: Option<Vec<&'static str>>,
    /// That card has been seen or skipped.
    met: bool,
    follow: live::Follow,
    was_live: bool,
    /// The learner's comfortable range, when known.
    pub voice: Option<(u8, u8)>,
    /// Keys down now (for the bass note held under a new chord).
    held: Vec<u8>,
    pub tempo_pct: f32,
    pub tempo: f32,
    pub ab: Option<(usize, usize)>,
    ab_pending: Option<usize>,
    pub melody_on: bool,
    pub click: bool,
    pub wf: bool,
    pub sargam_on: bool,
    pub pattern: Pattern,
    pub hands: Hands,
    st: Vec<SlotSt>,
    res: Vec<Option<bool>>,
    clock: Option<Clock>,
    listen: Option<ListenClock>,
    pub done: bool,
    report: Option<perf::Report>,
    pub passes: u32,
    last_pass: Option<(u32, u32)>,
    feedback: Option<(String, bool)>,
    finished_flag: bool,
    // microphone
    pub sing: bool,
    mic: Option<Mic>,
    mic_err: Option<String>,
    tally: Tally,
    sung: Option<(f32, Instant)>,
    last_sample: Instant,
    /// Latest verdict for the meter: (cents off target or off the nearest note, in tune / chord tone).
    meter: Option<(f32, bool)>,
    /// Snapshots: a pretend microphone, so no real capture starts.
    demo_mic: bool,
    // intro card and lyrics
    pub show_intro: bool,
    pub intro_dismissed: bool,
    lyrics: Lyrics,
    editing: bool,
    draft: Lyrics,
    lyric_note: Option<String>,
    /// PASTE ALL box: open flag, its text, and the last split preview.
    paste_open: bool,
    paste_buf: String,
    paste_split: Option<lyrics::Split>,
    /// Pending clear confirmation: Some(None) = all, Some(Some(i)) = section i.
    clear_ask: Option<Option<usize>>,
}

impl Data {
    fn build(song: &'static SingSong, shift: i8) -> Data {
        let slots = song.slots_in(shift);
        let spans = song.sect_spans();
        let total = song.total_beats();
        let bl = song.bar_len();
        let nbars = (total / bl).round() as usize;
        let bars: Vec<(f32, f32)> = (0..nbars).map(|i| (i as f32 * bl, (i + 1) as f32 * bl)).collect();
        let melody = song.melody_score_in(shift);
        let sa_note = song.sa_note_in(shift);
        let sa = sa_note.map(|n| n.midi());
        let mut mel_notes = Vec::new();
        let (mut sargam_txt, mut letter_txt) = (Vec::new(), Vec::new());
        if let Some(m) = &melody {
            let mut t = 0.0;
            for e in &m.staves[0].events {
                if let Some(n) = e.notes.first() {
                    mel_notes.push((t, e.beats, n.midi() as u8));
                    sargam_txt.push(sargam::label_for(n.midi(), sa.unwrap_or(60)));
                    letter_txt.push(n.pc_name());
                } else {
                    sargam_txt.push(String::new());
                    letter_txt.push(String::new());
                }
                t += e.beats;
            }
        }
        let full = song.full_score_in(shift);
        let full_starts = full.onsets().iter().map(|o| o.start).collect();
        // one shape for each chord, each close to the one before it
        let mut symbols: Vec<String> = Vec::new();
        for s in &slots {
            let sym = s.chord.name.replace('♭', "b").replace('♯', "#");
            if !symbols.contains(&sym) {
                symbols.push(sym);
            }
        }
        let shapes = changes::voicings(&symbols);
        let right = slots.iter().filter_map(|s| shapes.iter().find(|v| v.chord.name == s.chord.name).cloned()).collect();
        Data { song, slots, spans, bars, total, melody, mel_notes, sargam_txt, letter_txt, full, full_starts, sa, sa_name: sa_note.map(|n| n.pc_name()), right }
    }
}

/// The left hand's note for a chord: in the octave below the chords.
pub fn bass_key(root: u8) -> u8 {
    36 + root % 12
}

fn click_unit(song: &SingSong) -> f32 {
    if song.time.1 == 8 && song.time.0 % 3 == 0 {
        1.5
    } else {
        1.0
    }
}

impl SingRun {
    pub fn new(song: &'static SingSong, intro_seen: bool, load_lyrics: bool) -> SingRun {
        let d = Data::build(song, 0);
        let names: Vec<&str> = song.sections.iter().map(|s| s.name).collect();
        let lyrics = if load_lyrics { lyrics::load(song.id).map(|l| l.fitted(&names)).unwrap_or_else(|| Lyrics::blank(song.id, &names)) } else { Lyrics::blank(song.id, &names) };
        let n = d.slots.len();
        SingRun {
            d: Rc::new(d),
            shift: 0,
            shift_changed: false,
            simple: false,
            coach: None,
            acts: vec![],
            fit_open: false,
            known: None,
            met: false,
            follow: Default::default(),
            was_live: false,
            voice: None,
            held: vec![],
            tempo_pct: 100.0,
            tempo: song.bpm,
            ab: None,
            ab_pending: None,
            melody_on: true,
            click: true,
            wf: false,
            sargam_on: true,
            pattern: Pattern::Block,
            hands: Hands::Left,
            st: vec![SlotSt::default(); n],
            res: vec![None; n],
            clock: None,
            listen: None,
            done: false,
            report: None,
            passes: 0,
            last_pass: None,
            feedback: None,
            finished_flag: false,
            sing: false,
            mic: None,
            mic_err: None,
            tally: Tally::default(),
            sung: None,
            last_sample: Instant::now(),
            meter: None,
            demo_mic: false,
            show_intro: !intro_seen,
            intro_dismissed: false,
            draft: lyrics.clone(),
            lyrics,
            editing: false,
            lyric_note: None,
            paste_open: false,
            paste_buf: String::new(),
            paste_split: None,
            clear_ask: None,
        }
    }

    // ------------------------------------------------------------------ SING & PLAY, keys

    /// The player for a SING & PLAY step: no staff, bass and chord, one section looped.
    pub fn coached(at: At, def: SongDef, song: &'static SingSong, shift: i8, ease: u32, load_lyrics: bool) -> SingRun {
        let mut r = SingRun::new(song, true, load_lyrics);
        r.set_shift(shift, None);
        r.shift_changed = false;
        r.simple = true;
        r.hands = if def.bass { Hands::BassChord } else { Hands::Left };
        r.pattern = def.pattern;
        // a finish test keeps its speed; practice starts slower after a lost thread
        let pct = if singplay::is_finish(at) { def.tempo } else { def.tempo.saturating_sub(ease).max(40) };
        r.tempo_pct = pct as f32;
        r.tempo = (song.bpm * r.tempo_pct / 100.0).round();
        let section = def.section.and_then(|n| r.d.spans.iter().position(|s| s.name == n));
        if let Some(i) = section {
            let s = &r.d.spans[i];
            r.ab = Some((s.first_bar, s.first_bar + s.bars - 1));
        }
        r.fit_open = matches!(singplay::get(at).kind, singplay::Kind::Fit(_));
        r.coach = Some(Coach { at, def, section, result: None, said: None, played: false });
        r
    }

    /// The SING & PLAY view for a song outside any step.
    pub fn simple_view(&mut self) {
        self.simple = true;
        self.show_intro = false;
        self.hands = Hands::BassChord;
    }

    /// Snapshots: FIT MY VOICE open.
    pub fn snapshot_fit(&mut self) {
        self.fit_open = true;
    }

    /// Move the song to another key. Any run in progress starts again.
    pub fn set_shift(&mut self, shift: i8, audio: Option<&Audio>) {
        let shift = shift.clamp(-transpose::RANGE, transpose::RANGE);
        if shift == self.shift {
            return;
        }
        if let Some(a) = audio {
            self.stop(a);
        }
        self.shift = shift;
        self.shift_changed = true;
        self.met = false;
        self.d = Rc::new(Data::build(self.d.song, shift));
        self.reset();
    }

    /// The new key, once after it changes, to be remembered.
    pub fn take_shift_change(&mut self) -> Option<i8> {
        std::mem::take(&mut self.shift_changed).then_some(self.shift)
    }

    pub fn take_acts(&mut self) -> Vec<CoachAct> {
        std::mem::take(&mut self.acts)
    }

    pub fn coached_step(&self) -> Option<At> {
        self.coach.as_ref().map(|c| c.at)
    }

    /// Whether the written music is on screen: never in the SING & PLAY view.
    pub fn shows_staff(&self) -> bool {
        !self.simple && self.d.melody.is_some()
    }

    /// Dots and finger numbers for the keys of both hands.
    pub fn dock_hints(&self) -> Vec<(u8, u8)> {
        let Some(i) = self.now_slot().filter(|_| self.simple && self.hands == Hands::BassChord) else { return vec![] };
        let v = &self.d.right[i];
        let mut out = vec![(bass_key(self.d.slots[i].chord.root), 5)];
        out.extend(v.midis.iter().copied().zip(v.fingers.iter().copied()));
        out
    }

    /// A finished pass of the finish test.
    fn judge_test(&mut self, hits: u32, total: u32) {
        let range = self.ab;
        let pct = self.tempo_pct;
        let Some(c) = &mut self.coach else { return };
        c.played = true;
        if !singplay::is_finish(c.at) {
            return;
        }
        let want = c.section.map(|i| (self.d.spans[i].first_bar, self.d.spans[i].first_bar + self.d.spans[i].bars - 1));
        let score = format!("{hits} of {total} chords clean");
        c.result = Some(if range != want {
            (false, format!("{score}. For the test, play {}.", c.section.map(|i| format!("the {} loop", self.d.spans[i].name)).unwrap_or_else(|| "the whole song, with no loop".into())))
        } else if pct + 0.5 < c.def.tempo as f32 {
            (false, format!("{score}. The test needs {}% speed or faster.", c.def.tempo))
        } else if hits * 100 < total * singplay::PASS_PCT {
            (false, format!("{score}. The test needs 8 in 10: slow down to {}%, or practise the hard bar.", c.def.tempo))
        } else {
            self.acts.push(CoachAct::Done(c.at));
            (true, format!("{score}. Stage {} is done.", c.at.0 + 1))
        });
    }

    pub fn perf_report(&self) -> Option<&perf::Report> {
        self.report.as_ref()
    }

    pub fn song(&self) -> &'static SingSong {
        self.d.song
    }

    pub fn has_melody(&self) -> bool {
        self.d.melody.is_some()
    }

    /// True once after a full run was finished (so the app can count the practice day).
    pub fn take_finished(&mut self) -> bool {
        std::mem::take(&mut self.finished_flag)
    }

    // ------------------------------------------------------------------ range, positions

    fn range(&self) -> (f32, f32) {
        match self.ab {
            Some((a, b)) => {
                let last = self.d.bars.len() - 1;
                (self.d.bars[a.min(last)].0, self.d.bars[b.max(a).min(last)].1)
            }
            None => (0.0, self.d.total),
        }
    }

    fn slot_range(&self) -> (usize, usize) {
        let (lo, hi) = self.range();
        let first = self.d.slots.iter().position(|s| s.start >= lo - 1e-3).unwrap_or(0);
        let end = self.d.slots.iter().position(|s| s.start >= hi - 1e-3).unwrap_or(self.d.slots.len());
        (first, end)
    }

    fn spb(bpm: f32) -> f64 {
        60.0 / bpm as f64
    }

    fn beat_of(c: &Clock, el: f64) -> f32 {
        let spb = Self::spb(c.bpm);
        match c.len {
            Some(len) if el >= 0.0 => c.lo + ((el / spb) as f32).rem_euclid(len),
            _ => c.lo + (el / spb) as f32,
        }
    }

    fn pos(&self) -> Pos {
        if let Some(c) = &self.clock {
            let el = c.t0.elapsed().as_secs_f64() - c.count_in;
            if el < 0.0 {
                let cu = click_unit(self.d.song) as f64 * Self::spb(c.bpm);
                let n = ((el + c.count_in) / cu).floor() as u32 + 1;
                return Pos::Count(n);
            }
            return Pos::At(Self::beat_of(c, el));
        }
        if let Some(l) = &self.listen {
            let mut b = l.beat0 + l.t0.elapsed().as_secs_f32() * l.bpm / 60.0;
            if let Some(len) = l.len {
                b = l.beat0 + (b - l.beat0).rem_euclid(len);
            }
            return Pos::At(b);
        }
        Pos::Idle
    }

    fn slot_at(&self, beat: f32) -> Option<usize> {
        self.d.slots.iter().position(|s| s.start <= beat + 1e-3 && beat + 1e-3 < s.start + s.beats)
    }

    /// The chord to show as "now": the playing one, or the first of the range when idle.
    fn now_slot(&self) -> Option<usize> {
        match self.pos() {
            Pos::At(b) => self.slot_at(b.max(0.0)),
            Pos::Count(_) | Pos::Idle => {
                if self.done {
                    None
                } else {
                    Some(self.slot_range().0).filter(|&i| i < self.d.slots.len())
                }
            }
        }
    }

    /// The chord after `i`, wrapping inside a loop.
    fn next_slot(&self, i: usize) -> Option<usize> {
        let (first, end) = self.slot_range();
        if i + 1 < end {
            Some(i + 1)
        } else if self.ab.is_some() && first < end {
            Some(first)
        } else {
            None
        }
    }

    // ------------------------------------------------------------------ control

    /// Show any chords beyond `known` before the run.
    pub fn meet_first(&mut self, known: Vec<&'static str>) {
        self.known = Some(known);
    }

    fn reset(&mut self) {
        self.follow = Default::default();
        let n = self.d.slots.len();
        self.st = vec![SlotSt::default(); n];
        self.res = vec![None; n];
        self.done = false;
        self.report = None;
        self.passes = 0;
        self.last_pass = None;
        self.feedback = None;
        self.tally = Tally::default();
    }

    pub fn stop(&mut self, audio: &Audio) {
        audio.stop();
        audio.all_off();
        self.clock = None;
        self.listen = None;
        self.follow = Default::default();
    }

    fn set_pct(&mut self, pct: f32, audio: &Audio) {
        self.tempo_pct = pct.clamp(40.0, 120.0);
        self.tempo = (self.d.song.bpm * self.tempo_pct / 100.0).round();
        if self.clock.is_some() || self.listen.is_some() {
            self.stop(audio);
            self.reset();
        }
    }

    pub fn pick_bar(&mut self, bar: usize, audio: &Audio) {
        self.stop(audio);
        match self.ab_pending.take() {
            None => {
                self.ab = Some((bar, bar));
                self.ab_pending = Some(bar);
            }
            Some(a) => self.ab = Some((a.min(bar), a.max(bar))),
        }
        self.reset();
    }

    fn loop_section(&mut self, i: usize, audio: &Audio) {
        self.stop(audio);
        let s = &self.d.spans[i];
        let r = (s.first_bar, s.first_bar + s.bars - 1);
        self.ab = if self.ab == Some(r) { None } else { Some(r) };
        self.ab_pending = None;
        self.reset();
    }

    fn clear_loop(&mut self, audio: &Audio) {
        self.stop(audio);
        self.ab = None;
        self.ab_pending = None;
        self.reset();
    }

    fn melody_events(&self, base: f64, spb: f64, lo: f32, hi: f32, vel: f32, out: &mut Vec<(f64, Action)>) {
        for &(s, b, m) in &self.d.mel_notes {
            if s >= lo - 1e-3 && s < hi - 1e-3 {
                let t = base + (s - lo) as f64 * spb;
                out.push((t, Action::On(m, vel)));
                out.push((t + b as f64 * spb * 0.93, Action::Off(m)));
            }
        }
    }

    fn chord_events(&self, slot: &Slot, t: f64, spb: f64, out: &mut Vec<(f64, Action)>) {
        let m = &slot.chord.midis;
        let len = slot.beats as f64 * spb;
        let vel = 0.5;
        let mut on = |at: f64, notes: &[u8], dur: f64| {
            for &n in notes {
                out.push((at, Action::On(n, vel)));
                out.push((at + dur, Action::Off(n)));
            }
        };
        // bass and chord: the bass note rings under whatever the right hand does
        let bass = [bass_key(slot.chord.root)];
        let right = (self.hands == Hands::BassChord).then(|| self.d.slots.iter().position(|s| s.start == slot.start).map(|i| self.d.right[i].midis.as_slice())).flatten();
        if right.is_some() && self.pattern != Pattern::BassThenChord {
            on(t, &bass, len * 0.95);
        }
        let m = right.unwrap_or(m);
        let cu = click_unit(self.d.song);
        let units = (slot.beats / cu).round().max(1.0) as usize;
        match self.pattern {
            Pattern::Block => on(t, m, len * 0.95),
            Pattern::Pulse => {
                for k in 0..units {
                    on(t + k as f64 * cu as f64 * spb, m, cu as f64 * spb * 0.7);
                }
            }
            Pattern::BassThenChord => {
                let per_bar = (self.d.song.bar_len() / cu).round() as usize;
                for k in 0..units {
                    let in_bar = (((slot.start + k as f32 * cu) % self.d.song.bar_len()) / cu).round() as usize;
                    let strong = k == 0 || per_bar == 4 && in_bar == 2;
                    let at = t + k as f64 * cu as f64 * spb;
                    match (strong, right) {
                        (true, Some(_)) => on(at, &bass, cu as f64 * spb * 0.9),
                        (true, None) => on(at, &slot.chord.midis[..1], cu as f64 * spb * 0.9),
                        (false, _) => on(at, m, cu as f64 * spb * 0.6),
                    }
                }
            }
            Pattern::RootFifth => {
                on(t, &m[..1], spb * 0.9);
                if slot.beats >= 2.0 {
                    on(t + spb, &m[2..3], spb * 0.9);
                }
                if slot.beats >= 3.0 {
                    on(t + 2.0 * spb, m, len - 2.0 * spb);
                }
            }
            Pattern::Arpeggio => {
                let order = [0usize, 1, 2, 1];
                let mut k = 0;
                let mut at = 0.0;
                while at < slot.beats as f64 - 1e-6 {
                    on(t + at * spb, &m[order[k % 4] % m.len()..order[k % 4] % m.len() + 1], spb * 0.5);
                    at += 0.5;
                    k += 1;
                }
            }
        }
    }

    fn click_events(&self, base: f64, spb: f64, lo: f32, hi: f32, out: &mut Vec<(f64, Action)>) {
        let cu = click_unit(self.d.song);
        let bl = self.d.song.bar_len();
        let n = ((hi - lo) / cu).ceil() as u32;
        for j in 0..n {
            let beat = lo + j as f32 * cu;
            let accent = ((beat / bl) - (beat / bl).round()).abs() < 1e-3;
            out.push((base + j as f64 * cu as f64 * spb, Action::Click(accent)));
        }
    }

    /// LISTEN: the chords and the melody together.
    fn listen_song(&mut self, audio: &Audio) {
        let (lo, hi) = self.range();
        let spb = Self::spb(self.tempo);
        let (first, end) = self.slot_range();
        let mut ev = Vec::new();
        let d = self.d.clone();
        for s in &d.slots[first..end] {
            self.chord_events(s, (s.start - lo) as f64 * spb, spb, &mut ev);
        }
        if d.melody.is_some() {
            self.melody_events(0.0, spb, lo, hi, 0.7, &mut ev);
        }
        if self.click {
            self.click_events(0.0, spb, lo, hi, &mut ev);
        }
        let len_secs = (hi - lo) as f64 * spb;
        let looped = self.ab.is_some();
        // repeat the pass when looping
        if looped {
            let base = ev.clone();
            let passes = ((300.0 / len_secs.max(0.5)) as u32).clamp(2, 30);
            for p in 1..passes {
                for (t, a) in &base {
                    ev.push((t + p as f64 * len_secs, *a));
                }
            }
            ev.push((passes as f64 * len_secs + 0.3, Action::End));
        } else {
            ev.push((len_secs + 0.3, Action::End));
        }
        audio.stop();
        audio.play_events(ev);
        self.listen = Some(ListenClock { t0: Instant::now(), beat0: lo, bpm: self.tempo, len: looped.then_some(hi - lo) });
    }

    /// START: count-in bar, click, and (traditional tunes) the melody played softly.
    fn start_run(&mut self, audio: &Audio) {
        audio.stop();
        self.listen = None;
        self.reset();
        let (lo, hi) = self.range();
        let spb = Self::spb(self.tempo);
        let cu = click_unit(self.d.song);
        let per = (self.d.song.bar_len() / cu).round().max(1.0) as u32;
        let count_in = per as f64 * cu as f64 * spb;
        let mut ev: Vec<(f64, Action)> = (0..per).map(|i| (i as f64 * cu as f64 * spb, Action::Click(i == 0))).collect();
        let len_secs = (hi - lo) as f64 * spb;
        let looped = self.ab.is_some();
        let passes = if looped { ((600.0 / len_secs.max(0.5)) as u32).clamp(2, 40) } else { 1 };
        for p in 0..passes {
            let base = count_in + p as f64 * len_secs;
            if self.click {
                self.click_events(base, spb, lo, hi, &mut ev);
            }
            if self.melody_on && self.d.melody.is_some() {
                self.melody_events(base, spb, lo, hi, 0.34, &mut ev);
            }
        }
        ev.push((count_in + passes as f64 * len_secs + 0.3, Action::End));
        audio.play_events(ev);
        self.clock = Some(Clock { t0: Instant::now(), count_in, bpm: self.tempo, lo, len: looped.then_some(hi - lo), pass: 0 });
    }

    // ------------------------------------------------------------------ input

    pub fn on_events(&mut self, evts: &[NoteEvt]) {
        for e in evts {
            if e.is_tap() {
                continue;
            }
            self.held.retain(|&k| k != e.midi);
            if !e.down {
                continue;
            }
            self.held.push(e.midi);
            self.note(e);
        }
    }

    fn note(&mut self, e: &NoteEvt) {
        let Some(c) = self.clock else { return };
        if self.done {
            return;
        }
        let spb = Self::spb(c.bpm);
        let el = if e.at >= c.t0 { e.at.duration_since(c.t0).as_secs_f64() } else { -c.t0.duration_since(e.at).as_secs_f64() } - c.count_in;
        let (lo, hi) = (c.lo, c.lo + c.len.unwrap_or(self.range().1 - c.lo));
        let len_secs = (hi - lo) as f64 * spb;
        let mut rel = el;
        if c.len.is_some() && el >= -EARLY as f64 * spb {
            rel = el.rem_euclid(len_secs);
            if rel + EARLY as f64 * spb >= len_secs {
                rel -= len_secs;
            }
        }
        let b = lo + (rel / spb) as f32;
        let Some(i) = self.slot_at(b + EARLY) else { return };
        let (first, end) = self.slot_range();
        if i < first || i >= end || self.res[i].is_some() {
            return;
        }
        let d = self.d.clone();
        let chord = &d.slots[i].chord;
        let pc = e.midi % 12;
        let both = self.hands == Hands::BassChord;
        let held = &self.held;
        let st = &mut self.st[i];
        match chord.pcs.iter().position(|&p| p == pc) {
            Some(bit) => {
                st.seen |= 1 << bit;
                st.first.get_or_insert(rel);
                let full = (1u16 << chord.pcs.len()) - 1;
                st.keys.push(e.midi);
                let made = if both {
                    let mut keys = st.keys.clone();
                    keys.extend(held.iter().copied());
                    keys.sort();
                    keys.dedup();
                    changes::bass_and_chord(&keys, chord)
                } else {
                    st.seen & full == full
                };
                if made {
                    self.res[i] = Some(st.wrong == 0);
                    self.feedback = Some((format!("✓ {}", chord.name), true));
                } else {
                    let short = chord.name.trim_end_matches(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit());
                    let msg = if both && st.seen & full == full {
                        format!("{}: now {short} on its own, low down, with the left hand", chord.name)
                    } else {
                        format!("{}: now the rest of the chord", chord.name)
                    };
                    self.feedback = Some((msg, true));
                }
            }
            None => {
                st.wrong += 1;
                let flats = d.flats(i);
                self.feedback = Some((format!("That was {}. It is not in {}.", crate::music::midi_pc_name(e.midi as i32, flats), chord.name), false));
            }
        }
    }

    // ------------------------------------------------------------------ time

    fn finish_pass(&mut self, final_pass: bool) {
        let (first, end) = self.slot_range();
        let (lo, _) = self.range();
        let clk = self.clock;
        for i in first..end {
            if self.res[i].is_none() {
                self.res[i] = Some(false);
            }
        }
        let bpm = clk.map(|c| c.bpm).unwrap_or(self.tempo);
        let played: Vec<perf::Played> = (first..end)
            .map(|i| {
                let s = &self.st[i];
                perf::Played { start: self.d.slots[i].start - lo, t: s.first, vel: None, wrongs: s.wrong, hit: self.res[i] == Some(true) }
            })
            .collect();
        let hits = played.iter().filter(|p| p.hit).count() as u32;
        let ctx = perf::Ctx { bpm, mode: perf::Mode::InTime, bar_len: Some(self.d.song.bar_len()), pickup: 0.0, target: None };
        self.report = Some(perf::evaluate(&ctx, &played));
        self.passes += 1;
        self.last_pass = Some((hits, (end - first) as u32));
        self.judge_test(hits, (end - first) as u32);
        if final_pass {
            self.done = true;
            self.finished_flag = true;
            self.clock = None;
            self.feedback = Some(("All done.".to_string(), true));
        } else {
            for i in first..end {
                self.st[i] = SlotSt::default();
                self.res[i] = None;
            }
            self.feedback = Some((format!("Pass {}: {}/{} first try. Again!", self.passes, hits, end - first), true));
        }
    }

    /// Advance the run, resolve missed chords and drive the microphone. Call every frame.
    pub fn tick(&mut self, ctx: &egui::Context, audio: &Audio) {
        if let Some(mut c) = self.clock {
            let spb = Self::spb(c.bpm);
            let el = c.t0.elapsed().as_secs_f64() - c.count_in;
            if el >= 0.0 {
                if let Some(len) = c.len {
                    let now_pass = (el / (len as f64 * spb)).floor() as u32;
                    if now_pass > c.pass {
                        self.finish_pass(false);
                        // a passed test ends there
                        if self.coach.as_ref().is_some_and(|k| k.result.as_ref().is_some_and(|r| r.0)) {
                            self.stop(audio);
                            return;
                        }
                        c.pass = now_pass;
                        self.clock = Some(c);
                    }
                }
                let b = Self::beat_of(&c, el);
                let (first, end) = self.slot_range();
                for i in first..end {
                    let s = &self.d.slots[i];
                    if self.res[i].is_none() && b >= s.start + s.beats - EARLY {
                        self.res[i] = Some(false);
                    }
                }
                let (_, hi) = self.range();
                if c.len.is_none() && el > hi as f64 * spb + 0.2 {
                    self.finish_pass(true);
                    audio.stop();
                }
            }
            ctx.request_repaint_after(Duration::from_millis(16));
        }
        if let Some(l) = self.listen {
            if !audio.seq_active() && l.t0.elapsed().as_secs_f32() > 0.4 {
                self.listen = None;
            }
            ctx.request_repaint_after(Duration::from_millis(16));
        }
        self.tick_mic(ctx);
    }

    fn tick_mic(&mut self, ctx: &egui::Context) {
        if self.demo_mic {
            return;
        }
        if !self.sing {
            if self.mic.is_some() || self.mic_err.is_some() || self.sung.is_some() {
                self.mic = None;
                self.mic_err = None;
                self.sung = None;
                self.meter = None;
            }
            return;
        }
        if self.mic.is_none() && self.mic_err.is_none() {
            match Mic::start() {
                Ok(m) => self.mic = Some(m),
                Err(e) => self.mic_err = Some(e),
            }
        }
        let Some(m) = &self.mic else { return };
        if let Some(p) = m.problem() {
            self.mic_err = Some(p);
            self.mic = None;
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(30));
        if self.last_sample.elapsed() < Duration::from_millis(40) {
            return;
        }
        self.last_sample = Instant::now();
        let Some(p) = m.pitch() else {
            if self.sung.map(|(_, t)| t.elapsed() > Duration::from_millis(350)).unwrap_or(false) {
                self.sung = None;
                self.meter = None;
            }
            return;
        };
        self.sung = Some((p.hz, Instant::now()));
        let d = self.d.clone();
        let running = matches!(self.pos(), Pos::At(_)) && self.clock.is_some();
        let beat = if let Pos::At(b) = self.pos() { Some(b) } else { None };
        let verdict = match (&d.melody, beat) {
            (Some(_), Some(b)) => d
                .mel_notes
                .iter()
                .find(|&&(s, len, _)| s <= b && b < s + len)
                .map(|&(_, _, midi)| {
                    let c = pitch::cents_off_ignoring_octave(p.hz, midi as f32);
                    (c, c.abs() <= pitch::IN_TUNE_CENTS)
                }),
            (None, Some(b)) => self.slot_at(b).map(|i| {
                let (n, cents) = pitch::nearest_note(p.hz);
                (cents, d.slots[i].chord.pcs.contains(&(n.rem_euclid(12) as u8)) && cents.abs() <= 40.0)
            }),
            _ => None,
        };
        // idle meter: against the first melody note / chord so the learner can warm up
        self.meter = verdict.or_else(|| {
            if beat.is_some() {
                return None;
            }
            match (&d.melody, self.now_slot()) {
                (Some(_), _) => d.mel_notes.first().map(|&(_, _, midi)| {
                    let c = pitch::cents_off_ignoring_octave(p.hz, midi as f32);
                    (c, c.abs() <= pitch::IN_TUNE_CENTS)
                }),
                (None, Some(i)) => {
                    let (n, cents) = pitch::nearest_note(p.hz);
                    Some((cents, d.slots[i].chord.pcs.contains(&(n.rem_euclid(12) as u8)) && cents.abs() <= 40.0))
                }
                _ => None,
            }
        });
        if let (true, Some((_, good))) = (running, verdict) {
            self.tally.add(good);
        }
    }

    // ------------------------------------------------------------------ dock

    /// Spelling for the keyboard, from the chord shown now.
    pub fn prefer_flats(&self) -> bool {
        self.d.flats(self.now_slot().unwrap_or(0))
    }

    /// Chord tones to tint on the keyboard.
    pub fn dock_keys(&self) -> Vec<(u8, String)> {
        let Some(i) = self.now_slot() else { return vec![] };
        let mut v = Vec::new();
        if self.hands == Hands::BassChord {
            v.push((bass_key(self.d.slots[i].chord.root), String::new()));
            v.extend(self.d.right[i].midis.iter().map(|&m| (m, String::new())));
            return v;
        }
        for &m in &self.d.slots[i].chord.midis {
            v.push((m, String::new()));
            if self.hands == Hands::Both {
                v.push((m + 12, String::new()));
            }
        }
        v
    }

    pub fn dock_range(&self) -> (u8, u8) {
        let hi = self.d.mel_notes.iter().map(|n| n.2).max().unwrap_or(72);
        (36, if hi > 76 { 96 } else { 84 })
    }

    pub fn wf_active(&self) -> bool {
        self.wf
    }

    pub fn wf_frame(&self, lo: u8, hi: u8, height: f32) -> Option<WfData> {
        if !self.wf {
            return None;
        }
        let pos = match self.pos() {
            Pos::At(b) => b,
            Pos::Count(_) => self.range().0 - 1.0,
            Pos::Idle => self.range().0,
        };
        let cur = self.d.full_starts.iter().rposition(|&s| s <= pos + 1e-3).filter(|_| pos >= 0.0 && !self.done);
        Some(WfData { notes: waterfall::notes_of(&self.d.full), spans: self.d.bars.clone(), lo, hi, pos, cur, looped: self.ab, pending: self.ab_pending.is_some(), height, fingers: false, dim_hand: None })
    }

    /// Put the player into a practice state for snapshots.
    pub fn snapshot(&mut self, running_at: Option<f32>, lyrics_demo: bool, editing: bool) {
        self.show_intro = false;
        self.wf = false;
        if let Some(b) = running_at {
            let (first, _) = self.slot_range();
            let _ = first;
            // in a looped part, beats count from the start of the part
            let b = b.max(self.range().0);
            let i = self.d.slots.iter().position(|s| s.start + s.beats > b).unwrap_or(0);
            for k in 0..i {
                self.res[k] = Some(k % 5 != 3);
            }
            let spb = Self::spb(self.tempo);
            // fake clock: the run started `b` beats ago (after the count-in)
            let (lo, hi) = self.range();
            let t0 = Instant::now().checked_sub(Duration::from_secs_f64((b - lo).max(0.0) as f64 * spb)).unwrap_or_else(Instant::now);
            self.clock = Some(Clock { t0, count_in: 0.0, bpm: self.tempo, lo, len: self.ab.map(|_| hi - lo), pass: 0 });
        }
        if lyrics_demo {
            let names: Vec<&str> = self.d.song.sections.iter().map(|s| s.name).collect();
            let mut l = Lyrics::blank(self.d.song.id, &names);
            // placeholder syllables, not lyrics: they only show how chord markers sit over words
            let sect = self.d.slots.get(self.now_slot().unwrap_or(0)).map(|s| s.sect).unwrap_or(0);
            let c: Vec<String> = self.d.slots.iter().filter(|s| s.sect == sect).take(4).map(|s| s.chord.name.clone()).collect();
            let m = |i: usize| c.get(i).cloned().unwrap_or_else(|| "C".to_string());
            l.sections[sect].text = format!("[{}]la la la la [{}]la la la\n[{}]la la la la [{}]la la la", m(0), m(1), m(2), m(3));
            if self.simple {
                // every part gets four lines, to show how many fit
                for (si, sec) in l.sections.iter_mut().enumerate() {
                    let c: Vec<String> = self.d.slots.iter().filter(|s| s.sect == si).map(|s| s.chord.name.clone()).collect();
                    let line = |k: usize| format!("[{}]la la la la [{}]la la la", c[(2 * k) % c.len()], c[(2 * k + 1) % c.len()]);
                    sec.text = (0..4).map(line).collect::<Vec<_>>().join("\n");
                }
            }
            self.lyrics = l.clone();
            self.draft = l;
        }
        self.editing = editing;
    }

    /// Snapshot helper: pretend LISTEN is `beat` beats in.
    pub fn snapshot_listen(&mut self, beat: f32) {
        self.clock = None;
        self.listen = Some(ListenClock { t0: Instant::now(), beat0: beat, bpm: self.tempo, len: None });
    }

    /// Snapshot helper: pretend the microphone hears `hz`.
    pub fn snapshot_sing(&mut self, cents: f32, good: bool, pct: u32) {
        self.sing = true;
        self.demo_mic = true;
        self.mic_err = None;
        self.sung = Some((440.0, Instant::now() + Duration::from_secs(3600)));
        self.meter = Some((cents, good));
        self.tally = Tally { voiced: 100, good: pct };
    }

    pub fn snapshot_done(&mut self) {
        self.show_intro = false;
        for i in 0..self.res.len() {
            self.res[i] = Some(i % 6 != 4);
            self.st[i].first = Some(self.d.slots[i].start as f64 * Self::spb(self.tempo) + if i % 3 == 0 { 0.06 } else { -0.04 });
        }
        self.clock = None;
        self.finish_pass(true);
    }
}

// ====================================================================== UI

pub(crate) fn paint_chord_big(painter: &egui::Painter, pos: Pos2, name: &str, cell: f32, color: egui::Color32) -> f32 {
    let mut chars = name.chars();
    let mut head = String::new();
    if let Some(c) = chars.next() {
        head.push(c);
    }
    let rest: String = chars.collect();
    let (head, tail) = match rest.chars().next() {
        Some(a) if a == '♯' || a == '♭' => {
            let mut h = head;
            h.push(a);
            (h, rest.chars().skip(1).collect::<String>())
        }
        _ => (head, rest),
    };
    let r = theme::dot_text(painter, pos, &head, cell, color, None);
    let mut right = r.right();
    if !tail.is_empty() {
        let g = painter.layout_no_wrap(tail, FontId::new(cell * 5.6, theme::label_family()), color);
        painter.galley(Pos2::new(right + cell * 0.8, pos.y + theme::dot_height(cell) - g.size().y * 0.92), g.clone(), color);
        right += cell * 0.8 + g.size().x;
    }
    right - pos.x
}

pub(crate) fn chord_width(ui: &Ui, name: &str, cell: f32) -> f32 {
    let mut ch = name.chars();
    let mut n = 1;
    let rest: String = {
        ch.next();
        ch.collect()
    };
    if matches!(rest.chars().next(), Some('♯') | Some('♭')) {
        n = 2;
    }
    let tail: String = rest.chars().skip(n - 1).collect();
    let mut w = theme::dot_width(&name.chars().take(n).collect::<String>(), cell);
    if !tail.is_empty() {
        let g = ui.painter().layout_no_wrap(tail, FontId::new(cell * 5.6, theme::label_family()), egui::Color32::WHITE);
        w += cell * 0.8 + g.size().x;
    }
    w
}

fn note_label(midi: i32, flats: bool) -> String {
    crate::music::midi_pc_name(midi, flats)
}

impl SingRun {
    pub fn header(&self, ui: &mut Ui) -> bool {
        let p = pal();
        let mut close = false;
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.add_space(24.0);
            let (r, resp) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::click());
            let col = if resp.hovered() { p.text } else { p.muted };
            ui.painter().circle_stroke(r.center(), 16.5, Stroke::new(1.0, p.line));
            let c = r.center();
            ui.painter().line_segment([c + Vec2::new(-5.0, -5.0), c + Vec2::new(5.0, 5.0)], Stroke::new(1.5, col));
            ui.painter().line_segment([c + Vec2::new(-5.0, 5.0), c + Vec2::new(5.0, -5.0)], Stroke::new(1.5, col));
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            close = resp.clicked();
            ui.add_space(8.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                let cap = if self.d.song.group == Group::Traditional { "SING ALONG  ·  INDIA & NEPAL" } else { "CHORD CHART  ·  SING FROM MEMORY" };
                let step = self.coach.as_ref().map(|c| format!("SING & PLAY  ·  STAGE {}  ·  {}", c.at.0 + 1, singplay::get(c.at).title));
                ui.label(caption(step.as_deref().unwrap_or(cap)));
                ui.label(theme::title(self.d.song.title, 20.0));
            });
        });
        ui.add_space(10.0);
        close
    }

    pub fn body(&mut self, ui: &mut Ui, audio: &Audio, names: bool) {
        let ctx = ui.ctx().clone();
        self.tick(&ctx, audio);
        let _ = names;
        if self.is_live() {
            self.was_live = true;
            return self.ui_live(ui, audio);
        }
        let avail = ui.available_width();
        let w = (avail - 48.0).min(if self.wf { 980.0 } else { 800.0 });
        let pad = ((avail - w) / 2.0).max(0.0);
        let id = self.d.song.id;
        let mut sa = egui::ScrollArea::vertical().id_salt(("sing", id)).auto_shrink([false, false]);
        if let Some(o) = ui.data(|d| d.get_temp::<f32>(egui::Id::NULL.with("snap_scroll"))) {
            sa = sa.vertical_scroll_offset(o);
        } else if std::mem::take(&mut self.was_live) {
            // back from a run: the instructions and the result are at the top
            sa = sa.vertical_scroll_offset(0.0);
        }
        sa.show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.add_space(pad);
                ui.vertical(|ui| {
                    ui.set_width(w);
                    ui.add_space(6.0);
                    self.ui_main(ui, audio);
                    ui.add_space(24.0);
                });
            });
        });
    }

    /// The SING & PLAY view: the chord, the beat, the words and the keys.
    fn ui_simple(&mut self, ui: &mut Ui, audio: &Audio) {
        let unmet = self.unmet();
        if !self.met && !self.done && !unmet.is_empty() {
            return self.ui_meet(ui, audio, &unmet);
        }
        self.ui_coach(ui, audio);
        if self.fit_open {
            ui.add_space(8.0);
            self.ui_fit(ui, audio);
        }
        ui.add_space(8.0);
        let cur = self.now_slot();
        self.ui_now(ui, cur);
        ui.add_space(8.0);
        self.ui_transport(ui, audio);
        // the words come before the settings, so they are on screen while playing
        ui.add_space(8.0);
        self.ui_lyrics(ui, cur);
        ui.add_space(8.0);
        self.ui_tools(ui, audio);
        if self.sing {
            ui.add_space(8.0);
            ui.label(caption("HEADPHONES HELP: THE PIANO'S SOUND LEAKS INTO THE MICROPHONE"));
            self.ui_mic(ui);
        }
        ui.add_space(10.0);
        self.ui_chart(ui, audio);
    }

    fn ui_coach(&mut self, ui: &mut Ui, audio: &Audio) {
        let p = pal();
        let Some(c) = &self.coach else { return };
        let (at, def, result, said, played) = (c.at, c.def, c.result.clone(), c.said, c.played);
        let step = singplay::get(at);
        let test = singplay::is_finish(at);
        let (mut kept, mut lost, mut next, mut keep) = (false, false, false, false);
        let listen_only = at.1 == 0 && matches!(step.kind, singplay::Kind::Song(_)) && at.0 == 5;
        theme::card(ui, |ui| {
            theme::rich_paragraph(ui, step.how, 14.5);
            ui.horizontal_wrapped(|ui| {
                ui.label(caption_col("VOICE", p.accent));
                ui.label(theme::body(step.voice).size(14.0));
            });
            if test {
                ui.label(caption(&format!("THE TEST  ·  8 IN 10 CHORDS CLEAN AT {}% SPEED OR FASTER", def.tempo)));
            }
            if let Some((ok, msg)) = &result {
                ui.label(theme::title(if *ok { "PASSED" } else { "NOT YET" }, 15.0).color(if *ok { p.text } else { p.accent }));
                ui.label(theme::body(msg));
            }
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if self.fit_open && matches!(step.kind, singplay::Kind::Fit(_)) {
                    keep = Pill::new("KEEP THIS KEY").small().kind(PillKind::Accent).show(ui).clicked();
                } else {
                    ui.label(caption(if listen_only { "HOW DID THE HUMMING GO?" } else { "HOW DID THE SINGING GO?" }));
                    kept = Pill::new("I KEPT SINGING").small().selected(said == Some(true)).show(ui).clicked();
                    lost = Pill::new("I LOST IT").small().selected(said == Some(false)).show(ui).clicked();
                }
                let passed = result.as_ref().is_some_and(|r| r.0);
                if passed || said == Some(true) && !test {
                    next = Pill::new("NEXT STEP ▶").small().kind(PillKind::Accent).show(ui).clicked();
                } else if said == Some(false) && !test {
                    next = Pill::new("NEXT STEP ANYWAY").small().show(ui).clicked();
                }
            });
            if said == Some(false) {
                ui.label(theme::muted("That is normal. Slow down, loop one section, or make the hands simpler. Keep the voice going and catch the next chord.").size(13.0));
            } else if said == Some(true) && test && !played {
                ui.label(theme::muted("Good. Now play it through for the test.").size(13.0));
            }
        });
        if keep {
            self.acts.push(CoachAct::Done(at));
            self.acts.push(CoachAct::Next(at));
        }
        if kept {
            // singing is never a gate, and never passes a chord test either
            if !test {
                self.acts.push(CoachAct::Done(at));
            }
            self.set_said(true);
        }
        if lost {
            self.acts.push(CoachAct::Lost(at));
            self.set_said(false);
            if !test {
                self.set_pct(self.tempo_pct - 10.0, audio);
                self.pattern = Pattern::Block;
            }
        }
        if next {
            self.acts.push(CoachAct::Next(at));
        }
    }

    fn set_said(&mut self, v: bool) {
        if let Some(c) = &mut self.coach {
            c.said = Some(v);
        }
    }

    /// TRANSPOSE: the key now, up and down, and the way to FIT MY VOICE.
    fn ui_key(&mut self, ui: &mut Ui, audio: &Audio) {
        let song = self.d.song;
        let shift = self.shift;
        let mut to = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label(caption("KEY"));
            if Pill::new("−").small().enabled(shift > -transpose::RANGE).show(ui).on_hover_text("A semitone lower").clicked() {
                to = Some(shift - 1);
            }
            ui.label(theme::title(&transpose::key_name(song, shift), 16.0));
            if Pill::new("+").small().enabled(shift < transpose::RANGE).show(ui).on_hover_text("A semitone higher").clicked() {
                to = Some(shift + 1);
            }
            let note = if shift == 0 { "AS TAUGHT".to_string() } else { format!("{shift:+} FROM {}, THE KEY TAUGHT", transpose::key_name(song, 0)) };
            ui.label(caption(&note));
            if shift != 0 && Pill::new("BACK TO TAUGHT KEY").small().show(ui).clicked() {
                to = Some(0);
            }
            if Pill::new("FIT MY VOICE").small().selected(self.fit_open).show(ui).clicked() {
                self.fit_open = !self.fit_open;
            }
        });
        if let Some(t) = to {
            self.set_shift(t, Some(audio));
        }
    }

    fn ui_fit(&mut self, ui: &mut Ui, audio: &Audio) {
        let song = self.d.song;
        let shift = self.shift;
        let voice = self.voice;
        let mut to = None;
        let mut range = false;
        let name = |s: i8| format!("{} ({:+})", transpose::key_name(song, s), s);
        theme::card(ui, |ui| {
            ui.label(caption_col("FIT MY VOICE", pal().text));
            match (transpose::melody_range(song), voice) {
                (Some(tune), Some(v)) => {
                    let (best, fits) = transpose::fit(tune, v);
                    let note = |m: u8| crate::music::midi_name(m as i32, false);
                    let text = format!("The tune runs from {} to {}, and you are comfortable from {} to {}.", note(tune.0), note(tune.1), note(v.0), note(v.1));
                    ui.label(theme::body(&text).size(14.0));
                    ui.label(theme::muted(if fits { "Sing it in whichever octave is natural: this key sits inside your range." } else { "It is wider than your comfortable range. This key comes closest." }).size(13.0));
                    if best != shift {
                        if Pill::new(&format!("USE {}", name(best))).small().kind(PillKind::Accent).show(ui).clicked() {
                            to = Some(best);
                        }
                    } else {
                        ui.label(caption("YOU ARE IN THAT KEY NOW"));
                    }
                }
                (Some(_), None) => {
                    ui.label(theme::body("Find your comfortable range first, and Tonic can seat this tune inside it.").size(14.0));
                    range = Pill::new("FIND MY RANGE").small().show(ui).clicked();
                }
                (None, _) => {
                    ui.label(theme::body("Tonic has no melody for this song, so it cannot know how high it goes. Play a chord, sing or hum the highest line you know, then say how it felt.").size(14.0));
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        if Pill::new("TOO HIGH: GO DOWN").small().enabled(shift > -transpose::RANGE).show(ui).clicked() {
                            to = Some(shift - 2);
                        }
                        if Pill::new("TOO LOW: GO UP").small().enabled(shift < transpose::RANGE).show(ui).clicked() {
                            to = Some(shift + 2);
                        }
                        ui.label(caption("IF IT FEELS GOOD, LEAVE IT"));
                    });
                }
            }
            let near = transpose::easier_neighbour(song, shift);
            if let Some(s) = near {
                let (black, of) = transpose::black_chords(song, shift);
                let (fewer, _) = transpose::black_chords(song, s);
                ui.add_space(4.0);
                ui.label(theme::body(&format!("{} is awkward for the hand: {black} of its {of} chords need black keys. {}, one step {}, needs them in {fewer}.", transpose::key_name(song, shift), transpose::key_name(song, s), if s < shift { "down" } else { "up" })).size(14.0));
                if Pill::new(&format!("USE EASIER {}", name(s))).small().as_written().kind(PillKind::Accent).show(ui).clicked() {
                    to = Some(s);
                }
            }
            let easy: Vec<i8> = transpose::easiest(song, shift).into_iter().filter(|s| Some(*s) != near).collect();
            if !easy.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.label(caption("EASIER CHORDS NEARBY"));
                    for s in easy {
                        if Pill::new(&name(s)).small().as_written().show(ui).clicked() {
                            to = Some(s);
                        }
                    }
                });
            }
        });
        if range {
            self.acts.push(CoachAct::Range);
        }
        if let Some(t) = to {
            self.set_shift(t, Some(audio));
        }
    }

    fn ui_main(&mut self, ui: &mut Ui, audio: &Audio) {
        if self.simple {
            return self.ui_simple(ui, audio);
        }
        let p = pal();
        let d = self.d.clone();
        if self.show_intro {
            self.ui_intro(ui);
            ui.add_space(10.0);
        }
        // description + key line
        ui.label(caption(&format!("{}  ·  {}  ·  {}/{}  ·  {} BPM", d.song.by, d.song.key_note, d.song.time.0, d.song.time.1, self.tempo as i32)));
        ui.add_space(2.0);
        ui.label(theme::muted(d.song.blurb).size(13.5));
        if !d.song.caution.is_empty() {
            ui.add_space(2.0);
            ui.label(caption_col(d.song.caution, p.accent));
        }
        ui.add_space(10.0);

        let cur = self.now_slot();
        self.ui_now(ui, cur);
        ui.add_space(8.0);
        self.ui_transport(ui, audio);
        ui.add_space(6.0);
        self.ui_key(ui, audio);
        if self.fit_open {
            ui.add_space(6.0);
            self.ui_fit(ui, audio);
        }
        ui.add_space(10.0);

        // staff with sargam under it
        if let Some(mel) = &d.melody {
            let pos = self.pos();
            let hl = match pos {
                Pos::At(b) => mel.onsets().iter().rposition(|o| o.start <= b + 1e-3),
                _ => None,
            };
            let hl = if self.done { None } else { hl };
            let txt: &[String] = if self.sargam_on { &d.sargam_txt } else { &d.letter_txt };
            let (lo, hi) = self.range();
            let span = self.ab.map(|_| (lo, hi));
            let clicked = theme::card(ui, |ui| {
                let fb = match pos {
                    Pos::At(b) if !self.done => Some(b),
                    _ => None,
                };
                let opts = StaffOpts::new(d.song.id).ls(13.0).highlight(hl).loop_span(span).pick(true).texts(Some(txt)).follow_beat(fb);
                staff_view::show(ui, mel, &opts)
            })
            .inner;
            if let Some(pk) = clicked {
                let bar = waterfall::bar_of_beat(&d.bars, pk.beat);
                self.pick_bar(bar, audio);
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(caption("UNDER THE NOTES"));
                if Pill::new("SARGAM").small().selected(self.sargam_on).show(ui).clicked() {
                    self.sargam_on = true;
                }
                if Pill::new("LETTER NAMES").small().selected(!self.sargam_on).show(ui).clicked() {
                    self.sargam_on = false;
                }
                ui.add_space(4.0);
                if let Some(sa) = &d.sa_name {
                    ui.label(caption(&format!("SA = {sa}  ·  ♭ KOMAL  ·  ♯ TIVRA")));
                }
            });
            ui.add_space(8.0);
        }

        self.ui_lyrics(ui, cur);
        ui.add_space(10.0);
        self.ui_chart(ui, audio);
        ui.add_space(10.0);
        self.ui_tools(ui, audio);
        if self.sing {
            ui.add_space(8.0);
            self.ui_mic(ui);
        }
        if self.done {
            if let Some(rep) = &self.report {
                ui.add_space(10.0);
                crate::perf_ui::card(ui, rep, None);
            }
            if let Some(pct) = self.tally.percent() {
                ui.add_space(8.0);
                theme::card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(caption(if d.melody.is_some() { "SINGING IN TUNE" } else { "SUNG NOTES THAT FIT THE CHORD" }));
                        ui.add_space(10.0);
                        let txt = format!("{}%", pct);
                        let cell = 4.5;
                        let (r, _) = ui.allocate_exact_size(Vec2::new(theme::dot_width(&txt, cell), theme::dot_height(cell)), Sense::hover());
                        theme::dot_text(ui.painter(), r.min, &txt, cell, if pct < 60 { p.accent } else { p.text }, None);
                    });
                });
            }
        }
    }

    fn ui_intro(&mut self, ui: &mut Ui) {
        let p = pal();
        egui::Frame::new().fill(p.surface).stroke(Stroke::new(1.0, p.line)).corner_radius(CornerRadius::same(14)).inner_margin(egui::Margin::symmetric(18, 14)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::new(8.0, 14.0), Sense::hover());
                ui.painter().circle_filled(r.center(), 3.5, p.accent);
                ui.label(caption_col("HOW SING-ALONG WORKS", p.text));
            });
            ui.add_space(4.0);
            theme::rich_paragraph(ui, "Press **START**. You hear a count-in bar, then a click. Play each chord with your left hand on its first beat: any order of the notes and any octave is fine. The chord to play is big and red, the next one is shown beside it.", 14.5);
            ui.add_space(4.0);
            theme::rich_paragraph(ui, "While you play, sing. On the traditional tunes the app plays the melody softly (switch it off with **MELODY**) and writes the **sargam** syllables under each note: **Sa Re Ga Ma Pa Dha Ni** are do re mi fa sol la ti, counted from the song's Sa. **Komal** means flattened (♭), **tivra** means sharpened (♯, only Ma). A comma after a syllable is the lower octave, an apostrophe the higher.", 14.5);
            ui.add_space(4.0);
            theme::rich_paragraph(ui, "Turn on **SING** to see how close your voice is to the note. Words are yours: use **EDIT LYRICS** to paste them from your own songbook.", 14.5);
            ui.add_space(8.0);
            if Pill::new("GOT IT").small().kind(PillKind::Accent).show(ui).clicked() {
                self.show_intro = false;
                self.intro_dismissed = true;
            }
        });
    }

    fn ui_now(&mut self, ui: &mut Ui, cur: Option<usize>) {
        let p = pal();
        let d = self.d.clone();
        let h = if self.simple { 166.0 } else { 118.0 };
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), h), Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, CornerRadius::same(18), p.surface);
        painter.rect_stroke(rect, CornerRadius::same(18), Stroke::new(1.0, p.line), StrokeKind::Inside);
        let pos = self.pos();
        let (first, end) = self.slot_range();
        // left: section and bar
        let slot = cur.map(|i| &d.slots[i]);
        let sect = slot.map(|s| d.spans[s.sect].name).unwrap_or(if self.done { "DONE" } else { d.spans.first().map(|s| s.name).unwrap_or("") });
        theme::paint_label(&painter, Pos2::new(rect.left() + 22.0, rect.top() + 24.0), Align2::LEFT_CENTER, sect, 12.0, p.muted);
        let bar_txt = match (slot, &pos) {
            (Some(s), _) => format!("BAR {} OF {}", s.bar + 1, d.bars.len()),
            _ => String::new(),
        };
        theme::paint_label(&painter, Pos2::new(rect.left() + 22.0, rect.top() + 44.0), Align2::LEFT_CENTER, &bar_txt, 10.5, p.muted);
        match (&pos, slot) {
            (Pos::Count(n), _) => {
                let txt = n.to_string();
                let cell = 9.0;
                let x = rect.center().x - theme::dot_width(&txt, cell) / 2.0;
                theme::dot_text(&painter, Pos2::new(x, rect.center().y - theme::dot_height(cell) / 2.0 + 4.0), &txt, cell, p.text, None);
                theme::paint_label(&painter, Pos2::new(rect.center().x, rect.top() + 20.0), Align2::CENTER_CENTER, "COUNT-IN", 11.0, p.muted);
            }
            (_, Some(s)) => {
                let cell = 9.0;
                let w = chord_width(ui, &s.chord.name, cell);
                let x = rect.center().x - w / 2.0 - 30.0;
                let lift = if self.simple { 24.0 } else { 2.0 };
                paint_chord_big(&painter, Pos2::new(x, rect.center().y - theme::dot_height(cell) / 2.0 - lift), &s.chord.name, cell, p.accent);
                // beats left in this chord, as dots
                let n = s.beats.ceil() as usize;
                for k in 0..n.min(8) {
                    let c = Pos2::new(rect.center().x - 30.0 - (n.min(8) as f32 - 1.0) * 6.0 + k as f32 * 12.0, rect.bottom() - 16.0);
                    if !self.simple {
                        painter.circle_stroke(c, 2.6, Stroke::new(1.0, p.line));
                    }
                }
                if self.simple {
                    // bigger beat dots, filling as the chord goes by, and what each hand plays
                    let gone = match pos {
                        Pos::At(b) => (b - s.start).floor() as i32 + 1,
                        _ => 0,
                    };
                    for k in 0..n.min(8) {
                        let c = Pos2::new(rect.center().x - 30.0 - (n.min(8) as f32 - 1.0) * 10.0 + k as f32 * 20.0, rect.bottom() - 40.0);
                        if (k as i32) < gone {
                            painter.circle_filled(c, 5.5, p.accent);
                        } else {
                            painter.circle_stroke(c, 5.0, Stroke::new(1.0, p.muted));
                        }
                    }
                    if self.hands == Hands::BassChord {
                        let flats = d.flats(cur.unwrap());
                        let keys: Vec<String> = d.right[cur.unwrap()].midis.iter().map(|&m| note_label(m as i32, flats)).collect();
                        let left = note_label(bass_key(s.chord.root) as i32, flats);
                        theme::paint_label(&painter, Pos2::new(rect.center().x - 30.0, rect.bottom() - 18.0), Align2::CENTER_CENTER, &format!("LEFT HAND {left}   ·   RIGHT HAND {}", keys.join(" ")), 11.0, p.text);
                    }
                }
                // next chord
                if let Some(ni) = self.next_slot(cur.unwrap()) {
                    let nx = &d.slots[ni];
                    let rx = rect.right() - 24.0;
                    theme::paint_label(&painter, Pos2::new(rx, rect.top() + 24.0), Align2::RIGHT_CENTER, "NEXT", 10.5, p.muted);
                    let cell2 = 4.5;
                    let w2 = chord_width(ui, &nx.chord.name, cell2);
                    paint_chord_big(&painter, Pos2::new(rx - w2, rect.top() + 40.0), &nx.chord.name, cell2, p.text);
                    if nx.sect != s.sect {
                        theme::paint_label(&painter, Pos2::new(rx, rect.top() + 40.0 + theme::dot_height(cell2) + 14.0), Align2::RIGHT_CENTER, d.spans[nx.sect].name, 10.5, p.accent);
                    }
                }
            }
            _ => {
                // the simple view has no report below, so the count goes here
                let text = match (self.done, self.simple, self.last_pass) {
                    (true, true, Some((hit, of))) => format!("ALL DONE. {hit} OF {of} CHORDS ON TIME"),
                    (true, _, _) => "ALL DONE. SCROLL DOWN FOR YOUR RESULT".to_string(),
                    _ => "PRESS START".to_string(),
                };
                theme::paint_label(&painter, Pos2::new(rect.center().x, rect.center().y), Align2::CENTER_CENTER, &text, 13.0, p.muted);
            }
        }
        let _ = (first, end);
    }

    fn ui_lyrics(&mut self, ui: &mut Ui, cur: Option<usize>) {
        let p = pal();
        let d = self.d.clone();
        let sect_idx = cur.map(|i| d.slots[i].sect).unwrap_or(0);
        let sect_name = d.spans.get(sect_idx).map(|s| s.name).unwrap_or("");
        if self.editing {
            self.ui_lyric_editor(ui);
            return;
        }
        if self.simple && self.lyrics.text_for(sect_name).trim().is_empty() {
            ui.horizontal(|ui| {
                ui.label(theme::muted(&format!("No words for {} yet: add your own here.", sect_name)).size(14.0));
                if Pill::new("EDIT LYRICS").small().show(ui).clicked() {
                    self.draft = self.lyrics.clone();
                    self.editing = true;
                    self.lyric_note = None;
                }
            });
            return;
        }
        theme::card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(caption(&format!("MY LYRICS  ·  {}", sect_name)));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if Pill::new("EDIT LYRICS").small().show(ui).clicked() {
                        self.draft = self.lyrics.clone();
                        self.editing = true;
                        self.lyric_note = None;
                    }
                });
            });
            ui.add_space(8.0);
            let text = self.lyrics.text_for(sect_name).to_string();
            if text.trim().is_empty() {
                ui.label(egui::RichText::new("Add your own lyrics — paste them from your songbook").size(16.0).color(p.muted));
                ui.add_space(2.0);
                ui.label(caption("IN THE EDITOR, [AM] MARKERS OVER A WORD SHOW CHORDS AND KEEP THE LINE IN TIME"));
            } else {
                let lines = self.lyric_lines(sect_name);
                let sect_slots: Vec<&Slot> = d.slots.iter().filter(|s| s.sect == sect_idx).collect();
                let local = cur.and_then(|i| sect_slots.iter().position(|s| std::ptr::eq(*s, &d.slots[i])));
                let now_line = local.and_then(|k| lyrics::current_line(&lines, &sect_slots, k));
                let w = ui.available_width();
                for (li, segs) in lines.iter().enumerate() {
                    if segs.is_empty() {
                        ui.add_space(10.0);
                        continue;
                    }
                    let state = match now_line {
                        Some(n) if n == li => 2,
                        Some(_) => 1,
                        None => 0,
                    };
                    draw_lyric_line(ui, segs, w, state, false);
                }
                if now_line.is_none() && lines.iter().flatten().any(|s| s.chord.is_some()) {
                    ui.add_space(4.0);
                    ui.label(caption("CHORD MARKERS DO NOT MATCH THE CHART HERE, SO THE WHOLE SECTION IS SHOWN"));
                }
            }
            if let Some(n) = &self.lyric_note {
                ui.add_space(4.0);
                ui.label(caption(n));
            }
        });
    }

    fn ui_lyric_editor(&mut self, ui: &mut Ui) {
        let p = pal();
        theme::card(ui, |ui| {
            ui.label(caption("MY LYRICS  ·  ONE BOX PER SECTION"));
            ui.add_space(2.0);
            ui.label(theme::muted("Type or paste your own words. Put a chord in square brackets, like [Am], right before the word it falls on. It is saved on this Mac only.").size(13.0));
            if self.shift != 0 {
                ui.label(theme::muted(&format!("Write the chords as in {}, the key taught. They move with the song.", transpose::key_name(self.d.song, 0))).size(13.0));
            }
            ui.add_space(8.0);
            // PASTE ALL: egui has no clipboard read, so the paste arrives as a Cmd+V into this box
            ui.horizontal(|ui| {
                let lab = if self.paste_open { "HIDE PASTE BOX" } else { "PASTE ALL" };
                if Pill::new(lab).small().show(ui).clicked() {
                    self.paste_open = !self.paste_open;
                    self.paste_split = None;
                }
            });
            if self.paste_open {
                ui.add_space(4.0);
                ui.label(theme::muted("Paste the whole song here (Cmd+V). Headings like [Chorus], Verse 1 or Antara start a new section.").size(13.0));
                ui.add(egui::TextEdit::multiline(&mut self.paste_buf).desired_rows(8).desired_width(f32::INFINITY).font(FontId::new(15.0, egui::FontFamily::Proportional)).hint_text("Paste the whole song here"));
                let names: Vec<String> = self.draft.sections.iter().map(|s| s.name.clone()).collect();
                ui.horizontal(|ui| {
                    if Pill::new("SPLIT INTO SECTIONS").small().show(ui).clicked() {
                        let nm: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
                        self.paste_split = Some(lyrics::split_sections(&self.paste_buf, &nm));
                    }
                    if Pill::new("CLEAR PASTE BOX").small().show(ui).clicked() {
                        self.paste_buf.clear();
                        self.paste_split = None;
                    }
                });
                if let Some(sp) = self.paste_split.clone() {
                    ui.add_space(4.0);
                    if sp.blocks.is_empty() {
                        ui.label(caption("NOTHING TO SPLIT YET"));
                    } else {
                        ui.label(caption("PREVIEW  ·  WHERE EACH BLOCK GOES"));
                        for (label, ti, n) in &sp.blocks {
                            ui.label(theme::muted(&format!("{}  ->  {}  ({} line{})", label, names[*ti], n, if *n == 1 { "" } else { "s" })).size(13.0));
                        }
                        if !sp.had_headings {
                            ui.label(caption("NO HEADINGS FOUND, SO EVERYTHING GOES IN THE FIRST BOX. ADD LINES LIKE [CHORUS] TO SPLIT IT"));
                        }
                        for n in &sp.notes {
                            ui.label(caption(n));
                        }
                        if Pill::new("APPLY TO BOXES").small().kind(PillKind::Accent).show(ui).clicked() {
                            for (i, t) in sp.texts.iter().enumerate() {
                                if !t.is_empty() {
                                    self.draft.sections[i].text = t.clone();
                                }
                            }
                            self.paste_split = None;
                            self.paste_buf.clear();
                            self.paste_open = false;
                            self.lyric_note = Some("FILLED THE BOXES. PRESS SAVE TO KEEP IT".to_string());
                        }
                    }
                }
            }
            ui.add_space(8.0);
            for i in 0..self.draft.sections.len() {
                ui.horizontal(|ui| {
                    ui.label(caption_col(&self.draft.sections[i].name, p.text));
                    if self.clear_ask == Some(Some(i)) {
                        ui.label(caption("CLEAR THIS SECTION?"));
                        if Pill::new("YES").small().show(ui).clicked() {
                            self.draft.sections[i].text.clear();
                            self.clear_ask = None;
                        }
                        if Pill::new("NO").small().show(ui).clicked() {
                            self.clear_ask = None;
                        }
                    } else if Pill::new("CLEAR SECTION").small().show(ui).clicked() {
                        self.clear_ask = Some(Some(i));
                    }
                });
                ui.add_space(2.0);
                ui.add(egui::TextEdit::multiline(&mut self.draft.sections[i].text).desired_rows(3).desired_width(f32::INFINITY).font(FontId::new(15.0, egui::FontFamily::Proportional)).hint_text("Paste lyrics here"));
                ui.add_space(8.0);
            }
            ui.horizontal(|ui| {
                if Pill::new("SAVE").small().kind(PillKind::Accent).show(ui).clicked() {
                    match lyrics::save(&self.draft) {
                        Ok(()) => {
                            self.lyrics = self.draft.clone();
                            self.editing = false;
                            self.lyric_note = Some("SAVED".to_string());
                        }
                        Err(e) => self.lyric_note = Some(format!("COULD NOT SAVE: {e}")),
                    }
                }
                if Pill::new("CANCEL").small().show(ui).clicked() {
                    self.editing = false;
                    self.clear_ask = None;
                }
                if self.clear_ask == Some(None) {
                    ui.label(caption("CLEAR EVERY BOX?"));
                    if Pill::new("YES").small().show(ui).clicked() {
                        for s in &mut self.draft.sections {
                            s.text.clear();
                        }
                        self.clear_ask = None;
                    }
                    if Pill::new("NO").small().show(ui).clicked() {
                        self.clear_ask = None;
                    }
                } else if Pill::new("CLEAR ALL").small().show(ui).clicked() {
                    self.clear_ask = Some(None);
                }
                if let Some(n) = &self.lyric_note {
                    ui.label(caption(n));
                }
            });
        });
    }

    fn ui_chart(&mut self, ui: &mut Ui, audio: &Audio) {
        let p = pal();
        let d = self.d.clone();
        let cur = self.now_slot();
        let mut clicked: Option<usize> = None;
        ui.label(caption("CHORD CHART  ·  CLICK A BAR TO LOOP IT"));
        ui.add_space(4.0);
        let per_row = 4usize;
        let gap = 8.0;
        let cw = (ui.available_width() - gap * (per_row as f32 - 1.0)) / per_row as f32;
        let (lo_bar, hi_bar) = self.ab.unwrap_or((usize::MAX, 0));
        for (si, sp) in d.spans.iter().enumerate() {
            ui.add_space(6.0);
            ui.label(caption(&format!("{}  ·  {} BARS", sp.name, sp.bars)));
            ui.add_space(3.0);
            let mut b = 0;
            while b < sp.bars {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for k in 0..per_row.min(sp.bars - b) {
                        let bar = sp.first_bar + b + k;
                        let (rect, resp) = ui.allocate_exact_size(Vec2::new(cw, 46.0), Sense::click());
                        let looped = bar >= lo_bar && bar <= hi_bar && self.ab.is_some();
                        let hov = resp.hovered();
                        if hov {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        let painter = ui.painter();
                        painter.rect_filled(rect, CornerRadius::same(10), if looped { p.accent.gamma_multiply(0.10) } else { p.surface });
                        painter.rect_stroke(rect, CornerRadius::same(10), Stroke::new(1.0, if looped { p.accent } else if hov { p.muted } else { p.line }), StrokeKind::Inside);
                        let slots: Vec<(usize, &Slot)> = d.slots.iter().enumerate().filter(|(_, s)| s.bar == bar).collect();
                        let bl = d.song.bar_len();
                        let bar_start = bar as f32 * bl;
                        for (i, s) in &slots {
                            let x0 = rect.left() + rect.width() * (s.start - bar_start) / bl;
                            let x1 = x0 + rect.width() * s.beats / bl;
                            let is_cur = Some(*i) == cur;
                            if is_cur {
                                let r = Rect::from_min_max(Pos2::new(x0 + 2.0, rect.top() + 2.0), Pos2::new(x1 - 2.0, rect.bottom() - 2.0));
                                painter.rect_filled(r, CornerRadius::same(8), p.accent);
                            }
                            if *i != slots[0].0 {
                                painter.line_segment([Pos2::new(x0, rect.top() + 8.0), Pos2::new(x0, rect.bottom() - 8.0)], Stroke::new(1.0, p.line));
                            }
                            let col = if is_cur { egui::Color32::WHITE } else { p.text };
                            let size = if x1 - x0 < 60.0 { 14.0 } else { 17.0 };
                            painter.text(Pos2::new((x0 + x1) / 2.0, rect.center().y - 3.0), Align2::CENTER_CENTER, &s.chord.name, FontId::new(size, egui::FontFamily::Proportional), col);
                            if let Some(hit) = self.res[*i] {
                                let col = if is_cur { egui::Color32::WHITE } else if hit { p.text } else { p.accent };
                                painter.circle_filled(Pos2::new((x0 + x1) / 2.0, rect.bottom() - 7.0), 2.4, col);
                            }
                        }
                        painter.text(Pos2::new(rect.left() + 6.0, rect.top() + 7.0), Align2::LEFT_CENTER, (bar + 1).to_string(), FontId::new(8.5, theme::label_family()), p.muted);
                        if resp.clicked() {
                            clicked = Some(bar);
                        }
                    }
                });
                ui.add_space(gap);
                b += per_row;
            }
            let _ = si;
        }
        if let Some(b) = clicked {
            self.pick_bar(b, audio);
        }
    }

    fn ui_transport(&mut self, ui: &mut Ui, audio: &Audio) {
        let p = pal();
        let running = self.clock.is_some();
        let (msg, ok) = match (&self.feedback, self.done, running) {
            (_, true, _) => ("All done. Play again, or loop a hard part.".to_string(), true),
            (Some((m, ok)), _, _) => (m.clone(), *ok),
            (None, _, true) => ("Play the chords on the beat. It will not wait for you.".to_string(), true),
            (None, _, false) => ("Press START for a count-in, or LISTEN to hear it first.".to_string(), true),
        };
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::new(10.0, 18.0), Sense::hover());
            ui.painter().circle_filled(r.center(), 3.5, if ok { p.muted } else { p.accent });
            ui.label(egui::RichText::new(msg).size(15.5).color(if ok { p.text } else { p.accent }));
        });
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if running {
                if Pill::new("■ STOP").show(ui).clicked() {
                    self.stop(audio);
                    self.reset();
                }
            } else if Pill::new(if self.done { "▶ AGAIN" } else { "▶ START" }).kind(PillKind::Accent).show(ui).clicked() {
                self.start_run(audio);
            }
            let listening = self.listen.is_some();
            if !running && Pill::new(if listening { "■ STOP" } else { "▶ LISTEN" }).small().show(ui).clicked() {
                if listening {
                    self.stop(audio);
                } else {
                    self.listen_song(audio);
                }
            }
            if Pill::new("↺ RESTART").small().show(ui).clicked() {
                self.stop(audio);
                self.reset();
            }
            if self.d.melody.is_some() && Pill::new(if self.melody_on { "MELODY ON" } else { "MELODY OFF" }).small().selected(self.melody_on).show(ui).on_hover_text("The app plays the tune softly so you can sing over it").clicked() {
                self.melody_on = !self.melody_on;
                if running {
                    self.stop(audio);
                    self.reset();
                }
            }
            if Pill::new("CLICK").small().selected(self.click).show(ui).clicked() {
                self.click = !self.click;
            }
            if !self.simple && Pill::new("WATERFALL").small().selected(self.wf).show(ui).clicked() {
                self.wf = !self.wf;
            }
            if Pill::new("SING").small().selected(self.sing).show(ui).on_hover_text("Use the microphone to check your singing").clicked() {
                self.sing = !self.sing;
                self.tally = Tally::default();
            }
        });
    }

    fn ui_tools(&mut self, ui: &mut Ui, audio: &Audio) {
        let d = self.d.clone();
        ui.horizontal(|ui| {
            ui.label(caption("TEMPO"));
            let mut pct = self.tempo_pct;
            if ui.add(egui::Slider::new(&mut pct, 40.0..=120.0).show_value(false).step_by(5.0)).changed() {
                self.set_pct(pct, audio);
            }
            ui.label(caption(&format!("{}%  ·  {} BPM", self.tempo_pct as i32, self.tempo as i32)));
            for q in [50.0f32, 75.0, 100.0] {
                if Pill::new(&format!("{}%", q as i32)).small().selected((self.tempo_pct - q).abs() < 0.5).show(ui).clicked() {
                    self.set_pct(q, audio);
                }
            }
        });
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label(caption("LOOP SECTION"));
            let mut pick = None;
            for (i, sp) in d.spans.iter().enumerate() {
                let sel = self.ab == Some((sp.first_bar, sp.first_bar + sp.bars - 1));
                if Pill::new(sp.name).small().selected(sel).show(ui).clicked() {
                    pick = Some(i);
                }
            }
            if let Some(i) = pick {
                self.loop_section(i, audio);
            }
            if self.ab.is_some() && Pill::new("CLEAR LOOP").small().show(ui).clicked() {
                self.clear_loop(audio);
            }
        });
        let hint = match (self.ab, self.ab_pending) {
            (None, _) => "A-B LOOP: PICK A SECTION, OR CLICK A START BAR AND THEN AN END BAR IN THE CHART".to_string(),
            (Some(_), Some(_)) => "NOW CLICK THE END BAR (OR LEAVE IT AS A ONE-BAR LOOP)".to_string(),
            (Some((a, b)), None) => {
                let last = self.last_pass.map(|(h, t)| format!("  ·  LAST PASS {}/{}", h, t)).unwrap_or_default();
                format!("LOOPING BARS {}{}  ·  PASS {}{}", a + 1, if b > a { format!("-{}", b + 1) } else { String::new() }, self.passes + 1, last)
            }
        };
        ui.label(caption(&hint));
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label(caption("CHORD STYLE"));
            let styles: &[Pattern] = if self.simple { &[Pattern::Block, Pattern::Pulse, Pattern::BassThenChord, Pattern::Arpeggio] } else { &[Pattern::Block, Pattern::RootFifth, Pattern::Arpeggio] };
            for &pt in styles {
                if Pill::new(pt.label()).small().selected(self.pattern == pt).show(ui).clicked() {
                    self.pattern = pt;
                }
            }
            ui.add_space(8.0);
            ui.label(caption("HANDS"));
            if self.simple && Pill::new("BASS + CHORD").small().selected(self.hands == Hands::BassChord).show(ui).clicked() {
                self.hands = Hands::BassChord;
            }
            if Pill::new(if self.simple { "CHORD ONLY" } else { "LEFT HAND" }).small().selected(self.hands == Hands::Left).show(ui).clicked() {
                self.hands = Hands::Left;
            }
            if !self.simple && Pill::new("BOTH HANDS").small().selected(self.hands == Hands::Both).show(ui).clicked() {
                self.hands = Hands::Both;
            }
        });
        ui.label(caption(self.pattern.guide()));
        if self.simple {
            ui.add_space(4.0);
            self.ui_key(ui, audio);
        }
    }

    fn ui_mic(&mut self, ui: &mut Ui) {
        let p = pal();
        let d = self.d.clone();
        theme::card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(caption("SING"));
                if let Some(pct) = self.tally.percent() {
                    ui.add_space(8.0);
                    ui.label(caption(&format!("{}% {}", pct, if d.melody.is_some() { "IN TUNE SO FAR" } else { "ON CHORD TONES SO FAR" })));
                }
            });
            ui.add_space(6.0);
            if let Some(e) = &self.mic_err {
                ui.label(caption_col(e, p.accent));
                return;
            }
            let sung = self.sung.filter(|(_, t)| t.elapsed() < Duration::from_millis(500) || *t > Instant::now());
            let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 44.0), Sense::hover());
            let painter = ui.painter_at(rect);
            let mid = Pos2::new(rect.center().x, rect.center().y);
            let half = (rect.width() * 0.5 - 150.0).clamp(80.0, 230.0);
            // note read-out on the left
            let flats = self.shift != 0 && transpose::prefers_flats(d.song, self.shift);
            let (note_txt, svara_txt) = match sung {
                Some((hz, _)) => {
                    let (n, _) = pitch::nearest_note(hz);
                    (note_label(n, flats), d.sa.map(|sa| sargam::label_for(n, sa)).unwrap_or_default())
                }
                None => ("—".to_string(), String::new()),
            };
            theme::paint_label(&painter, Pos2::new(rect.left() + 4.0, rect.center().y - 8.0), Align2::LEFT_CENTER, &format!("YOU: {}", note_txt), 12.0, p.text);
            if !svara_txt.is_empty() {
                theme::paint_label(&painter, Pos2::new(rect.left() + 4.0, rect.center().y + 10.0), Align2::LEFT_CENTER, &svara_txt, 11.0, p.muted);
            }
            match (&d.melody, self.meter) {
                (Some(_), m) => {
                    // dot meter: -50 .. +50 cents around the target note
                    let (a, b) = (mid.x - half, mid.x + half);
                    painter.line_segment([Pos2::new(a, mid.y), Pos2::new(b, mid.y)], Stroke::new(1.0, p.line));
                    let band = half * pitch::IN_TUNE_CENTS / 50.0;
                    painter.rect_filled(Rect::from_center_size(mid, Vec2::new(band * 2.0, 18.0)), CornerRadius::same(9), p.raised);
                    for k in -5..=5 {
                        let x = mid.x + half * k as f32 / 5.0;
                        painter.circle_filled(Pos2::new(x, mid.y), if k == 0 { 2.5 } else { 1.4 }, if k == 0 { p.muted } else { p.line });
                    }
                    if let Some((c, good)) = m {
                        let x = mid.x + (c.clamp(-50.0, 50.0) / 50.0) * half;
                        painter.circle_filled(Pos2::new(x, mid.y), 7.0, if good { p.text } else { p.accent });
                    }
                    theme::paint_label(&painter, Pos2::new(a - 6.0, mid.y + 17.0), Align2::LEFT_CENTER, "FLAT", 9.0, p.muted);
                    theme::paint_label(&painter, Pos2::new(b + 6.0, mid.y + 17.0), Align2::RIGHT_CENTER, "SHARP", 9.0, p.muted);
                    let txt = match m {
                        Some((c, good)) => format!("{:+.0} CENTS  ·  {}", c, if good { "IN TUNE" } else if c > 0.0 { "A LITTLE HIGH" } else { "A LITTLE LOW" }),
                        None => "SING A NOTE OF THE TUNE".to_string(),
                    };
                    theme::paint_label(&painter, Pos2::new(rect.right() - 4.0, rect.center().y - 8.0), Align2::RIGHT_CENTER, &txt, 10.5, p.muted);
                }
                (None, m) => {
                    let (txt, good) = match m {
                        Some((_, true)) => ("CHORD TONE: IN TUNE", true),
                        Some((_, false)) => ("NOT IN THIS CHORD", false),
                        None => ("SING ALONG. ANY NOTE OF THE CHORD FITS", true),
                    };
                    let c = Pos2::new(mid.x - 40.0, mid.y);
                    if m.is_some() {
                        painter.circle_filled(c, 7.0, if good { p.text } else { p.accent });
                    } else {
                        painter.circle_stroke(c, 6.0, Stroke::new(1.0, p.line));
                    }
                    theme::paint_label(&painter, Pos2::new(c.x + 18.0, c.y), Align2::LEFT_CENTER, txt, 11.0, if good { p.text } else { p.accent });
                }
            }
        });
    }
}

/// One lyric line with chord markers drawn small and red above the words that follow them.
/// `state`: 0 = plain, 1 = dimmed (not the current line), 2 = current line.
/// `big`: sized to be read from a piano bench.
fn draw_lyric_line(ui: &mut Ui, segs: &[Seg], width: f32, state: u8, big: bool) -> Rect {
    let p = pal();
    let has_chords = segs.iter().any(|s| s.chord.is_some());
    let text_col = if state == 1 { p.muted } else { p.text };
    let (size, csize, tall, short, drop) = if big { (28.0, 17.0, 56.0, 36.0, 21.0) } else { (21.0, 11.0, 40.0, 26.0, 15.0) };
    let font = FontId::new(size, egui::FontFamily::Proportional);
    let cfont = FontId::new(csize, theme::label_family());
    let row_h = if has_chords { tall } else { short };
    // lay out words so long lines wrap
    let mut items: Vec<(f32, usize, std::sync::Arc<egui::Galley>, Option<std::sync::Arc<egui::Galley>>)> = Vec::new();
    let mut x = 14.0f32;
    let mut row = 0usize;
    for seg in segs {
        let g = ui.painter().layout_no_wrap(seg.text.clone(), font.clone(), text_col);
        let cg = seg.chord.as_ref().map(|c| ui.painter().layout_no_wrap(c.clone(), cfont.clone(), p.accent));
        let w = g.size().x.max(cg.as_ref().map(|c| c.size().x + 6.0).unwrap_or(0.0));
        if x + w > width && x > 14.0 {
            x = 14.0;
            row += 1;
        }
        let adv = g.size().x.max(cg_width(&cg));
        items.push((x, row, g, cg));
        x += adv;
    }
    let rows = row + 1;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, row_h * rows as f32 + 2.0), Sense::hover());
    let painter = ui.painter_at(rect);
    if state == 2 {
        painter.rect_filled(Rect::from_min_size(rect.min, Vec2::new(3.0, rect.height() - 2.0)), CornerRadius::same(2), p.accent);
    }
    for (x, r, g, cg) in items {
        let y = rect.top() + r as f32 * row_h;
        if let Some(cg) = cg {
            painter.galley(Pos2::new(rect.left() + x, y + 2.0), cg, p.accent);
        }
        let ty = y + if has_chords { drop } else { 0.0 };
        painter.galley(Pos2::new(rect.left() + x, ty), g, text_col);
    }
    rect
}

#[path = "sing_live.rs"]
mod live;

fn cg_width(g: &Option<std::sync::Arc<egui::Galley>>) -> f32 {
    g.as_ref().map(|c| c.size().x + 6.0).unwrap_or(0.0)
}

#[cfg(test)]
#[path = "sing_tests.rs"]
mod tests;
