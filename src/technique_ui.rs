//! TECHNIQUE screens: the home cards, the four lists and the exercise views.

use crate::app::{App, Screen};
use crate::audio::{onsets_to_events, Action, Audio};
use crate::input::{NoteEvt, PedalEvt, Source};
use crate::progress::{self, Progress};
use crate::score::{Clef, HandChoice, Score};
use crate::screens::{page, page_head};
use crate::staff_view::{self, StaffOpts};
use crate::technique::*;
use crate::theme::{self, caption, caption_col, pal, DotState, Pill, PillKind};
use crate::waterfall::{self, WfData};
use eframe::egui::{self, Align2, CornerRadius, Margin, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use std::time::Instant;

const COUNT_IN: usize = 4;
/// How long after the last note a touch line or pedal change is judged.
const SETTLE_S: f64 = 1.3;

// ------------------------------------------------------------------ state

#[derive(Default)]
pub enum View {
    #[default]
    Home,
    Hands,
    Warms,
    Pedals,
    Touches,
    Drill(Box<Drill>),
    Pedal(Box<PedalRun>),
    Touch(Box<TouchRun>),
}

#[derive(Default)]
pub struct TechState {
    pub view: View,
    warm_group: usize,
}

/// A click run in progress.
struct Running {
    t0: Instant,
    bpm: f32,
    count_in: f64,
}

impl Running {
    /// Seconds since the first beat (negative during the count-in).
    fn at(&self, i: Instant) -> f64 {
        signed_secs(i, self.t0) - self.count_in
    }
}

fn signed_secs(at: Instant, base: Instant) -> f64 {
    if at >= base {
        at.duration_since(base).as_secs_f64()
    } else {
        -base.duration_since(at).as_secs_f64()
    }
}

struct Daily {
    steps: Vec<(String, HandChoice)>,
    at: usize,
    /// Steps that were really played.
    played: Vec<bool>,
}

enum Source2 {
    Level(usize),
    Warm(Warm),
}

struct Report {
    outcome: Outcome,
    tip: String,
    passed: bool,
    /// Warm-ups: tempo before and after.
    tempo: Option<(u32, u32, Pass)>,
}

/// A note exercise: an independence level or a warm-up.
pub struct Drill {
    src: Source2,
    score: Score,
    /// Levels only.
    stage: Stage,
    /// Warm-ups only: which hands, and whether the click drives it.
    hands: HandChoice,
    click: bool,
    take: Take,
    origin: Instant,
    run: Option<Running>,
    looping: bool,
    wf: bool,
    report: Option<Report>,
    daily: Option<Daily>,
}

impl Drill {
    fn level(i: usize, rec: LevelRecord) -> Drill {
        let l = &LEVELS[i];
        let stage = [Stage::Right, Stage::Left, Stage::Both, Stage::Timed(0), Stage::Timed(1), Stage::Timed(2)]
            .into_iter()
            .find(|&s| !rec.done(s))
            .unwrap_or(Stage::Timed(2));
        let mut d = Drill::new(Source2::Level(i), l.score());
        d.stage = stage;
        d.reset();
        d
    }

    fn warm(w: Warm, hands: HandChoice) -> Drill {
        let score = w.score.clone();
        let mut d = Drill::new(Source2::Warm(w), score);
        d.hands = hands;
        d.click = true;
        d.reset();
        d
    }

    fn new(src: Source2, score: Score) -> Drill {
        Drill { src, take: Take::new(vec![], None), score, stage: Stage::Right, hands: HandChoice::Both, click: false, origin: Instant::now(), run: None, looping: false, wf: false, report: None, daily: None }
    }

    fn choice(&self) -> HandChoice {
        match self.src {
            Source2::Level(_) => self.stage.hands(),
            Source2::Warm(_) => self.hands,
        }
    }

    /// Does this stage run against the click?
    fn timed(&self) -> bool {
        match self.src {
            Source2::Level(_) => matches!(self.stage, Stage::Timed(_)),
            Source2::Warm(_) => self.click,
        }
    }

    fn bpm(&self, progress: &Progress) -> f32 {
        match &self.src {
            Source2::Level(i) => match self.stage {
                Stage::Timed(r) => LEVELS[*i].rung_bpm(r) as f32,
                _ => LEVELS[*i].rung_bpm(0) as f32,
            },
            Source2::Warm(w) => progress.technique.warm.get(&w.id).copied().unwrap_or_default().current() as f32,
        }
    }

    /// Clear the take; a wait-mode stage is armed at once.
    fn reset(&mut self) {
        self.run = None;
        self.report = None;
        self.origin = Instant::now();
        self.take = Take::new(expected(&self.score, self.choice()), None);
    }

    fn start(&mut self, audio: &Audio, progress: &Progress) {
        self.reset();
        if !self.timed() {
            return;
        }
        let bpm = self.bpm(progress);
        let spb = 60.0 / bpm as f64;
        let beats = self.score.total_beats().round() as usize;
        let passes = if self.looping { 30 } else { 1 };
        let mut ev: Vec<(f64, Action)> = (0..COUNT_IN + beats * passes).map(|i| (i as f64 * spb, Action::Click(i % 4 == 0))).collect();
        ev.push(((COUNT_IN + beats * passes) as f64 * spb + 0.3, Action::End));
        audio.play_events(ev);
        self.take.bpm = Some(bpm);
        self.run = Some(Running { t0: Instant::now(), bpm, count_in: COUNT_IN as f64 * spb });
    }

    /// Stop the click, keeping the last result on screen.
    fn stop(&mut self, audio: &Audio) {
        audio.stop();
        self.run = None;
    }

    fn on_events(&mut self, events: &[NoteEvt]) {
        if self.timed() && self.run.is_none() {
            return;
        }
        for e in events.iter().filter(|e| !e.is_tap()) {
            let t = match &self.run {
                Some(r) => r.at(e.at),
                None => signed_secs(e.at, self.origin),
            };
            if !e.down {
                self.take.release(t, e.midi);
            } else if self.report.is_none() || self.run.is_some() {
                // ignore stray notes in the count-in that are far too early to be the first beat
                if self.run.is_none() || t > -MATCH_WINDOW_S {
                    self.take.press(t, e.midi, (e.src == Source::Midi).then_some(e.vel));
                }
            }
        }
    }

    /// Evaluate a finished take and record it.
    fn finish(&mut self, progress: &mut Progress) {
        let outcome = evaluate(&self.take);
        let played = self.take.hit.iter().filter(|h| h.is_some()).count();
        let enough = played * 2 >= self.take.exp.len() && played > 0;
        let calib = progress.technique.calib.unwrap_or_default();
        let (section, tip, passed, tempo) = match &self.src {
            Source2::Level(i) => {
                let l = &LEVELS[*i];
                let v = judge_level(l, self.stage, &outcome, calib);
                if v.passed && enough {
                    progress.technique.pass_level(l, self.stage, outcome.sync);
                    if let Some(bpm) = self.take.bpm {
                        progress.history.tempo(&format!("level:{}", l.no), bpm.round() as u32, progress::today_num());
                    }
                }
                (SEC_HANDS, v.tip, v.passed && enough, None)
            }
            Source2::Warm(w) => {
                let mut tempo = None;
                let mut steady = true;
                let tip;
                if let Some(bpm) = self.take.bpm {
                    // eighth notes: two to the beat
                    let pass = grade(outcome.accuracy, outcome.spread_ms, 30_000.0 / bpm);
                    steady = pass != Pass::Poor;
                    // an untouched run says nothing about the tempo
                    if played > 0 {
                        let before = progress.technique.warm.get(&w.id).copied().unwrap_or_default();
                        let after = adapt(before, pass);
                        progress.technique.warm.insert(w.id.clone(), after);
                        if pass != Pass::Poor {
                            progress.history.tempo(&w.id, bpm.round() as u32, progress::today_num());
                        }
                        tempo = Some((before.current(), after.current(), pass));
                    }
                    tip = match pass {
                        Pass::Clean => "Clean and even.",
                        Pass::Fair => "Nearly there. Keep the same speed and even it out.",
                        Pass::Poor => "Go gently: hear every note before moving on.",
                    }
                    .to_string();
                } else {
                    tip = "Notes learned at your own pace. Switch on the click to build speed.".to_string();
                }
                (SEC_WARM, tip, enough && steady, tempo)
            }
        };
        if played > 0 {
            progress.technique.last.insert(section.to_string(), progress::today_string());
        }
        if let Some(d) = &mut self.daily {
            if enough {
                d.played[d.at] = true;
                if d.played.iter().all(|&p| p) {
                    progress.technique.daily_done.insert(progress::today_string());
                }
            }
        }
        if played > 0 {
            progress.mark_today();
        }
        self.report = Some(Report { outcome, tip, passed, tempo });
    }

    /// Advance the clock; returns true while something is moving on screen.
    fn tick(&mut self, progress: &mut Progress) -> bool {
        match &self.run {
            Some(r) => {
                let now = r.at(Instant::now());
                let spb = 60.0 / r.bpm as f64;
                let len = self.take.length_beats() as f64 * spb;
                if self.looping && now >= len - MATCH_WINDOW_S - 0.01 {
                    self.finish(progress);
                    let exp = expected(&self.score, self.choice());
                    let r = self.run.as_mut().unwrap();
                    r.t0 += std::time::Duration::from_secs_f64(len);
                    self.take = Take::new(exp, Some(r.bpm));
                } else if !self.looping && now >= len + 0.4 {
                    self.finish(progress);
                    self.run = None;
                }
                true
            }
            None => {
                if !self.timed() && self.report.is_none() && !self.take.exp.is_empty() && self.take.done_waiting() {
                    self.finish(progress);
                }
                false
            }
        }
    }

    /// Current beat for the staff and waterfall.
    fn beat(&self) -> Option<f32> {
        let r = self.run.as_ref()?;
        Some((r.at(Instant::now()) * r.bpm as f64 / 60.0) as f32)
    }

    /// Onset index to highlight.
    fn highlight(&self) -> Option<usize> {
        let at = match self.beat() {
            Some(b) => b.max(0.0),
            None if !self.timed() => self.take.exp.get(self.take.cursor()?)?.start,
            None => return None,
        };
        self.score.onsets().iter().rposition(|o| o.start <= at + 0.001)
    }

    fn results(&self) -> Vec<Option<bool>> {
        let now = self.run.as_ref().map(|r| r.at(Instant::now()));
        self.score
            .onsets()
            .iter()
            .map(|o| {
                let idx: Vec<usize> = (0..self.take.exp.len()).filter(|&i| (self.take.exp[i].start - o.start).abs() < 0.001).collect();
                if idx.is_empty() {
                    None
                } else if idx.iter().all(|&i| self.take.hit[i].is_some()) {
                    Some(idx.iter().all(|&i| self.take.wrongs[i] == 0))
                } else if now.map(|n| n > self.take.due(idx[0]) + MATCH_WINDOW_S).unwrap_or(false) {
                    Some(false)
                } else {
                    None
                }
            })
            .collect()
    }

    /// Keys to light on the keyboard, with fingers.
    fn hints(&self) -> Vec<(u8, u8)> {
        if self.timed() {
            let Some(b) = self.beat() else {
                // show where the hands start
                let first = self.take.exp.first().map(|e| e.start).unwrap_or(0.0);
                return self.take.exp.iter().filter(|e| e.start == first).map(|e| (e.midi, e.finger)).collect();
            };
            let at = b.max(0.0);
            self.take.exp.iter().filter(|e| e.start <= at + 0.001 && at < e.start + e.beats).map(|e| (e.midi, e.finger)).collect()
        } else {
            self.take.waiting_for()
        }
    }

    fn range(&self) -> (u8, u8) {
        let all = expected(&self.score, HandChoice::Both);
        key_range(all.iter().map(|e| e.midi))
    }
}

/// Whole octaves around `notes`, at least three, inside a 61-key keyboard.
fn key_range(notes: impl Iterator<Item = u8>) -> (u8, u8) {
    let v: Vec<u8> = notes.collect();
    let lo = v.iter().copied().min().unwrap_or(60);
    let hi = v.iter().copied().max().unwrap_or(72);
    let mut lo = (lo / 12) * 12;
    let mut hi = hi.div_ceil(12) * 12;
    while hi.saturating_sub(lo) < 36 {
        if hi < 96 {
            hi += 12;
        } else {
            lo -= 12;
        }
    }
    (lo.max(36), hi.min(96))
}

// ------------------------------------------------------------------ pedalling

pub struct PedalRun {
    ex: usize,
    origin: Instant,
    moves: Vec<Move>,
    start_down: bool,
    down: bool,
    /// A pedal (or the stand-in key) has moved while this screen was open.
    moved: bool,
    running: bool,
    /// Chord being waited for.
    at: usize,
    /// Keys of the current chord struck recently: (midi, time).
    struck: Vec<(u8, f64)>,
    /// Every key down right now.
    keys: Vec<u8>,
    /// Keys of the last completed chord still held, and when the last one came up.
    held: Vec<u8>,
    keys_up: Option<f64>,
    /// Times at which each chord sounded.
    chords: Vec<f64>,
    changes: Vec<Change>,
    holds: Vec<Hold>,
    cues: Vec<Option<f64>>,
    done: Option<(bool, String)>,
}

impl PedalRun {
    fn new(ex: usize, down: bool) -> PedalRun {
        PedalRun { ex, origin: Instant::now(), moves: vec![], start_down: down, down, moved: false, running: false, at: 0, struck: vec![], keys: vec![], held: vec![], keys_up: None, chords: vec![], changes: vec![], holds: vec![], cues: vec![], done: None }
    }

    fn def(&self) -> &'static PedalEx {
        &PEDALS[self.ex]
    }

    fn start(&mut self, audio: &Audio, down: bool) {
        let (ex, moved) = (self.ex, self.moved);
        *self = PedalRun::new(ex, down);
        self.moved = moved;
        self.running = true;
        if self.def().kind == PedalKind::Cue {
            let end = cue_times().last().map(|c| c.0 as usize + 2).unwrap_or(20);
            let mut ev: Vec<(f64, Action)> = (0..end).map(|i| (i as f64, Action::Click(i % 4 == 0))).collect();
            ev.push((end as f64 + 0.3, Action::End));
            audio.play_events(ev);
        }
    }

    fn chord_keys(&self, i: usize) -> Vec<u8> {
        self.def().chords.get(i).map(|c| Score::new(Clef::Treble, &format!("{}w", c.1)).onsets()[0].midis()).unwrap_or_default()
    }

    fn on_pedal(&mut self, e: &PedalEvt) {
        self.down = e.down;
        self.moved = true;
        let t = signed_secs(e.at, self.origin);
        if self.running && t >= 0.0 {
            self.moves.push((t, e.down));
        }
    }

    fn on_events(&mut self, events: &[NoteEvt]) {
        if !self.running {
            return;
        }
        for e in events.iter().filter(|e| !e.is_tap()) {
            let t = signed_secs(e.at, self.origin);
            self.keys.retain(|&k| k != e.midi);
            if e.down {
                self.keys.push(e.midi);
            }
            if !e.down {
                self.struck.retain(|s| s.0 != e.midi);
                if let Some(i) = self.held.iter().position(|&m| m == e.midi) {
                    self.held.remove(i);
                    if self.held.is_empty() {
                        self.keys_up = Some(t);
                    }
                }
                continue;
            }
            let want = self.chord_keys(self.at);
            if !want.contains(&e.midi) {
                continue;
            }
            // Hold: one chord at a time
            if self.def().kind == PedalKind::Hold && self.chords.len() > self.holds.len() {
                continue;
            }
            self.struck.retain(|s| t - s.1 < 0.5 && s.0 != e.midi);
            self.struck.push((e.midi, t));
            // a note shared with the chord before may simply stay down
            let carried = |m: u8| self.def().kind == PedalKind::Legato && self.keys.contains(&m) && self.held.contains(&m);
            if want.iter().all(|&m| self.struck.iter().any(|s| s.0 == m) || carried(m)) {
                let first = self.struck.iter().map(|s| s.1).fold(f64::MAX, f64::min);
                if self.def().kind == PedalKind::Legato {
                    self.judge_pending();
                    self.at += 1;
                }
                self.chords.push(first);
                self.held = want;
                self.keys_up = None;
                self.struck.clear();
            }
        }
    }

    /// Legato: judge the change for the latest chord, if not judged yet.
    fn judge_pending(&mut self) {
        let n = self.chords.len();
        if n >= 2 && self.changes.len() < n - 1 {
            self.changes.push(classify_change(&self.moves, self.start_down, self.chords[n - 1], Some(self.chords[n - 2])));
        }
    }

    fn tick(&mut self, progress: &mut Progress) -> bool {
        if !self.running {
            return false;
        }
        let now = signed_secs(Instant::now(), self.origin);
        let def = self.def();
        let result = match def.kind {
            PedalKind::Cue => {
                let cues = cue_times();
                (now > cues.last().unwrap().0 + 1.0).then(|| {
                    self.cues = judge_cues(&self.moves, &cues);
                    let good = self.cues.iter().filter(|c| c.is_some()).count();
                    let late = self.cues.iter().flatten().sum::<f64>() / good.max(1) as f64;
                    let passed = good * 100 >= cues.len() * TOUCH_PASS as usize;
                    let tip = if !passed {
                        "Watch the countdown and move your foot right on the beat."
                    } else if late > 0.15 {
                        "Good. You are a touch behind the beat, so move a little sooner."
                    } else {
                        "Right on cue."
                    };
                    (passed, format!("{good} of {} on time. {tip}", cues.len()))
                })
            }
            PedalKind::Hold => {
                if let Some(&chord) = self.chords.get(self.holds.len()) {
                    if now > chord + PEDAL_HOLD_S + 0.4 {
                        let h = judge_hold(&self.moves, self.start_down, chord, self.keys_up);
                        self.holds.push(h);
                        self.at += 1;
                    }
                }
                (self.holds.len() == def.chords.len()).then(|| {
                    let good = self.holds.iter().filter(|&&h| h == Hold::Held).count();
                    let tip = match self.holds.iter().find(|&&h| h != Hold::Held) {
                        None => "Every chord rang on by itself. Lovely.",
                        Some(Hold::NotCaught) => "Press the pedal while your fingers are still on the chord.",
                        Some(Hold::LiftedEarly) => "Keep your toe down until you see LIFT.",
                        _ => "Once the pedal is down, take your hand off the keys.",
                    };
                    (good == def.chords.len(), format!("{good} of {} held. {tip}", def.chords.len()))
                })
            }
            PedalKind::Legato => {
                if self.chords.last().map(|&c| now > c + SETTLE_S).unwrap_or(false) {
                    self.judge_pending();
                }
                (self.chords.len() == def.chords.len() && self.changes.len() + 1 == def.chords.len()).then(|| {
                    let good = self.changes.iter().filter(|&&c| c == Change::Clean).count();
                    let worst = self.changes.iter().find(|&&c| c != Change::Clean).copied().unwrap_or(Change::Clean);
                    let passed = good * 100 >= self.changes.len() * TOUCH_PASS as usize;
                    (passed, format!("{good} of {} changes clean. {}", self.changes.len(), worst.tip()))
                })
            }
        };
        if let Some((passed, tip)) = result {
            self.running = false;
            if passed {
                progress.technique.passed.insert(def.id.to_string());
            }
            progress.technique.last.insert(SEC_PEDAL.into(), progress::today_string());
            progress.mark_today();
            self.done = Some((passed, tip));
        }
        true
    }
}

// ------------------------------------------------------------------ touch

pub struct TouchRun {
    ex: usize,
    origin: Instant,
    notes: Vec<TouchNote>,
    keys: Vec<u8>,
    wrong: bool,
    result: Option<TouchResult>,
    /// Calibration in progress: soft notes then loud notes.
    calib: Option<(Vec<f32>, Vec<f32>)>,
    calib_failed: bool,
}

impl TouchRun {
    fn new(ex: usize, calibrated: bool) -> TouchRun {
        let calib = (TOUCHES[ex].kind.needs_velocity() && !calibrated).then(Default::default);
        TouchRun { ex, origin: Instant::now(), notes: vec![], keys: vec![], wrong: false, result: None, calib, calib_failed: false }
    }

    fn def(&self) -> &'static TouchEx {
        &TOUCHES[self.ex]
    }

    fn score(&self) -> Score {
        Score::new(Clef::Treble, self.def().dsl)
    }

    fn targets(&self) -> Vec<u8> {
        self.score().onsets().iter().map(|o| o.midis()[0]).collect()
    }

    fn restart(&mut self, audio: &Audio) {
        self.origin = Instant::now();
        self.notes.clear();
        self.keys.clear();
        self.result = None;
        self.wrong = false;
        if self.def().bpm > 0 {
            let spb = 60.0 / self.def().bpm as f64;
            let mut ev: Vec<(f64, Action)> = (0..40).map(|i| (i as f64 * spb, Action::Click(i % 4 == 0))).collect();
            ev.push((40.0 * spb, Action::End));
            audio.play_events(ev);
        }
    }

    fn on_events(&mut self, events: &[NoteEvt], progress: &mut Progress) {
        for e in events.iter().filter(|e| !e.is_tap()) {
            let t = signed_secs(e.at, self.origin);
            if let Some((soft, loud)) = &mut self.calib {
                if e.down && e.src == Source::Midi {
                    if soft.len() < CALIB_NOTES {
                        soft.push(e.vel);
                    } else {
                        loud.push(e.vel);
                    }
                    if loud.len() >= CALIB_NOTES {
                        match Calibration::from_notes(soft, loud) {
                            Some(c) => {
                                progress.technique.calib = Some(c);
                                progress.save();
                                self.calib = None;
                                self.calib_failed = false;
                            }
                            None => {
                                self.calib = Some(Default::default());
                                self.calib_failed = true;
                            }
                        }
                    }
                }
                continue;
            }
            if self.result.is_some() {
                continue;
            }
            if e.down {
                if self.def().kind.needs_velocity() && e.src != Source::Midi {
                    continue;
                }
                match self.targets().get(self.notes.len()) {
                    Some(&m) if m == e.midi => {
                        self.notes.push(TouchNote { on: t, off: None, vel: e.vel });
                        self.keys.push(e.midi);
                        self.wrong = false;
                    }
                    Some(_) => self.wrong = true,
                    None => {}
                }
            } else if let Some(i) = (0..self.keys.len()).rev().find(|&i| self.keys[i] == e.midi && self.notes[i].off.is_none()) {
                self.notes[i].off = Some(t);
            }
        }
    }

    fn tick(&mut self, audio: &Audio, progress: &mut Progress) -> bool {
        if self.result.is_some() || self.calib.is_some() || self.notes.is_empty() || self.notes.len() < self.targets().len() {
            return !self.notes.is_empty() && self.result.is_none();
        }
        let now = signed_secs(Instant::now(), self.origin);
        let released = self.notes.iter().all(|n| n.off.is_some());
        if released || now > self.notes.last().map(|n| n.on).unwrap_or(0.0) + SETTLE_S * 2.0 {
            let mut notes = self.notes.clone();
            for n in &mut notes {
                n.off = n.off.or(Some(now));
            }
            let def = self.def();
            let beat = 60.0 / def.bpm.max(60) as f64;
            let r = judge_touch(def.kind, &notes, progress.technique.calib.unwrap_or_default(), beat);
            if r.passed {
                progress.technique.passed.insert(def.id.to_string());
            }
            progress.technique.last.insert(SEC_TOUCH.into(), progress::today_string());
            progress.mark_today();
            self.result = Some(r);
            if def.bpm > 0 {
                audio.stop();
            }
        }
        true
    }
}

// ------------------------------------------------------------------ state glue

impl TechState {
    pub fn in_exercise(&self) -> bool {
        matches!(self.view, View::Drill(_) | View::Pedal(_) | View::Touch(_))
    }

    pub fn in_pedal(&self) -> bool {
        matches!(self.view, View::Pedal(_))
    }

    pub fn home(&mut self) {
        self.view = View::Home;
    }

    /// Open a level ("level:3") or a warm-up by id.
    pub fn open_exercise(&mut self, id: &str, progress: &Progress) {
        if let Some(i) = PEDALS.iter().position(|e| e.id == id) {
            self.view = View::Pedal(Box::new(PedalRun::new(i, false)));
            return;
        }
        if let Some(n) = id.strip_prefix("level:").and_then(|n| n.parse::<u32>().ok()) {
            if let Some(i) = LEVELS.iter().position(|l| l.no == n) {
                let rec = progress.technique.levels.get(&n).copied().unwrap_or_default();
                self.view = View::Drill(Box::new(Drill::level(i, rec)));
                return;
            }
        }
        self.view = match warmups().into_iter().find(|w| w.id == id) {
            Some(w) => View::Drill(Box::new(Drill::warm(w, HandChoice::Right))),
            None => View::Home,
        };
    }

    pub fn open_daily(&mut self, day: i64) {
        let steps = daily(day);
        let mut d = daily_drill(&steps[0]);
        d.daily = Some(Daily { played: vec![false; steps.len()], steps, at: 0 });
        self.view = View::Drill(Box::new(d));
    }

    pub fn on_events(&mut self, events: &[NoteEvt], progress: &mut Progress) {
        match &mut self.view {
            View::Drill(d) => d.on_events(events),
            View::Pedal(p) => p.on_events(events),
            View::Touch(t) => t.on_events(events, progress),
            _ => {}
        }
    }

    pub fn on_pedal(&mut self, events: &[PedalEvt]) {
        if let View::Pedal(p) = &mut self.view {
            for e in events {
                p.on_pedal(e);
            }
        }
    }

    /// Is a clock running (so practice time counts even between notes)?
    pub fn running(&self) -> bool {
        match &self.view {
            View::Drill(d) => d.run.is_some(),
            View::Pedal(p) => p.running,
            _ => false,
        }
    }

    // ------------------------------------------------------------ snapshots

    pub fn demo(&mut self, scene: &str, audio: &Audio, progress: &mut Progress) {
        match scene {
            "tech_home" => self.view = View::Home,
            "tech_hands" => self.view = View::Hands,
            "tech_warms" => self.view = View::Warms,
            "tech_pedals" => self.view = View::Pedals,
            "tech_touches" => self.view = View::Touches,
            "tech_level" | "tech_level_result" => {
                let mut d = Drill::level(if scene == "tech_level" { 8 } else { 4 }, LevelRecord { right: true, left: true, ..Default::default() });
                if scene == "tech_level_result" {
                    d.stage = Stage::Both;
                    d.reset();
                    let exp = d.take.exp.clone();
                    for (i, e) in exp.iter().enumerate() {
                        let late = if e.hand == 1 { 0.055 } else { 0.0 };
                        d.take.press(e.start as f64 * 0.9 + late + 0.002 * (i % 3) as f64, e.midi, Some(0.6));
                    }
                    d.finish(progress);
                }
                self.view = View::Drill(Box::new(d));
            }
            "tech_warm" | "tech_warm_result" => {
                self.open_daily(0);
                if let View::Drill(d) = &mut self.view {
                    if scene == "tech_warm_result" {
                        d.take.bpm = Some(50.0);
                        let exp = d.take.exp.clone();
                        for (i, e) in exp.iter().enumerate() {
                            d.take.press(e.start as f64 * 1.2 + 0.008 * (i % 3) as f64, e.midi, Some(0.55 + 0.02 * (i % 4) as f32));
                        }
                        d.finish(progress);
                    }
                }
            }
            "tech_pedal" => {
                let mut p = PedalRun::new(3, false);
                p.moved = true;
                p.running = true;
                p.at = 3;
                p.chords = vec![1.0, 3.0, 5.0];
                p.changes = vec![Change::Clean, Change::Blurred];
                p.down = true;
                self.view = View::Pedal(Box::new(p));
            }
            "tech_touch" => {
                let mut t = TouchRun::new(4, true);
                t.restart(audio);
                for (i, m) in t.targets().into_iter().enumerate() {
                    t.notes.push(TouchNote { on: i as f64 * 0.5, off: Some(i as f64 * 0.5 + 0.45), vel: 0.35 + 0.055 * i as f32 });
                    t.keys.push(m);
                }
                t.tick(audio, progress);
                self.view = View::Touch(Box::new(t));
            }
            _ => {}
        }
    }
}

fn daily_drill(step: &(String, HandChoice)) -> Drill {
    let w = warmups().into_iter().find(|w| w.id == step.0).expect("daily warm-up id");
    Drill::warm(w, step.1)
}

pub fn seed_snapshot(p: &mut Progress) {
    let t = &mut p.technique;
    for n in 1..=3u32 {
        t.levels.insert(n, LevelRecord { right: true, left: true, both: true, rungs: 3, best_bpm: 66, best_sync_ms: Some(31) });
    }
    t.warm.insert("five:C".into(), TempoState { bpm: 66, best: 62, poor: 0 });
    t.warm.insert("major:C:1".into(), TempoState { bpm: 58, best: 54, poor: 0 });
    t.passed.insert("pedal:cue".into());
    t.passed.insert("touch:legato".into());
    t.calib = Some(Calibration { soft: 0.32, loud: 0.78 });
    t.pedal_seen = true;
    t.last.insert(SEC_HANDS.into(), progress::today_string());
    t.last.insert(SEC_WARM.into(), progress::ymd_string(progress::today_num() - 1));
}

// ------------------------------------------------------------------ drawing

fn last_text(p: &Progress, sec: &str) -> String {
    match p.technique.last.get(sec) {
        Some(d) if *d == progress::today_string() => "PRACTISED TODAY".into(),
        Some(d) if *d == progress::ymd_string(progress::today_num() - 1) => "PRACTISED YESTERDAY".into(),
        Some(d) => format!("LAST {d}"),
        None => "NOT PRACTISED YET".into(),
    }
}

/// A row in a list: status dot, title, detail, button. Returns true when opened.
fn row(ui: &mut Ui, state: DotState, title: &str, detail: &str, right: &str) -> bool {
    let p = pal();
    let h = if detail.is_empty() { 42.0 } else { 54.0 };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), h), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(10), p.raised);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    theme::status_dot(ui.painter(), Pos2::new(rect.left() + 20.0, rect.center().y), state, 5.0);
    let ty = if detail.is_empty() { rect.center().y } else { rect.center().y - 9.0 };
    ui.painter().text(Pos2::new(rect.left() + 42.0, ty), Align2::LEFT_CENTER, title, egui::FontId::proportional(15.0), p.text);
    if !detail.is_empty() {
        ui.painter().text(Pos2::new(rect.left() + 42.0, rect.center().y + 11.0), Align2::LEFT_CENTER, detail, egui::FontId::proportional(12.5), p.muted);
    }
    theme::paint_label(ui.painter(), Pos2::new(rect.right() - 16.0, rect.center().y), Align2::RIGHT_CENTER, right, 10.5, p.muted);
    resp.clicked()
}

fn stat(ui: &mut Ui, cap: &str, value: &str, good: bool) {
    let p = pal();
    ui.vertical(|ui| {
        ui.label(caption(cap));
        let (r, _) = ui.allocate_exact_size(Vec2::new(theme::dot_width(value, 3.5).max(70.0), theme::dot_height(3.5)), Sense::hover());
        theme::dot_text(ui.painter(), r.min, value, 3.5, if good { p.text } else { p.accent }, None);
    });
    ui.add_space(18.0);
}

fn level_report(ui: &mut Ui, r: &Report) {
    ui.horizontal(|ui| {
        for (h, name) in [(0usize, "RIGHT"), (1, "LEFT")] {
            if let Some(s) = r.outcome.hands[h] {
                stat(ui, &format!("{name} NOTES"), &format!("{}%", s.notes), s.notes >= TIMED_NOTES_PASS);
                if let Some(t) = s.timing {
                    stat(ui, &format!("{name} TIMING"), &format!("{t}%"), t >= TIMED_TIMING_PASS);
                }
            }
        }
        if let Some(s) = r.outcome.sync {
            stat(ui, "HANDS APART", &format!("{} MS", s.mean_abs_ms.round() as u32), s.mean_abs_ms <= TIMED_SYNC_PASS_MS);
        }
    });
}

fn warm_report(ui: &mut Ui, r: &Report) {
    let o = &r.outcome;
    ui.horizontal(|ui| {
        stat(ui, "NOTES", &format!("{}%", o.accuracy), o.accuracy >= CLEAN_ACCURACY);
        if let Some(s) = o.spread_ms {
            stat(ui, "TIMING SPREAD", &format!("{} MS", s.round() as u32), r.tempo.map(|t| t.2 != Pass::Poor).unwrap_or(true));
        } else if let Some(t) = o.hands.iter().flatten().find_map(|h| h.timing) {
            stat(ui, "EVENNESS", &format!("{t}%"), t >= TIMED_TIMING_PASS);
        }
        match o.vel_spread {
            Some(v) => stat(ui, "LOUDNESS SPREAD", &format!("{}%", (v * 100.0).round() as u32), v < 0.12),
            None => stat(ui, "LOUDNESS SPREAD", "-", true),
        }
        if let Some(n) = o.notes_per_sec {
            stat(ui, "NOTES A SECOND", &format!("{n:.1}"), true);
        }
    });
    if let Some((before, after, _)) = r.tempo {
        let text = match after.cmp(&before) {
            std::cmp::Ordering::Greater => format!("Tempo up: {before} to {after} BPM."),
            std::cmp::Ordering::Less => format!("Tempo eased: {before} to {after} BPM."),
            std::cmp::Ordering::Equal => format!("Tempo stays at {after} BPM."),
        };
        ui.label(theme::body(&text));
    }
}

/// What the learner is told to do right now, big.
fn prompt(ui: &mut Ui, text: &str, accent: bool) {
    let p = pal();
    let cell = theme::fit_cell(text, 5.0, ui.available_width());
    theme::dot_label(ui, text, cell, if accent { p.accent } else { p.text });
}

impl App {
    /// Home and lists (shown beside the sidebar).
    pub fn screen_technique(&mut self, ui: &mut Ui) {
        let progress = &self.progress;
        let t = &progress.technique;
        let all = warmups();
        let group = self.tech.warm_group;
        let mut next: Option<View> = None;
        let mut new_group = group;
        let mut start_daily = false;
        let mut open_changes = false;
        page(ui, |ui| {
            if !matches!(self.tech.view, View::Home) && Pill::new("← TECHNIQUE").small().show(ui).clicked() {
                next = Some(View::Home);
            }
            match &self.tech.view {
                View::Home => {
                    page_head(ui, "HANDS, FINGERS AND FOOT", "TECHNIQUE");
                    let done = t.daily_done.contains(&progress::today_string());
                    theme::card(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.set_width((ui.available_width() - 150.0).max(240.0));
                                ui.label(caption(if done { "DAILY WARM-UP  ·  DONE TODAY" } else { "DAILY WARM-UP  ·  3 MINUTES" }));
                                ui.add_space(4.0);
                                ui.label(theme::title("Wake up your fingers", 20.0));
                                ui.label(theme::muted("A five-finger pattern, a scale and an arpeggio, one hand at a time. New keys each day.").size(13.5));
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let kind = if done { PillKind::Outline } else { PillKind::Accent };
                                if Pill::new("START").kind(kind).width(100.0).show(ui).clicked() {
                                    start_daily = true;
                                }
                            });
                        });
                    });
                    ui.add_space(8.0);
                    let clean = all.iter().filter(|w| t.warm.get(&w.id).map(|s| s.best > 0).unwrap_or(false)).count();
                    let count = |prefix: &str| t.passed.iter().filter(|p| p.starts_with(prefix)).count();
                    let tempo = |b: u32| if b == 0 { "BEST TEMPO -".to_string() } else { format!("BEST TEMPO {b} BPM") };
                    let cards = [
                        ("HAND INDEPENDENCE", format!("LEVEL {} OF {}", t.next_level(), LEVELS.len()), tempo(t.best_level_bpm()), SEC_HANDS, "Teach each hand to mind its own business."),
                        ("WARM-UPS", format!("{clean} OF {} CLEAN", all.len()), tempo(t.best_warm_bpm()), SEC_WARM, "Patterns, scales and arpeggios with a tempo that follows you."),
                        ("PEDALLING", format!("{} OF {} PASSED", count("pedal:"), PEDALS.len()), "NO TEMPO".to_string(), SEC_PEDAL, "Catch, hold and change the sustain pedal cleanly."),
                        ("TOUCH", format!("{} OF {} PASSED", count("touch:"), TOUCHES.len()), "NO TEMPO".to_string(), SEC_TOUCH, "Smooth, short, loud, soft, growing and fading."),
                    ];
                    for (row_i, pair) in cards.chunks(2).enumerate() {
                        ui.columns(2, |cols| {
                            for (i, (name, level, tempo, sec, blurb)) in pair.iter().enumerate() {
                                theme::card(&mut cols[i], |ui| {
                                    ui.set_min_height(150.0);
                                    ui.label(caption(&format!("{level}  ·  {tempo}")));
                                    ui.add_space(4.0);
                                    ui.label(theme::title(name, 18.0));
                                    ui.label(theme::muted(blurb).size(13.5));
                                    ui.label(caption(&last_text(progress, sec)));
                                    ui.add_space(6.0);
                                    if Pill::new("OPEN").kind(PillKind::Accent).small().show(ui).clicked() {
                                        next = Some(match row_i * 2 + i {
                                            0 => View::Hands,
                                            1 => View::Warms,
                                            2 => View::Pedals,
                                            _ => View::Touches,
                                        });
                                    }
                                });
                            }
                        });
                        ui.add_space(4.0);
                    }
                    theme::card(ui, |ui| {
                        let timed = progress.history.changes.len();
                        let slow = progress.history.slowest().map(|s| format!("  ·  SLOWEST {}", s.replace('-', " · "))).unwrap_or_default();
                        ui.label(caption(&if timed == 0 { "NOT TIMED YET".to_string() } else { format!("{timed} TIMED{slow}") }));
                        ui.add_space(4.0);
                        ui.label(theme::title("CHORD CHANGES", 18.0));
                        ui.label(theme::muted("Move between chords cleanly, against the clock and in time. Works from your song charts too.").size(13.5));
                        ui.add_space(6.0);
                        open_changes = Pill::new("OPEN").kind(PillKind::Accent).small().show(ui).clicked();
                    });
                    ui.add_space(4.0);
                    ui.label(theme::muted(SAFETY).size(12.5));
                }
                View::Hands => {
                    page_head(ui, "RIGHT, LEFT, BOTH, THEN IN TIME", "INDEPENDENCE");
                    let nl = t.next_level();
                    theme::card(ui, |ui| {
                        for (i, l) in LEVELS.iter().enumerate() {
                            let rec = t.levels.get(&l.no).copied().unwrap_or_default();
                            let state = if rec.passed() { DotState::Done } else if l.no == nl { DotState::Next } else { DotState::Todo };
                            let right = if rec.passed() { format!("{} BPM", rec.best_bpm) } else if l.no == nl { "NEXT".into() } else { "OPEN".into() };
                            if row(ui, state, &format!("{:02}  {}", l.no, l.title), l.goal, &right) {
                                next = Some(View::Drill(Box::new(Drill::level(i, rec))));
                            }
                        }
                    });
                }
                View::Warms => {
                    page_head(ui, "EVEN TIMING, EVEN SOUND", "WARM-UPS");
                    ui.horizontal_wrapped(|ui| {
                        for (i, g) in WarmGroup::ALL.iter().enumerate() {
                            if Pill::new(g.label()).small().selected(i == group).show(ui).clicked() {
                                new_group = i;
                            }
                        }
                    });
                    ui.add_space(6.0);
                    theme::card(ui, |ui| {
                        for w in all.iter().filter(|w| w.group == WarmGroup::ALL[group.min(4)]) {
                            let st = t.warm.get(&w.id).copied().unwrap_or_default();
                            let right = if st.best > 0 { format!("NOW {}  ·  BEST {}", st.current(), st.best) } else { format!("NOW {} BPM", st.current()) };
                            let state = if st.best > 0 { DotState::Done } else { DotState::Todo };
                            if row(ui, state, &w.title, "", &right) {
                                next = Some(View::Drill(Box::new(Drill::warm(w.clone(), HandChoice::Right))));
                            }
                        }
                    });
                }
                View::Pedals => {
                    page_head(ui, "HEEL ON THE FLOOR, TOE DOES THE WORK", "PEDALLING");
                    theme::card(ui, |ui| {
                        for (i, e) in PEDALS.iter().enumerate() {
                            let done = t.passed.contains(e.id);
                            if row(ui, if done { DotState::Done } else { DotState::Todo }, e.title, e.blurb, if done { "PASSED" } else { "OPEN" }) {
                                next = Some(View::Pedal(Box::new(PedalRun::new(i, false))));
                            }
                        }
                    });
                }
                View::Touches => {
                    page_head(ui, "HOW A NOTE FEELS AND SOUNDS", "TOUCH");
                    theme::card(ui, |ui| {
                        for (i, e) in TOUCHES.iter().enumerate() {
                            let done = t.passed.contains(e.id);
                            let right = if done { "PASSED" } else if e.kind.needs_velocity() { "MIDI KEYBOARD" } else { "OPEN" };
                            if row(ui, if done { DotState::Done } else { DotState::Todo }, e.title, e.how, right) {
                                next = Some(View::Touch(Box::new(TouchRun::new(i, t.calib.is_some()))));
                            }
                        }
                    });
                }
                _ => {}
            }
        });
        self.tech.warm_group = new_group;
        if open_changes {
            self.pending = Some(crate::app::Act::Nav(Screen::Changes));
        }
        if start_daily {
            self.tech.open_daily(progress::today_num());
        }
        if let Some(v) = next {
            self.audio.stop();
            self.tech.view = v;
            if let View::Touch(t) = &mut self.tech.view {
                t.restart(&self.audio);
            }
        }
    }

    fn tech_header(ui: &mut Ui, cap: &str, title: &str) -> bool {
        let p = pal();
        let mut back = false;
        egui::Panel::top("thead").resizable(false).frame(egui::Frame::new().fill(p.bg).inner_margin(Margin { left: 40, right: 40, top: 20, bottom: 4 })).show(ui, |ui| {
            ui.horizontal(|ui| {
                back = Pill::new("← BACK").small().show(ui).clicked();
                ui.label(caption(cap));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(theme::muted(SAFETY).size(12.0));
                });
            });
            ui.add_space(4.0);
            ui.label(theme::title(title, 24.0));
        });
        back
    }

    fn tech_dock(&mut self, ui: &mut Ui, range: (u8, u8), hints: &[(u8, u8)], wf: Option<WfData>, flats: bool) {
        let p = pal();
        let keys: Vec<u8> = hints.iter().map(|h| h.0).collect();
        self.dock_fingers = if self.progress.settings.fingers { hints.iter().filter(|h| h.1 > 0).copied().collect() } else { vec![] };
        egui::Panel::bottom("dock")
            .resizable(false)
            .frame(egui::Frame::new().fill(p.surface).stroke(Stroke::new(1.0, p.line)).inner_margin(Margin { left: 0, right: 0, top: 10, bottom: 14 }))
            .show(ui, |ui| match &wf {
                Some(d) => {
                    let mut hook = |ui: &mut Ui| {
                        waterfall::show(ui, d);
                    };
                    self.dock_ex(ui, "tdock", range.0, range.1, &[], &keys, 100.0, flats, false, Some(&mut hook));
                }
                None => self.dock(ui, "tdock", range.0, range.1, &[], &keys, 120.0, flats, true),
            });
        self.dock_fingers.clear();
    }

    /// A full-screen exercise.
    pub fn technique_view(&mut self, ui: &mut Ui) {
        match std::mem::take(&mut self.tech.view) {
            View::Drill(d) => self.drill_view(ui, d),
            View::Pedal(p) => self.pedal_view(ui, p),
            View::Touch(t) => self.touch_view(ui, t),
            other => self.tech.view = other,
        }
    }

    fn drill_view(&mut self, ui: &mut Ui, mut d: Box<Drill>) {
        let p = pal();
        let moving = d.tick(&mut self.progress) || self.audio.seq_active();
        if moving {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));
        }
        let (cap, title, goal) = match &d.src {
            Source2::Level(i) => {
                let l = &LEVELS[*i];
                (format!("HAND INDEPENDENCE  ·  LEVEL {} OF {}", l.no, LEVELS.len()), l.title.to_string(), l.goal.to_string())
            }
            Source2::Warm(w) => {
                let cap = match &d.daily {
                    Some(day) => format!("DAILY WARM-UP  ·  STEP {} OF {}", day.at + 1, day.steps.len()),
                    None => format!("WARM-UP  ·  {}", w.group.label()),
                };
                (cap, w.title.clone(), "Slow and even beats fast and lumpy.".to_string())
            }
        };
        let back = Self::tech_header(ui, &cap, &title);
        let no_touch = matches!(d.src, Source2::Level(i) if LEVELS[i].needs_velocity()) && self.input.midi_status() == "NO MIDI";
        let (lo, hi) = d.range();
        let choice = d.choice();
        let wf = d.wf.then(|| WfData {
            notes: waterfall::notes_of(&d.score),
            spans: waterfall::bar_spans(&d.score),
            lo,
            hi,
            pos: d.beat().unwrap_or_else(|| d.take.cursor().map(|c| d.take.exp[c].start).unwrap_or(0.0)),
            cur: d.highlight(),
            looped: None,
            pending: false,
            height: 120.0,
            fingers: self.progress.settings.fingers,
            dim_hand: choice.app_staff().map(|s| s as u8),
        });
        self.tech_dock(ui, (lo, hi), &d.hints(), wf, d.score.prefers_flats().unwrap_or(false));

        let bpm = d.bpm(&self.progress);
        let record = match &d.src {
            Source2::Level(i) => self.progress.technique.levels.get(&LEVELS[*i].no).copied().unwrap_or_default(),
            _ => LevelRecord::default(),
        };
        let state = match &d.src {
            Source2::Warm(w) => self.progress.technique.warm.get(&w.id).copied().unwrap_or_default(),
            _ => TempoState::default(),
        };
        let (mut start, mut stop, mut listen, mut again, mut advance) = (false, false, false, false, false);
        let mut stage = d.stage;
        let (mut hands, mut click, mut looping, mut wf_on) = (d.hands, d.click, d.looping, d.wf);
        egui::CentralPanel::default().frame(egui::Frame::new().fill(p.bg)).show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                egui::Frame::new().inner_margin(Margin { left: 40, right: 40, top: 6, bottom: 16 }).show(ui, |ui| {
                    ui.set_max_width(1000.0);
                    ui.label(theme::body(&goal));
                    if no_touch {
                        theme::callout(ui, "MIDI KEYBOARD NEEDED", "Notes and timing can be practised here, but only a touch-sensitive keyboard can pass the loud and soft part.");
                    }
                    ui.horizontal(|ui| {
                        match &d.src {
                            Source2::Level(i) => {
                                let l = &LEVELS[*i];
                                let mut pill = |ui: &mut Ui, s: Stage, text: String| {
                                    let text = if record.done(s) { format!("● {text}") } else { text };
                                    if Pill::new(&text).small().selected(d.stage == s).show(ui).clicked() {
                                        stage = s;
                                    }
                                };
                                pill(ui, Stage::Right, "RIGHT".into());
                                pill(ui, Stage::Left, "LEFT".into());
                                pill(ui, Stage::Both, "BOTH".into());
                                ui.label(caption("IN TIME"));
                                for r in 0..RUNGS.len() {
                                    pill(ui, Stage::Timed(r), format!("{} BPM", l.rung_bpm(r)));
                                }
                            }
                            Source2::Warm(_) => {
                                for h in HandChoice::ALL {
                                    if Pill::new(h.label()).small().selected(d.hands == h).show(ui).clicked() {
                                        hands = h;
                                    }
                                }
                                ui.add_space(12.0);
                                if Pill::new("AT YOUR PACE").small().selected(!d.click).show(ui).clicked() {
                                    click = false;
                                }
                                if Pill::new(&format!("WITH CLICK  {} BPM", state.current())).small().selected(d.click).show(ui).clicked() {
                                    click = true;
                                }
                            }
                        }
                    });
                    ui.horizontal(|ui| {
                        if d.timed() {
                            if d.run.is_some() {
                                stop = Pill::new("■ STOP").width(120.0).show(ui).clicked();
                            } else {
                                start = Pill::new("START").kind(PillKind::Accent).width(120.0).show(ui).clicked();
                            }
                        } else {
                            again = Pill::new("START OVER").show(ui).clicked();
                        }
                        listen = Pill::new("▶ LISTEN").small().enabled(d.run.is_none()).show(ui).clicked();
                        if d.timed() && Pill::new("LOOP").small().selected(looping).enabled(d.run.is_none()).show(ui).clicked() {
                            looping = !looping;
                        }
                        if Pill::new("WATERFALL").small().selected(wf_on).show(ui).clicked() {
                            wf_on = !wf_on;
                        }
                        if d.timed() {
                            ui.label(caption(&format!("{} BPM", bpm.round() as u32)));
                        }
                    });
                    // count-in / what to do
                    match d.beat() {
                        Some(b) if b < 0.0 => prompt(ui, &format!("{}", (-b).ceil().max(1.0) as u32), true),
                        _ => {}
                    }
                    if let Some(r) = &d.report {
                        theme::card(ui, |ui| {
                            ui.horizontal(|ui| {
                                let head = if r.passed { "PASSED" } else { "NOT YET" };
                                ui.label(caption_col(head, if r.passed { pal().text } else { pal().accent }));
                                ui.label(theme::body(&r.tip));
                            });
                            ui.add_space(4.0);
                            match &d.src {
                                Source2::Level(_) => level_report(ui, r),
                                Source2::Warm(_) => warm_report(ui, r),
                            }
                            if d.run.is_none() {
                                ui.horizontal(|ui| {
                                    if Pill::new("AGAIN").small().show(ui).clicked() {
                                        again = true;
                                    }
                                    let has_next = match (&d.src, &d.daily) {
                                        (_, Some(day)) => day.at + 1 < day.steps.len(),
                                        (Source2::Level(i), None) => r.passed && (d.stage != Stage::Timed(RUNGS.len() - 1) || *i + 1 < LEVELS.len()),
                                        _ => false,
                                    };
                                    if has_next && Pill::new("NEXT").kind(PillKind::Accent).small().show(ui).clicked() {
                                        advance = true;
                                    }
                                    if let Some(day) = &d.daily {
                                        if day.played.iter().all(|&x| x) {
                                            ui.label(caption_col("DAILY WARM-UP COMPLETE", pal().accent));
                                        }
                                    }
                                });
                            }
                        });
                    }
                    theme::card(ui, |ui| {
                        let res = d.results();
                        let opts = StaffOpts::new("tech")
                            .ls(9.5)
                            .highlight(d.highlight())
                            .results(&res)
                            .fingers(self.progress.settings.fingers)
                            .dim_staff(choice.app_staff());
                        staff_view::show(ui, &d.score, &opts);
                    });
                    if matches!(d.src, Source2::Warm(_)) {
                        ui.label(theme::muted(&format!(
                            "With the click: at least {CLEAN_ACCURACY}% right and steady adds {TEMPO_STEP} BPM. {POOR_LIMIT} shaky passes in a row take {TEMPO_STEP} off."
                        )).size(12.5));
                    }
                });
            });
        });

        d.looping = looping;
        d.wf = wf_on;
        if stage != d.stage {
            self.audio.stop();
            d.stage = stage;
            d.reset();
        }
        if hands != d.hands || click != d.click {
            self.audio.stop();
            d.hands = hands;
            d.click = click;
            d.reset();
        }
        if start {
            d.start(&self.audio, &self.progress);
        }
        if stop {
            d.stop(&self.audio);
        }
        if again {
            self.audio.stop();
            d.reset();
        }
        if listen {
            d.reset();
            self.audio.play_events(onsets_to_events(&d.score.onsets(), bpm, 0.65));
        }
        if advance {
            self.audio.stop();
            if let Some(mut day) = d.daily.take() {
                day.at += 1;
                let mut n = daily_drill(&day.steps[day.at]);
                n.daily = Some(day);
                *d = n;
            } else if let Source2::Level(i) = d.src {
                if d.stage == Stage::Timed(RUNGS.len() - 1) {
                    let j = (i + 1).min(LEVELS.len() - 1);
                    let rec = self.progress.technique.levels.get(&LEVELS[j].no).copied().unwrap_or_default();
                    *d = Drill::level(j, rec);
                } else {
                    d.stage = match d.stage {
                        Stage::Right => Stage::Left,
                        Stage::Left => Stage::Both,
                        Stage::Both => Stage::Timed(0),
                        Stage::Timed(r) => Stage::Timed(r + 1),
                    };
                    d.reset();
                }
            }
        }
        if back {
            self.audio.stop();
            self.audio.all_off();
            self.tech.view = match d.src {
                Source2::Level(_) => View::Hands,
                Source2::Warm(_) if d.daily.is_some() => View::Home,
                Source2::Warm(_) => View::Warms,
            };
        } else {
            self.tech.view = View::Drill(d);
        }
    }

    fn pedal_view(&mut self, ui: &mut Ui, mut r: Box<PedalRun>) {
        let p = pal();
        if r.tick(&mut self.progress) {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(30));
        }
        let def = r.def();
        let back = Self::tech_header(ui, "PEDALLING", def.title);
        let hints: Vec<(u8, u8)> = match def.chords.get(r.at) {
            Some(c) => {
                let s = Score::new(Clef::Treble, &format!("{}w", c.1));
                let e = &s.staves[0].events[0];
                e.notes.iter().enumerate().map(|(i, n)| (n.midi() as u8, e.finger(i))).collect()
            }
            None => vec![],
        };
        let flats = def.chords.get(r.at).is_some_and(|c| crate::music::flats_in_text(c.1).unwrap_or(false));
        self.tech_dock(ui, (48, 84), &hints, None, flats);
        let seen = self.progress.technique.pedal_seen;
        let ready = seen || r.moved;
        let now = signed_secs(Instant::now(), r.origin);
        let mut start = false;
        egui::CentralPanel::default().frame(egui::Frame::new().fill(p.bg)).show(ui, |ui| {
            egui::Frame::new().inner_margin(Margin { left: 40, right: 40, top: 8, bottom: 16 }).show(ui, |ui| {
                ui.set_max_width(1000.0);
                ui.label(theme::body(def.how));
                ui.add_space(8.0);
                if !ready {
                    theme::callout(ui, "PEDAL", "**Press your pedal to begin.** No pedal plugged in? Hold **P** on the computer keyboard to try the exercise.");
                } else if !seen {
                    theme::callout(ui, "STAND-IN", "Using **P** as the pedal. Plug in your pedal for the real feel.");
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let label = if r.running { "RESTART" } else if r.done.is_some() { "AGAIN" } else { "START" };
                    start = Pill::new(label).kind(PillKind::Accent).width(120.0).enabled(ready).show(ui).clicked();
                    ui.add_space(16.0);
                    let (dot, _) = ui.allocate_exact_size(Vec2::new(16.0, 26.0), Sense::hover());
                    if r.down {
                        ui.painter().circle_filled(dot.center(), 6.0, pal().accent);
                    } else {
                        ui.painter().circle_stroke(dot.center(), 5.5, Stroke::new(1.0, pal().muted));
                    }
                    ui.label(caption(if r.down { "PEDAL DOWN" } else { "PEDAL UP" }));
                });
                ui.add_space(12.0);
                theme::card(ui, |ui| {
                    ui.set_min_height(120.0);
                    if r.running {
                        match def.kind {
                            PedalKind::Cue => {
                                let next = cue_times().into_iter().find(|c| c.0 + PEDAL_CUE_TOL > now);
                                if let Some((t, down)) = next {
                                    let wait = (t - now).ceil() as i64;
                                    let word = if down { "PRESS" } else { "LIFT" };
                                    if wait > 0 {
                                        prompt(ui, &format!("{word} IN {wait}"), false);
                                    } else {
                                        prompt(ui, &format!("{word} NOW"), true);
                                    }
                                }
                            }
                            PedalKind::Hold => match r.chords.get(r.holds.len()) {
                                Some(&c) if now < c + PEDAL_HOLD_S => prompt(ui, &format!("HOLD {}", (c + PEDAL_HOLD_S - now).ceil() as i64), false),
                                Some(_) => prompt(ui, "LIFT", true),
                                None => {
                                    let name = def.chords.get(r.at).map(|c| c.0).unwrap_or("");
                                    prompt(ui, &format!("PLAY {name}"), true);
                                }
                            },
                            PedalKind::Legato => match def.chords.get(r.at) {
                                Some(c) => prompt(ui, &format!("PLAY {}", c.0), true),
                                None => prompt(ui, "LET IT RING", false),
                            },
                        }
                    } else if r.done.is_none() {
                        ui.label(theme::muted("Press START when you are ready."));
                    }
                    ui.add_space(10.0);
                    ui.horizontal_wrapped(|ui| {
                        for (i, c) in def.chords.iter().enumerate() {
                            let note = match def.kind {
                                PedalKind::Legato => i.checked_sub(1).and_then(|j| r.changes.get(j)).map(|x| (x.label(), *x == Change::Clean)),
                                PedalKind::Hold => r.holds.get(i).map(|h| (if *h == Hold::Held { "HELD" } else { "AGAIN" }, *h == Hold::Held)),
                                PedalKind::Cue => None,
                            };
                            ui.vertical(|ui| {
                                ui.set_width(72.0);
                                ui.label(theme::title(c.0, 20.0));
                                match note {
                                    Some((t, ok)) => ui.label(caption_col(t, if ok { pal().text } else { pal().accent })),
                                    None => ui.label(caption(if i == r.at && r.running { "NOW" } else { "-" })),
                                };
                            });
                        }
                    });
                    if let Some((passed, tip)) = &r.done {
                        ui.add_space(6.0);
                        ui.label(caption_col(if *passed { "PASSED" } else { "NOT YET" }, if *passed { pal().text } else { pal().accent }));
                        ui.label(theme::body(tip));
                    }
                });
            });
        });
        if start {
            let down = self.input.pedal_down();
            r.start(&self.audio, down);
        }
        if back {
            self.audio.stop();
            self.audio.all_off();
            self.tech.view = View::Pedals;
        } else {
            self.tech.view = View::Pedal(r);
        }
    }

    fn touch_view(&mut self, ui: &mut Ui, mut r: Box<TouchRun>) {
        let p = pal();
        if r.tick(&self.audio, &mut self.progress) {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(30));
        }
        let def = r.def();
        let back = Self::tech_header(ui, "TOUCH", def.title);
        let score = r.score();
        let targets = r.targets();
        let fingers = &score.staves[0].events;
        let hints: Vec<(u8, u8)> = match targets.get(r.notes.len()) {
            Some(&m) if r.calib.is_none() => vec![(m, fingers.get(r.notes.len()).map(|e| e.finger(0)).unwrap_or(0))],
            _ => vec![],
        };
        self.tech_dock(ui, (48, 84), &hints, None, score.prefers_flats().unwrap_or(false));
        // snapshots have no keyboard attached but should show the exercise itself
        let midi = self.input.midi_status() != "NO MIDI" || self.snap.is_some();
        let blocked = def.kind.needs_velocity() && !midi;
        let calib = self.progress.technique.calib;
        let (mut again, mut recalibrate) = (false, false);
        egui::CentralPanel::default().frame(egui::Frame::new().fill(p.bg)).show(ui, |ui| {
            egui::Frame::new().inner_margin(Margin { left: 40, right: 40, top: 8, bottom: 16 }).show(ui, |ui| {
                ui.set_max_width(1000.0);
                ui.label(theme::body(def.how));
                ui.add_space(8.0);
                if blocked {
                    theme::callout(ui, "MIDI KEYBOARD NEEDED", "Only a touch-sensitive keyboard can tell how hard you play. Plug one in by USB to use this exercise.");
                    return;
                }
                if let Some((soft, loud)) = &r.calib {
                    theme::card(ui, |ui| {
                        ui.label(caption("FIRST, FIND YOUR OWN SOFT AND LOUD"));
                        ui.add_space(8.0);
                        if soft.len() < CALIB_NOTES {
                            prompt(ui, &format!("SOFT  {}/{CALIB_NOTES}", soft.len()), false);
                            ui.label(theme::muted("Play any note five times, as softly as you comfortably can."));
                        } else {
                            prompt(ui, &format!("LOUD  {}/{CALIB_NOTES}", loud.len()), true);
                            ui.label(theme::muted("Now five times with a strong, full sound. No thumping."));
                        }
                        if r.calib_failed {
                            ui.label(caption_col("THOSE SOUNDED ALIKE. TRY A BIGGER DIFFERENCE.", pal().accent));
                        }
                    });
                    return;
                }
                ui.horizontal(|ui| {
                    again = Pill::new("START OVER").show(ui).clicked();
                    if def.kind.needs_velocity() && calib.is_some() {
                        recalibrate = Pill::new("RECALIBRATE").small().show(ui).clicked();
                    }
                    if def.bpm > 0 {
                        ui.label(caption(&format!("CLICK {} BPM", def.bpm)));
                    }
                    ui.label(caption(&format!("{} OF {} NOTES", r.notes.len(), targets.len())));
                    if r.wrong {
                        ui.label(caption_col("THAT WAS ANOTHER KEY", pal().accent));
                    }
                });
                if let Some(res) = &r.result {
                    theme::card(ui, |ui| {
                        ui.horizontal(|ui| {
                            stat(ui, "SCORE", &format!("{}%", res.score), res.passed);
                            ui.vertical(|ui| {
                                ui.label(caption_col(if res.passed { "PASSED" } else { "NOT YET" }, if res.passed { pal().text } else { pal().accent }));
                                ui.label(theme::body(&res.tip));
                            });
                        });
                        // one bar per note: how hard each was played
                        if def.kind.needs_velocity() {
                            ui.add_space(8.0);
                            let (rect, _) = ui.allocate_exact_size(Vec2::new((r.notes.len() as f32 * 34.0).min(ui.available_width()), 60.0), Sense::hover());
                            let c = calib.unwrap_or_default();
                            for (i, n) in r.notes.iter().enumerate() {
                                let h = (c.scale(n.vel).clamp(-0.1, 1.2) + 0.15) / 1.35 * rect.height();
                                let x = rect.left() + i as f32 * 34.0;
                                let bar = Rect::from_min_max(Pos2::new(x, rect.bottom() - h.max(3.0)), Pos2::new(x + 20.0, rect.bottom()));
                                ui.painter().rect_filled(bar, CornerRadius::same(4), pal().accent);
                            }
                        }
                    });
                }
                theme::card(ui, |ui| {
                    let res: Vec<Option<bool>> = (0..targets.len()).map(|i| (i < r.notes.len()).then_some(true)).collect();
                    let next = (r.notes.len() < targets.len()).then_some(r.notes.len());
                    let opts = StaffOpts::new("touch").ls(11.0).highlight(next).results(&res).fingers(self.progress.settings.fingers);
                    staff_view::show(ui, &score, &opts);
                });
            });
        });
        if again {
            self.audio.stop();
            r.restart(&self.audio);
        }
        if recalibrate {
            r.calib = Some(Default::default());
            r.result = None;
        }
        if back {
            self.audio.stop();
            self.audio.all_off();
            self.tech.view = View::Touches;
        } else {
            self.tech.view = View::Touch(r);
        }
    }

    /// Open the Technique section at its home, or straight into today's warm-up.
    pub fn open_technique(&mut self, warmup: bool) {
        self.screen = Screen::Technique;
        self.runner = None;
        if warmup {
            self.tech.open_daily(progress::today_num());
        } else {
            self.tech.home();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn note(r: &PedalRun, at: f64, midi: u8, down: bool) -> NoteEvt {
        NoteEvt { midi, down, vel: 0.6, at: r.origin + Duration::from_secs_f64(at), src: Source::Midi }
    }

    fn pedal(r: &PedalRun, at: f64, down: bool) -> PedalEvt {
        PedalEvt { down, at: r.origin + Duration::from_secs_f64(at), stand_in: false }
    }

    #[test]
    fn a_pedal_exercise_opens_by_its_id() {
        let mut t = TechState::default();
        t.open_exercise("pedal:legato2", &Progress::default());
        assert!(t.in_pedal());
    }

    #[test]
    fn legato_run_follows_chords_even_with_a_common_note_held() {
        // PEDALS[2] starts C, F, C
        let mut r = PedalRun::new(2, false);
        r.running = true;
        let c: Vec<NoteEvt> = [60, 64, 67].iter().map(|&m| note(&r, 1.0, m, true)).collect();
        r.on_events(&c);
        r.on_pedal(&pedal(&r, 1.3, true));
        assert_eq!((r.at, r.chords.len()), (1, 1));
        // keep C4 down, move the other two up to F and A
        let f = [note(&r, 3.0, 64, false), note(&r, 3.0, 67, false), note(&r, 3.1, 65, true), note(&r, 3.1, 69, true)];
        r.on_events(&f);
        assert_eq!((r.at, r.chords.len()), (2, 2));
        r.on_pedal(&pedal(&r, 3.2, false));
        r.on_pedal(&pedal(&r, 3.4, true));
        r.judge_pending();
        assert_eq!(r.changes, vec![Change::Clean]);
    }

    #[test]
    fn keyboard_range_covers_the_notes_and_three_octaves() {
        assert_eq!(key_range([60u8, 67].into_iter()), (60, 96));
        assert_eq!(key_range([36u8, 95].into_iter()), (36, 96));
        assert_eq!(key_range([48u8, 72].into_iter()), (48, 84));
    }
}
