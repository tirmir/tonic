//! Glue for spaced review and sight-reading: App entry points, run bookkeeping and the cards
//! shown on Today and Practice. Kept out of app.rs / screens.rs on purpose.

use crate::app::{Act, App};
use crate::input::{NoteEvt, Source};
use crate::progress::{self, Progress};
use crate::review;
use crate::runner::{RunKind, Runner};
use crate::sightread;
use crate::theme::{self, caption, pal, Pill, PillKind};
use eframe::egui::{self, Pos2, Sense, Ui, Vec2};
use std::time::{Duration, Instant};

impl App {
    pub fn start_review(&mut self) {
        let (lesson, tags) = crate::review_session::build(&self.progress, &self.units, progress::today_num());
        self.runner = Some(Box::new(Runner::for_review(lesson, tags)));
    }

    /// `setting` 0 = follow completed lessons, otherwise a fixed level.
    pub fn start_sight(&mut self, setting: u8) {
        let unlocked = sightread::unlocked_level(&self.progress.completed);
        let level = if setting == 0 { unlocked } else { setting.clamp(1, sightread::max_level()) };
        self.progress.sight.level = setting;
        let m = sightread::generate(level, fastrand::u64(..));
        self.runner = Some(Box::new(Runner::for_sight(&m, setting, unlocked)));
    }

    pub fn review_due(&self) -> usize {
        crate::review_session::due_count(&self.progress, &self.units, progress::today_num())
    }
}

/// Give old progress files a review schedule for lessons they already completed.
pub fn backfill(p: &mut Progress) {
    let done = p.completed.clone();
    review::backfill_lessons(&mut p.review, &done, progress::today_num());
}

/// Record review data when a run finishes.
pub fn on_run_finished(p: &mut Progress, r: &Runner) {
    let today = progress::today_num();
    let tags: Vec<Option<String>> = match &r.kind {
        RunKind::Drill(_) => r.lesson.steps.iter().map(crate::drills::tag_of).collect(),
        RunKind::Review => r.tags.clone().unwrap_or_default(),
        RunKind::Sight(_) => {
            p.sight.played += 1;
            vec![]
        }
        _ => vec![],
    };
    for (i, t) in tags.iter().enumerate() {
        if let (Some(tag), Some(Some(ok))) = (t, r.results.get(i)) {
            review::record_tag(&mut p.review, tag, *ok, today);
        }
    }
    p.save();
}

/// Demo data for snapshots: some weak items that are due.
pub fn seed_snapshot(p: &mut Progress) {
    let t = progress::today_num();
    for (k, misses) in [("note:treble:G4", 2), ("note:bass:F3", 1), ("interval:5th", 2), ("keysig:-3", 1), ("chord:Minor", 1)] {
        for _ in 0..misses {
            review::record_item(&mut p.review, k, false, t - 5);
        }
    }
    let done = p.completed.clone();
    review::backfill_lessons(&mut p.review, &done, t - 10);
}

/// Snapshot helper: play the current melody through the runner with MIDI-like velocities.
pub fn demo_play(r: &mut Runner, audio: &crate::audio::Audio) {
    let targets: Vec<Vec<u8>> = match &r.lesson.steps[r.step] {
        crate::curriculum::Step::Play(p) => p.targets.clone(),
        _ => return,
    };
    let t0 = Instant::now();
    let mut evs = Vec::new();
    for (i, tg) in targets.iter().enumerate() {
        let jitter = if (4..7).contains(&i) { -0.12 * (i as f64 - 3.0) } else { 0.0 };
        let at = t0 + Duration::from_secs_f64((0.7 * i as f64 + jitter + 1.0).max(0.0));
        let vel = if (3..6).contains(&i) { 0.9 } else { 0.55 + 0.03 * (i % 3) as f32 };
        for &m in tg {
            evs.push(NoteEvt { midi: m, down: true, vel, at, src: Source::Midi });
        }
    }
    r.on_events(&evs, audio);
}

/// "REVIEW · N DUE" card for Today.
pub fn review_card(ui: &mut Ui, due: usize, act: &mut Option<Act>) {
    let p = pal();
    theme::card(ui, |ui| {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::new(56.0, 40.0), Sense::hover());
            let txt = format!("{}", due.min(99));
            theme::dot_text(ui.painter(), Pos2::new(r.left(), r.center().y - theme::dot_height(4.0) / 2.0), &txt, 4.0, if due > 0 { p.accent } else { p.muted }, None);
            ui.vertical(|ui| {
                ui.set_width((ui.available_width() - 150.0).max(160.0));
                ui.label(caption(&format!("REVIEW  ·  {} DUE", due)));
                ui.add_space(2.0);
                if due > 0 {
                    ui.label(theme::title("Revisit what you missed", 17.0));
                    ui.label(theme::muted("Weak notes, intervals and older lessons, spaced out so they stick.").size(13.0));
                } else {
                    ui.label(theme::title("Nothing due right now", 17.0));
                    ui.label(theme::muted("Mistakes in drills come back here at the right time.").size(13.0));
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let kind = if due > 0 { PillKind::Accent } else { PillKind::Outline };
                if Pill::new("START").small().kind(kind).width(90.0).show(ui).clicked() {
                    *act = Some(Act::Review);
                }
            });
        });
    });
}

/// REVIEW and SIGHT-READING cards at the top of Practice.
pub fn practice_extras(ui: &mut Ui, due: usize, setting: &mut u8, unlocked: u8, act: &mut Option<Act>) {
    ui.columns(2, |cols| {
        theme::card(&mut cols[0], |ui| {
            ui.set_min_height(150.0);
            ui.label(caption(&format!("SPACED REVIEW  ·  {} DUE", due)));
            ui.add_space(4.0);
            ui.label(theme::title("Review", 18.0));
            ui.label(theme::muted("A short mixed session from your weak spots and older lessons.").size(13.5));
            ui.add_space(10.0);
            if Pill::new("START").kind(PillKind::Accent).small().show(ui).clicked() {
                *act = Some(Act::Review);
            }
        });
        theme::card(&mut cols[1], |ui| {
            ui.set_min_height(150.0);
            let lv = if *setting == 0 { unlocked } else { *setting };
            ui.label(caption(&format!("LEVEL {} OF {}  ·  {}", lv, sightread::max_level(), sightread::level(lv).name)));
            ui.add_space(4.0);
            ui.label(theme::title("Sight-reading", 18.0));
            ui.label(theme::muted("Endless fresh melodies at your level.").size(13.5));
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                if Pill::new("AUTO").small().selected(*setting == 0).show(ui).clicked() {
                    *setting = 0;
                }
                for n in 1..=sightread::max_level() {
                    if Pill::new(&n.to_string()).small().selected(*setting == n).show(ui).clicked() {
                        *setting = n;
                    }
                }
            });
            ui.add_space(8.0);
            if Pill::new("START").kind(PillKind::Accent).small().show(ui).clicked() {
                *act = Some(Act::Sight(*setting));
            }
        });
    });
    ui.add_space(8.0);
    ui.columns(2, |cols| {
        for (col, (title, cap, blurb, screen)) in cols.iter_mut().zip([
            ("Play by ear", "SEVEN LEVELS", "Hear a short phrase and play it back, then see it written.", crate::app::Screen::Ear),
            ("Improvise", "NO SCORE", "Play freely over a looping backing with the safe keys lit.", crate::app::Screen::Improv),
        ]) {
            theme::card(col, |ui| {
                ui.set_min_height(110.0);
                ui.label(caption(cap));
                ui.add_space(4.0);
                ui.label(theme::title(title, 18.0));
                ui.label(theme::muted(blurb).size(13.5));
                ui.add_space(8.0);
                if Pill::new("OPEN").kind(PillKind::Accent).small().show(ui).clicked() {
                    *act = Some(Act::Nav(screen));
                }
            });
        }
    });
    ui.add_space(8.0);
    theme::card(ui, |ui| {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::new(64.0, 40.0), Sense::hover());
            theme::dot_text(ui.painter(), Pos2::new(r.left(), r.center().y - theme::dot_height(4.0) / 2.0), "75", 4.0, pal().accent, None);
            ui.vertical(|ui| {
                ui.set_width((ui.available_width() - 170.0).max(200.0));
                ui.label(caption("MOCK THEORY PAPERS  ·  GRADES 1 TO 5"));
                ui.add_space(2.0);
                ui.label(theme::title("Exams", 18.0));
                ui.label(theme::muted("ABRSM-style papers marked out of 75: rhythm, clefs, keys, intervals, chords, terms and a short score. Full or 15-minute, timed or not.").size(13.0));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if Pill::new("OPEN EXAMS").kind(PillKind::Accent).small().show(ui).clicked() {
                    *act = Some(Act::Nav(crate::app::Screen::Exam));
                }
            });
        });
    });
    ui.add_space(8.0);
}
