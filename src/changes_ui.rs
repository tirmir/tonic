//! The CHORD CHANGES screen: pick a pair, a loop or the changes of a song, then drill them.

use crate::app::{App, Screen};
use crate::audio::{Action, Audio};
use crate::changes::*;
use crate::input::NoteEvt;
use crate::progress::{self, Progress};
use crate::screens::{page, page_head};
use crate::singsongs::{self, parse_chord};
use crate::theme::{self, caption, caption_col, pal, DotState, Pill, PillKind};
use eframe::egui::{self, Align2, CornerRadius, Margin, Pos2, Sense, Stroke, Ui, Vec2};
use std::time::Instant;

const COUNT_IN: f64 = 4.0;

#[derive(Clone, Copy, PartialEq, Default)]
pub enum Mode {
    #[default]
    OneMinute,
    InTime,
}

#[derive(Default)]
enum Run {
    #[default]
    Idle,
    /// The clock starts when the first chord is down.
    Minute(Box<Minute>, Option<Instant>),
    Timed(Box<InTime>, Instant, f32),
}

#[derive(Default)]
pub struct ChangesState {
    /// The chords being drilled; empty = the list.
    set: Vec<String>,
    voiced: Vec<Voicing>,
    song: Option<&'static str>,
    mode: Mode,
    bpm: u32,
    run: Run,
    result: Option<String>,
    feedback: Option<(String, bool)>,
}

fn secs(at: Instant, base: Instant) -> f64 {
    if at >= base {
        at.duration_since(base).as_secs_f64()
    } else {
        -base.duration_since(at).as_secs_f64()
    }
}

impl ChangesState {
    pub fn open(&mut self, chords: Vec<String>) {
        self.voiced = voicings(&chords);
        self.set = chords;
        self.run = Run::Idle;
        self.result = None;
        self.feedback = None;
        if self.bpm == 0 {
            self.bpm = 60;
        }
    }

    pub fn home(&mut self) {
        self.set.clear();
        self.run = Run::Idle;
        self.result = None;
    }

    pub fn running(&self) -> bool {
        !matches!(self.run, Run::Idle)
    }

    /// On the list of sets, not inside one.
    pub fn at_list(&self) -> bool {
        self.set.is_empty()
    }

    fn start(&mut self, audio: &Audio) {
        self.result = None;
        self.feedback = None;
        match self.mode {
            Mode::OneMinute => {
                audio.stop();
                self.run = Run::Minute(Box::new(Minute::new(self.voiced.clone())), None);
            }
            Mode::InTime => {
                let r = InTime::new(self.voiced.clone());
                let bpm = self.bpm as f32;
                let spb = 60.0 / bpm as f64;
                let beats = (COUNT_IN + r.end()) as usize;
                let mut ev: Vec<(f64, Action)> = (0..beats).map(|i| (i as f64 * spb, Action::Click(i % 4 == 0))).collect();
                ev.push((beats as f64 * spb + 0.3, Action::End));
                audio.play_events(ev);
                self.run = Run::Timed(Box::new(r), Instant::now(), bpm);
            }
        }
    }

    fn stop(&mut self, audio: &Audio) {
        audio.stop();
        self.run = Run::Idle;
    }

    pub fn on_events(&mut self, events: &[NoteEvt]) {
        for e in events.iter().filter(|e| !e.is_tap()) {
            match &mut self.run {
                Run::Idle => {}
                Run::Minute(m, t0) => {
                    if !e.down {
                        m.release(e.midi);
                        continue;
                    }
                    let t = t0.map(|t0| secs(e.at, t0)).unwrap_or(0.0);
                    if t > MINUTE {
                        continue;
                    }
                    let name = m.set[m.at].chord.name.clone();
                    if let Some(clean) = m.press(t, e.midi) {
                        t0.get_or_insert(e.at);
                        self.feedback = Some(if clean { (format!("✓ {name}"), true) } else { (format!("{name}, with a wrong note on the way"), false) });
                    }
                }
                Run::Timed(r, t0, bpm) => {
                    if !e.down {
                        r.release(e.midi);
                        continue;
                    }
                    let t = secs(e.at, *t0);
                    r.press(t, t * *bpm as f64 / 60.0 - COUNT_IN, e.midi);
                }
            }
        }
    }

    /// Finish a run whose time is up and record it.
    fn tick(&mut self, progress: &mut Progress) {
        let name = set_name(&self.set);
        match &mut self.run {
            Run::Idle => {}
            Run::Minute(m, t0) => {
                if t0.map(|t| t.elapsed().as_secs_f64() >= MINUTE).unwrap_or(false) {
                    let new = progress.history.change(&name, m.clean, progress::today_num());
                    progress.mark_today();
                    self.result = Some(format!("{} clean changes in one minute ({} in all).{}", m.clean, m.changes, if new { " A new best." } else { "" }));
                    self.run = Run::Idle;
                }
            }
            Run::Timed(r, t0, bpm) => {
                let beat = t0.elapsed().as_secs_f64() * *bpm as f64 / 60.0 - COUNT_IN;
                r.advance(beat);
                if beat >= r.end() {
                    let (a, b) = r.score(STAGES[0]);
                    let (c, d) = r.score(STAGES[1]);
                    self.result = Some(format!("On time: {a} of {b} every 4 beats, {c} of {d} every 2 beats, at {} BPM.", *bpm as u32));
                    if r.hit.iter().any(|h| *h == Some(true)) {
                        progress.mark_today();
                    }
                    self.run = Run::Idle;
                }
            }
        }
    }

    /// (current chord, next chord) as indexes into the voicings.
    fn now(&self) -> (usize, usize) {
        let n = self.voiced.len().max(1);
        let at = match &self.run {
            Run::Idle => 0,
            Run::Minute(m, _) => m.at,
            Run::Timed(r, t0, bpm) => {
                let beat = t0.elapsed().as_secs_f64() * *bpm as f64 / 60.0 - COUNT_IN;
                r.slots.iter().rposition(|s| s.start <= beat).map(|i| r.slots[i].chord).unwrap_or(0)
            }
        };
        (at, (at + 1) % n)
    }

    pub fn demo(&mut self, scene: &str, audio: &Audio) {
        match scene {
            "changes" => {
                self.home();
                self.song = Some("resham");
            }
            "changes_run" => {
                self.open(vec!["C".into(), "G".into(), "Am".into(), "F".into()]);
                self.start(audio);
                if let Run::Minute(m, t0) = &mut self.run {
                    for _ in 0..6 {
                        let keys = m.set[m.at].midis.clone();
                        for k in &keys {
                            m.press(0.0, *k);
                        }
                        for k in keys {
                            m.release(k);
                        }
                    }
                    *t0 = Some(Instant::now() - std::time::Duration::from_secs(22));
                }
                self.feedback = Some(("✓ G".into(), true));
            }
            _ => {
                self.open(vec!["C".into(), "Am".into()]);
                self.mode = Mode::InTime;
                self.result = Some("On time: 7 of 8 every 4 beats, 5 of 8 every 2 beats, at 60 BPM.".into());
            }
        }
    }
}

/// A clickable row: dot, title, detail, right-hand note.
fn row(ui: &mut Ui, state: DotState, title: &str, detail: &str, right: &str, flag: bool) -> bool {
    let p = pal();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 46.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(10), p.raised);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    theme::status_dot(ui.painter(), Pos2::new(rect.left() + 20.0, rect.center().y), state, 5.0);
    ui.painter().text(Pos2::new(rect.left() + 42.0, rect.center().y), Align2::LEFT_CENTER, title, egui::FontId::proportional(16.0), p.text);
    ui.painter().text(Pos2::new(rect.left() + 190.0, rect.center().y), Align2::LEFT_CENTER, detail, egui::FontId::proportional(12.5), p.muted);
    theme::paint_label(ui.painter(), Pos2::new(rect.right() - 16.0, rect.center().y), Align2::RIGHT_CENTER, right, 10.5, if flag { p.accent } else { p.muted });
    resp.clicked()
}

fn chord_names(chords: &[String]) -> String {
    chords.iter().filter_map(|c| parse_chord(c)).map(|c| c.name).collect::<Vec<_>>().join("  ·  ")
}

fn set_row(ui: &mut Ui, progress: &Progress, chords: Vec<String>, detail: &str, open: &mut Option<Vec<String>>) {
    let name = set_name(&chords);
    let best = progress.history.changes.get(&name);
    let slow = progress.history.slowest() == Some(name.as_str());
    let right = match best {
        Some(b) if slow => format!("SLOWEST  ·  BEST {b} A MINUTE"),
        Some(b) => format!("BEST {b} A MINUTE"),
        None => "NOT TIMED YET".into(),
    };
    let detail = if detail.is_empty() {
        let v = voicings(&chords);
        let common = if v.len() == 2 { common_tones(&v[0].chord, &v[1].chord) } else { vec![] };
        if common.is_empty() { String::new() } else { format!("keep {}", common.join(" and ")) }
    } else {
        detail.to_string()
    };
    let state = if best.is_some() { DotState::Done } else { DotState::Todo };
    if row(ui, state, &chord_names(&chords), &detail, &right, slow) {
        *open = Some(chords);
    }
}

impl App {
    pub fn screen_changes(&mut self, ui: &mut Ui) {
        let p = pal();
        self.changes.tick(&mut self.progress);
        if self.changes.running() {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
        }
        if self.changes.set.is_empty() {
            let mut open = None;
            let mut back = false;
            let progress = &self.progress;
            let song = &mut self.changes.song;
            egui::CentralPanel::default().frame(egui::Frame::new().fill(p.bg)).show(ui, |ui| {
                page(ui, |ui| {
                    back = Pill::new("← TECHNIQUE").small().show(ui).clicked();
                    page_head(ui, "ANY INVERSION COUNTS  ·  MOVE AS LITTLE AS YOU CAN", "CHORD CHANGES");
                    ui.label(caption("PAIRS"));
                    theme::card(ui, |ui| {
                        for (a, b) in PAIRS {
                            set_row(ui, progress, vec![a.into(), b.into()], "", &mut open);
                        }
                    });
                    ui.add_space(12.0);
                    ui.label(caption("LOOPS OF FOUR"));
                    theme::card(ui, |ui| {
                        for l in LOOPS {
                            set_row(ui, progress, l.iter().map(|s| s.to_string()).collect(), "round and round", &mut open);
                        }
                    });
                    ui.add_space(12.0);
                    ui.label(caption("PRACTISE THE CHANGES IN THIS SONG"));
                    theme::card(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            for s in singsongs::SONGS {
                                if Pill::new(&s.title.to_uppercase()).small().selected(*song == Some(s.id)).show(ui).clicked() {
                                    *song = Some(s.id);
                                }
                            }
                        });
                        if let Some(s) = song.and_then(singsongs::find) {
                            ui.add_space(8.0);
                            for (a, b, times) in song_pairs(s) {
                                let detail = if times == 1 { "once in the chart".to_string() } else { format!("{times} times in the chart") };
                                set_row(ui, progress, vec![a, b], &detail, &mut open);
                            }
                        }
                    });
                });
            });
            if let Some(c) = open {
                self.changes.open(c);
            }
            if back {
                self.pending = Some(crate::app::Act::Nav(Screen::Technique));
            }
            return;
        }

        // ---- one set -----------------------------------------------------------------
        let (at, next) = self.changes.now();
        let voiced = self.changes.voiced.clone();
        let cur = voiced[at].clone();
        let fingers: Vec<(u8, u8)> = cur.midis.iter().zip(&cur.fingers).map(|(&m, &f)| (m, f)).collect();
        self.dock_fingers = if self.progress.settings.fingers { fingers } else { vec![] };
        let show: Vec<(u8, String)> = voiced[next].midis.iter().map(|&m| (m, String::new())).collect();
        let hints = cur.midis.clone();
        // the chord under the hand first, then the one coming
        let flats = chords_prefer_flats([&cur.chord, &voiced[next].chord]);
        egui::Panel::bottom("chgdock")
            .resizable(false)
            .frame(egui::Frame::new().fill(p.surface).stroke(Stroke::new(1.0, p.line)).inner_margin(Margin { left: 0, right: 0, top: 10, bottom: 14 }))
            .show(ui, |ui| self.dock(ui, "chg", 48, 84, &show, &hints, 130.0, flats, true));
        self.dock_fingers.clear();

        let (mut back, mut start, mut stop) = (false, false, false);
        let progress = &self.progress;
        let audio = &self.audio;
        let st = &mut self.changes;
        egui::CentralPanel::default().frame(egui::Frame::new().fill(p.bg)).show(ui, |ui| {
            page(ui, |ui| {
                back = Pill::new("← CHORD CHANGES").small().show(ui).clicked();
                ui.add_space(6.0);
                ui.label(theme::title(&chord_names(&st.set), 24.0));
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let idle = !st.running();
                    for (m, name) in [(Mode::OneMinute, "ONE MINUTE"), (Mode::InTime, "IN TIME: EVERY 4, THEN 2 BEATS")] {
                        if Pill::new(name).small().selected(st.mode == m).enabled(idle).show(ui).clicked() {
                            st.mode = m;
                            st.result = None;
                        }
                    }
                    if st.mode == Mode::InTime {
                        ui.add_space(10.0);
                        if Pill::new("−").small().enabled(idle).show(ui).clicked() {
                            st.bpm = st.bpm.saturating_sub(4).max(40);
                        }
                        ui.label(caption(&format!("{} BPM", st.bpm)));
                        if Pill::new("+").small().enabled(idle).show(ui).clicked() {
                            st.bpm = (st.bpm + 4).min(160);
                        }
                    }
                    ui.add_space(10.0);
                    if idle {
                        start = Pill::new("START").kind(PillKind::Accent).small().show(ui).clicked();
                    } else {
                        stop = Pill::new("STOP").small().show(ui).clicked();
                    }
                });
                ui.add_space(10.0);
                theme::card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.set_width(230.0);
                            ui.label(caption("PLAY NOW"));
                            ui.add_space(6.0);
                            chord_label(ui, &voiced[at].chord.name, 8.0, p.accent);
                        });
                        ui.vertical(|ui| {
                            ui.set_width(150.0);
                            ui.label(caption("THEN"));
                            ui.add_space(6.0);
                            chord_label(ui, &voiced[next].chord.name, 5.0, p.muted);
                        });
                        ui.vertical(|ui| {
                            let line = match &st.run {
                                Run::Idle => {
                                    let best = progress.history.changes.get(&set_name(&st.set));
                                    best.map(|b| format!("BEST {b} CLEAN CHANGES A MINUTE")).unwrap_or_else(|| "NOT TIMED YET".into())
                                }
                                Run::Minute(m, t0) => match t0 {
                                    None => "PLAY THE FIRST CHORD TO START THE CLOCK".into(),
                                    Some(t) => format!("{} S LEFT  ·  {} CLEAN  ·  {} CHANGES", (MINUTE - t.elapsed().as_secs_f64()).ceil().max(0.0), m.clean, m.changes),
                                },
                                Run::Timed(r, t0, bpm) => {
                                    let beat = t0.elapsed().as_secs_f64() * *bpm as f64 / 60.0 - COUNT_IN;
                                    if beat < 0.0 {
                                        format!("COUNT IN  ·  {}", (COUNT_IN + beat).floor() as i32 + 1)
                                    } else {
                                        let every = r.slots.iter().rfind(|s| s.start <= beat).map(|s| s.beats).unwrap_or(4);
                                        let on = r.hit.iter().skip(1).filter(|h| **h == Some(true)).count();
                                        format!("EVERY {every} BEATS  ·  {on} ON TIME")
                                    }
                                }
                            };
                            ui.label(caption(&line));
                            if let Some((text, good)) = &st.feedback {
                                ui.label(theme::title(text, 17.0).color(if *good { p.text } else { p.accent }));
                            }
                            if let Some(r) = &st.result {
                                ui.add_space(4.0);
                                ui.label(theme::body(r));
                            }
                        });
                    });
                });
                ui.add_space(10.0);
                ui.label(caption("SUGGESTED HAND SHAPES  ·  RIGHT HAND, FINGERS 1 (THUMB) TO 5"));
                theme::card(ui, |ui| {
                    for (i, v) in voiced.iter().enumerate() {
                        let notes: Vec<String> = v.midis.iter().map(|&m| crate::music::midi_name(m as i32, chords_prefer_flats([&v.chord]))).collect();
                        let fing: Vec<String> = v.fingers.iter().map(|f| f.to_string()).collect();
                        let common = common_tones(&voiced[(i + voiced.len() - 1) % voiced.len()].chord, &v.chord);
                        ui.horizontal(|ui| {
                            for (w, text, col) in [
                                (80.0, v.chord.name.clone(), if i == at { p.accent } else { p.text }),
                                (170.0, notes.join("  "), p.text),
                                (110.0, format!("fingers {}", fing.join(" ")), p.text),
                                (150.0, inversion_name(v.inversion).to_lowercase(), p.muted),
                            ] {
                                let (r, _) = ui.allocate_exact_size(Vec2::new(w, 24.0), Sense::hover());
                                ui.painter().text(r.left_center(), Align2::LEFT_CENTER, text, egui::FontId::proportional(14.0), col);
                            }
                            if !common.is_empty() {
                                ui.label(caption_col(&format!("KEEP {} DOWN", common.join(" AND ")), p.muted));
                            }
                        });
                    }
                });
                ui.add_space(6.0);
                ui.label(theme::muted("The numbered or dotted keys are the chord to play now; the tinted ones come next. A change is clean when no wrong note sounds on the way.").size(12.5));
            });
        });
        if start {
            st.start(audio);
        }
        if stop {
            st.stop(audio);
        }
        if back {
            st.stop(audio);
            st.home();
        }
    }
}

/// A big chord name that keeps the small "m", so A minor never reads as "AM".
fn chord_label(ui: &mut egui::Ui, name: &str, cell: f32, color: egui::Color32) {
    let size = egui::vec2(crate::sing::chord_width(ui, name, cell), theme::dot_height(cell));
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    crate::sing::paint_chord_big(ui.painter(), rect.min, name, cell, color);
}
