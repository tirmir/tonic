//! The lesson engine: runs info, quiz, play and rhythm steps for lessons, drills and songs.

use crate::audio::{onsets_to_events, Action, Audio};
use crate::curriculum::*;
use crate::input::{NoteEvt, Source};
use crate::perf;
use crate::music::{is_black, midi_name, midi_pc_name};
use crate::score::{split_hands, Clef, HandChoice, HandOnset, Score};
use crate::staff_view::{self, StaffOpts};
use crate::waterfall::{self, WfData};
use crate::theme::{self, caption, caption_col, pal, Pill, PillKind};
use eframe::egui::{self, Align2, Color32, CornerRadius, FontFamily, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};
use std::time::Instant;

#[derive(Clone, PartialEq, Debug)]
pub enum RunKind {
    Lesson,
    Drill(String),
    Song(String),
    /// Spaced-review session built from due items.
    Review,
    /// Endless sight-reading; the value is the chosen level (0 = follow lessons).
    Sight(u8),
}

pub enum Exit {
    None,
    Close,
    Next,
    Again,
}

#[derive(Default)]
struct QuizState {
    wrong: Vec<usize>,
    correct: Option<usize>,
}

#[derive(Default)]
struct PlayState {
    idx: usize,
    wrongs_here: u32,
    total_wrongs: u32,
    hits: Vec<(usize, Instant)>,
    feedback: Option<(String, bool)>,
    done: bool,
    revealed: bool,
    results: Vec<Option<bool>>,
    /// Per onset: when and how it was played (for timing and dynamics scoring).
    rec: Vec<Option<OnsetRec>>,
    /// The chord currently being assembled.
    cur: ChordRec,
    report: Option<perf::Report>,
    /// The per-hand result of this play-through has been handed out.
    recorded: bool,
}

#[derive(Clone, Copy)]
struct OnsetRec {
    at: Instant,
    /// Mean velocity (0..1), only when every note came from MIDI.
    vel: Option<f32>,
    wrongs: u32,
}

#[derive(Default)]
struct ChordRec {
    first: Option<Instant>,
    vels: Vec<f32>,
    midi: bool,
}

/// An "in time" run: count-in plus click, the step does not wait.
#[derive(Clone, Copy)]
struct TimedRun {
    t0: Instant,
    count_in: f64,
    bpm: f32,
    /// A-B loop: the run repeats this section until stopped.
    sec: Option<Sec>,
    pass: u32,
}

/// A looped section of a song: onset range [first, end), beat start and length.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sec {
    pub first: usize,
    pub end: usize,
    pub start: f32,
    pub len: f32,
}

/// Resolve zero-based inclusive bars (a, b) to a section of `score`.
pub fn section_of(score: &Score, ab: Option<(usize, usize)>) -> Option<Sec> {
    let (a, b) = ab?;
    let spans = waterfall::bar_spans(score);
    let last = spans.len().checked_sub(1)?;
    let (a, b) = (a.min(last), b.min(last));
    let (s, e) = (spans[a].0, spans[b.max(a)].1);
    let on = score.onsets();
    let first = on.iter().position(|o| o.start >= s - 0.001)?;
    let end = on.iter().position(|o| o.start >= e - 0.001).unwrap_or(on.len());
    if end <= first {
        return None;
    }
    Some(Sec { first, end, start: s, len: e - s })
}

/// What LISTEN is playing, so the waterfall can scroll smoothly.
#[derive(Clone, Copy)]
struct ListenClock {
    t0: Instant,
    beat0: f32,
    bpm: f32,
    loop_len: Option<f32>,
}

/// Sequencer events for a song (or a looped section of it) with an optional click track.
fn song_events(sc: &Score, bpm: f32, sec: Option<Sec>, click: bool) -> Vec<(f64, Action)> {
    let spb = 60.0 / bpm as f64;
    let on = sc.onsets();
    let (first, end, start, len) = match sec {
        Some(s) => (s.first, s.end, s.start, s.len),
        None => (0, on.len(), 0.0, sc.total_beats()),
    };
    let len_secs = len as f64 * spb;
    let passes = if sec.is_some() { ((600.0 / len_secs.max(0.5)) as u32).clamp(2, 40) } else { 1 };
    let spans = waterfall::bar_spans(sc);
    let cu = click_unit(sc) as f64;
    let mut ev = Vec::new();
    for pass in 0..passes {
        let base = pass as f64 * len_secs;
        for (i, o) in on.iter().enumerate().take(end).skip(first) {
            let t = base + (o.start - start) as f64 * spb;
            ev.push((t, Action::Mark(i as i32)));
            for &(m, b) in &o.notes {
                ev.push((t, Action::On(m, 0.7)));
                ev.push((t + b as f64 * spb * 0.93, Action::Off(m)));
            }
        }
        if click {
            let n = (len as f64 / cu).ceil() as u32;
            for j in 0..n {
                let beat = start + (j as f64 * cu) as f32;
                let accent = spans.iter().any(|s| (s.0 - beat).abs() < 0.01);
                ev.push((base + j as f64 * cu * spb, Action::Click(accent)));
            }
        }
    }
    ev.push((passes as f64 * len_secs + 0.3, Action::End));
    ev
}

// ------------------------------------------------------------------ hands

/// The first onset in `from..end` that the learner has to play, else `end`. Without a split
/// (a step with no score) every onset is the learner's.
fn next_yours(split: &[HandOnset], from: usize, end: usize) -> usize {
    (from..end).find(|&i| split.get(i).map(|o| !o.yours.is_empty()).unwrap_or(true)).unwrap_or(end)
}

/// The app's notes of onsets `from..to`, timed from `base` (a beat) plus `offset` beats.
fn backing_events(split: &[HandOnset], from: usize, to: usize, base: f32, offset: f32, bpm: f32) -> Vec<(f64, Action)> {
    let spb = 60.0 / bpm as f64;
    let mut ev = Vec::new();
    for o in split.iter().take(to).skip(from) {
        let t = (o.start - base + offset) as f64 * spb;
        for n in &o.app {
            ev.push((t, Action::On(n.midi, 0.55)));
            ev.push((t + n.beats as f64 * spb * 0.93, Action::Off(n.midi)));
        }
    }
    ev
}

/// What the app plays when the learner starts onset `idx`: its notes there and up to the
/// learner's next onset, never further. At the end of a loop the start of the next pass is
/// appended, so a rest at the top of the loop is filled too.
fn follow_events(split: &[HandOnset], idx: usize, sec: Option<Sec>, bpm: f32) -> Vec<(f64, Action)> {
    let end = sec.map(|s| s.end).unwrap_or(split.len()).min(split.len());
    let Some(here) = split.get(idx) else { return vec![] };
    let next = next_yours(split, idx + 1, end);
    let mut ev = backing_events(split, idx, next, here.start, 0.0, bpm);
    if let Some(s) = sec {
        if next == end {
            let first = next_yours(split, s.first, end);
            ev.extend(backing_events(split, s.first, first, s.start, s.start + s.len - here.start, bpm));
        }
    }
    ev
}

/// Is `midi` one of the app's notes the learner may be doubling while due to play onset `idx`?
fn app_note_near(split: &[HandOnset], idx: usize, sec: Option<Sec>, midi: u8) -> bool {
    let (first, end) = sec.map(|s| (s.first, s.end)).unwrap_or((0, split.len()));
    let end = end.min(split.len());
    let Some(here) = split.get(idx) else { return false };
    let has = |o: &HandOnset| o.app.iter().any(|n| n.midi == midi);
    let prev = (first..idx).rev().find(|&i| !split[i].yours.is_empty());
    let since = prev.map(|i| split[i].start).unwrap_or(f32::MIN);
    // sounding at any time between the learner's previous note and this one
    let sounding = split[..=idx].iter().any(|o| o.app.iter().any(|n| n.midi == midi && o.start + n.beats > since + 0.001 && o.start <= here.start + 0.001));
    // at the top of a loop, the tail of the pass before
    let tail = sec.is_some() && prev.is_none() && {
        let last = (first..end).rev().find(|&i| !split[i].yours.is_empty()).unwrap_or(first);
        split[last..end].iter().any(has)
    };
    sounding || tail
}

/// What the sight-reading bar shows and asks for.
#[derive(Clone)]
pub struct SightInfo {
    pub level: u8,
    /// 0 = AUTO (follow completed lessons)
    pub setting: u8,
    pub unlocked: u8,
    pub desc: String,
}

#[derive(Clone, Copy, PartialEq)]
enum RPhase {
    Idle,
    Count,
    Run,
    Done,
}

struct RhythmState {
    phase: RPhase,
    t0: Instant,
    taps: Vec<f64>,
    pct: u32,
    extra: usize,
    passed: bool,
    note_results: Vec<Option<bool>>,
    last_tap: Option<Instant>,
}

impl Default for RhythmState {
    fn default() -> Self {
        RhythmState { phase: RPhase::Idle, t0: Instant::now(), taps: vec![], pct: 0, extra: 0, passed: false, note_results: vec![], last_tap: None }
    }
}

enum StepState {
    Info,
    Quiz(QuizState),
    Play(PlayState),
    Rhythm(RhythmState),
}

impl Runner {
    /// Notes, timing and dynamics of the finished play step.
    pub fn perf_report(&self) -> Option<&perf::Report> {
        match &self.st {
            StepState::Play(s) => s.report.as_ref(),
            _ => None,
        }
    }
}

pub struct Runner {
    pub kind: RunKind,
    pub caption: String,
    pub lesson: Lesson,
    pub unit_no: u32,
    pub step: usize,
    pub results: Vec<Option<bool>>,
    st: StepState,
    pub finished: bool,
    pub recorded: bool,
    pending_autoplay: bool,
    pub tempo: f32,
    /// "IN TIME": metronome count-in, no waiting, timing is scored.
    in_time: bool,
    run: Option<TimedRun>,
    pub sight: Option<SightInfo>,
    /// Set by the sight-reading bar: restart with this level setting (0 = auto).
    pub sight_req: Option<u8>,
    /// Review tags per step (review sessions only).
    pub tags: Option<Vec<Option<String>>>,
    // ---- songbook practice tools
    pub song_bpm: f32,
    /// Tempo as a percentage of the song's tempo (40..=120).
    pub tempo_pct: f32,
    pub wf: bool,
    /// A-B loop as zero-based inclusive bars.
    pub ab: Option<(usize, usize)>,
    ab_pending: Option<usize>,
    /// LISTEN also plays a click.
    pub click: bool,
    listen: Option<ListenClock>,
    pub passes: u32,
    pub last_pass: Option<(u32, u32)>,
    // ---- hands-separate practice and fingering
    /// The chosen hand; only steps with two hands honour it (see `hand`).
    hands: HandChoice,
    /// Do not sound the app's hand.
    mute_app: bool,
    /// The app's notes before the learner's first one are still to be played.
    pending_lead: bool,
    /// The running sequence is accompaniment rather than LISTEN.
    backing: bool,
    /// Show finger numbers (the persisted FINGERS setting; the app copies it in and out).
    pub fingers: bool,
    /// Set when a two-hand song is finished: (song id, hand, score) for the app to record.
    pub hand_result: Option<(String, HandChoice, u32)>,
}

// ------------------------------------------------------------------ helpers

fn score_is_rhythm(s: &Score) -> bool {
    s.staves.iter().all(|st| st.clef == Clef::Rhythm)
}

/// Length of one click in beat units (quarter = 1).
fn click_unit(s: &Score) -> f32 {
    match s.time {
        Some((n, d)) if d == 8 && n % 3 == 0 => 1.5,
        // 5/8, 7/8: click every eighth so the uneven groups can be felt
        Some((_, 8)) => 0.5,
        // cut time and other half-note metres: click on the half note
        Some((_, 2)) => 2.0,
        _ => 1.0,
    }
}

fn clicks_per_bar(s: &Score) -> u32 {
    match s.time {
        Some((n, d)) => ((n as f32 * 4.0 / d as f32) / click_unit(s)).round().max(1.0) as u32,
        None => 4,
    }
}

fn rhythm_events(s: &Score, bpm: f32, taps: bool, clicks: bool) -> Vec<(f64, Action)> {
    let spb = 60.0 / bpm as f64;
    let total = s.total_beats() as f64;
    let cu = click_unit(s) as f64;
    let mut ev = Vec::new();
    if clicks {
        let n = (total / cu).ceil() as u32;
        let per = clicks_per_bar(s);
        for i in 0..n {
            ev.push((i as f64 * cu * spb, Action::Click(i % per == 0)));
        }
    }
    for (i, o) in s.onsets().iter().enumerate() {
        let t = o.start as f64 * spb;
        ev.push((t, Action::Mark(i as i32)));
        if taps {
            ev.push((t, Action::Tap));
        }
    }
    ev.push((total * spb + 0.2, Action::End));
    ev
}

pub fn clip_events(c: &Clip) -> Vec<(f64, Action)> {
    let spb = 60.0 / c.bpm as f64;
    let mut t = 0.0;
    let mut ev = Vec::new();
    for e in &c.events {
        for &n in &e.notes {
            ev.push((t, Action::On(n, e.vel)));
            ev.push((t + e.beats as f64 * spb * 0.95, Action::Off(n)));
        }
        t += e.beats as f64 * spb;
    }
    ev.push((t + 0.4, Action::End));
    ev
}

fn targets_events(tg: &[Vec<u8>], step_secs: f64) -> Vec<(f64, Action)> {
    let mut ev = Vec::new();
    for (i, t) in tg.iter().enumerate() {
        let at = i as f64 * step_secs;
        ev.push((at, Action::Mark(i as i32)));
        for &n in t {
            ev.push((at, Action::On(n, 0.7)));
            ev.push((at + step_secs * 0.9, Action::Off(n)));
        }
    }
    ev.push((tg.len() as f64 * step_secs + 0.2, Action::End));
    ev
}

fn play_score_audio(audio: &Audio, s: &Score, bpm: f32) {
    if score_is_rhythm(s) {
        audio.play_events(rhythm_events(s, bpm, true, true));
    } else {
        audio.play_events(onsets_to_events(&s.onsets(), bpm, 0.7));
    }
}

/// Steps whose timing and touch can be scored: a written melody with at least three onsets.
fn timeable(p: &PlayStep) -> bool {
    !p.any_key && p.targets.len() >= 3 && p.score.as_ref().map(|s| !score_is_rhythm(s)).unwrap_or(false)
}

fn signed_secs(at: Instant, base: Instant) -> f64 {
    if at >= base {
        at.duration_since(base).as_secs_f64()
    } else {
        -base.duration_since(at).as_secs_f64()
    }
}

/// Score a finished play-through (see `perf`): only the onsets the learner played.
fn make_report(step: &PlayStep, st: &PlayState, run: Option<&TimedRun>, split: &[HandOnset]) -> Option<perf::Report> {
    let yours = |i: usize| split.get(i).map(|o| !o.yours.is_empty()).unwrap_or(true);
    if !timeable(step) || (0..step.targets.len()).filter(|&i| yours(i)).count() < 3 {
        return None;
    }
    let sc = step.score.as_ref()?;
    let onsets = sc.onsets();
    let (mode, base, bpm) = match run {
        Some(r) => (perf::Mode::InTime, r.t0 + std::time::Duration::from_secs_f64(r.count_in), r.bpm),
        None => (perf::Mode::Wait, st.rec.iter().flatten().map(|r| r.at).min()?, 80.0),
    };
    let notes: Vec<perf::Played> = onsets
        .iter()
        .enumerate()
        .filter(|(i, _)| yours(*i))
        .map(|(i, o)| {
            let r = st.rec.get(i).and_then(|x| x.as_ref());
            perf::Played { start: o.start, t: r.map(|r| signed_secs(r.at, base)), vel: r.and_then(|r| r.vel), wrongs: r.map(|r| r.wrongs).unwrap_or(0), hit: st.results.get(i).copied().flatten() == Some(true) }
        })
        .collect();
    let ctx = perf::Ctx { bpm, mode, bar_len: sc.time.map(|_| sc.bar_len()), pickup: sc.pickup, target: step.dynamic };
    Some(perf::evaluate(&ctx, &notes))
}

fn hand_name(h: HandChoice) -> &'static str {
    match h {
        HandChoice::Both => "BOTH HANDS",
        HandChoice::Right => "RIGHT HAND",
        HandChoice::Left => "LEFT HAND",
    }
}

fn play_button(ui: &mut Ui, playing: bool, label: &str) -> bool {
    let text = if playing { "■ STOP".to_string() } else { format!("▶ {}", label) };
    Pill::new(&text).small().show(ui).clicked()
}

// ------------------------------------------------------------------ runner

impl Runner {
    pub fn new(kind: RunKind, caption: String, unit_no: u32, lesson: Lesson) -> Runner {
        let n = lesson.steps.len();
        let mut r = Runner {
            kind,
            caption,
            lesson,
            unit_no,
            step: 0,
            results: vec![None; n],
            st: StepState::Info,
            finished: false,
            recorded: false,
            pending_autoplay: false,
            tempo: 80.0,
            in_time: false,
            run: None,
            sight: None,
            sight_req: None,
            tags: None,
            song_bpm: 80.0,
            tempo_pct: 100.0,
            wf: false,
            ab: None,
            ab_pending: None,
            click: false,
            listen: None,
            passes: 0,
            last_pass: None,
            hands: HandChoice::Both,
            mute_app: false,
            pending_lead: false,
            backing: false,
            fingers: true,
            hand_result: None,
        };
        r.begin_step();
        r
    }

    pub fn for_song(song: &crate::songs::Song) -> Runner {
        let mut st = play_score(song.title, "Play along: the next note is shown in red. Press LISTEN to hear it first.", song.score.clone());
        if let Step::Play(p) = &mut st {
            p.tempo = true;
            p.bpm = song.bpm;
        }
        let lesson = Lesson { id: format!("song:{}", song.id), title: song.title.to_string(), minutes: 5, steps: vec![st] };
        let mut r = Runner::new(RunKind::Song(song.id.to_string()), "SONGBOOK".to_string(), 0, lesson);
        r.tempo = song.bpm;
        r.song_bpm = song.bpm;
        r
    }

    pub fn for_review(lesson: Lesson, tags: Vec<Option<String>>) -> Runner {
        let cap = format!("REVIEW  ·  {} QUESTIONS", lesson.steps.len());
        let mut r = Runner::new(RunKind::Review, cap, 0, lesson);
        r.tags = Some(tags);
        r
    }

    pub fn for_sight(m: &crate::sightread::Melody, setting: u8, unlocked: u8) -> Runner {
        let title = format!("{} major, {}/{}", crate::music::major_key_name(m.key), m.time.0, m.time.1);
        let instr = "Scan the shape and check the key and time signature, then play. The next key lights up only if you get stuck.".to_string();
        let mut st = play_score(&title, &instr, m.score.clone()).hints(false);
        if let Step::Play(p) = &mut st {
            p.tempo = true;
            p.bpm = m.bpm;
        }
        let lesson = Lesson { id: format!("sight:{}", m.level), title: "Sight-reading".to_string(), minutes: 2, steps: vec![st] };
        let mut r = Runner::new(RunKind::Sight(setting), "SIGHT-READING".to_string(), 0, lesson);
        r.tempo = m.bpm;
        r.sight = Some(SightInfo { level: m.level, setting, unlocked, desc: m.describe() });
        r
    }

    fn cur(&self) -> &Step {
        &self.lesson.steps[self.step]
    }

    fn begin_step(&mut self) {
        self.pending_autoplay = false;
        self.run = None;
        self.st = match &self.lesson.steps[self.step] {
            Step::Info(_) => StepState::Info,
            Step::Quiz(q) => {
                self.pending_autoplay = q.autoplay && q.clip.is_some();
                StepState::Quiz(QuizState::default())
            }
            Step::Play(p) => {
                let n = p.score.as_ref().map(|s| s.onsets().len()).unwrap_or(0);
                if let Step::Play(p) = &self.lesson.steps[self.step] {
                    self.tempo = if p.tempo { self.tempo } else { p.bpm };
                }
                StepState::Play(PlayState { results: vec![None; n], rec: vec![None; n], ..Default::default() })
            }
            Step::Rhythm(_) => StepState::Rhythm(RhythmState::default()),
        };
        if matches!(self.st, StepState::Play(_)) {
            self.reset_play();
        }
    }

    fn play_step(&self) -> Option<&PlayStep> {
        match &self.lesson.steps[self.step] {
            Step::Play(p) => Some(p),
            _ => None,
        }
    }

    /// Does the current step have two hands that can be practised separately?
    pub fn two_handed(&self) -> bool {
        self.play_step().and_then(|p| p.score.as_ref()).map(|s| s.two_handed()).unwrap_or(false)
    }

    /// The hand the learner is playing in the current step.
    pub fn hand(&self) -> HandChoice {
        if self.two_handed() {
            self.hands
        } else {
            HandChoice::Both
        }
    }

    /// The current step's score divided between learner and app (empty without a score).
    fn split(&self) -> Vec<HandOnset> {
        self.play_step().and_then(|p| p.score.as_ref()).map(|s| split_hands(s, self.hand())).unwrap_or_default()
    }

    /// Choose which hand to practise; the step starts over.
    pub fn set_hands(&mut self, hands: HandChoice, audio: &Audio) {
        audio.stop();
        self.listen = None;
        self.run = None;
        self.hands = hands;
        self.reset_play();
    }

    fn sound_backing(&mut self, events: Vec<(f64, Action)>, audio: &Audio) {
        if events.is_empty() {
            return;
        }
        self.listen = None;
        self.backing = true;
        audio.back_up(events);
    }

    /// Play what the app has before the learner's first note.
    fn lead_in(&mut self, audio: &Audio) {
        if !std::mem::take(&mut self.pending_lead) || self.mute_app || self.run.is_some() || self.in_time {
            return;
        }
        let split = self.split();
        let sec = self.sec();
        let (first, end, base) = match sec {
            Some(s) => (s.first, s.end, s.start),
            None => (0, split.len(), 0.0),
        };
        let to = next_yours(&split, first, end.min(split.len()));
        let ev = backing_events(&split, first, to, base, 0.0, self.tempo);
        self.sound_backing(ev, audio);
    }

    pub fn goto(&mut self, step: usize) {
        self.step = step.min(self.lesson.steps.len() - 1);
        self.begin_step();
    }

    pub fn can_continue(&self) -> bool {
        match &self.st {
            StepState::Info => true,
            StepState::Quiz(q) => q.correct.is_some(),
            StepState::Play(p) => p.done,
            StepState::Rhythm(r) => r.passed,
        }
    }

    pub fn is_last(&self) -> bool {
        self.step + 1 >= self.lesson.steps.len()
    }

    pub fn next(&mut self, audio: &Audio) {
        audio.stop();
        if self.step + 1 < self.lesson.steps.len() {
            self.step += 1;
            self.begin_step();
        } else {
            self.finished = true;
        }
    }

    pub fn back(&mut self, audio: &Audio) {
        audio.stop();
        if self.step > 0 {
            self.step -= 1;
            self.begin_step();
        }
    }

    pub fn skip(&mut self, audio: &Audio) {
        if self.cur().is_interactive() && self.results[self.step].is_none() {
            self.results[self.step] = Some(false);
        }
        self.next(audio);
    }

    pub fn accuracy(&self) -> u32 {
        let tot = self.results.iter().flatten().count();
        if tot == 0 {
            return 100;
        }
        let ok = self.results.iter().flatten().filter(|&&b| b).count();
        (ok as f32 * 100.0 / tot as f32).round() as u32
    }

    pub fn correct_count(&self) -> u32 {
        self.results.iter().flatten().filter(|&&b| b).count() as u32
    }

    /// Select a quiz option via keyboard 1-4.
    pub fn press_option(&mut self, i: usize, audio: &Audio) {
        let Step::Quiz(q) = &self.lesson.steps[self.step] else { return };
        if i < q.options.len() {
            let ans = q.answer;
            self.choose(i, ans, audio);
        }
    }

    fn choose(&mut self, i: usize, ans: usize, _audio: &Audio) {
        if let StepState::Quiz(qs) = &mut self.st {
            if qs.correct.is_some() {
                return;
            }
            if i == ans {
                if self.results[self.step].is_none() {
                    self.results[self.step] = Some(qs.wrong.is_empty());
                }
                qs.correct = Some(i);
            } else if !qs.wrong.contains(&i) {
                qs.wrong.push(i);
            }
        }
    }

    // ---------------------------------------------------------- events

    pub fn on_events(&mut self, evts: &[NoteEvt], audio: &Audio) {
        for e in evts {
            if !e.down {
                continue;
            }
            match &self.st {
                StepState::Play(_) if !e.is_tap() => {
                    let listening = self.listen.is_some() && !self.backing && audio.seq_active();
                    let ev = self.play_note(e);
                    if !listening {
                        self.sound_backing(ev, audio);
                    }
                }
                StepState::Rhythm(_) => self.rhythm_tap(e.at, e.is_tap(), audio),
                _ => {}
            }
        }
    }

    /// Judge a key press; returns what the app should play along with it (wait mode, one hand).
    fn play_note(&mut self, e: &NoteEvt) -> Vec<(f64, Action)> {
        let midi = e.midi;
        let split = self.split();
        let hand = self.hand();
        let none = Vec::new();
        let mut backing = Vec::new();
        let flats = self.prefer_flats();
        let Step::Play(step) = &self.lesson.steps[self.step] else { return none };
        let StepState::Play(st) = &mut self.st else { return none };
        if st.done {
            return none;
        }
        if self.in_time && timeable(step) && self.run.is_none() {
            st.feedback = Some(("Press START for the count-in, or switch IN TIME off.".to_string(), false));
            return none;
        }
        let sec = if matches!(self.kind, RunKind::Song(_)) { step.score.as_ref().and_then(|sc| section_of(sc, self.ab)) } else { None };
        if let Some(s) = sec {
            if st.idx >= s.end {
                return none; // section finished, or this hand rests in it: wait
            }
        }
        if step.any_key {
            st.idx += 1;
            st.feedback = Some(("✓".to_string(), true));
            if st.idx >= step.targets.len() {
                st.done = true;
                self.results[self.step] = Some(true);
            }
            return none;
        }
        let Some(all) = step.targets.get(st.idx) else { return none };
        let target: Vec<u8> = match split.get(st.idx) {
            Some(o) if hand != HandChoice::Both => o.midis(),
            _ => all.clone(),
        };
        let pos = target.iter().position(|&t| t == midi || (step.any_octave && t % 12 == midi % 12));
        let now = Instant::now();
        match pos {
            Some(p) => {
                if st.cur.first.is_none() {
                    if hand != HandChoice::Both && !self.mute_app && self.run.is_none() {
                        backing = follow_events(&split, st.idx, sec, self.tempo);
                    }
                    st.cur.first = Some(e.at);
                    st.cur.midi = true;
                    st.cur.vels.clear();
                }
                if e.src == Source::Midi {
                    st.cur.vels.push(e.vel);
                } else {
                    st.cur.midi = false;
                }
                st.hits.retain(|(_, t)| now.duration_since(*t).as_secs_f32() < 2.5);
                st.hits.retain(|(q, _)| *q != p);
                st.hits.push((p, now));
                if st.hits.len() >= target.len() {
                    let first = st.wrongs_here == 0;
                    if let Some(r) = st.results.get_mut(st.idx) {
                        *r = Some(first);
                    }
                    if let Some(slot) = st.rec.get_mut(st.idx) {
                        let vel = if st.cur.midi && !st.cur.vels.is_empty() { Some(st.cur.vels.iter().sum::<f32>() / st.cur.vels.len() as f32) } else { None };
                        *slot = Some(OnsetRec { at: st.cur.first.unwrap_or(e.at), vel, wrongs: st.wrongs_here });
                    }
                    st.cur = ChordRec::default();
                    st.idx = next_yours(&split, st.idx + 1, sec.map(|s| s.end).unwrap_or(step.targets.len()));
                    st.hits.clear();
                    st.wrongs_here = 0;
                    st.feedback = Some(("✓".to_string(), true));
                    if let Some(s) = sec {
                        if st.idx >= s.end {
                            if self.run.is_none() {
                                let hits = st.results[s.first..s.end].iter().filter(|r| **r == Some(true)).count() as u32;
                                self.passes += 1;
                                let total = (s.first..s.end).filter(|&i| split.get(i).map(|o| !o.yours.is_empty()).unwrap_or(true)).count() as u32;
                                self.last_pass = Some((hits, total));
                                for i in s.first..s.end {
                                    st.results[i] = None;
                                    st.rec[i] = None;
                                }
                                st.idx = next_yours(&split, s.first, s.end);
                                st.total_wrongs = 0;
                                st.feedback = Some((format!("Loop {} done: {}/{} first try. Again!", self.passes, hits, total), true));
                            } else {
                                st.feedback = Some(("Section done. The next pass starts on the beat.".to_string(), true));
                            }
                        }
                    } else if st.idx >= step.targets.len() {
                        st.done = true;
                        self.results[self.step] = Some(st.total_wrongs == 0);
                        st.report = make_report(step, st, self.run.as_ref(), &split);
                    }
                } else {
                    st.feedback = Some(("✓ now the rest of the chord".to_string(), true));
                }
            }
            // doubling the app's hand is not a mistake
            None if hand != HandChoice::Both && app_note_near(&split, st.idx, sec, midi) => {}
            None => {
                st.wrongs_here += 1;
                st.total_wrongs += 1;
                let same_pc = target.iter().any(|&t| t % 12 == midi % 12);
                let msg = if same_pc && !step.any_octave {
                    "Right note, wrong octave. Try the glowing one.".to_string()
                } else {
                    format!("That was {}. Try again.", midi_pc_name(midi as i32, flats))
                };
                st.feedback = Some((msg, false));
                if st.wrongs_here >= 2 {
                    st.revealed = true;
                }
            }
        }
        backing
    }

    fn rhythm_tap(&mut self, at: Instant, is_space: bool, audio: &Audio) {
        let Step::Rhythm(step) = &self.lesson.steps[self.step] else { return };
        let StepState::Rhythm(rs) = &mut self.st else { return };
        if is_space {
            audio.tap();
        }
        if rs.phase != RPhase::Count && rs.phase != RPhase::Run {
            return;
        }
        let spb = 60.0 / step.bpm as f64;
        let cu = click_unit(&step.score) as f64;
        let count_in = clicks_per_bar(&step.score) as f64 * cu * spb;
        let rel = at.saturating_duration_since(rs.t0).as_secs_f64() - count_in;
        rs.last_tap = Some(at);
        rs.taps.push(rel);
    }

    fn finish_rhythm(&mut self) {
        let Step::Rhythm(step) = &self.lesson.steps[self.step] else { return };
        let StepState::Rhythm(rs) = &mut self.st else { return };
        let spb = 60.0 / step.bpm as f64;
        let tol = (0.150f64).max(0.2 * spb);
        let onsets = step.score.onsets();
        let exp: Vec<f64> = onsets.iter().map(|o| o.start as f64 * spb).collect();
        let mut taps: Vec<f64> = rs.taps.iter().cloned().filter(|&t| t > -tol).collect();
        taps.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let mut used = vec![false; taps.len()];
        let mut hits = 0;
        let mut res = vec![Some(false); exp.len()];
        for (i, e) in exp.iter().enumerate() {
            let mut best: Option<(usize, f64)> = None;
            for (j, t) in taps.iter().enumerate() {
                if used[j] {
                    continue;
                }
                let d = (t - e).abs();
                if d <= tol && best.map(|b| d < b.1).unwrap_or(true) {
                    best = Some((j, d));
                }
            }
            if let Some((j, _)) = best {
                used[j] = true;
                hits += 1;
                res[i] = Some(true);
            }
        }
        let extra = used.iter().filter(|u| !**u).count();
        let pct = if exp.is_empty() { 100 } else { (hits as f32 * 100.0 / exp.len() as f32).round() as u32 };
        rs.pct = pct;
        rs.extra = extra;
        rs.passed = pct >= 80 && extra <= 2;
        rs.note_results = res;
        rs.phase = RPhase::Done;
        if self.results[self.step].is_none() {
            self.results[self.step] = Some(rs.passed);
        }
    }

    /// Advance time-based state. Call every frame.
    pub fn tick(&mut self, audio: &Audio) {
        let mut finish = false;
        if let (Step::Rhythm(step), StepState::Rhythm(rs)) = (&self.lesson.steps[self.step], &mut self.st) {
            if rs.phase == RPhase::Count || rs.phase == RPhase::Run {
                let spb = 60.0 / step.bpm as f64;
                let cu = click_unit(&step.score) as f64;
                let count_in = clicks_per_bar(&step.score) as f64 * cu * spb;
                let el = rs.t0.elapsed().as_secs_f64();
                rs.phase = if el < count_in { RPhase::Count } else { RPhase::Run };
                let total = step.score.total_beats() as f64 * spb;
                if el > count_in + total + 0.45 {
                    finish = true;
                }
            }
        }
        if finish {
            self.finish_rhythm();
        }
        let split = self.split();
        let yours = |i: usize| split.get(i).map(|o| !o.yours.is_empty()).unwrap_or(true);
        // "in time" runs do not wait: a note not played by its beat (plus a grace) counts as missed
        if let (Step::Play(step), StepState::Play(st), Some(run)) = (&self.lesson.steps[self.step], &mut self.st, &mut self.run) {
            if !st.done {
                if let Some(sc) = &step.score {
                    let on = sc.onsets();
                    let spb = 60.0 / run.bpm as f64;
                    let el = run.t0.elapsed().as_secs_f64() - run.count_in;
                    let n = st.results.len().min(on.len());
                    let (first, end, base) = match run.sec {
                        Some(s) => (s.first, s.end.min(n), s.start),
                        None => (0, n, 0.0),
                    };
                    let mut rel = el;
                    if let Some(s) = run.sec {
                        let pass_secs = s.len as f64 * spb;
                        if el >= 0.0 {
                            let now_pass = (el / pass_secs).floor() as u32;
                            if now_pass > run.pass {
                                // the pass is over: whatever was not played counts as missed, then start afresh
                                for i in (st.idx..end).filter(|&i| yours(i)) {
                                    st.results[i] = Some(false);
                                }
                                let hits = st.results[first..end].iter().filter(|r| **r == Some(true)).count() as u32;
                                self.passes += 1;
                                let total = (first..end).filter(|&i| yours(i)).count() as u32;
                                self.last_pass = Some((hits, total));
                                for i in first..end {
                                    st.results[i] = None;
                                    st.rec[i] = None;
                                }
                                st.idx = next_yours(&split, first, end);
                                st.hits.clear();
                                st.cur = ChordRec::default();
                                st.wrongs_here = 0;
                                st.total_wrongs = 0;
                                st.feedback = Some((format!("Pass {}: {}/{} first try. Again!", self.passes, hits, total), true));
                                run.pass = now_pass;
                            }
                        }
                        rel = el - run.pass as f64 * pass_secs;
                    }
                    let mut missed = false;
                    while st.idx < end && rel > (on[st.idx].start - base) as f64 * spb + 0.6 * spb + 0.12 {
                        st.results[st.idx] = Some(false);
                        st.total_wrongs += 1;
                        st.idx = next_yours(&split, st.idx + 1, end);
                        st.hits.clear();
                        st.cur = ChordRec::default();
                        st.wrongs_here = 0;
                        missed = true;
                    }
                    if missed {
                        st.feedback = Some(("Missed one. Keep the beat and rejoin.".to_string(), false));
                    }
                    if run.sec.is_none() && st.idx >= n {
                        st.done = true;
                        self.results[self.step] = Some(st.total_wrongs == 0);
                        st.report = make_report(step, st, Some(&*run), &split);
                    }
                }
            }
        }
        let _ = audio;
        self.note_hand_result(&split);
    }

    /// Once a song is played through, pass its result on to be recorded. A one-hand song
    /// counts as played with both.
    fn note_hand_result(&mut self, split: &[HandOnset]) {
        let RunKind::Song(id) = &self.kind else { return };
        let hand = self.hand();
        let StepState::Play(st) = &mut self.st else { return };
        if !st.done || st.recorded {
            return;
        }
        st.recorded = true;
        let mine: Vec<usize> = (0..split.len()).filter(|&i| !split[i].yours.is_empty()).collect();
        let played = mine.iter().filter(|&&i| st.rec.get(i).map(|r| r.is_some()).unwrap_or(false)).count();
        // an in-time run that was mostly missed is not a completion
        if mine.is_empty() || played * 2 < mine.len() {
            return;
        }
        let first_try = mine.iter().filter(|&&i| st.results.get(i).copied().flatten() == Some(true)).count();
        let score = st.report.as_ref().map(|r| r.overall()).unwrap_or((first_try * 100 / mine.len()) as u32);
        self.hand_result = Some((id.clone(), hand, score));
    }

    // ---------------------------------------------------------- dock info

    /// Keys to tint on the dock keyboard and keys to mark with hint dots.
    pub fn dock_marks(&self, view_lo: u8, view_hi: u8) -> (Vec<(u8, String)>, Vec<u8>) {
        match (&self.lesson.steps[self.step], &self.st) {
            (Step::Info(i), _) => (i.keys.iter().map(|&k| (k, String::new())).collect(), vec![]),
            (Step::Quiz(q), _) => (q.keys.iter().map(|&k| (k, String::new())).collect(), vec![]),
            (Step::Play(p), StepState::Play(st)) => {
                if st.done || p.any_key || !(p.hints || st.revealed) || st.idx >= p.targets.len() {
                    return (vec![], vec![]);
                }
                let t = match self.split().get(st.idx) {
                    Some(o) if self.hand() != HandChoice::Both => o.midis(),
                    _ => p.targets[st.idx].clone(),
                };
                let mut v = Vec::new();
                for &n in &t {
                    if p.any_octave {
                        for m in view_lo..=view_hi {
                            if m % 12 == n % 12 {
                                v.push(m);
                            }
                        }
                    } else {
                        v.push(n);
                    }
                }
                (vec![], v)
            }
            _ => (vec![], vec![]),
        }
    }

    /// Finger numbers for the keys that `dock_marks` hints: (midi, finger).
    pub fn dock_fingers(&self) -> Vec<(u8, u8)> {
        let (Step::Play(p), StepState::Play(st)) = (&self.lesson.steps[self.step], &self.st) else { return vec![] };
        if !self.fingers || st.done || p.any_key || !(p.hints || st.revealed) || st.idx >= p.targets.len() {
            return vec![];
        }
        match self.split().get(st.idx) {
            Some(o) => o.yours.iter().filter(|n| n.finger > 0).map(|n| (n.midi, n.finger)).collect(),
            None => p.fingers.get(st.idx).cloned().unwrap_or_default(),
        }
    }

    pub fn dock_range(&self) -> (u8, u8) {
        let mut notes: Vec<u8> = Vec::new();
        match self.cur() {
            Step::Info(i) => {
                notes.extend(&i.keys);
                if let Some(s) = &i.score {
                    notes.extend(s.onsets().iter().flat_map(|o| o.midis()));
                }
            }
            Step::Quiz(q) => notes.extend(&q.keys),
            Step::Play(p) => {
                notes.extend(p.targets.iter().flatten());
            }
            Step::Rhythm(_) => {}
        }
        let lo = notes.iter().copied().min().unwrap_or(60);
        let hi = notes.iter().copied().max().unwrap_or(60);
        let dlo = if lo < 36 { 24 } else if lo < 48 { 36 } else { 48 };
        let dhi = if hi > 96 { 108 } else if hi > 84 { 96 } else { 84 };
        (dlo, dhi)
    }

    pub fn prefer_flats(&self) -> bool {
        self.cur().prefers_flats()
    }

    // ---------------------------------------------------------- UI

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
                ui.label(caption(&self.caption));
                ui.label(theme::title(&self.lesson.title, 20.0));
            });
        });
        ui.add_space(10.0);
        // segmented progress
        let n = self.lesson.steps.len();
        let w = ui.available_width() - 48.0;
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 6.0), Sense::hover());
        let gap = 4.0;
        let seg = ((w - gap * (n as f32 - 1.0)) / n as f32).max(4.0);
        for i in 0..n {
            let x = rect.left() + 24.0 + i as f32 * (seg + gap);
            let r = Rect::from_min_size(Pos2::new(x, rect.top() + 1.0), Vec2::new(seg, 4.0));
            let col = if i < self.step || self.finished { p.text } else if i == self.step { p.accent } else { p.line };
            ui.painter().rect_filled(r, CornerRadius::same(2), col);
        }
        ui.add_space(10.0);
        close
    }

    /// Footer actions: returns (back, continue, skip)
    pub fn footer(&self, ui: &mut Ui) -> (bool, bool, bool) {
        let (mut b, mut c, mut s) = (false, false, false);
        let p = pal();
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.add_space(24.0);
            if Pill::new("← BACK").enabled(self.step > 0).show(ui).clicked() {
                b = true;
            }
            let avail = ui.available_width();
            ui.add_space((avail - 220.0).max(0.0));
            if self.cur().is_interactive() && !self.can_continue() {
                let t = caption_col("SKIP", p.muted);
                let r = ui.add(egui::Label::new(t).sense(Sense::click()));
                if r.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if r.clicked() {
                    s = true;
                }
                ui.add_space(14.0);
            }
            let label = if matches!(self.kind, RunKind::Sight(_)) { "NEXT →" } else if self.is_last() { "FINISH →" } else { "CONTINUE →" };
            let ok = self.can_continue();
            let pill = if ok { Pill::new(label).kind(PillKind::Accent) } else { Pill::new(label) };
            if pill.enabled(ok).show(ui).clicked() {
                c = true;
            }
        });
        ui.add_space(10.0);
        (b, c, s)
    }

    pub fn body(&mut self, ui: &mut Ui, audio: &Audio, names: bool) {
        self.tick(audio);
        self.lead_in(audio);
        if self.pending_autoplay {
            self.pending_autoplay = false;
            if let Step::Quiz(q) = self.cur() {
                if let Some(c) = &q.clip {
                    audio.play_events(clip_events(c));
                }
            }
        }
        let avail = ui.available_width();
        let w = (avail - 48.0).min(if self.wf_active() { 980.0 } else { 760.0 });
        let pad = ((avail - w) / 2.0).max(0.0);
        let step = self.cur().clone();
        let sid = format!("{}-{}", self.lesson.id, self.step);
        egui::ScrollArea::vertical().id_salt(("runner", sid.clone())).auto_shrink([false, false]).show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.add_space(pad);
                ui.vertical(|ui| {
                    ui.set_width(w);
                    ui.add_space(8.0);
                    match &step {
                        Step::Info(s) => self.ui_info(ui, s, audio, &sid, names),
                        Step::Quiz(q) => self.ui_quiz(ui, q, audio, &sid),
                        Step::Play(p) => self.ui_play(ui, p, audio, &sid, names),
                        Step::Rhythm(r) => self.ui_rhythm(ui, r, audio, &sid),
                    }
                    ui.add_space(24.0);
                });
            });
        });
    }

    fn show_score(&self, ui: &mut Ui, score: &Score, audio: &Audio, sid: &str, labels: bool, hl: Option<usize>, results: &[Option<bool>]) {
        let hl = hl.or_else(|| audio.seq_index());
        theme::card(ui, |ui| {
            let opts = StaffOpts::new(sid).ls(if score.staves.len() > 1 { 10.0 } else { 11.0 }).highlight(hl).results(results).labels(labels).fingers(self.fingers);
            staff_view::show(ui, score, &opts);
        });
    }

    fn ui_info(&mut self, ui: &mut Ui, s: &InfoStep, audio: &Audio, sid: &str, names: bool) {
        ui.label(theme::title(&s.title, 26.0));
        ui.add_space(6.0);
        for para in &s.body {
            theme::rich_paragraph(ui, para, 16.0);
            ui.add_space(4.0);
        }
        if let Some(sc) = &s.score {
            ui.add_space(8.0);
            self.show_score(ui, sc, audio, sid, s.labels || names, None, &[]);
            ui.horizontal(|ui| {
                if play_button(ui, audio.seq_active(), "HEAR IT") {
                    if audio.seq_active() {
                        audio.stop();
                    } else {
                        play_score_audio(audio, sc, 84.0);
                    }
                }
            });
        }
        if let Some(c) = &s.clip {
            ui.add_space(6.0);
            if play_button(ui, audio.seq_active(), if s.score.is_some() { "HEAR THE SOUND" } else { "HEAR IT" }) {
                if audio.seq_active() {
                    audio.stop();
                } else {
                    audio.play_events(clip_events(c));
                }
            }
        }
        if !s.keys.is_empty() {
            ui.add_space(6.0);
            ui.label(caption("THE KEYS ARE MARKED ON THE KEYBOARD BELOW"));
        }
        if let Some(t) = &s.tip {
            ui.add_space(10.0);
            theme::callout(ui, "TIP", t);
        }
    }

    fn ui_quiz(&mut self, ui: &mut Ui, q: &QuizStep, audio: &Audio, sid: &str) {
        let p = pal();
        ui.label(caption("QUESTION"));
        ui.add_space(2.0);
        ui.label(theme::title(&q.prompt, 22.0));
        ui.add_space(8.0);
        if let Some(c) = &q.clip {
            if play_button(ui, audio.seq_active(), "PLAY") {
                if audio.seq_active() {
                    audio.stop();
                } else {
                    audio.play_events(clip_events(c));
                }
            }
            ui.add_space(4.0);
        }
        if let Some(sc) = &q.score {
            self.show_score(ui, sc, audio, sid, false, None, &[]);
            ui.add_space(6.0);
        }
        let (wrong, correct) = match &self.st {
            StepState::Quiz(s) => (s.wrong.clone(), s.correct),
            _ => (vec![], None),
        };
        let mut clicked = None;
        for (i, opt) in q.options.iter().enumerate() {
            let state = if correct == Some(i) {
                2
            } else if wrong.contains(&i) {
                1
            } else if correct.is_some() {
                3
            } else {
                0
            };
            let width = ui.available_width();
            let galley = ui.painter().layout(opt.clone(), FontId::new(16.0, FontFamily::Proportional), if state == 3 { p.muted } else { p.text }, width - 90.0);
            let h = (galley.size().y + 28.0).max(54.0);
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, h), Sense::click());
            let hov = resp.hovered() && correct.is_none();
            if hov {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let fill = match state {
                2 => p.raised,
                _ => p.surface,
            };
            let stroke = match state {
                1 => Stroke::new(1.6, p.accent),
                2 => Stroke::new(1.6, p.text),
                _ => Stroke::new(1.0, if hov { p.muted } else { p.line }),
            };
            ui.painter().rect_filled(rect, CornerRadius::same(14), fill);
            ui.painter().rect_stroke(rect, CornerRadius::same(14), stroke, StrokeKind::Inside);
            // number chip
            let c = Pos2::new(rect.left() + 28.0, rect.center().y);
            ui.painter().circle_stroke(c, 12.0, Stroke::new(1.0, if state == 1 { p.accent } else { p.line }));
            let chip = match state {
                2 => "✓".to_string(),
                1 => "×".to_string(),
                _ => (i + 1).to_string(),
            };
            ui.painter().text(c, Align2::CENTER_CENTER, chip, FontId::new(12.0, theme::label_family()), if state == 1 { p.accent } else if state == 2 { p.text } else { p.muted });
            ui.painter().galley(Pos2::new(rect.left() + 54.0, rect.center().y - galley.size().y / 2.0), galley, p.text);
            if resp.clicked() {
                clicked = Some(i);
            }
        }
        if let Some(i) = clicked {
            self.choose(i, q.answer, audio);
        }
        if correct.is_some() {
            ui.add_space(8.0);
            theme::callout(ui, "CORRECT", &q.explain);
        } else if !wrong.is_empty() {
            ui.add_space(6.0);
            ui.label(caption_col("NOT QUITE. TRY ANOTHER ANSWER", p.accent));
        } else {
            ui.add_space(6.0);
            ui.label(caption("PRESS 1 TO 4, OR CLICK AN ANSWER"));
        }
    }

    fn ui_play(&mut self, ui: &mut Ui, p: &PlayStep, audio: &Audio, sid: &str, _names: bool) {
        let pal = pal();
        let is_song = matches!(self.kind, RunKind::Song(_));
        let wf = is_song && self.wf;
        let compact = wf || matches!(&self.st, StepState::Play(s) if s.done && s.report.is_some());
        if let Some(si) = self.sight.clone() {
            self.sight_bar(ui, &si);
        }
        if !compact {
            ui.label(caption("PLAY"));
            ui.add_space(2.0);
            ui.label(theme::title(&p.title, 24.0));
            ui.add_space(4.0);
            theme::rich_paragraph(ui, &p.instruction, 16.0);
        }
        ui.add_space(8.0);
        let (idx, done, feedback, results, revealed, report) = match &self.st {
            StepState::Play(s) => (s.idx, s.done, s.feedback.clone(), s.results.clone(), s.revealed, s.report.clone()),
            _ => (0, false, None, vec![], false, None),
        };
        let running = self.run.is_some() && !done;
        if let Some(sc) = &p.score {
            let hl = if done { None } else { Some(idx) };
            // when audio is playing show the audio playhead instead
            let hl = audio.seq_index().or(hl);
            let sec = if is_song { section_of(sc, self.ab) } else { None };
            let span = sec.map(|s| (s.start, s.start + s.len));
            let ls = match (wf, sc.staves.len() > 1) {
                (true, true) => 7.5,
                (true, false) => 9.0,
                (false, true) => 10.0,
                (false, false) => 11.0,
            };
            let dim = self.hand().app_staff();
            let clicked = theme::card(ui, |ui| {
                let fb = if is_song { self.follow_beat(audio) } else { None };
                let opts = StaffOpts::new(sid).ls(ls).highlight(hl).results(&results).labels(p.labels).loop_span(span).pick(is_song).follow_beat(fb).fingers(self.fingers).dim_staff(dim);
                staff_view::show(ui, sc, &opts)
            })
            .inner;
            if let Some(beat) = clicked.map(|c| c.beat) {
                let bar = waterfall::bar_of_beat(&waterfall::bar_spans(sc), beat);
                self.pick_bar(bar, audio);
            }
            ui.add_space(6.0);
        }
        // progress dots, one per note the learner has to play
        let split = self.split();
        let mine: Vec<usize> = (0..p.targets.len()).filter(|&i| split.get(i).map(|o| !o.yours.is_empty()).unwrap_or(true)).collect();
        let n = mine.len();
        let dot_w = if n > 40 { 7.0 } else { 14.0 };
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 16.0), Sense::hover());
        let max_per = ((rect.width() / dot_w) as usize).max(1);
        let shown = n.min(max_per);
        for i in 0..shown {
            let c = Pos2::new(rect.left() + 6.0 + i as f32 * dot_w, rect.center().y);
            let k = mine[i];
            let st = if k < idx || done { theme::DotState::Done } else if k == idx { theme::DotState::Next } else { theme::DotState::Todo };
            theme::status_dot(ui.painter(), c, st, if dot_w < 10.0 { 2.5 } else { 4.0 });
        }
        ui.add_space(8.0);
        // feedback line
        let (msg, ok) = match (&feedback, done) {
            (_, true) => (if matches!(self.kind, RunKind::Sight(_)) { "All done. Press NEXT for a new melody.".to_string() } else { "All done. Press CONTINUE.".to_string() }, true),
            (Some((m, ok)), _) => (m.clone(), *ok),
            (None, _) if running => ("Play along with the click. It will not wait for you.".to_string(), true),
            (None, _) => (if p.any_key { "Press any key.".to_string() } else if p.hints || revealed { "Follow the glowing key.".to_string() } else { "Read it and play it.".to_string() }, true),
        };
        let resting = !done && idx >= p.targets.len().min(self.sec().map(|s| s.end).unwrap_or(usize::MAX)) && self.hand() != HandChoice::Both && self.sec().is_some() && self.run.is_none();
        let (msg, ok) = if resting { ("This hand rests in these bars. Pick other bars or clear the loop.".to_string(), false) } else { (msg, ok) };
        let col = if ok { pal.text } else { pal.accent };
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::new(10.0, 18.0), Sense::hover());
            ui.painter().circle_filled(r.center(), 3.5, if ok && done { pal.text } else if ok { pal.muted } else { pal.accent });
            ui.label(egui::RichText::new(msg).size(16.0).color(col));
        });
        if done {
            if let Some(rep) = &report {
                ui.add_space(8.0);
                let hand = self.two_handed().then(|| hand_name(self.hand()));
                crate::perf_ui::card(ui, rep, hand);
                ui.add_space(4.0);
            }
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let listening = audio.seq_active() && !self.backing;
            if play_button(ui, listening, "LISTEN") {
                self.backing = false;
                if listening {
                    audio.stop();
                } else if let (true, Some(sc)) = (is_song, &p.score) {
                    self.listen_song(sc, audio);
                } else if let Some(sc) = &p.score {
                    play_score_audio(audio, sc, self.tempo);
                } else {
                    audio.play_events(targets_events(&p.targets, 60.0 / self.tempo as f64));
                }
            }
            if Pill::new("↺ RESTART").small().show(ui).clicked() {
                audio.stop();
                self.run = None;
                self.reset_play();
            }
            if is_song {
                if Pill::new("WATERFALL").small().selected(self.wf).show(ui).clicked() {
                    self.wf = !self.wf;
                }
                if Pill::new("CLICK").small().selected(self.click).show(ui).on_hover_text("Add a metronome click to LISTEN").clicked() {
                    self.click = !self.click;
                }
            } else if p.tempo {
                ui.add_space(12.0);
                ui.label(caption("TEMPO"));
                ui.add(egui::Slider::new(&mut self.tempo, 40.0..=160.0).show_value(true).suffix(" bpm"));
            }
            let fingered = p.score.as_ref().map(|s| s.has_fingers()).unwrap_or(false) || p.fingers.iter().any(|f| !f.is_empty());
            if (is_song || fingered) && Pill::new("FINGERS").small().selected(self.fingers).show(ui).on_hover_text("Finger numbers: 1 is the thumb, 5 the little finger").clicked() {
                self.fingers = !self.fingers;
            }
        });
        if self.two_handed() {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(caption("HANDS"));
                for h in HandChoice::ALL {
                    if Pill::new(h.label()).small().selected(self.hands == h).show(ui).clicked() && self.hands != h {
                        self.set_hands(h, audio);
                    }
                }
                let app = match self.hands {
                    HandChoice::Both => None,
                    HandChoice::Right => Some("LEFT"),
                    HandChoice::Left => Some("RIGHT"),
                };
                if let Some(app) = app {
                    ui.add_space(12.0);
                    if Pill::new(&format!("MUTE {} HAND", app)).small().selected(self.mute_app).show(ui).clicked() {
                        audio.stop();
                        self.mute_app = !self.mute_app;
                        if self.run.is_some() {
                            self.run = None;
                            self.reset_play();
                        } else {
                            self.pending_lead = !self.mute_app && idx == mine.first().copied().unwrap_or(0);
                        }
                    }
                    ui.add_space(4.0);
                    ui.label(caption(&if self.mute_app { format!("THE {} HAND IS SILENT", app) } else { format!("TONIC PLAYS THE {} HAND WITH YOU", app) }));
                }
            });
        }
        if is_song {
            self.song_tools(ui, p, audio);
        }
        if timeable(p) {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if Pill::new("IN TIME").small().selected(self.in_time).show(ui).clicked() {
                    audio.stop();
                    self.in_time = !self.in_time;
                    self.run = None;
                    self.reset_play();
                }
                if self.in_time {
                    if self.run.is_some() && !done {
                        if Pill::new("■ STOP").small().show(ui).clicked() {
                            audio.stop();
                            self.run = None;
                            self.reset_play();
                        }
                    } else if Pill::new(if done { "▶ AGAIN" } else { "▶ START" }).small().kind(PillKind::Accent).show(ui).clicked() {
                        self.start_in_time(p, audio);
                    }
                }
                ui.add_space(4.0);
                ui.label(caption(if self.in_time { "COUNT-IN, THEN A CLICK. NO WAITING. TIMING IS SCORED" } else { "OPTIONAL: PLAY AGAINST A CLICK TO SCORE YOUR TIMING" }));
            });
        }
        if running {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));
        }
    }

    fn reset_play(&mut self) {
        let sec = self.sec();
        let split = self.split();
        self.pending_lead = self.hand() != HandChoice::Both;
        self.passes = 0;
        self.last_pass = None;
        if let StepState::Play(s) = &mut self.st {
            let n = s.results.len();
            *s = PlayState { results: vec![None; n], rec: vec![None; n], ..Default::default() };
            let (from, end) = sec.map(|s| (s.first, s.end)).unwrap_or((0, n));
            s.idx = next_yours(&split, from, end);
        }
    }

    /// The A-B section of the current song step, if one is set.
    pub fn sec(&self) -> Option<Sec> {
        if !matches!(self.kind, RunKind::Song(_)) {
            return None;
        }
        let Step::Play(p) = &self.lesson.steps[self.step] else { return None };
        section_of(p.score.as_ref()?, self.ab)
    }

    /// Choose loop bars: the first pick sets A (a one-bar loop), the second sets B.
    pub fn pick_bar(&mut self, bar: usize, audio: &Audio) {
        audio.stop();
        self.listen = None;
        self.run = None;
        match self.ab_pending.take() {
            None => {
                self.ab = Some((bar, bar));
                self.ab_pending = Some(bar);
            }
            Some(a) => self.ab = Some((a.min(bar), a.max(bar))),
        }
        self.reset_play();
    }

    pub fn clear_loop(&mut self, audio: &Audio) {
        audio.stop();
        self.listen = None;
        self.run = None;
        self.ab = None;
        self.ab_pending = None;
        self.reset_play();
    }

    /// Set the tempo as a percentage of the song's tempo.
    fn set_pct(&mut self, pct: f32, audio: &Audio) {
        self.tempo_pct = pct.clamp(40.0, 120.0);
        self.tempo = (self.song_bpm * self.tempo_pct / 100.0).round();
        audio.stop();
        self.listen = None;
        if self.run.is_some() {
            self.run = None;
            self.reset_play();
        }
    }

    fn listen_song(&mut self, sc: &Score, audio: &Audio) {
        let sec = section_of(sc, self.ab);
        self.backing = false;
        audio.play_events(song_events(sc, self.tempo, sec, self.click));
        self.listen = Some(ListenClock { t0: Instant::now(), beat0: sec.map(|s| s.start).unwrap_or(0.0), bpm: self.tempo, loop_len: sec.map(|s| s.len) });
    }

    /// TEMPO and A-B loop controls of the song player.
    fn song_tools(&mut self, ui: &mut Ui, p: &PlayStep, audio: &Audio) {
        ui.add_space(6.0);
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
        let Some(sc) = &p.score else { return };
        let spans = waterfall::bar_spans(sc);
        if spans.len() < 2 {
            return;
        }
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label(caption("LOOP BARS"));
            let mut pick = None;
            for i in 0..spans.len() {
                let inside = self.ab.map(|(a, b)| i >= a && i <= b).unwrap_or(false);
                if Pill::new(&(i + 1).to_string()).small().selected(inside).width(30.0).show(ui).clicked() {
                    pick = Some(i);
                }
            }
            if let Some(i) = pick {
                self.pick_bar(i, audio);
            }
            if self.ab.is_some() && Pill::new("CLEAR LOOP").small().show(ui).clicked() {
                self.clear_loop(audio);
            }
        });
        let hint = match (self.ab, self.ab_pending) {
            (None, _) => "A-B LOOP: CLICK A START BAR, THEN AN END BAR. YOU CAN ALSO CLICK THE STAFF OR THE WATERFALL".to_string(),
            (Some(_), Some(_)) => "NOW CLICK THE END BAR (OR LEAVE IT AS A ONE-BAR LOOP)".to_string(),
            (Some((a, b)), None) => {
                let last = match self.last_pass {
                    Some((h, t)) => format!("  ·  LAST PASS {}/{}", h, t),
                    None => String::new(),
                };
                format!("LOOPING BARS {}{}  ·  PASS {}{}", a + 1, if b > a { format!("-{}", b + 1) } else { String::new() }, self.passes + 1, last)
            }
        };
        ui.label(caption(&hint));
    }

    /// Continuous playback position in beats while a clock is running (listen / play-in-time), else None.
    fn follow_beat(&self, audio: &Audio) -> Option<f32> {
        if let Some(l) = self.listen.filter(|_| audio.seq_active()) {
            let mut b = l.beat0 + l.t0.elapsed().as_secs_f32() * l.bpm / 60.0;
            if let Some(len) = l.loop_len {
                b = l.beat0 + (b - l.beat0).rem_euclid(len);
            }
            return Some(b);
        }
        let StepState::Play(st) = &self.st else { return None };
        let run = self.run.as_ref().filter(|_| !st.done)?;
        let spb = 60.0 / run.bpm;
        let el = (run.t0.elapsed().as_secs_f64() - run.count_in) as f32;
        let base = run.sec.map(|s| s.start).unwrap_or(0.0);
        let rel = match run.sec {
            Some(s) if el >= 0.0 => el.rem_euclid(s.len * spb),
            _ => el,
        };
        Some(base + rel / spb)
    }

    /// Data for the waterfall above the keyboard, or None when it is off.
    pub fn wf_frame(&self, audio: &Audio, ctx: &egui::Context, lo: u8, hi: u8, height: f32) -> Option<WfData> {
        if !self.wf || !matches!(self.kind, RunKind::Song(_)) {
            return None;
        }
        let Step::Play(p) = self.cur() else { return None };
        let sc = p.score.as_ref()?;
        let StepState::Play(st) = &self.st else { return None };
        let onsets = sc.onsets();
        let sec = section_of(sc, self.ab);
        let total = sc.total_beats();
        let (pos, cur) = if let Some(l) = self.listen.filter(|_| audio.seq_active()) {
            let mut b = l.beat0 + l.t0.elapsed().as_secs_f32() * l.bpm / 60.0;
            if let Some(len) = l.loop_len {
                b = l.beat0 + (b - l.beat0).rem_euclid(len);
            }
            (b, audio.seq_index())
        } else if let (Some(run), false) = (&self.run, st.done) {
            let spb = 60.0 / run.bpm;
            let el = (run.t0.elapsed().as_secs_f64() - run.count_in) as f32;
            let base = run.sec.map(|s| s.start).unwrap_or(0.0);
            let rel = match run.sec {
                Some(s) if el >= 0.0 => el.rem_euclid(s.len * spb),
                _ => el,
            };
            (base + rel / spb, Some(st.idx))
        } else {
            let target = if st.done { total } else { onsets.get(st.idx).map(|o| o.start).unwrap_or(total) };
            let id = egui::Id::unique(("wfpos", &self.lesson.id));
            (ctx.animate_value_with_time(id, target, 0.2), if st.done { None } else { Some(st.idx) })
        };
        let _ = sec;
        let dim_hand = self.hand().app_staff().map(|s| s as u8);
        Some(WfData { notes: waterfall::notes_of(sc), spans: waterfall::bar_spans(sc), lo, hi, pos, cur, looped: self.ab, pending: self.ab_pending.is_some(), height, fingers: self.fingers, dim_hand })
    }

    /// Put a song into a practice state for snapshots: waterfall on, A-B loop set, `idx` notes in.
    pub fn snapshot_song(&mut self, ab: (usize, usize), idx: usize) {
        self.wf = true;
        self.ab = Some(ab);
        self.tempo_pct = 75.0;
        self.tempo = (self.song_bpm * 0.75).round();
        self.reset_play();
        self.passes = 1;
        self.last_pass = Some((7, 8));
        if let StepState::Play(st) = &mut self.st {
            for i in 0..idx.min(st.results.len()) {
                if i >= st.idx {
                    st.results[i] = Some(true);
                }
            }
            st.idx = idx;
            st.feedback = Some(("✓".to_string(), true));
        }
    }

    /// Snapshot helper: one hand, waterfall on, `notes` of the learner's notes already played.
    pub fn snapshot_hand(&mut self, hand: HandChoice, notes: usize) {
        self.wf = true;
        self.hands = hand;
        self.reset_play();
        self.pending_lead = false;
        let split = self.split();
        if let StepState::Play(st) = &mut self.st {
            for _ in 0..notes {
                if let Some(r) = st.results.get_mut(st.idx) {
                    *r = Some(true);
                }
                st.idx = next_yours(&split, st.idx + 1, split.len());
            }
            st.feedback = Some(("✓".to_string(), true));
        }
    }

    pub fn wf_active(&self) -> bool {
        self.wf && matches!(self.kind, RunKind::Song(_))
    }

    fn start_in_time(&mut self, p: &PlayStep, audio: &Audio) {
        let Some(sc) = &p.score else { return };
        let bpm = self.tempo;
        let spb = 60.0 / bpm as f64;
        let cu = click_unit(sc) as f64;
        let per = clicks_per_bar(sc);
        let count_in = per as f64 * cu * spb;
        let sec = if matches!(self.kind, RunKind::Song(_)) { section_of(sc, self.ab) } else { None };
        let mut ev: Vec<(f64, Action)> = (0..per).map(|i| (i as f64 * cu * spb, Action::Click(i == 0))).collect();
        match sec {
            Some(s) => {
                let len_secs = s.len as f64 * spb;
                let passes = ((600.0 / len_secs.max(0.5)) as u32).clamp(2, 40);
                let n = (s.len as f64 / cu).ceil() as u32;
                for pass in 0..passes {
                    for j in 0..n {
                        ev.push((count_in + pass as f64 * len_secs + j as f64 * cu * spb, Action::Click(j % per == 0)));
                    }
                }
                ev.push((count_in + passes as f64 * len_secs + 0.3, Action::End));
            }
            None => {
                let total = sc.total_beats() as f64;
                let n = (total / cu).ceil() as u32;
                for j in 0..n {
                    ev.push((count_in + j as f64 * cu * spb, Action::Click(j % per == 0)));
                }
                ev.push((count_in + total * spb + 0.3, Action::End));
            }
        }
        let split = self.split();
        if self.hand() != HandChoice::Both && !self.mute_app {
            let (from, to, base, passes, len) = match sec {
                Some(s) => (s.first, s.end, s.start, ((600.0 / (s.len as f64 * spb).max(0.5)) as u32).clamp(2, 40), s.len),
                None => (0, split.len(), 0.0, 1, 0.0),
            };
            for pass in 0..passes {
                let offset = (count_in / spb) as f32 + pass as f32 * len;
                ev.extend(backing_events(&split, from, to, base, offset, bpm));
            }
            // the sequence must outlast the app's last note
            ev.retain(|e| !matches!(e.1, Action::End));
        }
        self.backing = false;
        audio.play_events(ev);
        self.listen = None;
        self.reset_play();
        self.pending_lead = false;
        self.run = Some(TimedRun { t0: Instant::now(), count_in, bpm, sec, pass: 0 });
    }

    /// Level indicator and picker for sight-reading.
    fn sight_bar(&mut self, ui: &mut Ui, si: &SightInfo) {
        let p = pal();
        let max = crate::sightread::max_level();
        ui.horizontal(|ui| {
            ui.label(caption(&format!("LEVEL {} OF {}  ·  {}", si.level, max, crate::sightread::level(si.level).name)));
            ui.add_space(6.0);
            let (r, _) = ui.allocate_exact_size(Vec2::new(max as f32 * 14.0, 16.0), Sense::hover());
            for i in 0..max {
                let c = Pos2::new(r.left() + 6.0 + i as f32 * 14.0, r.center().y);
                if i + 1 == si.level {
                    ui.painter().circle_filled(c, 4.0, p.accent);
                } else if i + 1 < si.level {
                    ui.painter().circle_filled(c, 3.0, p.text);
                } else if i + 1 <= si.unlocked {
                    ui.painter().circle_stroke(c, 3.0, Stroke::new(1.0, p.muted));
                } else {
                    ui.painter().circle_stroke(c, 2.5, Stroke::new(1.0, p.line));
                }
            }
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if Pill::new("LEVEL −").small().enabled(si.level > 1).show(ui).clicked() {
                self.sight_req = Some(si.level - 1);
            }
            if Pill::new("LEVEL +").small().enabled(si.level < max).show(ui).clicked() {
                self.sight_req = Some(si.level + 1);
            }
            if Pill::new("AUTO").small().selected(si.setting == 0).show(ui).clicked() && si.setting != 0 {
                self.sight_req = Some(0);
            }
            ui.add_space(4.0);
            ui.label(caption(&si.desc));
        });
        ui.add_space(12.0);
    }

    fn ui_rhythm(&mut self, ui: &mut Ui, r: &RhythmStep, audio: &Audio, sid: &str) {
        let p = pal();
        ui.label(caption("RHYTHM"));
        ui.add_space(2.0);
        ui.label(theme::title(&r.title, 24.0));
        ui.add_space(4.0);
        theme::rich_paragraph(ui, &r.instruction, 16.0);
        ui.add_space(8.0);
        let (phase, el, pct, extra, passed, note_results, last_tap) = match &self.st {
            StepState::Rhythm(s) => (s.phase, s.t0.elapsed().as_secs_f64(), s.pct, s.extra, s.passed, s.note_results.clone(), s.last_tap),
            _ => return,
        };
        let spb = 60.0 / r.bpm as f64;
        let cu = click_unit(&r.score) as f64;
        let count_in = clicks_per_bar(&r.score) as f64 * cu * spb;
        let onsets = r.score.onsets();
        // current note highlight
        let hl = match phase {
            RPhase::Run => {
                let t = (el - count_in) as f32 / spb as f32;
                onsets.iter().rposition(|o| o.start <= t + 0.08)
            }
            RPhase::Idle | RPhase::Done => audio.seq_index(),
            _ => None,
        };
        theme::card(ui, |ui| {
            let opts = StaffOpts::new(sid).ls(12.0).highlight(hl).results(&note_results);
            staff_view::show(ui, &r.score, &opts);
        });
        ui.add_space(10.0);
        let running = phase == RPhase::Count || phase == RPhase::Run;
        ui.horizontal(|ui| {
            if !running && play_button(ui, audio.seq_active(), "LISTEN") {
                if audio.seq_active() {
                    audio.stop();
                } else {
                    audio.play_events(rhythm_events(&r.score, r.bpm, true, true));
                }
            }
            if running {
                if Pill::new("■ STOP").show(ui).clicked() {
                    audio.stop();
                    if let StepState::Rhythm(s) = &mut self.st {
                        s.phase = RPhase::Idle;
                        s.taps.clear();
                    }
                }
            } else {
                let label = if phase == RPhase::Done { "TRY AGAIN" } else { "START" };
                if Pill::new(label).kind(PillKind::Accent).show(ui).clicked() {
                    audio.stop();
                    let mut ev = rhythm_events(&r.score, r.bpm, false, true);
                    // shift by the count-in bar and add count-in clicks
                    let per = clicks_per_bar(&r.score);
                    let mut all: Vec<(f64, Action)> = (0..per).map(|i| (i as f64 * cu * spb, Action::Click(i == 0))).collect();
                    for e in ev.drain(..) {
                        if matches!(e.1, Action::Mark(_)) {
                            continue;
                        }
                        all.push((e.0 + count_in, e.1));
                    }
                    audio.play_events(all);
                    if let StepState::Rhythm(s) = &mut self.st {
                        *s = RhythmState { phase: RPhase::Count, t0: Instant::now(), ..Default::default() };
                    }
                }
            }
            ui.add_space(8.0);
            ui.label(caption(&format!("{} BPM  ·  {}/{}", r.bpm as i32, r.score.time.map(|t| t.0).unwrap_or(4), r.score.time.map(|t| t.1).unwrap_or(4))));
        });
        ui.add_space(12.0);
        // tap pad / count display
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width().min(520.0), 130.0), Sense::click());
        let flash = last_tap.map(|t| t.elapsed().as_secs_f32() < 0.12).unwrap_or(false);
        let fill = if flash { p.accent } else { p.surface };
        ui.painter().rect_filled(rect, CornerRadius::same(20), fill);
        ui.painter().rect_stroke(rect, CornerRadius::same(20), Stroke::new(1.0, if resp.hovered() { p.muted } else { p.line }), StrokeKind::Inside);
        match phase {
            RPhase::Count => {
                let n = ((el / (cu * spb)).floor() as u32 + 1).min(clicks_per_bar(&r.score));
                let cell = 9.0;
                let txt = n.to_string();
                let pos = Pos2::new(rect.center().x - theme::dot_width(&txt, cell) / 2.0, rect.center().y - theme::dot_height(cell) / 2.0);
                theme::dot_text(ui.painter(), pos, &txt, cell, p.accent, None);
            }
            RPhase::Done => {
                let txt = format!("{}%", pct);
                let cell = 7.0;
                let pos = Pos2::new(rect.center().x - theme::dot_width(&txt, cell) / 2.0, rect.top() + 20.0);
                theme::dot_text(ui.painter(), pos, &txt, cell, if passed { p.text } else { p.accent }, None);
                let m = if passed { format!("NICE TIMING. {} EXTRA TAP{}", extra, if extra == 1 { "" } else { "S" }) } else if pct < 80 { "TRY AGAIN. AIM FOR 80% OR MORE".to_string() } else { format!("TOO MANY EXTRA TAPS ({}). KEEP IT TIGHT", extra) };
                theme::paint_label(ui.painter(), Pos2::new(rect.center().x, rect.bottom() - 26.0), Align2::CENTER_CENTER, &m, 11.0, p.muted);
            }
            _ => {
                let txt = "TAP";
                let cell = 6.0;
                let pos = Pos2::new(rect.center().x - theme::dot_width(txt, cell) / 2.0, rect.center().y - theme::dot_height(cell) / 2.0 - 8.0);
                theme::dot_text(ui.painter(), pos, txt, cell, if flash { Color32::WHITE } else { p.text }, None);
                theme::paint_label(ui.painter(), Pos2::new(rect.center().x, rect.bottom() - 20.0), Align2::CENTER_CENTER, "SPACE, ANY PIANO KEY, OR CLICK HERE", 10.0, if flash { Color32::WHITE } else { p.muted });
            }
        }
        if resp.is_pointer_button_down_on() && resp.drag_started() || resp.clicked() {
            self.rhythm_tap(Instant::now(), true, audio);
        }
        if running || flash {
            ui.ctx().request_repaint();
        }
    }

    // ---------------------------------------------------------- completion

    pub fn done_screen(&self, ui: &mut Ui, best: Option<u32>) -> Exit {
        if matches!(self.kind, RunKind::Sight(_)) {
            // endless: straight on to the next melody
            return Exit::Again;
        }
        let p = pal();
        let mut exit = Exit::None;
        let avail = ui.available_width();
        ui.vertical_centered(|ui| {
            ui.add_space(60.0);
            let cell = theme::fit_cell("DONE", 14.0, avail - 80.0);
            let (rect, _) = ui.allocate_exact_size(Vec2::new(theme::dot_width("DONE", cell), theme::dot_height(cell)), Sense::hover());
            theme::dot_text(ui.painter(), rect.min, "DONE", cell, p.text, Some(p.line));
            ui.add_space(28.0);
            if self.two_handed() {
                ui.label(caption_col(hand_name(self.hand()), p.accent));
                ui.add_space(10.0);
            }
            ui.label(caption("FIRST-TRY ACCURACY"));
            let acc = format!("{}%", self.accuracy());
            let cell2 = 8.0;
            let (r2, _) = ui.allocate_exact_size(Vec2::new(theme::dot_width(&acc, cell2), theme::dot_height(cell2)), Sense::hover());
            theme::dot_text(ui.painter(), r2.min, &acc, cell2, p.accent, None);
            if matches!(self.kind, RunKind::Drill(_) | RunKind::Review) {
                ui.add_space(8.0);
                ui.label(caption(&format!("SCORE {}/{}   ·   BEST {}", self.correct_count(), self.lesson.steps.len(), best.unwrap_or(0).max(self.correct_count()))));
            }
            ui.add_space(30.0);
            ui.horizontal(|ui| {
                let (a, b) = match self.kind {
                    RunKind::Lesson => ("NEXT LESSON →", "BACK TO COURSE"),
                    RunKind::Drill(_) | RunKind::Review | RunKind::Sight(_) => ("AGAIN", "BACK TO PRACTICE"),
                    RunKind::Song(_) => ("PLAY AGAIN", "BACK TO SONGBOOK"),
                };
                let total = 210.0 + 190.0 + 12.0;
                ui.add_space(((avail - total) / 2.0).max(0.0));
                if Pill::new(a).kind(PillKind::Accent).show(ui).clicked() {
                    exit = if self.kind == RunKind::Lesson { Exit::Next } else { Exit::Again };
                }
                if Pill::new(b).show(ui).clicked() {
                    exit = Exit::Close;
                }
            });
        });
        exit
    }
}

#[allow(dead_code)]
fn unused(_: bool) -> bool {
    is_black(60) && !midi_name(60, false).is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::NoteEvt;

    fn press(midi: u8) -> NoteEvt {
        NoteEvt { midi, down: true, vel: 0.6, at: Instant::now(), src: Source::Midi }
    }

    fn runner(score: Score) -> Runner {
        let st = play_score("t", "t", score);
        Runner::new(RunKind::Song("t".into()), String::new(), 0, Lesson { id: "t".into(), title: "t".into(), minutes: 1, steps: vec![st] })
    }

    fn idx(r: &Runner) -> usize {
        match &r.st {
            StepState::Play(s) => s.idx,
            _ => panic!(),
        }
    }

    fn set(r: &mut Runner, h: HandChoice) {
        r.hands = h;
        r.reset_play();
    }

    fn ons(ev: &[(f64, Action)]) -> Vec<(f64, u8)> {
        ev.iter().filter_map(|(t, a)| if let Action::On(m, _) = a { Some((*t, *m)) } else { None }).collect()
    }

    /// Right hand rests in bar 2, left hand enters after a beat.
    fn piece() -> Score {
        Score::new(Clef::Treble, "C4q D4q E4q F4q | rw | G4w").staff(Clef::Bass, "rq C3q D3h | E3q F3q G3h | C3w")
    }

    #[test]
    fn one_hand_waits_only_for_its_notes_and_is_accompanied() {
        let mut r = runner(piece());
        set(&mut r, HandChoice::Right);
        assert_eq!(idx(&r), 0);
        assert!(r.play_note(&press(60)).is_empty(), "nothing for the app on beat 1");
        assert_eq!(ons(&r.play_note(&press(62))), [(0.0, 48)]);
        r.tempo = 60.0;
        assert_eq!(ons(&r.play_note(&press(64))), [(0.0, 50)]);
        // the last note before the rest: the app plays through the right hand's silent bar, no further
        let fill = r.play_note(&press(65));
        assert_eq!(ons(&fill), [(1.0, 52), (2.0, 53), (3.0, 55)]);
        assert_eq!(r.split()[idx(&r)].midis(), vec![67], "skipped the rest");
        assert_eq!(ons(&r.play_note(&press(67))), [(0.0, 48)]);
        let StepState::Play(st) = &r.st else { panic!() };
        assert!(st.done);
        assert_eq!(st.total_wrongs, 0);
        assert_eq!(st.report.as_ref().unwrap().notes, 100);
        r.tick_result();
        assert_eq!(r.hand_result, Some(("t".into(), HandChoice::Right, r.hand_result.as_ref().unwrap().2)));
    }

    impl Runner {
        fn tick_result(&mut self) {
            let split = self.split();
            self.note_hand_result(&split);
        }
    }

    #[test]
    fn the_apps_notes_are_not_mistakes_and_not_scored() {
        let mut r = runner(piece());
        set(&mut r, HandChoice::Right);
        r.play_note(&press(60));
        r.play_note(&press(48)); // the app's C3, due with the next note
        r.play_note(&press(62));
        r.play_note(&press(48));
        r.play_note(&press(30)); // a real mistake
        let StepState::Play(st) = &r.st else { panic!() };
        assert_eq!((st.idx, st.total_wrongs), (2, 1));
        // left hand: starts after its own rest, and only its notes move it on
        set(&mut r, HandChoice::Left);
        assert_eq!(r.split()[idx(&r)].midis(), vec![48]);
        for m in [48, 50, 52, 53, 55, 48] {
            r.play_note(&press(m));
        }
        let StepState::Play(st) = &r.st else { panic!() };
        assert!(st.done && st.total_wrongs == 0);
        assert!(st.results.iter().enumerate().all(|(i, x)| x.is_none() != !r.split()[i].yours.is_empty()));
    }

    #[test]
    fn intro_before_the_first_note_is_the_apps_to_play() {
        let split = split_hands(&piece(), HandChoice::Left);
        assert_eq!(ons(&backing_events(&split, 0, next_yours(&split, 0, split.len()), 0.0, 0.0, 60.0)), [(0.0, 60)]);
    }

    #[test]
    fn loops_with_one_hand_wrap_and_rests_do_not_stall() {
        let mut r = runner(piece());
        r.hands = HandChoice::Right;
        r.ab = Some((0, 1));
        r.reset_play();
        for m in [60, 62, 64] {
            r.play_note(&press(m));
        }
        // end of the loop: the rest of the section, then on to the next pass
        let ev = r.play_note(&press(65));
        assert_eq!(ons(&ev).iter().map(|x| x.1).collect::<Vec<_>>(), [52, 53, 55]);
        assert_eq!((idx(&r), r.passes, r.last_pass), (0, 1, Some((4, 4))));
        // a loop made of this hand's rest bar asks for nothing and does not crash
        r.ab = Some((1, 1));
        r.reset_play();
        assert_eq!(idx(&r), r.sec().unwrap().end);
        assert!(r.play_note(&press(60)).is_empty());
        r.hands = HandChoice::Left;
        r.reset_play();
        assert_eq!(r.split()[idx(&r)].midis(), vec![52]);
    }

    #[test]
    fn both_hands_and_single_staff_are_unchanged() {
        let mut r = runner(piece());
        assert!(r.play_note(&press(60)).is_empty());
        assert_eq!(idx(&r), 1);
        r.play_note(&press(62));
        assert_eq!(idx(&r), 1, "still waits for the chord");
        let mut one = runner(Score::new(Clef::Treble, "C4^1q D4^2q"));
        set(&mut one, HandChoice::Left);
        assert_eq!(one.hand(), HandChoice::Both);
        assert_eq!(one.dock_fingers(), vec![(60, 1)]);
        one.fingers = false;
        assert!(one.dock_fingers().is_empty());
    }
}
