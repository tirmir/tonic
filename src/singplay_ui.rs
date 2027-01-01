//! The SING & PLAY screens: the path, each kind of step, the key finder, what can I play now and
//! the end of a stage. Songs themselves open in the sing-along player (`sing.rs`). Chords are
//! always shown as names and keys, never as written music.

use crate::app::{Act, App, Screen};
use crate::audio::{Action, Audio};
use crate::changes::{voicings, Matcher, Voicing};
use crate::input::{NoteEvt, Source};
use crate::keyboard_view::{self, KbOpts};
use crate::mic::Mic;
use crate::music::{midi_name, midi_pc_name};
use crate::pitch;
use crate::progress::Progress;
use crate::screens::{page, page_head};
use crate::singplay::{self, At, DrillDef, Judge, Kind, Score, STAGES};
use crate::theme::{self, caption, caption_col, pal, DotState, Pill, PillKind};
use eframe::egui::{self, Align2, CornerRadius, Margin, Pos2, Sense, Stroke, Ui, Vec2};
use std::time::{Duration, Instant};

const COUNT_IN: f64 = 4.0;
/// Seconds a held chord must last, and how often.
const HOLD_SECS: f64 = 4.0;
const HOLDS: u32 = 2;

#[derive(Default)]
enum View {
    #[default]
    Path,
    Step(At, Box<Run>),
    Songs,
    StageDone(usize),
}

/// The live state of one step.
enum Run {
    Find {
        found: Vec<u8>,
        note: Option<String>,
    },
    Cards {
        set: Vec<Voicing>,
        played: Vec<bool>,
        keys: Matcher,
        bass: bool,
    },
    Hold(Hold),
    Drill(Box<DrillRun>),
    Range(Range),
    /// A text card, or the pedal exercise.
    Plain,
}

struct Hold {
    chord: Voicing,
    keys: Matcher,
    /// Keys clicked lately: a mouse cannot hold three at once.
    clicks: Vec<(u8, f64)>,
    origin: Instant,
    since: Option<Instant>,
    mouse: bool,
    holds: u32,
    note: Option<String>,
}

struct DrillRun {
    def: DrillDef,
    set: Vec<Voicing>,
    bpm: u32,
    run: Option<(Judge, Instant)>,
    result: Option<Score>,
    said: Option<bool>,
}

#[derive(Default)]
struct Range {
    low: Option<u8>,
    high: Option<u8>,
    /// The note last played or sung.
    heard: Option<u8>,
    mic: Option<Mic>,
    mic_err: Option<String>,
}

#[derive(Default)]
pub struct SingPlayState {
    view: View,
    /// The stage whose steps are listed (besides the next one).
    open: Option<usize>,
    /// A pedal exercise or a chord drill was opened from here: come back afterwards.
    pub return_here: bool,
}

fn shapes(chords: &[&str]) -> Vec<Voicing> {
    let mut v = voicings(&chords.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    // From C to A minor only the little finger moves, so the other two keep their places.
    if v.len() > 1 && v[0].midis == [60, 64, 67] {
        for x in v.iter_mut().skip(1).filter(|x| x.midis == [60, 64, 69]) {
            x.fingers = vec![1, 3, 5];
        }
    }
    v
}

fn bass_of(v: &Voicing) -> u8 {
    crate::sing::bass_key(v.chord.root)
}

impl SingPlayState {
    pub fn home(&mut self) {
        self.view = View::Path;
        self.return_here = false;
    }

    pub fn show_stage_done(&mut self, stage: usize) {
        self.view = View::StageDone(stage);
    }

    /// Open a step that lives on this screen. `false`: it is played in the sing-along player.
    pub fn open_step(&mut self, at: At, progress: &Progress) -> bool {
        let ease = progress.singplay.ease(at);
        let run = match singplay::get(at).kind {
            Kind::Song(_) | Kind::Fit(_) => return false,
            Kind::Find => Run::Find { found: vec![], note: None },
            Kind::Cards(c) => Run::Cards { set: shapes(c), played: vec![false; c.len()], keys: Matcher::forgiving(2.5), bass: false },
            Kind::Bass(c) => Run::Cards { set: shapes(c), played: vec![false; c.len()], keys: Matcher::default(), bass: true },
            Kind::Hold(c) => {
                let Some(chord) = shapes(&[c]).pop() else { return true };
                Run::Hold(Hold { chord, keys: Matcher::default(), clicks: vec![], origin: Instant::now(), since: None, mouse: false, holds: 0, note: None })
            }
            Kind::Drill(def) => {
                let bpm = if singplay::is_finish(at) { def.bpm } else { def.bpm - def.bpm * ease / 100 };
                Run::Drill(Box::new(DrillRun { def, set: shapes(def.chords), bpm, run: None, result: None, said: None }))
            }
            Kind::Range => Run::Range(Range { low: progress.singplay.low, high: progress.singplay.high, ..Default::default() }),
            Kind::Read | Kind::Pedal(_) => Run::Plain,
        };
        self.view = View::Step(at, Box::new(run));
        true
    }

    /// Whether something is going on that should count as practice time.
    pub fn running(&self) -> bool {
        matches!(&self.view, View::Step(_, r) if matches!(&**r, Run::Drill(d) if d.run.is_some()))
    }

    /// Keys from the keyboard, mouse or MIDI. Returns true when progress changed.
    pub fn on_events(&mut self, events: &[NoteEvt], progress: &mut Progress) -> bool {
        let View::Step(at, run) = &mut self.view else { return false };
        let at = *at;
        let mut done = false;
        for e in events.iter().filter(|e| !e.is_tap()) {
            match &mut **run {
                Run::Find { found, note } if e.down => {
                    if e.midi % 12 == 0 {
                        if !found.contains(&e.midi) {
                            found.push(e.midi);
                        }
                        *note = Some(if found.len() >= 2 { "✓ C again. You can find it anywhere now.".into() } else { "✓ That is C. Now find another one, higher or lower.".into() });
                        done |= found.len() >= 2;
                    } else {
                        *note = Some(format!("That was {}. C is just left of a group of two black keys.", midi_pc_name(e.midi as i32, false)));
                    }
                }
                Run::Cards { set, played, keys, bass } => {
                    if !e.down {
                        keys.release(e.midi);
                        continue;
                    }
                    let t = e.at.elapsed().as_secs_f64();
                    let now = -t;
                    let mut hit = false;
                    for (i, v) in set.iter().enumerate() {
                        if *bass {
                            if e.midi % 12 == v.chord.root {
                                played[i] = true;
                            }
                        } else if !played[i] && !hit {
                            keys.press(now, e.midi, &v.chord);
                            if keys.matches(now, &v.chord) {
                                played[i] = true;
                                hit = true;
                            }
                        }
                    }
                    if hit {
                        keys.next();
                    }
                    done |= played.iter().all(|&p| p);
                }
                Run::Hold(h) => {
                    let t = h.origin.elapsed().as_secs_f64();
                    if !e.down {
                        h.keys.release(e.midi);
                        continue;
                    }
                    h.keys.press(t, e.midi, &h.chord.chord);
                    let mouse = e.src == Source::Mouse;
                    let made = if mouse {
                        h.clicks.retain(|c| t - c.1 < HOLD_SECS && c.0 != e.midi);
                        h.clicks.push((e.midi, t));
                        h.chord.chord.pcs.iter().all(|&pc| h.clicks.iter().any(|c| c.0 % 12 == pc))
                    } else {
                        h.keys.matches(t, &h.chord.chord)
                    };
                    if made && h.since.is_none() && h.holds < HOLDS {
                        h.since = Some(Instant::now());
                        h.mouse = mouse;
                        h.note = None;
                    }
                }
                Run::Drill(d) => {
                    if let Some((judge, t0)) = &mut d.run {
                        if !e.down {
                            judge.run.release(e.midi);
                            continue;
                        }
                        let t = if e.at >= *t0 { e.at.duration_since(*t0).as_secs_f64() } else { 0.0 };
                        judge.press(t, t * d.bpm as f64 / 60.0 - COUNT_IN, e.midi);
                    }
                }
                Run::Range(r) if e.down => r.heard = Some(e.midi),
                _ => {}
            }
        }
        if done && !progress.singplay.step_done(at) {
            progress.singplay.finish_step(at);
            progress.mark_today();
            return true;
        }
        false
    }

    /// Timers and the microphone. Returns true when progress changed.
    fn tick(&mut self, ctx: &egui::Context, progress: &mut Progress) -> bool {
        let View::Step(at, run) = &mut self.view else { return false };
        let at = *at;
        match &mut **run {
            Run::Hold(h) => {
                let Some(since) = h.since else { return false };
                ctx.request_repaint_after(Duration::from_millis(30));
                if !h.mouse && !h.keys.matches(h.origin.elapsed().as_secs_f64(), &h.chord.chord) {
                    h.since = None;
                    h.note = Some("You let go early. Press all the keys and keep them down.".into());
                } else if since.elapsed().as_secs_f64() >= HOLD_SECS {
                    h.since = None;
                    h.holds += 1;
                    h.clicks.clear();
                    h.note = Some(if h.holds >= HOLDS { "✓ Held. That is your first chord.".into() } else { "✓ Four beats. Let go, then once more.".into() });
                    if h.holds >= HOLDS {
                        progress.singplay.finish_step(at);
                        progress.mark_today();
                        return true;
                    }
                }
            }
            Run::Drill(d) => {
                let Some((judge, t0)) = &mut d.run else { return false };
                ctx.request_repaint_after(Duration::from_millis(30));
                let beat = t0.elapsed().as_secs_f64() * d.bpm as f64 / 60.0 - COUNT_IN;
                judge.run.advance(beat);
                if beat >= judge.run.end() {
                    let score = judge.score();
                    d.run = None;
                    d.result = Some(score);
                    // a practice round counts once played; the test has to be passed, at its speed
                    let test = singplay::is_finish(at);
                    let tried = judge_any(&score);
                    if if test { score.passed() && d.bpm >= d.def.bpm } else { tried } {
                        progress.singplay.finish_step(at);
                    }
                    if tried {
                        progress.mark_today();
                        return true;
                    }
                }
            }
            Run::Range(r) => {
                if let Some(m) = &r.mic {
                    ctx.request_repaint_after(Duration::from_millis(50));
                    if let Some(p) = m.problem() {
                        r.mic_err = Some(p);
                        r.mic = None;
                    } else if let Some(p) = m.pitch() {
                        r.heard = Some(pitch::nearest_note(p.hz).0.clamp(0, 127) as u8);
                    }
                }
            }
            _ => {}
        }
        false
    }

    /// Snapshots: put a step into a state worth looking at.
    pub fn demo(&mut self, scene: &str, progress: &mut Progress, audio: &Audio) {
        self.home();
        let sp = &mut progress.singplay;
        for s in 0..2 {
            sp.finish_step((s, STAGES[s].steps.len() - 1));
        }
        sp.finish_step((2, 0));
        match scene {
            "sp_path" => {}
            "sp_path_low" => {}
            "sp_path_plan" => sp.daily_plan = true,
            "sp_songs" => self.view = View::Songs,
            "sp_stage_done" => self.view = View::StageDone(1),
            "sp_find" => {
                self.open_step((0, 0), progress);
                if let View::Step(_, r) = &mut self.view {
                    if let Run::Find { found, note } = &mut **r {
                        found.push(60);
                        *note = Some("✓ That is C. Now find another one, higher or lower.".into());
                    }
                }
            }
            "sp_cards" => {
                self.open_step((2, 0), progress);
                if let View::Step(_, r) = &mut self.view {
                    if let Run::Cards { played, .. } = &mut **r {
                        played[0] = true;
                        played[1] = true;
                    }
                }
            }
            "sp_bass" => {
                self.open_step((3, 0), progress);
            }
            "sp_hold" => {
                self.open_step((0, 2), progress);
                if let View::Step(_, r) = &mut self.view {
                    if let Run::Hold(h) = &mut **r {
                        h.holds = 1;
                        h.since = Some(Instant::now());
                        h.mouse = true;
                    }
                }
            }
            "sp_drill" | "sp_drill_result" => {
                self.open_step((3, 3), progress);
                if let View::Step(_, r) = &mut self.view {
                    if let Run::Drill(d) = &mut **r {
                        if scene == "sp_drill" {
                            d.start(audio);
                            if let Some((judge, t0)) = &mut d.run {
                                for h in judge.run.hit.iter_mut().take(5) {
                                    *h = Some(true);
                                }
                                judge.run.hit[3] = Some(false);
                                *t0 = Instant::now() - Duration::from_secs_f64(COUNT_IN + 21.5);
                            }
                        } else {
                            d.result = Some(Score { clean: 8, changes: 12, pulse: Some(71) });
                        }
                    }
                }
            }
            "sp_range" => {
                self.open_step((6, 1), progress);
                if let View::Step(_, r) = &mut self.view {
                    if let Run::Range(g) = &mut **r {
                        g.low = Some(45);
                        g.heard = Some(62);
                    }
                }
            }
            "sp_read" => {
                self.open_step((6, 0), progress);
            }
            "sp_pedal" => {
                self.open_step((9, 1), progress);
            }
            _ => {}
        }
    }
}

/// Whether anything at all was played in a drill.
fn judge_any(s: &Score) -> bool {
    s.clean > 0 || s.pulse.is_some_and(|p| p > 0)
}

impl DrillRun {
    fn start(&mut self, audio: &Audio) {
        self.result = None;
        self.said = None;
        let def = DrillDef { bpm: self.bpm, ..self.def };
        let judge = Judge::new(&def, self.set.clone());
        let spb = 60.0 / self.bpm as f64;
        let beats = (COUNT_IN + judge.run.end()) as usize;
        let mut ev: Vec<(f64, Action)> = (0..beats).map(|i| (i as f64 * spb, Action::Click(i % 4 == 0))).collect();
        ev.push((beats as f64 * spb + 0.3, Action::End));
        audio.play_events(ev);
        self.run = Some((judge, Instant::now()));
    }

    /// (current beat, chord now, chord next)
    fn now(&self) -> (Option<f64>, usize, usize) {
        let n = self.set.len().max(1);
        match &self.run {
            Some((judge, t0)) => {
                let beat = t0.elapsed().as_secs_f64() * self.bpm as f64 / 60.0 - COUNT_IN;
                let slots = &judge.run.slots;
                let i = slots.iter().rposition(|s| s.start <= beat).unwrap_or(0);
                let next = slots.get(i + 1).map(|s| s.chord).unwrap_or(slots[i].chord);
                (Some(beat), slots[i].chord, next)
            }
            None => (None, 0, 1 % n),
        }
    }
}

// ====================================================================== drawing

fn big_chord(ui: &mut Ui, name: &str, cell: f32, color: egui::Color32) {
    let size = Vec2::new(crate::sing::chord_width(ui, name, cell), theme::dot_height(cell));
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    crate::sing::paint_chord_big(ui.painter(), rect.min, name, cell, color);
}

/// A small keyboard picture with fingers on the keys to press. Returns keys clicked on it.
/// A small keyboard with a chord lit. `names` off leaves names on the chord's keys only.
#[allow(clippy::too_many_arguments)]
pub(crate) fn picture(ui: &mut Ui, id: &str, lo: u8, hi: u8, keys: &[(u8, u8)], width: f32, names: bool, flats: bool) -> Vec<(u8, bool)> {
    let show: Vec<(u8, String)> = keys.iter().map(|k| (k.0, String::new())).collect();
    let hints: Vec<u8> = keys.iter().map(|k| k.0).collect();
    // a key with no finger (0) is lit without a number
    let fingers: Vec<(u8, u8)> = keys.iter().copied().filter(|k| k.1 > 0).collect();
    let mut out = Vec::new();
    ui.allocate_ui(Vec2::new(width, 84.0), |ui| {
        ui.set_width(width);
        let o = KbOpts { id, lo, hi, names, pc_keys: false, pc_base: 60, show: &show, hints: &hints, fingers: &fingers, held: &|_| false, height: 84.0, prefer_flats: flats };
        out = keyboard_view::show(ui, &o).into_iter().map(|e| (e.midi, e.down)).collect();
    });
    out
}

fn finger_words(v: &Voicing) -> String {
    let name = |f: u8| ["thumb", "first finger", "middle finger", "ring finger", "little finger"][(f.clamp(1, 5) - 1) as usize];
    let flats = crate::changes::chords_prefer_flats([&v.chord]);
    v.midis.iter().zip(&v.fingers).map(|(&m, &f)| format!("{} on {}", name(f), midi_pc_name(m as i32, flats))).collect::<Vec<_>>().join(", ")
}

/// A clickable line of the path.
fn row(ui: &mut Ui, state: DotState, title: &str, right: &str, highlight: bool) -> bool {
    let p = pal();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 36.0), Sense::click());
    if resp.hovered() || highlight {
        ui.painter().rect_filled(rect, CornerRadius::same(10), p.raised);
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    theme::status_dot(ui.painter(), Pos2::new(rect.left() + 20.0, rect.center().y), state, 5.0);
    ui.painter().text(Pos2::new(rect.left() + 42.0, rect.center().y), Align2::LEFT_CENTER, title, egui::FontId::proportional(15.0), p.text);
    theme::paint_label(ui.painter(), Pos2::new(rect.right() - 16.0, rect.center().y), Align2::RIGHT_CENTER, right, 10.5, if highlight { p.accent } else { p.muted });
    resp.clicked()
}

/// What the learner has already done elsewhere that bears on a stage.
fn elsewhere(progress: &Progress, stage: usize) -> Option<&'static str> {
    let teaches = STAGES[stage].teaches;
    let drilled = progress.history.changes.keys().any(|set| set.split('-').any(|c| teaches.contains(&c)));
    let pedalled = stage == 9 && progress.technique.passed.contains("pedal:legato2");
    match (drilled, pedalled) {
        (true, _) => Some("You have drilled some of these chords in CHORD CHANGES."),
        (_, true) => Some("You have passed the pedal exercise in TECHNIQUE."),
        _ => None,
    }
}

enum Do {
    Open(At),
    Path,
    Songs,
    StageDone(usize),
    ShowStage(usize),
    Daily(bool),
    Play(&'static str),
    Changes(&'static [&'static str]),
    Pedal(&'static str),
    Finish(At),
    Lost(At),
}

impl App {
    pub fn screen_singplay(&mut self, ui: &mut Ui) {
        let p = pal();
        let ctx = ui.ctx().clone();
        if self.singplay.tick(&ctx, &mut self.progress) {
            self.singplay_saved();
        }
        let mut act = None;
        match &self.singplay.view {
            View::Path => self.sp_path(ui, &mut act),
            View::Songs => self.sp_songs(ui, &mut act),
            View::StageDone(s) => {
                let s = *s;
                self.sp_stage_done(ui, s, &mut act);
            }
            View::Step(..) => {
                let View::Step(at, mut run) = std::mem::take(&mut self.singplay.view) else { return };
                self.sp_dock(ui, &run);
                egui::CentralPanel::default().frame(egui::Frame::new().fill(p.bg)).show(ui, |ui| {
                    page(ui, |ui| self.sp_step(ui, at, &mut run, &mut act));
                });
                self.singplay.view = View::Step(at, run);
            }
        }
        if let Some(a) = act {
            self.sp_do(a);
        }
    }

    /// Progress from this section changed: save it, and let the reminders know.
    pub fn singplay_saved(&mut self) {
        self.progress.save();
        if self.progress.singplay.daily_plan && self.snap.is_none() {
            crate::iphone::submit(&self.progress, false);
        }
    }

    /// Open a step of the path, wherever it is played.
    pub fn open_singplay_step(&mut self, at: At) {
        self.audio.stop();
        self.screen = Screen::SingPlay;
        self.runner = None;
        self.sing = None;
        if !self.singplay.open_step(at, &self.progress) {
            self.singplay.home();
            self.start_sing_step(at);
        }
    }

    /// The step after `at`; at the end of a stage, its summary.
    pub fn next_singplay_step(&mut self, at: At) {
        self.audio.stop();
        self.sing = None;
        if !singplay::is_finish(at) {
            self.open_singplay_step((at.0, at.1 + 1));
        } else {
            self.singplay.show_stage_done(at.0);
        }
    }

    fn sp_do(&mut self, a: Do) {
        match a {
            Do::Open(at) => self.open_singplay_step(at),
            Do::Path => {
                self.audio.stop();
                self.audio.all_off();
                self.singplay.home();
            }
            Do::Songs => self.singplay.view = View::Songs,
            Do::StageDone(s) => {
                self.audio.stop();
                self.singplay.show_stage_done(s);
            }
            Do::ShowStage(s) => self.singplay.open = (self.singplay.open != Some(s)).then_some(s),
            Do::Daily(on) => {
                self.progress.singplay.daily_plan = on;
                self.progress.save();
                if self.snap.is_none() {
                    crate::iphone::submit(&self.progress, false);
                }
            }
            Do::Play(id) => self.pending = Some(Act::SingSong(id.to_string())),
            Do::Changes(chords) => {
                self.audio.stop();
                self.changes.open(chords.iter().map(|s| s.to_string()).collect());
                self.singplay.return_here = true;
                self.screen = Screen::Changes;
            }
            Do::Pedal(id) => {
                self.audio.stop();
                self.tech.open_exercise(id, &self.progress);
                self.singplay.return_here = true;
                self.screen = Screen::Technique;
            }
            Do::Finish(at) => {
                self.progress.singplay.finish_step(at);
                self.progress.mark_today();
                self.singplay_saved();
                self.next_singplay_step(at);
            }
            Do::Lost(at) => {
                let n = self.progress.singplay.lost.entry(singplay::step_id(at)).or_insert(0);
                *n = n.saturating_add(1);
                self.progress.save();
            }
        }
    }

    fn sp_path(&mut self, ui: &mut Ui, act: &mut Option<Do>) {
        let p = pal();
        let sp = &self.progress.singplay;
        let next = sp.next();
        let open = self.singplay.open;
        let ready = singplay::playable(sp).iter().filter(|s| s.1.is_empty()).count();
        let progress = &self.progress;
        egui::CentralPanel::default().frame(egui::Frame::new().fill(p.bg)).show(ui, |ui| {
            page(ui, |ui| {
                page_head(ui, "CHORDS BY NAME AND SHAPE  ·  NO WRITTEN MUSIC", "SING & PLAY");
                // CONTINUE
                egui::Frame::new().fill(p.surface).stroke(Stroke::new(1.0, p.line)).corner_radius(CornerRadius::same(20)).inner_margin(Margin::same(24)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    match next {
                        Some(at) => {
                            let (stage, step) = (&STAGES[at.0], singplay::get(at));
                            ui.label(caption_col(&format!("NEXT UP  ·  STAGE {} OF {}  ·  STEP {} OF {}", at.0 + 1, STAGES.len(), at.1 + 1, stage.steps.len()), p.accent));
                            ui.add_space(4.0);
                            ui.label(theme::title(step.title, 30.0));
                            ui.label(theme::body(&format!("{}. After this stage you can {}", stage.title, stage.goal)));
                            if progress.singplay.ease(at) > 0 && !singplay::is_finish(at) {
                                ui.label(theme::muted("Last time you lost the thread, so this one starts a little slower.").size(13.0));
                            }
                            ui.add_space(10.0);
                            ui.horizontal(|ui| {
                                let first = progress.singplay.done.is_empty();
                                if Pill::new(if first { "START" } else { "CONTINUE" }).kind(PillKind::Accent).width(220.0).show(ui).clicked() {
                                    *act = Some(Do::Open(at));
                                }
                                ui.label(caption(&format!("ABOUT {} MIN", step.minutes)));
                            });
                        }
                        None => {
                            ui.label(caption_col("ALL TEN STAGES DONE", p.accent));
                            ui.add_space(4.0);
                            ui.label(theme::title("You can accompany yourself.", 28.0));
                            ui.label(theme::body("Pick a song, find your key and sing it."));
                            ui.add_space(10.0);
                            if Pill::new("WHAT CAN I PLAY").kind(PillKind::Accent).width(220.0).show(ui).clicked() {
                                *act = Some(Do::Songs);
                            }
                        }
                    }
                });
                ui.add_space(12.0);
                theme::card(ui, |ui| {
                    ui.horizontal(|ui| {
                        if Pill::new("WHAT CAN I PLAY NOW").show(ui).clicked() {
                            *act = Some(Do::Songs);
                        }
                        ui.label(theme::muted(&format!("{ready} of {} songs use only chords you know.", crate::singsongs::SONGS.len())).size(13.0));
                    });
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        let on = progress.singplay.daily_plan;
                        if Pill::new(if on { "ON" } else { "OFF" }).selected(on).width(70.0).show(ui).clicked() {
                            *act = Some(Do::Daily(!on));
                        }
                        ui.vertical(|ui| {
                            ui.label(caption_col("MAKE THIS MY DAILY PLAN", p.text));
                            ui.label(theme::muted("Today's plan and your reminders point to the next step here, and a song.").size(13.0));
                        });
                    });
                });
                ui.add_space(18.0);
                ui.label(caption("THE PATH  ·  NOTHING IS LOCKED  ·  REPEAT A STAGE AS OFTEN AS YOU LIKE"));
                ui.add_space(6.0);
                for (s, stage) in STAGES.iter().enumerate() {
                    let done = progress.singplay.stage_done(s);
                    let is_next = next.is_some_and(|n| n.0 == s);
                    let shown = is_next || open == Some(s);
                    theme::card(ui, |ui| {
                        ui.horizontal_top(|ui| {
                            let (r, _) = ui.allocate_exact_size(Vec2::new(22.0, 24.0), Sense::hover());
                            let state = if done { DotState::Done } else if is_next { DotState::Next } else { DotState::Todo };
                            theme::status_dot(ui.painter(), r.center(), state, 6.0);
                            ui.vertical(|ui| {
                                ui.label(theme::title(&format!("{}. {}", s + 1, stage.title), 18.0));
                                ui.label(theme::muted(&format!("After this you can {}", stage.goal)).size(13.5));
                                let ticked = (0..stage.steps.len()).filter(|&i| progress.singplay.step_done((s, i))).count();
                                let state = if done { "DONE".to_string() } else { format!("{ticked} OF {} STEPS", stage.steps.len()) };
                                let chords = if stage.teaches.is_empty() { String::new() } else { format!("  ·  ADDS {}", stage.teaches.join(" ")) };
                                ui.horizontal(|ui| {
                                    ui.label(caption(&format!("{state}  ·  ABOUT {} MIN A TIME THROUGH", singplay::stage_minutes(s))));
                                    // chord names keep their case: Am is not AM
                                    if !chords.is_empty() {
                                        ui.label(caption("·  ADDS"));
                                        ui.label(theme::title(&stage.teaches.join("  "), 13.0));
                                    }
                                });
                                if !done {
                                    if let Some(note) = elsewhere(progress, s) {
                                        ui.label(theme::muted(note).size(12.5));
                                    }
                                }
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    if !is_next && Pill::new(if shown { "HIDE STEPS" } else { "SHOW STEPS" }).small().show(ui).clicked() {
                                        *act = Some(Do::ShowStage(s));
                                    }
                                    if !done && Pill::new("I CAN ALREADY DO THIS").small().show(ui).on_hover_text("Go straight to this stage's finish test").clicked() {
                                        *act = Some(Do::Open((s, stage.steps.len() - 1)));
                                    }
                                });
                            });
                        });
                        if shown {
                            ui.add_space(6.0);
                            for (i, step) in stage.steps.iter().enumerate() {
                                let at = (s, i);
                                let here = next == Some(at);
                                let state = if progress.singplay.step_done(at) { DotState::Done } else if here { DotState::Next } else { DotState::Todo };
                                let right = if here { format!("NEXT  ·  {} MIN", step.minutes) } else { format!("{} MIN", step.minutes) };
                                if row(ui, state, step.title, &right, here) {
                                    *act = Some(Do::Open(at));
                                }
                            }
                        }
                    });
                    ui.add_space(4.0);
                }
            });
        });
    }

    fn sp_songs(&mut self, ui: &mut Ui, act: &mut Option<Do>) {
        let p = pal();
        let sp = &self.progress.singplay;
        let list = singplay::playable(sp);
        let learned = sp.learned();
        egui::CentralPanel::default().frame(egui::Frame::new().fill(p.bg)).show(ui, |ui| {
            page(ui, |ui| {
                if Pill::new("← THE PATH").small().show(ui).clicked() {
                    *act = Some(Do::Path);
                }
                ui.add_space(8.0);
                page_head(ui, "SORTED BY THE CHORDS STILL TO LEARN", "WHAT CAN I PLAY NOW");
                if learned.is_empty() {
                    ui.label(theme::muted("Finish stage 1 and your first chord appears here. You can still open any song.").size(13.5));
                } else {
                    ui.horizontal(|ui| {
                        ui.label(caption("YOU KNOW"));
                        ui.label(theme::title(&learned.join("   "), 16.0));
                    });
                }
                ui.add_space(8.0);
                for (song, missing) in &list {
                    let shift = sp.shift(song.id);
                    let total = singplay::chord_count(song, shift);
                    theme::card(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(Vec2::new(18.0, 40.0), Sense::hover());
                            theme::status_dot(ui.painter(), r.center(), if missing.is_empty() { DotState::Done } else { DotState::Todo }, 5.0);
                            ui.vertical(|ui| {
                                ui.set_width((ui.available_width() - 120.0).max(240.0));
                                ui.label(theme::title(song.title, 17.0));
                                let line = if missing.is_empty() { format!("You know all {total} chords.") } else { format!("You know {} of {total}: learn {}.", total - missing.len(), missing.join(", ")) };
                                ui.label(theme::body(&line).size(14.0));
                                if shift != 0 {
                                    ui.label(theme::muted(&format!("In your key, {} ({shift:+}).", crate::transpose::key_name(song, shift))).size(12.5));
                                }
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let kind = if missing.is_empty() { PillKind::Accent } else { PillKind::Outline };
                                if Pill::new("PLAY").small().kind(kind).width(90.0).show(ui).clicked() {
                                    *act = Some(Do::Play(song.id));
                                }
                            });
                        });
                    });
                    ui.add_space(2.0);
                }
            });
        });
    }

    fn sp_stage_done(&mut self, ui: &mut Ui, stage: usize, act: &mut Option<Do>) {
        let p = pal();
        let s = &STAGES[stage];
        let sp = &self.progress.singplay;
        let passed = sp.stage_done(stage);
        let next = sp.next();
        let ready: Vec<&str> = singplay::playable(sp).into_iter().filter(|x| x.1.is_empty()).map(|x| x.0.title).collect();
        egui::CentralPanel::default().frame(egui::Frame::new().fill(p.bg)).show(ui, |ui| {
            page(ui, |ui| {
                if Pill::new("← THE PATH").small().show(ui).clicked() {
                    *act = Some(Do::Path);
                }
                ui.add_space(16.0);
                let head = if passed { format!("STAGE {} DONE", stage + 1) } else { format!("STAGE {}", stage + 1) };
                page_head(ui, s.title, &head);
                theme::card(ui, |ui| {
                    ui.label(theme::title(&format!("{} {}", if passed { "You can now" } else { "Still to come: the finish test. Then you can" }, s.goal), 19.0));
                    if !ready.is_empty() {
                        ui.add_space(8.0);
                        ui.label(caption("SONGS WHOSE CHORDS YOU ALL KNOW"));
                        ui.label(theme::body(&ready.join("  ·  ")));
                    }
                });
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if let Some(at) = next {
                        if Pill::new(&format!("NEXT: {}", singplay::step_name(at))).kind(PillKind::Accent).show(ui).clicked() {
                            *act = Some(Do::Open(at));
                        }
                    }
                    if Pill::new("WHAT CAN I PLAY NOW").show(ui).clicked() {
                        *act = Some(Do::Songs);
                    }
                });
            });
        });
    }

    /// The keyboard under a step, with the keys to press lit.
    fn sp_dock(&mut self, ui: &mut Ui, run: &Run) {
        let p = pal();
        let mut keys: Vec<(u8, u8)> = Vec::new();
        let chord_keys = |v: &Voicing| v.midis.iter().copied().zip(v.fingers.iter().copied()).collect::<Vec<_>>();
        match run {
            Run::Find { .. } => keys = vec![(48, 0), (60, 0), (72, 0)],
            Run::Cards { set, played, bass, .. } => {
                if let Some(i) = played.iter().position(|&x| !x) {
                    keys = if *bass { vec![(bass_of(&set[i]), 5)] } else { chord_keys(&set[i]) };
                }
            }
            Run::Hold(h) => keys = chord_keys(&h.chord),
            Run::Drill(d) => {
                // only the chord to play now: the next one is named above
                let (_, now, _) = d.now();
                keys = chord_keys(&d.set[now]);
                if d.def.bass {
                    keys.push((bass_of(&d.set[now]), 5));
                }
            }
            _ => {}
        }
        let hints: Vec<u8> = keys.iter().map(|k| k.0).collect();
        let show: Vec<(u8, String)> = hints.iter().map(|&m| (m, String::new())).collect();
        self.dock_fingers = if self.progress.settings.fingers { keys.into_iter().filter(|k| k.1 > 0).collect() } else { vec![] };
        egui::Panel::bottom("spdock")
            .resizable(false)
            .frame(egui::Frame::new().fill(p.surface).stroke(Stroke::new(1.0, p.line)).inner_margin(Margin { left: 0, right: 0, top: 10, bottom: 14 }))
            .show(ui, |ui| self.dock(ui, "sp", 36, 84, &show, &hints, 120.0, false, true));
        self.dock_fingers.clear();
    }

    fn sp_step(&mut self, ui: &mut Ui, at: At, run: &mut Run, act: &mut Option<Do>) {
        let p = pal();
        let step = singplay::get(at);
        let done = self.progress.singplay.step_done(at);
        let finish = singplay::is_finish(at);
        ui.horizontal(|ui| {
            if Pill::new("← THE PATH").small().show(ui).clicked() {
                *act = Some(Do::Path);
            }
            ui.label(caption(&format!("STAGE {}  ·  {}  ·  STEP {} OF {}", at.0 + 1, STAGES[at.0].title, at.1 + 1, STAGES[at.0].steps.len())));
        });
        ui.add_space(8.0);
        ui.label(theme::title(step.title, 26.0));
        theme::rich_paragraph(ui, step.how, 15.0);
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.add_space(4.0);
                ui.label(caption_col("VOICE", p.accent));
            });
            theme::rich_paragraph(ui, step.voice, 14.5);
        });
        ui.add_space(8.0);
        match run {
            Run::Find { note, .. } => {
                theme::card(ui, |ui| {
                    ui.label(caption("EVERY C HAS THE SAME PLACE: LEFT OF THE TWO BLACK KEYS"));
                    ui.add_space(6.0);
                    let w = ui.available_width().min(620.0);
                    for (m, down) in picture(ui, "find", 48, 83, &[(48, 0), (60, 0), (72, 0)], w, true, false) {
                        self.input.push(m, down, 0.72, Source::Mouse);
                    }
                    ui.add_space(6.0);
                    ui.label(theme::title(note.as_deref().unwrap_or("Press any C: on your piano, or on the keys below."), 16.0));
                });
            }
            Run::Cards { set, played, bass, .. } => {
                let n = if set.len() == 1 { 1 } else { 2 };
                let gap = 10.0;
                let cw = ((ui.available_width() - gap) / 2.0).min(460.0);
                for (r, chunk) in set.chunks(n).enumerate() {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for (c, v) in chunk.iter().enumerate() {
                            let i = r * n + c;
                            theme::card_frame().show(ui, |ui| {
                                ui.vertical(|ui| {
                                    let inner = cw - 42.0;
                                    ui.set_width(inner);
                                    ui.horizontal(|ui| {
                                        big_chord(ui, &v.chord.name, 4.5, if played[i] { p.text } else { p.accent });
                                        ui.add_space(8.0);
                                        let shape = if *bass { "LEFT HAND, ONE LOW NOTE" } else if v.inversion == 0 { "HOME SHAPE" } else { "NEARBY SHAPE" };
                                        ui.label(caption(shape));
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            if Pill::new("HEAR").small().show(ui).clicked() {
                                                let notes = if *bass { vec![bass_of(v)] } else { v.midis.clone() };
                                                self.audio.play_chord(&notes, 0.55, 1.6);
                                            }
                                        });
                                    });
                                    let (lo, hi, keys) = if *bass { (36, 59, vec![(bass_of(v), 5)]) } else { (55, 79, v.midis.iter().copied().zip(v.fingers.iter().copied()).collect()) };
                                    for (m, down) in picture(ui, &format!("card{i}"), lo, hi, &keys, inner, false, false) {
                                        self.input.push(m, down, 0.72, Source::Mouse);
                                    }
                                    let words = if *bass { format!("little finger on {}", midi_pc_name(bass_of(v) as i32, false)) } else { finger_words(v) };
                                    ui.label(theme::muted(&words).size(12.5));
                                    ui.label(caption_col(if played[i] { "✓ PLAYED" } else { "NOT PLAYED YET" }, if played[i] { p.text } else { p.muted }));
                                });
                            });
                        }
                    });
                    ui.add_space(6.0);
                }
            }
            Run::Hold(h) => {
                theme::card(ui, |ui| {
                    ui.horizontal(|ui| {
                        big_chord(ui, &h.chord.chord.name, 9.0, p.accent);
                        ui.add_space(30.0);
                        ui.vertical(|ui| {
                            let beats = h.since.map(|s| s.elapsed().as_secs_f64().min(HOLD_SECS)).unwrap_or(0.0);
                            ui.label(caption(&format!("HOLD FOR FOUR BEATS  ·  {} OF {HOLDS} DONE", h.holds.min(HOLDS))));
                            let (r, _) = ui.allocate_exact_size(Vec2::new(200.0, 30.0), Sense::hover());
                            for k in 0..4 {
                                let c = Pos2::new(r.left() + 14.0 + k as f32 * 34.0, r.center().y);
                                if h.since.is_some() && beats >= k as f64 {
                                    ui.painter().circle_filled(c, 9.0, p.accent);
                                } else {
                                    ui.painter().circle_stroke(c, 8.5, Stroke::new(1.0, p.muted));
                                }
                            }
                            ui.label(theme::muted(&finger_words(&h.chord)).size(13.0));
                        });
                    });
                    let idle = "Press all three keys together. With the mouse, click them one after another.";
                    ui.label(theme::title(h.note.as_deref().unwrap_or(if h.since.is_some() { "Holding... hum the C." } else { idle }), 16.0));
                });
            }
            Run::Drill(d) => self.sp_drill(ui, at, d, act),
            Run::Range(r) => self.sp_range(ui, at, r, act),
            Run::Plain => match step.kind {
                Kind::Pedal(id) => {
                    let passed = self.progress.technique.passed.contains(id);
                    theme::card(ui, |ui| {
                        ui.label(theme::body("The exercise shows when to press and lift, and tells you whether each change was clean. It uses C, F and A minor shapes."));
                        if passed {
                            ui.label(caption_col("✓ PASSED IN TECHNIQUE", p.text));
                        }
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            let kind = if passed || done { PillKind::Outline } else { PillKind::Accent };
                            if Pill::new("OPEN THE PEDAL EXERCISE").kind(kind).show(ui).clicked() {
                                *act = Some(Do::Pedal(id));
                            }
                            if !done && Pill::new(if passed { "NEXT STEP" } else { "I HAVE NO PEDAL: SKIP" }).show(ui).clicked() {
                                *act = Some(Do::Finish(at));
                            }
                        });
                    });
                }
                _ => {
                    if !done && Pill::new("GOT IT").kind(PillKind::Accent).show(ui).clicked() {
                        *act = Some(Do::Finish(at));
                    }
                }
            },
        }
        // onwards
        if done && !matches!(run, Run::Drill(d) if d.run.is_some()) {
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if finish {
                    if Pill::new("SEE WHAT YOU CAN DO NOW").kind(PillKind::Accent).show(ui).clicked() {
                        *act = Some(Do::StageDone(at.0));
                    }
                } else if Pill::new("NEXT STEP ▶").kind(PillKind::Accent).show(ui).clicked() {
                    *act = Some(Do::Open((at.0, at.1 + 1)));
                }
                ui.add_space(6.0);
                ui.label(caption_col("✓ STEP DONE", p.text));
            });
        }
    }

    fn sp_drill(&mut self, ui: &mut Ui, at: At, d: &mut DrillRun, act: &mut Option<Do>) {
        let p = pal();
        let test = singplay::is_finish(at);
        let (beat, now, next) = d.now();
        let running = d.run.is_some();
        let (mut start, mut stop) = (false, false);
        theme::card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(190.0);
                    ui.label(caption("PLAY NOW"));
                    ui.add_space(4.0);
                    big_chord(ui, &d.set[now].chord.name, 9.0, p.accent);
                });
                ui.vertical(|ui| {
                    ui.set_width(110.0);
                    ui.label(caption("THEN"));
                    ui.add_space(4.0);
                    big_chord(ui, &d.set[next].chord.name, 5.0, p.muted);
                });
                ui.vertical(|ui| {
                    let label = match beat {
                        Some(b) if b < 0.0 => format!("COUNT IN  ·  {}", (COUNT_IN + b).floor() as i32 + 1),
                        Some(b) => {
                            let slots = &d.run.as_ref().unwrap().0.run.slots;
                            let i = slots.iter().rposition(|s| s.start <= b).unwrap_or(0);
                            format!("CHANGE {} OF {}", i, slots.len() - 1)
                        }
                        None => format!("{} CHANGES, ONE EVERY {} BEATS", d.def.changes, d.def.beats),
                    };
                    ui.label(caption(&label));
                    let (r, _) = ui.allocate_exact_size(Vec2::new(4.0 * 30.0, 28.0), Sense::hover());
                    let lit = beat.map(|b| if b < 0.0 { -1 } else { b.floor() as i64 % d.def.beats as i64 });
                    for k in 0..d.def.beats.min(4) {
                        let c = Pos2::new(r.left() + 12.0 + k as f32 * 30.0, r.center().y);
                        if lit.is_some_and(|l| k as i64 <= l) {
                            ui.painter().circle_filled(c, 8.0, p.accent);
                        } else {
                            ui.painter().circle_stroke(c, 7.5, Stroke::new(1.0, p.muted));
                        }
                    }
                    if d.def.bass {
                        let both = format!("Left hand {}, right hand {}", midi_pc_name(bass_of(&d.set[now]) as i32, false), d.set[now].midis.iter().map(|&m| midi_pc_name(m as i32, false)).collect::<Vec<_>>().join(" "));
                        ui.label(theme::body(&both).size(14.0));
                    }
                    if d.def.pulse {
                        ui.label(caption("RIGHT HAND ON EVERY BEAT"));
                    }
                });
            });
            // one dot per change
            if let Some((judge, _)) = &d.run {
                let hits = &judge.run.hit;
                let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 14.0), Sense::hover());
                for (i, h) in hits.iter().skip(1).enumerate() {
                    let c = Pos2::new(r.left() + 8.0 + i as f32 * 16.0, r.center().y);
                    match h {
                        Some(true) => ui.painter().circle_filled(c, 4.5, p.text),
                        Some(false) => ui.painter().circle_filled(c, 4.5, p.accent),
                        None => ui.painter().circle_stroke(c, 4.0, Stroke::new(1.0, p.line)),
                    };
                }
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if running {
                    stop = Pill::new("■ STOP").width(110.0).show(ui).clicked();
                } else {
                    start = Pill::new(if d.result.is_some() { "▶ AGAIN" } else { "▶ START" }).kind(PillKind::Accent).width(140.0).show(ui).clicked();
                }
                ui.add_space(12.0);
                if Pill::new("−").small().enabled(!running && d.bpm > 40).show(ui).on_hover_text("Slower").clicked() {
                    d.bpm -= 4;
                }
                ui.label(caption(&format!("{} BPM", d.bpm)));
                if Pill::new("+").small().enabled(!running && d.bpm < 120).show(ui).on_hover_text("Faster").clicked() {
                    d.bpm += 4;
                }
                if !d.def.bass && !running {
                    ui.add_space(12.0);
                    if Pill::new("ONE-MINUTE CHANGES").small().show(ui).on_hover_text("Drill these chords in CHORD CHANGES").clicked() {
                        *act = Some(Do::Changes(d.def.chords));
                    }
                }
            });
            if test {
                let pulse = if d.def.pulse { "  ·  CHORD ON MOST BEATS" } else { "" };
                ui.label(caption(&format!("THE TEST  ·  8 IN 10 CHANGES CLEAN AT {} BPM OR FASTER{pulse}", d.def.bpm)));
            }
            if let Some(s) = d.result {
                let mut line = format!("{} of {} changes clean and on time.", s.clean, s.changes);
                if let Some(pulse) = s.pulse {
                    line.push_str(&format!(" The chord was heard on {pulse}% of beats."));
                }
                if test {
                    let ok = s.passed() && d.bpm >= d.def.bpm;
                    ui.label(theme::title(if ok { "PASSED" } else { "NOT YET" }, 17.0).color(if ok { p.text } else { p.accent }));
                } else if s.passed() {
                    ui.label(theme::title("Clean enough to move on.", 16.0));
                }
                ui.label(theme::body(&line));
                if test && s.passed() && d.bpm < d.def.bpm {
                    ui.label(theme::body(&format!("Lovely. Now the same at {} BPM.", d.def.bpm)));
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(caption("HOW DID THE VOICE GO?"));
                    if Pill::new("I KEPT SINGING").small().selected(d.said == Some(true)).show(ui).clicked() {
                        d.said = Some(true);
                        self.progress.singplay.lost.remove(&singplay::step_id(at));
                        self.progress.save();
                    }
                    if Pill::new("I LOST IT").small().selected(d.said == Some(false)).show(ui).clicked() && d.said != Some(false) {
                        d.said = Some(false);
                        d.bpm = d.bpm.saturating_sub(6).max(40);
                        *act = Some(Do::Lost(at));
                    }
                });
                if d.said == Some(false) {
                    let tip = if d.def.bass { "I have slowed it a little. Make the hands simpler: just the left-hand note, or hold the chord without pulsing. Never drop the voice." } else { "I have slowed it a little. Do less with the voice's tune, not less voice, and after a mistake keep going." };
                    ui.label(theme::muted(tip).size(13.0));
                }
            }
        });
        if start {
            d.start(&self.audio);
        }
        if stop {
            self.audio.stop();
            d.run = None;
        }
    }

    fn sp_range(&mut self, ui: &mut Ui, at: At, r: &mut Range, act: &mut Option<Do>) {
        let p = pal();
        let mut save = false;
        theme::card(ui, |ui| {
            ui.horizontal(|ui| {
                let listening = r.mic.is_some();
                if Pill::new(if listening { "MICROPHONE ON" } else { "USE THE MICROPHONE" }).small().selected(listening).show(ui).clicked() {
                    if listening {
                        r.mic = None;
                    } else {
                        match Mic::start() {
                            Ok(m) => {
                                r.mic = Some(m);
                                r.mic_err = None;
                            }
                            Err(e) => r.mic_err = Some(e),
                        }
                    }
                }
                ui.label(caption("HEADPHONES HELP: THE PIANO LEAKS INTO THE MIC"));
            });
            if let Some(e) = &r.mic_err {
                ui.label(caption_col(e, p.accent));
            }
            ui.label(theme::muted("No microphone? Press a key, sing the same note, and move down or up until it stops feeling comfortable.").size(13.0));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                for (cap, v) in [("HEARD NOW", r.heard), ("LOWEST", r.low), ("HIGHEST", r.high)] {
                    ui.vertical(|ui| {
                        ui.set_width(150.0);
                        ui.label(caption(cap));
                        big_chord(ui, &v.map(|m| midi_name(m as i32, false)).unwrap_or_else(|| "-".into()), 5.0, if cap == "HEARD NOW" { p.accent } else { p.text });
                    });
                }
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if Pill::new("THIS IS MY LOWEST").small().enabled(r.heard.is_some()).show(ui).clicked() {
                    r.low = r.heard;
                }
                if Pill::new("THIS IS MY HIGHEST").small().enabled(r.heard.is_some()).show(ui).clicked() {
                    r.high = r.heard;
                }
                let ok = matches!((r.low, r.high), (Some(a), Some(b)) if a < b);
                if Pill::new("SAVE MY RANGE").small().kind(PillKind::Accent).enabled(ok).show(ui).clicked() {
                    save = true;
                }
            });
            if matches!((r.low, r.high), (Some(a), Some(b)) if a >= b) {
                ui.label(caption_col("THE LOWEST HAS TO BE BELOW THE HIGHEST", p.accent));
            }
        });
        if save {
            self.progress.singplay.low = r.low;
            self.progress.singplay.high = r.high;
            r.mic = None;
            *act = Some(Do::Finish(at));
        }
    }
}
