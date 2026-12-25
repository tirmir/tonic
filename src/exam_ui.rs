//! Exam screens: grade picker, the paper (with section navigation and optional timer) and the
//! marked result. Logic lives in exam.rs; this file draws it and keeps the paper's state.

use crate::app::{Act, App, Screen};
use crate::audio::{Action, Audio};
use crate::exam::{self, Answer, Band, Outcome, Paper, PlayMode, QKind, Question, Section};
use crate::input::NoteEvt;
use crate::progress::{self, Progress};
use crate::review;
use crate::screens::{page, page_head};
use crate::staff_view::{self, StaffOpts};
use crate::theme::{self, caption, caption_col, pal, Pill, PillKind};
use eframe::egui::{self, Align2, Color32, CornerRadius, FontFamily, FontId, Margin, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Picker,
    Paper,
    Result,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum TapPhase {
    Idle,
    Count,
    Run,
}

pub struct ExamState {
    pub phase: Phase,
    pub sel_grade: u8,
    pub mini: bool,
    pub timed: bool,
    pub seed: u64,
    pub paper: Option<Paper>,
    pub answers: Vec<Option<Answer>>,
    pub cur: usize,
    pub started: Instant,
    /// Seconds used, fixed when the paper is submitted.
    pub spent: u32,
    pub confirm_submit: bool,
    pub confirm_exit: bool,
    pub outcome: Option<Outcome>,
    tap_phase: TapPhase,
    tap_t0: Instant,
    taps: Vec<f64>,
    tap_last: Option<Instant>,
}

impl Default for ExamState {
    fn default() -> Self {
        ExamState {
            phase: Phase::Picker,
            sel_grade: 1,
            mini: false,
            timed: false,
            seed: fastrand::u64(1..99999),
            paper: None,
            answers: vec![],
            cur: 0,
            started: Instant::now(),
            spent: 0,
            confirm_submit: false,
            confirm_exit: false,
            outcome: None,
            tap_phase: TapPhase::Idle,
            tap_t0: Instant::now(),
            taps: vec![],
            tap_last: None,
        }
    }
}

fn clock(secs: i64) -> String {
    let s = secs.max(0);
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
    } else {
        format!("{:02}:{:02}", s / 60, s % 60)
    }
}

impl ExamState {
    pub fn begin(&mut self, grade: u8, seed: u64, mini: bool, timed: bool) {
        self.sel_grade = grade;
        self.seed = seed;
        self.mini = mini;
        self.timed = timed;
        let p = exam::generate(grade, seed, mini);
        self.answers = vec![None; p.questions.len()];
        self.paper = Some(p);
        self.cur = 0;
        self.started = Instant::now();
        self.spent = 0;
        self.confirm_submit = false;
        self.confirm_exit = false;
        self.outcome = None;
        self.tap_phase = TapPhase::Idle;
        self.taps.clear();
        self.phase = Phase::Paper;
    }

    pub fn restart_same(&mut self) {
        let (g, s, m, t) = (self.sel_grade, self.seed, self.mini, self.timed);
        self.begin(g, s, m, t);
    }

    pub fn fresh_seed(&mut self) {
        self.seed = fastrand::u64(1..99999);
    }

    fn q(&self) -> Option<&Question> {
        self.paper.as_ref().and_then(|p| p.questions.get(self.cur))
    }

    pub fn limit_secs(&self) -> Option<i64> {
        if !self.timed {
            return None;
        }
        self.paper.as_ref().map(|p| p.minutes() as i64 * 60)
    }

    pub fn elapsed(&self) -> i64 {
        if self.phase == Phase::Result {
            self.spent as i64
        } else {
            self.started.elapsed().as_secs() as i64
        }
    }

    pub fn answered(&self) -> usize {
        self.answers.iter().filter(|a| a.is_some()).count()
    }

    fn go(&mut self, i: usize, audio: &Audio) {
        if self.tap_phase != TapPhase::Idle {
            audio.stop();
            self.tap_phase = TapPhase::Idle;
            self.taps.clear();
        }
        if let Some(p) = &self.paper {
            self.cur = i.min(p.questions.len().saturating_sub(1));
        }
    }

    /// Notes and taps from the keyboard, MIDI and mouse.
    pub fn on_events(&mut self, evs: &[NoteEvt], audio: &Audio) {
        if self.phase != Phase::Paper {
            return;
        }
        let Some(q) = self.q() else { return };
        let (is_play, is_tap) = (q.is_play(), q.is_tap());
        for e in evs {
            if !e.down {
                continue;
            }
            if is_play && !e.is_tap() {
                let i = self.cur;
                match &mut self.answers[i] {
                    Some(Answer::Play(v)) => {
                        v.push(e.midi);
                        if v.len() > 40 {
                            v.remove(0);
                        }
                    }
                    slot => *slot = Some(Answer::Play(vec![e.midi])),
                }
            } else if is_tap {
                if e.is_tap() {
                    audio.tap();
                }
                if self.tap_phase != TapPhase::Idle {
                    if let Some(QKind::Tap { score, bpm }) = self.q().map(|q| q.kind.clone()) {
                        let spb = 60.0 / bpm as f64;
                        let count_in = exam::clicks_per_bar(&score) as f64 * exam::click_unit(&score) as f64 * spb;
                        let rel = e.at.saturating_duration_since(self.tap_t0).as_secs_f64() - count_in;
                        self.taps.push(rel);
                        self.tap_last = Some(e.at);
                    }
                }
            }
        }
    }

    /// Time-based state. Returns true when the time limit has run out.
    fn tick(&mut self) -> bool {
        if self.phase != Phase::Paper {
            return false;
        }
        if self.tap_phase != TapPhase::Idle {
            if let Some(QKind::Tap { score, bpm }) = self.q().map(|q| q.kind.clone()) {
                let spb = 60.0 / bpm as f64;
                let cu = exam::click_unit(&score) as f64;
                let count_in = exam::clicks_per_bar(&score) as f64 * cu * spb;
                let el = self.tap_t0.elapsed().as_secs_f64();
                self.tap_phase = if el < count_in { TapPhase::Count } else { TapPhase::Run };
                if el > count_in + score.total_beats() as f64 * spb + 0.45 {
                    let i = self.cur;
                    self.answers[i] = Some(Answer::Tap(std::mem::take(&mut self.taps)));
                    self.tap_phase = TapPhase::Idle;
                }
            }
        }
        match self.limit_secs() {
            Some(l) => self.started.elapsed().as_secs() as i64 >= l,
            None => false,
        }
    }

    fn start_tap(&mut self, audio: &Audio) {
        let Some(QKind::Tap { score, bpm }) = self.q().map(|q| q.kind.clone()) else { return };
        let spb = 60.0 / bpm as f64;
        let cu = exam::click_unit(&score) as f64;
        let per = exam::clicks_per_bar(&score);
        let count_in = per as f64 * cu * spb;
        let total = score.total_beats() as f64;
        let mut ev: Vec<(f64, Action)> = (0..per).map(|i| (i as f64 * cu * spb, Action::Click(i == 0))).collect();
        let n = (total / cu).ceil() as u32;
        for i in 0..n {
            ev.push((count_in + i as f64 * cu * spb, Action::Click(i % per == 0)));
        }
        ev.push((count_in + total * spb + 0.2, Action::End));
        audio.stop();
        audio.play_events(ev);
        self.taps.clear();
        self.tap_t0 = Instant::now();
        self.tap_phase = TapPhase::Count;
        let i = self.cur;
        self.answers[i] = None;
    }

    /// Mark the paper and move to the result.
    pub fn submit(&mut self, progress: &mut Progress, audio: &Audio) {
        let Some(p) = self.paper.clone() else { return };
        audio.stop();
        self.tap_phase = TapPhase::Idle;
        self.spent = self.started.elapsed().as_secs() as u32;
        let out = exam::grade_paper(&p, &self.answers);
        progress.exams.record(p.grade, p.mini, out.total, progress::today_num(), self.spent);
        feed_review(&p, &out, progress);
        progress.mark_today();
        self.outcome = Some(out);
        self.confirm_submit = false;
        self.phase = Phase::Result;
    }

    // ------------------------------------------------------------ snapshot helpers

    pub fn demo_picker(&mut self, progress: &mut Progress) {
        progress.exams.record(1, false, 66, progress::today_num() - 6, 4800);
        progress.exams.record(2, false, 57, progress::today_num() - 4, 5200);
        progress.exams.record(3, false, 48, progress::today_num() - 2, 6100);
        progress.exams.record(3, true, 52, progress::today_num() - 1, 800);
        self.phase = Phase::Picker;
        self.sel_grade = 3;
    }

    /// Open a seeded paper at the first question with this clef.
    pub fn demo_clef(&mut self, grade: u8, clef: crate::score::Clef) {
        let seed = (1..200u64).find(|&s| {
            let p = exam::generate(grade, s, false);
            p.questions.iter().any(|q| q.score.as_ref().map(|sc| sc.staves[0].clef == clef && matches!(q.kind, QKind::Choice { .. })).unwrap_or(false))
        });
        self.begin(grade, seed.unwrap_or(7), false, true);
        if let Some(p) = &self.paper {
            if let Some(i) = p.questions.iter().position(|q| q.score.as_ref().map(|sc| sc.staves[0].clef == clef && matches!(q.kind, QKind::Choice { .. })).unwrap_or(false)) {
                self.cur = i;
            }
        }
        // a few answers so the navigation shows progress
        let n = self.cur.min(self.answers.len());
        for i in 0..n {
            if let Some(QKind::Choice { answer, options }) = self.paper.as_ref().map(|p| p.questions[i].kind.clone()) {
                self.answers[i] = Some(Answer::Choice((answer + 1) % options.len()));
            }
        }
        self.started = Instant::now() - Duration::from_secs(12 * 60 + 5);
    }

    /// A marked paper with some wrong answers.
    pub fn demo_result(&mut self, progress: &mut Progress, audio: &Audio) {
        self.begin(3, 11, false, true);
        let p = self.paper.clone().unwrap();
        for (i, q) in p.questions.iter().enumerate() {
            let wrong = i % 5 == 3 || i % 7 == 6;
            self.answers[i] = match &q.kind {
                QKind::Choice { answer, options } => Some(Answer::Choice(if wrong { (answer + 1) % options.len() } else { *answer })),
                QKind::Play { targets, .. } => {
                    if wrong {
                        let mut t = targets.clone();
                        t[0] += 1;
                        Some(Answer::Play(t))
                    } else {
                        Some(Answer::Play(targets.clone()))
                    }
                }
                QKind::Tap { score, bpm } => Some(Answer::Tap(score.onsets().iter().map(|o| o.start as f64 * 60.0 / *bpm as f64).collect())),
            };
        }
        self.submit(progress, audio);
        self.spent = 87 * 60 + 14;
    }
}

/// Wrong answers go to the spaced-review system: item tags where the question maps to one, the
/// revision lesson otherwise (only for lessons already completed).
fn feed_review(p: &Paper, out: &Outcome, progress: &mut Progress) {
    let today = progress::today_num();
    for (i, q) in p.questions.iter().enumerate() {
        let ok = out.marks.get(i).copied().unwrap_or(0) >= q.marks;
        match &q.tag {
            Some(tag) => {
                // a hit only counts for items that are already being tracked
                if !ok || progress.review.items.contains_key(tag) {
                    review::record_tag(&mut progress.review, tag, ok, today);
                }
            }
            None => {
                if !ok && progress.is_done(q.revise) {
                    review::record_lesson_review(&mut progress.review, q.revise, false, today);
                }
            }
        }
    }
}

fn your_answer(q: &Question, a: Option<&Answer>) -> String {
    match (&q.kind, a) {
        (_, None) => "Not answered".into(),
        (QKind::Choice { options, .. }, Some(Answer::Choice(i))) => options.get(*i).cloned().unwrap_or_default(),
        (QKind::Play { targets, .. }, Some(Answer::Play(v))) => {
            let n = targets.len();
            let tail: Vec<String> = v.iter().rev().take(n).rev().map(|&m| crate::music::midi_name(m as i32, false)).collect();
            tail.join(" ")
        }
        (QKind::Tap { score, bpm }, Some(Answer::Tap(t))) => {
            let (pct, extra) = exam::tap_result(score, *bpm, t);
            format!("{} taps, {}% of the notes in time, {} extra", t.len(), pct, extra)
        }
        _ => "Not answered".into(),
    }
}

fn lesson_title(units: &[crate::curriculum::Unit], id: &str) -> String {
    crate::curriculum::find_lesson(units, id).map(|(_, l)| l.title.to_uppercase()).unwrap_or_default()
}

const GRADE_BLURBS: [&str; 5] = [
    "Rhythm and bar-lines, treble and bass clef, keys C, G, D and F, intervals by number, tonic triads, basic terms.",
    "Ledger lines, triplets, keys A, B♭ and E♭ plus A, E and D minor, relative keys, more terms and signs.",
    "Alto clef, compound time, keys to four sharps and flats, interval quality, chords I, IV and V, octave transposition.",
    "Double sharps and flats, augmented and diminished intervals, cadences, keys to five, ornaments.",
    "Tenor clef, irregular time, every key to six, inversions, transposing by interval, German terms.",
];

fn band_text(score: u32) -> &'static str {
    exam::band(score).label()
}

impl App {
    /// Grade picker (the page with the sidebar).
    pub fn screen_exam(&mut self, ui: &mut Ui) {
        let p = pal();
        let mut ex = std::mem::take(&mut self.exam);
        let mut start: Option<u8> = None;
        let mut back = false;
        let recs = self.progress.exams.clone();
        page(ui, |ui| {
            page_head(ui, "MOCK THEORY PAPERS  ·  ABRSM-STYLE", "EXAMS");
            theme::card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(caption("PAPER"));
                    ui.add_space(8.0);
                    if Pill::new("FULL PAPER").small().selected(!ex.mini).show(ui).clicked() {
                        ex.mini = false;
                    }
                    if Pill::new("15-MIN MINI PAPER").small().selected(ex.mini).show(ui).clicked() {
                        ex.mini = true;
                    }
                    ui.add_space(18.0);
                    ui.label(caption("TIMER"));
                    ui.add_space(8.0);
                    if Pill::new("UNTIMED").small().selected(!ex.timed).show(ui).clicked() {
                        ex.timed = false;
                    }
                    let tl = if ex.mini { "15 MIN" } else { "2 HOURS" };
                    if Pill::new(&format!("TIMED  ·  {}", tl)).small().selected(ex.timed).show(ui).clicked() {
                        ex.timed = true;
                    }
                });
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.label(caption(&format!("PAPER #{}", ex.seed)));
                    if Pill::new("NEW PAPER").small().show(ui).on_hover_text("A fresh set of questions. The same number always gives the same paper.").clicked() {
                        ex.fresh_seed();
                    }
                    ui.add_space(8.0);
                    ui.label(theme::muted(if ex.mini { "About a dozen questions, still marked out of 75." } else { "About thirty questions in eight sections. The real exam is two hours." }).size(13.0));
                });
            });
            ui.add_space(14.0);
            for g in 1..=5u8 {
                theme::card(ui, |ui| {
                    ui.horizontal(|ui| {
                        let num = g.to_string();
                        let cell = 7.0;
                        let (r, _) = ui.allocate_exact_size(Vec2::new(theme::dot_width(&num, cell) + 22.0, theme::dot_height(cell)), Sense::hover());
                        theme::dot_text(ui.painter(), r.min, &num, cell, p.accent, None);
                        ui.vertical(|ui| {
                            ui.set_width((ui.available_width() - 190.0).max(200.0));
                            let best = recs.best_for(g, false);
                            let best_m = recs.best_for(g, true);
                            let mut cap = match best {
                                Some(b) => format!("BEST {}/75  ·  {}", b, band_text(b)),
                                None => "NOT ATTEMPTED".to_string(),
                            };
                            if let Some(b) = best_m {
                                cap.push_str(&format!("  ·  MINI {}", b));
                            }
                            ui.label(caption(&cap));
                            ui.add_space(2.0);
                            ui.label(theme::title(&format!("Grade {}", g), 19.0));
                            ui.label(theme::muted(GRADE_BLURBS[(g - 1) as usize]).size(13.5));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if Pill::new("START").kind(PillKind::Accent).width(110.0).show(ui).clicked() {
                                start = Some(g);
                            }
                        });
                    });
                });
                ui.add_space(8.0);
            }
            ui.add_space(6.0);
            ui.label(theme::muted("Mock papers are marked out of 75: PASS 50, MERIT 65, DISTINCTION 70. These are Tonic's own mock bands, not official ABRSM marks, and real papers are written differently.").size(12.5));
            ui.add_space(10.0);
            if Pill::new("← BACK TO PRACTICE").small().show(ui).clicked() {
                back = true;
            }
        });
        if let Some(g) = start {
            let (s, m, t) = (ex.seed, ex.mini, ex.timed);
            ex.begin(g, s, m, t);
        }
        self.exam = ex;
        if back {
            self.pending = Some(Act::Nav(Screen::Practice));
        }
    }

    /// The paper and the result, full screen.
    pub fn exam_view(&mut self, ui: &mut Ui) {
        let mut ex = std::mem::take(&mut self.exam);
        let ctx = ui.ctx().clone();
        let mut submit = false;
        let mut leave = false;
        let mut lesson: Option<String> = None;
        match ex.phase {
            Phase::Paper => {
                if ex.tick() {
                    submit = true;
                }
                ctx.request_repaint_after(Duration::from_millis(250));
                self.exam_paper(ui, &mut ex, &mut submit, &mut leave);
            }
            Phase::Result => {
                let p = pal();
                let units = self.units.clone();
                let mut act = 0;
                egui::CentralPanel::default().frame(egui::Frame::new().fill(p.bg)).show(ui, |ui| {
                    page(ui, |ui| exam_result(ui, &ex, &units, &mut act, &mut lesson));
                });
                match act {
                    1 => ex.restart_same(),
                    2 => {
                        ex.fresh_seed();
                        ex.restart_same();
                    }
                    3 => {
                        ex.phase = Phase::Picker;
                        ex.paper = None;
                    }
                    _ => {}
                }
            }
            Phase::Picker => {}
        }
        if submit {
            ex.submit(&mut self.progress, &self.audio);
            self.progress.save();
        }
        if leave {
            self.audio.stop();
            ex.phase = Phase::Picker;
            ex.paper = None;
            ex.confirm_exit = false;
        }
        self.exam = ex;
        if let Some(id) = lesson {
            self.pending = Some(Act::Lesson(id));
        }
    }

    fn exam_paper(&mut self, ui: &mut Ui, ex: &mut ExamState, submit: &mut bool, leave: &mut bool) {
        let p = pal();
        let Some(paper) = ex.paper.clone() else { return };
        let n = paper.questions.len();
        let ctx = ui.ctx().clone();
        let q = paper.questions[ex.cur].clone();
        // keyboard: 1-4 pick an option, arrows move
        if !ctx.egui_wants_keyboard_input() {
            let (digit, left, right) = ctx.input(|i| {
                let mut d = None;
                for (k, key) in [egui::Key::Num1, egui::Key::Num2, egui::Key::Num3, egui::Key::Num4].iter().enumerate() {
                    if i.key_pressed(*key) {
                        d = Some(k);
                    }
                }
                (d, i.key_pressed(egui::Key::ArrowLeft), i.key_pressed(egui::Key::ArrowRight))
            });
            if let (Some(d), QKind::Choice { options, .. }) = (digit, &q.kind) {
                if d < options.len() {
                    ex.answers[ex.cur] = Some(Answer::Choice(d));
                }
            }
            if left && ex.cur > 0 {
                ex.go(ex.cur - 1, &self.audio);
            }
            if right && ex.cur + 1 < n {
                ex.go(ex.cur + 1, &self.audio);
            }
        }
        let is_play = q.is_play();
        // dock (keyboard) for play questions
        if is_play {
            egui::Panel::bottom("exam_dock")
                .resizable(false)
                .frame(egui::Frame::new().fill(p.surface).stroke(Stroke::new(1.0, p.line)).inner_margin(Margin { left: 0, right: 0, top: 10, bottom: 14 }))
                .show(ui, |ui| self.dock(ui, "exam_dock", 48, 84, &[], &[], 132.0, q.score.as_ref().and_then(|s| s.prefers_flats()).or_else(|| crate::music::flats_in_text(&q.prompt)).unwrap_or(false), true));
        }
        // footer
        let mut nav: Option<usize> = None;
        egui::Panel::bottom("exam_footer").resizable(false).frame(egui::Frame::new().fill(p.bg)).show(ui, |ui| {
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.add_space(24.0);
                if Pill::new("← PREVIOUS").enabled(ex.cur > 0).show(ui).clicked() {
                    nav = Some(ex.cur - 1);
                }
                ui.add_space(12.0);
                ui.label(caption(&format!("{} OF {} ANSWERED", ex.answered(), n)));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_space(24.0);
                    if ex.cur + 1 < n {
                        let has = ex.answers[ex.cur].is_some();
                        let pill = Pill::new("NEXT →");
                        let pill = if has { pill.kind(PillKind::Accent) } else { pill };
                        if pill.show(ui).clicked() {
                            nav = Some(ex.cur + 1);
                        }
                    } else if Pill::new("SUBMIT PAPER →").kind(PillKind::Accent).show(ui).clicked() {
                        ex.confirm_submit = true;
                    }
                });
            });
            ui.add_space(10.0);
        });
        // header
        let sections = paper.sections();
        egui::Panel::top("exam_head").resizable(false).frame(egui::Frame::new().fill(p.bg)).show(ui, |ui| {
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
                if resp.clicked() {
                    ex.confirm_exit = true;
                }
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(caption(&format!("{}  ·  PAPER #{}  ·  MOCK, NOT OFFICIAL", paper.title(), paper.seed)));
                    ui.label(theme::title(q.section.label(), 20.0));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_space(24.0);
                    if Pill::new("SUBMIT").kind(PillKind::Accent).small().show(ui).clicked() {
                        ex.confirm_submit = true;
                    }
                    ui.add_space(10.0);
                    let el = ex.elapsed();
                    let (txt, hot) = match ex.limit_secs() {
                        Some(l) => (clock(l - el), l - el < 300),
                        None => (clock(el), false),
                    };
                    let cell = 3.0;
                    let (r, _) = ui.allocate_exact_size(Vec2::new(theme::dot_width(&txt, cell), theme::dot_height(cell)), Sense::hover());
                    theme::dot_text(ui.painter(), r.min, &txt, cell, if hot { p.accent } else { p.text }, None);
                    ui.label(caption(if ex.timed { "LEFT" } else { "TIME" }));
                });
            });
            if ex.confirm_exit || ex.confirm_submit {
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.add_space(24.0);
                    if ex.confirm_exit {
                        ui.label(theme::body("Leave this paper? Your answers will be lost."));
                        if Pill::new("LEAVE").small().kind(PillKind::Accent).show(ui).clicked() {
                            *leave = true;
                        }
                        if Pill::new("KEEP GOING").small().show(ui).clicked() {
                            ex.confirm_exit = false;
                        }
                    } else {
                        let left = n - ex.answered();
                        let msg = if left == 0 { "Submit your paper for marking?".to_string() } else { format!("{} question{} not answered yet. Submit anyway?", left, if left == 1 { " is" } else { "s are" }) };
                        ui.label(theme::body(&msg));
                        if Pill::new("SUBMIT FOR MARKING").small().kind(PillKind::Accent).show(ui).clicked() {
                            *submit = true;
                        }
                        if Pill::new("KEEP GOING").small().show(ui).clicked() {
                            ex.confirm_submit = false;
                        }
                    }
                });
            }
            ui.add_space(10.0);
            // section tabs
            ui.horizontal_wrapped(|ui| {
                ui.add_space(24.0);
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                for s in &sections {
                    let idx: Vec<usize> = (0..n).filter(|&i| paper.questions[i].section == *s).collect();
                    let done = idx.iter().filter(|&&i| ex.answers[i].is_some()).count();
                    let label = format!("{}  {}/{}", s.short(), done, idx.len());
                    if Pill::new(&label).small().selected(*s == q.section).show(ui).clicked() {
                        nav = Some(idx[0]);
                    }
                }
            });
            ui.add_space(6.0);
            // question chips within the section
            ui.horizontal(|ui| {
                ui.add_space(24.0);
                ui.spacing_mut().item_spacing.x = 6.0;
                for i in (0..n).filter(|&i| paper.questions[i].section == q.section) {
                    let (r, resp) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
                    let cur = i == ex.cur;
                    let ans = ex.answers[i].is_some();
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    let c = r.center();
                    if ans {
                        ui.painter().circle_filled(c, 12.5, if cur { p.accent } else { p.text });
                    } else {
                        ui.painter().circle_stroke(c, 12.0, Stroke::new(if cur { 1.8 } else { 1.0 }, if cur { p.accent } else { p.line }));
                    }
                    let txt_col = if ans { if cur { Color32::WHITE } else { p.bg } } else if cur { p.accent } else { p.muted };
                    ui.painter().text(c, Align2::CENTER_CENTER, (i + 1).to_string(), FontId::new(10.5, theme::label_family()), txt_col);
                    if resp.clicked() {
                        nav = Some(i);
                    }
                }
            });
            ui.add_space(10.0);
        });
        if let Some(i) = nav {
            ex.go(i, &self.audio);
        }
        // body
        egui::CentralPanel::default().frame(egui::Frame::new().fill(p.bg)).show(ui, |ui| {
            let avail = ui.available_width();
            let w = (avail - 48.0).min(780.0);
            let pad = ((avail - w) / 2.0).max(0.0);
            egui::ScrollArea::vertical().id_salt(("exambody", ex.cur)).auto_shrink([false, false]).show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    ui.add_space(pad);
                    ui.vertical(|ui| {
                        ui.set_width(w);
                        ui.add_space(8.0);
                        self.exam_question(ui, ex, &q, n);
                        ui.add_space(24.0);
                    });
                });
            });
        });
    }

    fn exam_question(&mut self, ui: &mut Ui, ex: &mut ExamState, q: &Question, n: usize) {
        let p = pal();
        ui.label(caption(&format!("QUESTION {} OF {}  ·  {} MARK{}  ·  {}", ex.cur + 1, n, q.marks, if q.marks == 1 { "" } else { "S" }, q.section.label())));
        ui.add_space(4.0);
        ui.label(theme::title(&q.prompt, 21.0));
        ui.add_space(8.0);
        if let Some(sc) = &q.score {
            let sid = format!("exam-{}-{}", ex.seed, ex.cur);
            theme::card(ui, |ui| {
                let hl = if q.is_tap() { None } else { None };
                let opts = StaffOpts::new(&sid).ls(if q.is_tap() { 12.0 } else { 13.0 }).highlight(hl).hide_time(q.hide_time);
                staff_view::show(ui, sc, &opts);
            });
            ui.add_space(8.0);
        }
        match &q.kind {
            QKind::Choice { options, .. } => {
                let sel = match &ex.answers[ex.cur] {
                    Some(Answer::Choice(i)) => Some(*i),
                    _ => None,
                };
                for (i, opt) in options.iter().enumerate() {
                    if option_row(ui, i, opt, sel == Some(i)) {
                        ex.answers[ex.cur] = Some(Answer::Choice(i));
                    }
                }
                ui.add_space(4.0);
                ui.label(caption("PRESS 1 TO 4 TO ANSWER  ·  ← → TO MOVE"));
            }
            QKind::Play { targets, mode, .. } => {
                let how = match mode {
                    PlayMode::Seq => "Play the notes one after another on the keyboard below.",
                    PlayMode::Set { bass_pc: Some(_) } => "Press the notes together. The lowest note matters.",
                    PlayMode::Set { bass_pc: None } => "Press the notes together, in any order.",
                };
                ui.label(theme::muted(how).size(14.5));
                ui.add_space(8.0);
                theme::card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(caption("YOUR ANSWER"));
                        let played: Vec<u8> = match &ex.answers[ex.cur] {
                            Some(Answer::Play(v)) => v.clone(),
                            _ => vec![],
                        };
                        ui.add_space(8.0);
                        if played.is_empty() {
                            ui.label(theme::muted("Nothing played yet").size(14.0));
                        } else {
                            let n = targets.len();
                            let tail: Vec<String> = played.iter().rev().take(n).rev().map(|&m| crate::music::midi_name(m as i32, q.prompt.contains('♭') || q.score.as_ref().map(|s| s.key < 0).unwrap_or(false))).collect();
                            ui.label(theme::title(&tail.join("  "), 18.0));
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if Pill::new("CLEAR").small().show(ui).clicked() {
                                ex.answers[ex.cur] = None;
                            }
                        });
                    });
                    ui.add_space(2.0);
                    ui.label(theme::muted(&format!("The last {} note{} you play are marked.", targets.len(), if targets.len() == 1 { "" } else { "s" })).size(12.5));
                });
            }
            QKind::Tap { score, bpm } => {
                let running = ex.tap_phase != TapPhase::Idle;
                let done = matches!(ex.answers[ex.cur], Some(Answer::Tap(_)));
                ui.horizontal(|ui| {
                    if running {
                        if Pill::new("■ STOP").show(ui).clicked() {
                            self.audio.stop();
                            ex.tap_phase = TapPhase::Idle;
                            ex.taps.clear();
                        }
                    } else {
                        let label = if done { "TAP IT AGAIN" } else { "START" };
                        if Pill::new(label).kind(PillKind::Accent).show(ui).clicked() {
                            ex.start_tap(&self.audio);
                        }
                    }
                    ui.add_space(8.0);
                    let t = score.time.unwrap_or((4, 4));
                    ui.label(caption(&format!("{} BPM  ·  {}/{}", *bpm as i32, t.0, t.1)));
                });
                ui.add_space(10.0);
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width().min(520.0), 120.0), Sense::click());
                let flash = ex.tap_last.map(|t| t.elapsed().as_secs_f32() < 0.12).unwrap_or(false);
                ui.painter().rect_filled(rect, CornerRadius::same(20), if flash { p.accent } else { p.surface });
                ui.painter().rect_stroke(rect, CornerRadius::same(20), Stroke::new(1.0, if resp.hovered() { p.muted } else { p.line }), StrokeKind::Inside);
                match ex.tap_phase {
                    TapPhase::Count => {
                        let spb = 60.0 / *bpm as f64;
                        let cu = exam::click_unit(score) as f64;
                        let k = ((ex.tap_t0.elapsed().as_secs_f64() / (cu * spb)).floor() as u32 + 1).min(exam::clicks_per_bar(score));
                        let txt = k.to_string();
                        let cell = 9.0;
                        let pos = Pos2::new(rect.center().x - theme::dot_width(&txt, cell) / 2.0, rect.center().y - theme::dot_height(cell) / 2.0);
                        theme::dot_text(ui.painter(), pos, &txt, cell, p.accent, None);
                    }
                    _ => {
                        let txt = if done && !running { "DONE" } else { "TAP" };
                        let cell = 6.0;
                        let col = if flash { Color32::WHITE } else { p.text };
                        let pos = Pos2::new(rect.center().x - theme::dot_width(txt, cell) / 2.0, rect.center().y - theme::dot_height(cell) / 2.0 - 8.0);
                        theme::dot_text(ui.painter(), pos, txt, cell, col, None);
                        let sub = if running {
                            "TAP IN TIME WITH THE CLICKS"
                        } else if done {
                            "RECORDED. MARKED WHEN YOU SUBMIT"
                        } else {
                            "PRESS START, THEN SPACE, ANY PIANO KEY OR CLICK HERE"
                        };
                        theme::paint_label(ui.painter(), Pos2::new(rect.center().x, rect.bottom() - 20.0), Align2::CENTER_CENTER, sub, 10.0, if flash { Color32::WHITE } else { p.muted });
                    }
                }
                if resp.clicked() && running {
                    let now = Instant::now();
                    self.audio.tap();
                    let spb = 60.0 / *bpm as f64;
                    let count_in = exam::clicks_per_bar(score) as f64 * exam::click_unit(score) as f64 * spb;
                    ex.taps.push(now.saturating_duration_since(ex.tap_t0).as_secs_f64() - count_in);
                    ex.tap_last = Some(now);
                }
                if running || flash {
                    ui.ctx().request_repaint();
                }
            }
        }
    }
}

fn option_row(ui: &mut Ui, i: usize, text: &str, selected: bool) -> bool {
    let p = pal();
    let width = ui.available_width();
    let galley = ui.painter().layout(text.to_string(), FontId::new(16.0, FontFamily::Proportional), p.text, width - 90.0);
    let h = (galley.size().y + 24.0).max(50.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, h), Sense::click());
    let hov = resp.hovered();
    if hov {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let fill = if selected { p.raised } else { p.surface };
    let stroke = if selected { Stroke::new(1.6, p.text) } else { Stroke::new(1.0, if hov { p.muted } else { p.line }) };
    ui.painter().rect_filled(rect, CornerRadius::same(14), fill);
    ui.painter().rect_stroke(rect, CornerRadius::same(14), stroke, StrokeKind::Inside);
    let c = Pos2::new(rect.left() + 28.0, rect.center().y);
    if selected {
        ui.painter().circle_filled(c, 12.0, p.accent);
        ui.painter().text(c, Align2::CENTER_CENTER, (i + 1).to_string(), FontId::new(12.0, theme::label_family()), Color32::WHITE);
    } else {
        ui.painter().circle_stroke(c, 12.0, Stroke::new(1.0, p.line));
        ui.painter().text(c, Align2::CENTER_CENTER, (i + 1).to_string(), FontId::new(12.0, theme::label_family()), p.muted);
    }
    ui.painter().galley(Pos2::new(rect.left() + 54.0, rect.center().y - galley.size().y / 2.0), galley, p.text);
    resp.clicked()
}

/// The marked result. `act`: 1 try again, 2 new paper, 3 back to the picker.
fn exam_result(ui: &mut Ui, ex: &ExamState, units: &[crate::curriculum::Unit], act: &mut i32, lesson: &mut Option<String>) {
    let p = pal();
    let (Some(paper), Some(out)) = (&ex.paper, &ex.outcome) else { return };
    ui.label(caption(&format!("{}  ·  PAPER #{}  ·  MOCK RESULT, NOT AN OFFICIAL MARK", paper.title(), paper.seed)));
    ui.add_space(8.0);
    theme::card(ui, |ui| {
        ui.horizontal(|ui| {
            let txt = format!("{}", out.total);
            let cell = 12.0;
            let (r, _) = ui.allocate_exact_size(Vec2::new(theme::dot_width(&txt, cell) + 12.0, theme::dot_height(cell)), Sense::hover());
            let col = if out.band == Band::Below { p.accent } else { p.text };
            theme::dot_text(ui.painter(), r.min, &txt, cell, col, Some(p.line));
            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.add_space(8.0);
                ui.label(caption(&format!("OUT OF {}", out.max)));
                ui.add_space(2.0);
                ui.label(theme::title(out.band.label(), 26.0));
                ui.label(theme::muted(&format!("Time used {}{}.", clock(ex.spent as i64), if ex.timed { format!(" of {}", clock(paper.minutes() as i64 * 60)) } else { String::new() })).size(13.0));
            });
        });
        ui.add_space(14.0);
        // score bar with the three band marks
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 38.0), Sense::hover());
        let track = Rect::from_min_size(Pos2::new(rect.left(), rect.top() + 4.0), Vec2::new(rect.width(), 10.0));
        ui.painter().rect_filled(track, CornerRadius::same(5), p.line);
        let fw = track.width() * out.total as f32 / out.max as f32;
        ui.painter().rect_filled(Rect::from_min_size(track.min, Vec2::new(fw, track.height())), CornerRadius::same(5), if out.band == Band::Below { p.accent } else { p.text });
        for (v, lab) in [(exam::PASS, "PASS 50"), (exam::MERIT, "MERIT 65"), (exam::DISTINCTION, "DIST 70")] {
            let x = track.left() + track.width() * v as f32 / out.max as f32;
            ui.painter().line_segment([Pos2::new(x, track.top() - 3.0), Pos2::new(x, track.bottom() + 3.0)], Stroke::new(1.5, p.muted));
            theme::paint_label(ui.painter(), Pos2::new(x, track.bottom() + 14.0), Align2::CENTER_CENTER, lab, 9.5, p.muted);
        }
    });
    ui.add_space(10.0);
    theme::card(ui, |ui| {
        ui.label(caption("MARKS BY SECTION"));
        ui.add_space(8.0);
        for (s, got, max) in &out.per_section {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::new(190.0, 20.0), Sense::hover());
                theme::paint_label(ui.painter(), Pos2::new(r.left(), r.center().y), Align2::LEFT_CENTER, s.label(), 10.5, p.text);
                let (br, _) = ui.allocate_exact_size(Vec2::new((ui.available_width() - 80.0).max(60.0), 20.0), Sense::hover());
                let track = Rect::from_min_size(Pos2::new(br.left(), br.center().y - 4.0), Vec2::new(br.width(), 8.0));
                ui.painter().rect_filled(track, CornerRadius::same(4), p.line);
                let frac = if *max == 0 { 0.0 } else { *got as f32 / *max as f32 };
                ui.painter().rect_filled(Rect::from_min_size(track.min, Vec2::new(track.width() * frac, 8.0)), CornerRadius::same(4), if frac < 0.6 { p.accent } else { p.text });
                ui.add_space(8.0);
                ui.label(caption(&format!("{}/{}", got, max)));
            });
        }
    });
    // questions to revise
    let wrong: Vec<usize> = (0..paper.questions.len()).filter(|&i| out.marks[i] < paper.questions[i].marks).collect();
    ui.add_space(18.0);
    ui.label(caption(&if wrong.is_empty() { "NOTHING TO REVISE. FULL MARKS".to_string() } else { format!("TO REVISE  ·  {} QUESTION{}", wrong.len(), if wrong.len() == 1 { "" } else { "S" }) }));
    ui.add_space(6.0);
    for &i in &wrong {
        let q = &paper.questions[i];
        theme::card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(caption(&format!("Q{}  ·  {}  ·  {}/{} MARKS", i + 1, q.section.label(), out.marks[i], q.marks)));
            });
            ui.add_space(2.0);
            ui.label(theme::title(&q.prompt, 17.0));
            if let Some(sc) = &q.score {
                ui.add_space(6.0);
                let sid = format!("res-{}-{}", paper.seed, i);
                let opts = StaffOpts::new(&sid).ls(11.0).hide_time(q.hide_time);
                staff_view::show(ui, sc, &opts);
            }
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(caption_col("YOURS", p.accent));
                ui.label(theme::body(&your_answer(q, ex.answers[i].as_ref())));
            });
            ui.horizontal_wrapped(|ui| {
                ui.label(caption("CORRECT"));
                ui.label(theme::title(&q.answer_text(), 15.0));
            });
            if !q.explain.is_empty() {
                ui.label(theme::muted(&q.explain).size(13.0));
            }
            ui.add_space(8.0);
            let t = lesson_title(units, q.revise);
            let label = if t.is_empty() { format!("REVISE: LESSON {}", q.revise) } else { format!("REVISE: LESSON {}  ·  {}", q.revise, t) };
            if Pill::new(&label).small().kind(PillKind::Accent).show(ui).clicked() {
                *lesson = Some(q.revise.to_string());
            }
        });
        ui.add_space(8.0);
    }
    ui.add_space(14.0);
    ui.horizontal(|ui| {
        if Pill::new("TRY THIS PAPER AGAIN").show(ui).clicked() {
            *act = 1;
        }
        if Pill::new("NEW PAPER").kind(PillKind::Accent).show(ui).clicked() {
            *act = 2;
        }
        if Pill::new("BACK TO EXAMS").show(ui).clicked() {
            *act = 3;
        }
    });
    let _ = Section::Rhythm;
}
