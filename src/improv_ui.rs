//! The IMPROVISE screen: a looping backing and the safe keys lit underneath.

use crate::app::{App, Screen};
use crate::audio::Audio;
use crate::improv::*;
use crate::screens::{page, page_head};
use crate::theme::{self, caption, pal, Pill, PillKind};
use eframe::egui::{self, Align2, CornerRadius, Margin, Sense, Stroke, StrokeKind, Ui, Vec2};
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct ImprovState {
    pick: usize,
    bpm: u32,
    click: bool,
    three: bool,
    hint: usize,
    started: Option<Instant>,
    recording: bool,
    saved: Option<String>,
    from_piano: bool,
}

impl ImprovState {
    fn backing(&self) -> &'static Backing {
        &BACKINGS[self.pick.min(BACKINGS.len() - 1)]
    }
    fn tempo(&self) -> u32 {
        if self.bpm == 0 { self.backing().bpm } else { self.bpm }
    }
    pub fn playing(&self) -> bool {
        self.started.is_some()
    }
    pub fn came_from_piano(&mut self, yes: bool) {
        self.from_piano = yes;
    }
    fn start(&mut self, audio: &Audio) {
        audio.play_events(events(self.backing(), self.tempo(), self.click));
        self.started = Some(Instant::now());
    }
    fn stop(&mut self, audio: &Audio) {
        if self.started.take().is_some() {
            audio.stop();
        }
    }
    fn bar(&self, audio: &Audio) -> usize {
        audio.seq_index().unwrap_or(0) % self.backing().bars.len()
    }
    pub fn demo(&mut self, audio: &Audio) {
        self.pick = 0;
        self.hint = 1;
        self.three = true;
        self.start(audio);
    }
}

impl App {
    /// Stop the backing (and keep any recording) when the screen is left.
    pub fn leave_improv(&mut self) {
        if self.improv.recording {
            self.improv.recording = false;
            self.rec.stop(&self.audio, true);
        }
        self.improv.stop(&self.audio);
    }

    pub fn screen_improv(&mut self, ui: &mut Ui) {
        let p = pal();
        if let Some(t) = self.improv.started {
            if !self.audio.seq_active() && t.elapsed() > Duration::from_millis(500) {
                self.improv.started = None;
            }
            ui.ctx().request_repaint_after(Duration::from_millis(33));
        }
        let b = self.improv.backing();
        let bar = self.improv.bar(&self.audio);
        let (lit, hints) = marks(b, bar, self.improv.three, 48, 84);
        let show: Vec<(u8, String)> = lit.into_iter().map(|m| (m, String::new())).collect();
        egui::Panel::bottom("impdock")
            .resizable(false)
            .frame(egui::Frame::new().fill(p.surface).stroke(Stroke::new(1.0, p.line)).inner_margin(Margin { left: 0, right: 0, top: 10, bottom: 14 }))
            .show(ui, |ui| self.dock(ui, "imp", 48, 84, &show, &hints, 140.0, b.flats, true));

        let audio = &self.audio;
        let st = &mut self.improv;
        let (mut back, mut record) = (false, false);
        egui::CentralPanel::default().frame(egui::Frame::new().fill(p.bg)).show(ui, |ui| {
            page(ui, |ui| {
                back = Pill::new(if st.from_piano { "← PIANO" } else { "← PRACTICE" }).small().show(ui).clicked();
                page_head(ui, "NO WRONG ANSWERS  ·  NOTHING IS SCORED", "IMPROVISE");
                let mut restart = false;
                ui.horizontal_wrapped(|ui| {
                    for (i, x) in BACKINGS.iter().enumerate() {
                        if Pill::new(&if x.name.contains("-vi-") { x.name.to_string() } else { x.name.to_uppercase() }).as_written().small().selected(st.pick == i).show(ui).clicked() && st.pick != i {
                            st.pick = i;
                            st.bpm = 0;
                            restart = st.playing();
                        }
                    }
                });
                ui.add_space(8.0);
                theme::card(ui, |ui| {
                    ui.label(theme::body(st.backing().blurb));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if st.playing() {
                            if Pill::new("■ STOP").kind(PillKind::Accent).width(120.0).show(ui).clicked() {
                                st.stop(audio);
                            }
                        } else if Pill::new("▶ START").kind(PillKind::Accent).width(120.0).show(ui).clicked() {
                            st.start(audio);
                        }
                        ui.add_space(10.0);
                        let bpm = st.tempo();
                        if Pill::new("−").small().show(ui).clicked() {
                            st.bpm = bpm.saturating_sub(4).max(40);
                            restart = st.playing();
                        }
                        ui.label(caption(&format!("{} BPM", st.tempo())));
                        if Pill::new("+").small().show(ui).clicked() {
                            st.bpm = (bpm + 4).min(160);
                            restart = st.playing();
                        }
                        ui.add_space(10.0);
                        if Pill::new("CLICK").small().selected(st.click).show(ui).clicked() {
                            st.click = !st.click;
                            restart = st.playing();
                        }
                        if Pill::new(if st.recording { "● STOP RECORDING" } else { "● RECORD MY PLAYING" }).small().selected(st.recording).show(ui).clicked() {
                            record = true;
                        }
                    });
                    if let Some(s) = &st.saved {
                        ui.label(theme::muted(s).size(12.5));
                    }
                    ui.add_space(12.0);
                    // the chart: one box per bar, the current one filled
                    let bars = st.backing().bars;
                    let now = st.playing().then(|| st.bar(audio));
                    for (row, chunk) in bars.chunks(4).enumerate() {
                        ui.horizontal(|ui| {
                            for (i, sym) in chunk.iter().enumerate() {
                                let on = now == Some(row * 4 + i);
                                let (r, _) = ui.allocate_exact_size(Vec2::new(110.0, 34.0), Sense::hover());
                                ui.painter().rect_filled(r, CornerRadius::same(8), if on { p.accent } else { p.raised });
                                ui.painter().rect_stroke(r, CornerRadius::same(8), Stroke::new(1.0, p.line), StrokeKind::Inside);
                                let text = if st.backing().style == Style::Drone { "C + G" } else { sym };
                                ui.painter().text(r.center(), Align2::CENTER_CENTER, text, egui::FontId::proportional(15.0), if on { egui::Color32::WHITE } else { p.text });
                            }
                        });
                    }
                });
                ui.add_space(10.0);
                theme::card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(caption(&format!("SAFE NOTES: {}", st.backing().scale)));
                        ui.add_space(8.0);
                        if Pill::new("ONLY THREE NOTES").small().selected(st.three).show(ui).clicked() {
                            st.three = !st.three;
                        }
                    });
                    ui.label(theme::muted("Tinted keys are safe. A dot marks a note of the chord sounding now: land on one of those to sound settled.").size(13.0));
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if Pill::new("GIVE ME AN IDEA").small().show(ui).clicked() {
                            st.hint = (st.hint + 1) % HINTS.len();
                            // the three-note idea narrows the lit keys to match
                            st.three = st.hint == 1;
                        }
                        ui.label(theme::body(HINTS[st.hint]));
                    });
                });
                if restart {
                    st.start(audio);
                }
            });
        });
        if record {
            if self.improv.recording {
                self.improv.recording = false;
                let n = self.rec.takes.len();
                self.rec.stop(&self.audio, true);
                self.improv.saved = Some(if self.rec.takes.len() > n { "Saved. Play it back under PIANO, RECORD (your notes only).".into() } else { "Nothing was played.".into() });
            } else {
                self.rec.load();
                let metro = std::mem::replace(&mut self.rec.metro, false);
                self.rec.start(&self.audio, self.sustain || self.pedal_last);
                self.rec.metro = metro;
                self.improv.recording = true;
                self.improv.saved = None;
            }
        }
        if back {
            let to = if self.improv.from_piano { Screen::Piano } else { Screen::Practice };
            self.pending = Some(crate::app::Act::Nav(to));
        }
    }
}
