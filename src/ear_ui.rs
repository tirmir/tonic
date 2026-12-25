//! The PLAY BY EAR screen.

use crate::app::{App, Screen};
use crate::audio::{Action, Audio};
use crate::ear::{self, Judged, Phrase, LEVELS};
use crate::input::NoteEvt;
use crate::music::SpelledNote;
use crate::progress::{self, Progress};
use crate::review;
use crate::score::{Clef, Event, Score};
use crate::screens::{page, page_head};
use crate::staff_view::{self, StaffOpts};
use crate::theme::{self, caption, pal, Pill, PillKind};
use eframe::egui::{self, Margin, Sense, Stroke, Ui, Vec2};
use std::time::{Duration, Instant};

pub struct EarState {
    level: usize,
    seed: u64,
    phrase: Option<Phrase>,
    played: Vec<(f64, u8)>,
    replays: u32,
    judged: Option<Judged>,
    origin: Instant,
    /// Keys pressed before this are part of listening, not answering.
    listening_until: Instant,
    /// (phrases right, phrases answered) this visit.
    tally: (u32, u32),
}

impl Default for EarState {
    fn default() -> Self {
        let now = Instant::now();
        EarState { level: 0, seed: 0, phrase: None, played: vec![], replays: 0, judged: None, origin: now, listening_until: now, tally: (0, 0) }
    }
}

/// The phrase as sound: events and how long they last.
fn sound(p: &Phrase) -> (Vec<(f64, Action)>, f64) {
    let spb = 0.65;
    let mut ev = Vec::new();
    let mut t = 0.1;
    for (i, &n) in p.notes.iter().enumerate() {
        let dur = p.beats[i] as f64 * spb;
        let keys: Vec<u8> = p.chords.get(i).map(|c| c.to_vec()).unwrap_or_else(|| vec![n]);
        for k in keys {
            ev.push((t, Action::On(k, 0.65)));
            ev.push((t + dur * 0.9, Action::Off(k)));
        }
        t += dur;
    }
    ev.push((t + 0.1, Action::End));
    (ev, t)
}

impl EarState {
    fn play(&mut self, audio: &Audio) {
        let Some(p) = &self.phrase else { return };
        let (ev, len) = sound(p);
        audio.play_events(ev);
        self.listening_until = Instant::now() + Duration::from_secs_f64(len);
        self.played.clear();
    }

    fn fresh(&mut self, audio: &Audio, seed: u64) {
        self.seed = seed;
        self.phrase = Some(ear::generate(self.level, seed));
        self.replays = 0;
        self.judged = None;
        self.play(audio);
    }

    pub fn leave(&mut self) {
        self.phrase = None;
        self.judged = None;
        self.played.clear();
    }

    pub fn on_events(&mut self, events: &[NoteEvt], progress: &mut Progress) {
        let Some(p) = self.phrase.clone() else { return };
        for e in events.iter().filter(|e| e.down && !e.is_tap()) {
            if self.judged.is_some() || e.at < self.listening_until {
                continue;
            }
            self.played.push((e.at.duration_since(self.origin).as_secs_f64(), e.midi));
            if self.played.len() == p.notes.len() {
                self.answer(progress);
            }
        }
    }

    fn answer(&mut self, progress: &mut Progress) {
        let Some(p) = &self.phrase else { return };
        let j = ear::judge(p, &self.played);
        let today = progress::today_num();
        for (tag, ok) in ear::review_tags(p, &j) {
            // only misses start a review item; later successes move it on
            if !ok || progress.review.items.contains_key(&tag) {
                review::record_tag(&mut progress.review, &tag, ok, today);
            }
        }
        self.tally.1 += 1;
        self.tally.0 += j.all_right() as u32;
        self.judged = Some(j);
        progress.mark_today();
    }

    pub fn demo(&mut self, scene: &str, audio: &Audio, progress: &mut Progress) {
        self.level = if scene == "ear" { 0 } else { 3 };
        self.fresh(audio, 11);
        if scene == "ear_answered" {
            let mut keys = self.phrase.as_ref().map(|p| p.notes.clone()).unwrap_or_default();
            if let Some(k) = keys.last_mut() {
                *k += 2;
            }
            self.played = keys.into_iter().enumerate().map(|(i, k)| (i as f64, k)).collect();
            self.replays = 1;
            self.answer(progress);
        }
    }
}

/// The phrase written out: shown only once it has been answered.
fn written(p: &Phrase) -> Score {
    let clef = if p.chords.is_empty() { Clef::Treble } else { Clef::Bass };
    let mut s = Score::new(clef, "rq").no_time();
    s.staves[0].events = p
        .notes
        .iter()
        .enumerate()
        .map(|(i, &n)| {
            let keys = p.chords.get(i).map(|c| c.to_vec()).unwrap_or_else(|| vec![n]);
            Event { notes: keys.into_iter().map(|k| SpelledNote::from_midi(k as i32, false)).collect(), beats: p.beats[i], fingers: vec![] }
        })
        .collect();
    s
}

impl App {
    pub fn screen_ear(&mut self, ui: &mut Ui) {
        let p = pal();
        let phrase = self.ear.phrase.clone();
        let hints: Vec<u8> = match (&phrase, &self.ear.judged) {
            (Some(ph), None) if ph.first_given() && self.ear.played.is_empty() => vec![ph.notes[0]],
            _ => vec![],
        };
        egui::Panel::bottom("eardock")
            .resizable(false)
            .frame(egui::Frame::new().fill(p.surface).stroke(Stroke::new(1.0, p.line)).inner_margin(Margin { left: 0, right: 0, top: 10, bottom: 14 }))
            .show(ui, |ui| self.dock(ui, "ear", 48, 84, &[], &hints, 140.0, false, true));
        if Instant::now() < self.ear.listening_until {
            ui.ctx().request_repaint_after(Duration::from_millis(50));
        }
        let audio = &self.audio;
        let st = &mut self.ear;
        let mut back = false;
        let seed = fastrand::u64(..);
        egui::CentralPanel::default().frame(egui::Frame::new().fill(p.bg)).show(ui, |ui| {
            page(ui, |ui| {
                back = Pill::new("← PRACTICE").small().show(ui).clicked();
                page_head(ui, "LISTEN, THEN PLAY IT BACK", "PLAY BY EAR");
                ui.horizontal_wrapped(|ui| {
                    for (i, l) in LEVELS.iter().enumerate() {
                        if Pill::new(&format!("{}  {}", i + 1, l.0.to_uppercase())).small().selected(st.level == i).show(ui).clicked() && st.level != i {
                            st.level = i;
                            st.leave();
                            audio.stop();
                        }
                    }
                });
                ui.add_space(10.0);
                let mut answered = false;
                theme::card(ui, |ui| {
                    ui.label(caption(&format!("LEVEL {} OF {}  ·  {} OF {} RIGHT THIS VISIT", st.level + 1, LEVELS.len(), st.tally.0, st.tally.1)));
                    ui.add_space(4.0);
                    ui.label(theme::body(LEVELS[st.level].1));
                    ui.add_space(10.0);
                    let Some(ph) = st.phrase.clone() else {
                        if Pill::new("PLAY ME A PHRASE").kind(PillKind::Accent).show(ui).clicked() {
                            st.fresh(audio, seed);
                        }
                        return;
                    };
                    ui.horizontal(|ui| {
                        if Pill::new("▶ PLAY IT AGAIN").small().show(ui).clicked() {
                            st.replays += (st.judged.is_none()) as u32;
                            st.play(audio);
                        }
                        if Pill::new("HOME NOTE").small().show(ui).clicked() {
                            audio.play_chord(&[ph.home()], 0.6, 1.0);
                            st.listening_until = Instant::now() + Duration::from_secs_f64(1.0);
                        }
                        if st.judged.is_none() && Pill::new("↺ CLEAR MY NOTES").small().enabled(!st.played.is_empty()).show(ui).clicked() {
                            st.played.clear();
                        }
                        if Pill::new("NEXT PHRASE").small().kind(if st.judged.is_some() { PillKind::Accent } else { PillKind::Outline }).show(ui).clicked() {
                            st.fresh(audio, seed);
                        }
                    });
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        for i in 0..ph.notes.len() {
                            let (r, _) = ui.allocate_exact_size(Vec2::new(20.0, 20.0), Sense::hover());
                            match &st.judged {
                                Some(j) => {
                                    ui.painter().circle_filled(r.center(), 6.0, if j.right[i] { p.text } else { p.accent });
                                }
                                None if i < st.played.len() => {
                                    ui.painter().circle_filled(r.center(), 6.0, p.muted);
                                }
                                None => {
                                    ui.painter().circle_stroke(r.center(), 5.0, Stroke::new(1.0, p.muted));
                                }
                            }
                        }
                        ui.add_space(8.0);
                        let what = if st.judged.is_some() { "" } else if Instant::now() < st.listening_until { "LISTEN" } else { "YOUR TURN" };
                        ui.label(caption(what));
                        if st.replays > 0 {
                            ui.label(caption(&format!("REPLAYS: {}", st.replays)));
                        }
                    });
                    answered = st.judged.is_some();
                });
                if let (true, Some(ph), Some(j)) = (answered, st.phrase.clone(), st.judged.clone()) {
                    ui.add_space(10.0);
                    theme::card(ui, |ui| {
                        let verdict = if j.all_right() {
                            if st.replays == 0 { "Right, first time." } else { "Right." }
                        } else if j.right.iter().all(|&r| r) {
                            "The notes are right. Listen again for the rhythm."
                        } else {
                            "Not quite. Play it again while you read it."
                        };
                        ui.label(theme::title(verdict, 18.0));
                        let res: Vec<Option<bool>> = j.right.iter().map(|&r| Some(r)).collect();
                        staff_view::show(ui, &written(&ph), &StaffOpts::new("ear").ls(11.0).results(&res).labels(ph.chords.is_empty()));
                    });
                } else {
                    ui.add_space(10.0);
                    ui.label(theme::muted("The notes are written out after you answer.").size(12.5));
                }
            });
        });
        if back {
            audio.stop();
            st.leave();
            self.pending = Some(crate::app::Act::Nav(Screen::Practice));
        }
    }
}
