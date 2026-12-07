//! The COMPOSE tab of the Piano screen.

use crate::app::App;
use crate::compose::{self, beats_text, Composition, Saved};
use crate::midifile;
use crate::music::{major_key_name, SpelledNote};
use crate::staff_view::{self, Ghost, StaffOpts};
use crate::takes::{stamps, tilde};
use crate::theme::{self, caption, caption_col, pal, Pill, PillKind};
use eframe::egui::{self, CornerRadius, Margin, Sense, Stroke, Ui, Vec2};
use std::path::PathBuf;
use std::time::Instant;

pub struct CompState {
    pub c: Composition,
    /// Base note value in beats (4, 2, 1 or 0.5).
    pub dur: f32,
    pub dotted: bool,
    /// One-shot accidental for the next note (Some(1) sharp, Some(-1) flat, Some(0) natural).
    pub acc: Option<i8>,
    pub staff: usize,
    undo: Vec<Composition>,
    pub msg: Option<(String, bool)>,
    play: Option<Instant>,
    pub saved: Vec<Saved>,
    loaded: bool,
    pub cur_id: Option<String>,
    pub exported: Option<PathBuf>,
    confirm_clear: bool,
}

impl Default for CompState {
    fn default() -> Self {
        CompState { c: Composition::default(), dur: 1.0, dotted: false, acc: None, staff: 0, undo: vec![], msg: None, play: None, saved: vec![], loaded: false, cur_id: None, exported: None, confirm_clear: false }
    }
}

impl CompState {
    pub fn beats(&self) -> f32 {
        if self.dotted && self.dur < 4.0 && self.dur > 0.5 {
            self.dur * 1.5
        } else {
            self.dur
        }
    }

    fn snapshot(&mut self) {
        self.undo.push(self.c.clone());
        if self.undo.len() > 100 {
            self.undo.remove(0);
        }
        self.exported = None;
        self.confirm_clear = false;
    }

    fn placed(&mut self, a: compose::Added) {
        self.msg = if a.shortened { Some((format!("SHORTENED TO {} BEAT{} TO FIT THE BAR", beats_text(a.beats), if a.beats > 1.0 { "S" } else { "" }), false)) } else { None };
    }

    pub fn place_note(&mut self, n: SpelledNote) {
        self.snapshot();
        let a = self.c.add(self.staff, Some(n), self.beats());
        self.acc = None;
        self.placed(a);
    }

    pub fn place_rest(&mut self) {
        self.snapshot();
        let a = self.c.add(self.staff, None, self.beats());
        self.placed(a);
    }

    /// Step entry from the keyboard (MIDI, on-screen or Mac keys).
    pub fn key_note(&mut self, midi: u8) {
        let flats = match self.acc {
            Some(-1) => true,
            Some(1) => false,
            _ => self.c.key < 0,
        };
        self.place_note(SpelledNote::from_midi(midi as i32, flats));
    }

    pub fn delete(&mut self) {
        if self.c.staves[self.staff].is_empty() {
            return;
        }
        self.snapshot();
        self.c.delete_last(self.staff);
        self.msg = None;
    }

    pub fn undo(&mut self) {
        if let Some(c) = self.undo.pop() {
            self.c = c;
            self.msg = None;
        }
    }

    /// A short tune for snapshots.
    pub fn demo() -> CompState {
        let mut s = CompState::default();
        s.c.name = "MORNING TUNE".into();
        s.c.set_dsl(0, "G4q B4q D5q B4q | A4q C5q E5h | D5e C5e B4e A4e G4q E4q | F#4q A4q D4h | G4h. rq").unwrap();
        s.c.set_key(1);
        s.c.grand = true;
        s.c.set_dsl(1, "G3h D3h | A2h C3h | G2h. rq | D3h D3h | G2h. rq").unwrap();
        s.dur = 1.0;
        s
    }

    pub fn active_notes(&mut self, audio: &crate::audio::Audio) -> Vec<u8> {
        let Some(t0) = self.play else { return vec![] };
        if !audio.seq_active() && t0.elapsed().as_secs_f32() > 0.3 {
            self.play = None;
            return vec![];
        }
        let beat = t0.elapsed().as_secs_f32() * self.c.bpm / 60.0;
        let mut out = vec![];
        for o in self.c.to_score().onsets() {
            for (m, b) in o.notes {
                if o.start <= beat && beat < o.start + b {
                    out.push(m);
                }
            }
        }
        out
    }
}

fn staff_title(i: usize) -> &'static str {
    if i == 0 {
        "TREBLE"
    } else {
        "BASS"
    }
}

impl App {
    pub fn piano_compose(&mut self, ui: &mut Ui) {
        let p = pal();
        if !self.comp.loaded {
            self.comp.loaded = true;
            if !self.progress.dry {
                self.comp.saved = compose::load_all();
            }
        }
        let playing = self.audio.seq_active() && self.comp.play.is_some();
        let mut play_toggle = false;
        let mut exp = false;
        let mut save = false;
        let mut load: Option<usize> = None;
        let mut del_saved: Option<usize> = None;
        let mut new_comp = false;

        // ------------------------------------------------ staff
        let score = self.comp.c.to_score();
        let ghost = Ghost { ends: vec![self.comp.c.staff_beats(0), self.comp.c.staff_beats(1)], beats: self.comp.beats().min(self.comp.c.remaining_in_bar(self.comp.staff)), rest: false, acc: self.comp.acc };
        let hl = if playing { self.audio.seq_index() } else { None };
        let end = self.comp.c.staff_beats(self.comp.staff);
        let ls = if score.staves.len() > 1 { 9.5 } else { 11.0 };
        let pick = theme::card(ui, |ui| {
            let mut o = StaffOpts::new("compose").ls(ls).open_end(true).pick(!playing).highlight(hl).scroll_to(Some(end));
            if !playing {
                o = o.ghost(Some(ghost));
            }
            staff_view::show(ui, &score, &o)
        })
        .inner;
        if let Some(pk) = pick {
            if self.comp.c.grand && pk.staff != self.comp.staff {
                self.comp.staff = pk.staff;
            }
            let note = self.comp.c.note_at(pk.dia, self.comp.acc);
            self.comp.place_note(note);
        }
        ui.add_space(6.0);
        ui.label(caption(if self.comp.c.is_empty() { "CLICK ON THE STAFF TO PLACE A NOTE, OR PLAY KEYS FOR STEP ENTRY" } else { "CLICK TO ADD THE NEXT NOTE  ·  KEYS WORK TOO  ·  BACKSPACE DELETES THE LAST ONE" }));

        // ------------------------------------------------ controls
        ui.add_space(12.0);
        theme::card(ui, |ui| {
            let cs = &mut self.comp;
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                ui.label(caption("VALUE"));
                for (b, name) in [(4.0f32, "WHOLE"), (2.0, "HALF"), (1.0, "QUARTER"), (0.5, "EIGHTH")] {
                    if Pill::new(name).small().selected(cs.dur == b).show(ui).clicked() {
                        cs.dur = b;
                    }
                }
                let dot_ok = cs.dur < 4.0 && cs.dur > 0.5;
                if Pill::new("DOTTED").small().enabled(dot_ok).selected(cs.dotted && dot_ok).show(ui).clicked() {
                    cs.dotted = !cs.dotted;
                }
                if Pill::new("+ REST").small().show(ui).clicked() {
                    cs.place_rest();
                }
                ui.add_space(8.0);
                ui.label(caption("ACCIDENTAL"));
                for (a, name) in [(1i8, "♯"), (-1, "♭"), (0, "♮")] {
                    if Pill::new(name).small().selected(cs.acc == Some(a)).width(34.0).show(ui).clicked() {
                        cs.acc = if cs.acc == Some(a) { None } else { Some(a) };
                    }
                }
                if cs.c.grand {
                    ui.add_space(8.0);
                    ui.label(caption("ENTER ON"));
                    for i in 0..2 {
                        if Pill::new(staff_title(i)).small().selected(cs.staff == i).show(ui).clicked() {
                            cs.staff = i;
                        }
                    }
                }
            });
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                ui.label(caption("KEY"));
                if Pill::new("−").small().enabled(cs.c.key > -5).show(ui).clicked() {
                    cs.snapshot();
                    let k = cs.c.key - 1;
                    cs.c.set_key(k);
                }
                ui.label(caption(&format!("{} MAJOR", major_key_name(cs.c.key))));
                if Pill::new("+").small().enabled(cs.c.key < 5).show(ui).clicked() {
                    cs.snapshot();
                    let k = cs.c.key + 1;
                    cs.c.set_key(k);
                }
                ui.add_space(8.0);
                ui.label(caption("TIME"));
                for t in compose::TIMES {
                    if Pill::new(&format!("{}/{}", t.0, t.1)).small().selected(cs.c.time == t).show(ui).clicked() && cs.c.time != t {
                        cs.snapshot();
                        cs.c.set_time(t);
                    }
                }
                ui.add_space(8.0);
                ui.label(caption("TEMPO"));
                if Pill::new("−").small().show(ui).clicked() {
                    cs.c.bpm = (cs.c.bpm - 4.0).max(40.0);
                }
                ui.label(caption(&format!("{} BPM", cs.c.bpm as i32)));
                if Pill::new("+").small().show(ui).clicked() {
                    cs.c.bpm = (cs.c.bpm + 4.0).min(200.0);
                }
                ui.add_space(8.0);
                if Pill::new("GRAND STAFF").small().selected(cs.c.grand).show(ui).clicked() {
                    cs.snapshot();
                    cs.c.grand = !cs.c.grand;
                    cs.staff = 0;
                }
            });
            ui.add_space(12.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                if Pill::new(if playing { "■ STOP" } else { "▶ PLAY" }).kind(PillKind::Accent).enabled(!cs.c.is_empty()).show(ui).clicked() {
                    play_toggle = true;
                }
                if Pill::new("⌫ DELETE").small().enabled(!cs.c.staves[cs.staff].is_empty()).show(ui).on_hover_text("Remove the last note on the active staff (Backspace)").clicked() {
                    cs.delete();
                }
                if Pill::new("↶ UNDO").small().enabled(!cs.undo.is_empty()).show(ui).clicked() {
                    cs.undo();
                }
                if Pill::new("CLEAR").small().enabled(!cs.c.is_empty()).show(ui).clicked() {
                    cs.confirm_clear = true;
                }
                if cs.confirm_clear {
                    ui.label(caption_col("CLEAR THE WHOLE TUNE?", p.accent));
                    if Pill::new("YES").small().kind(PillKind::Accent).show(ui).clicked() {
                        cs.snapshot();
                        cs.c.clear();
                        cs.confirm_clear = false;
                    }
                    if Pill::new("NO").small().show(ui).clicked() {
                        cs.confirm_clear = false;
                    }
                }
            });
            if let Some((m, ok)) = &cs.msg {
                ui.add_space(8.0);
                ui.label(caption_col(m, if *ok { p.text } else { p.accent }));
            }
        });

        // ------------------------------------------------ bars
        let nbars = self.comp.c.bar_count();
        if nbars > 0 {
            ui.add_space(14.0);
            ui.label(caption("BARS AND CHORDS"));
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                for b in 0..nbars {
                    let (full, status) = self.comp.c.bar_status(b);
                    let chord = self.comp.c.chord_for_bar(b);
                    egui::Frame::new().fill(p.surface).stroke(Stroke::new(1.0, if full { p.line } else { p.accent })).corner_radius(CornerRadius::same(12)).inner_margin(Margin::symmetric(14, 10)).show(ui, |ui| {
                        ui.set_min_width(84.0);
                        ui.label(caption(&format!("BAR {}", b + 1)));
                        ui.label(theme::caption_col(&if full { format!("{} ✓", status) } else { status }, if full { p.muted } else { p.accent }));
                        ui.add_space(2.0);
                        match chord {
                            Some(c) => {
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new(&c.symbol).family(theme::label_family()).size(17.0).color(p.text));
                                    ui.label(egui::RichText::new(c.roman).family(theme::label_family()).size(11.0).color(p.muted));
                                });
                            }
                            None => {
                                ui.label(caption("NO CHORD"));
                            }
                        }
                    });
                }
            });
        }

        // ------------------------------------------------ hints
        ui.add_space(14.0);
        ui.label(caption("THEORY CHECK"));
        ui.add_space(6.0);
        theme::card(ui, |ui| {
            for h in self.comp.c.hints() {
                ui.horizontal_top(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::new(14.0, 20.0), Sense::hover());
                    match h.ok {
                        Some(true) => ui.painter().circle_filled(r.center(), 3.5, p.text),
                        Some(false) => ui.painter().circle_filled(r.center(), 3.5, p.accent),
                        None => ui.painter().circle_stroke(r.center(), 3.0, Stroke::new(1.0, p.muted)),
                    };
                    ui.add(egui::Label::new(theme::body(&h.text).size(14.5)).wrap());
                });
            }
        });

        // ------------------------------------------------ save / load / export
        ui.add_space(14.0);
        ui.label(caption("SAVE AND EXPORT"));
        ui.add_space(6.0);
        theme::card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                ui.label(caption("TITLE"));
                let mut name = self.comp.c.name.clone();
                let r = ui.add(egui::TextEdit::singleline(&mut name).desired_width(220.0).font(egui::FontId::new(13.0, theme::label_family())));
                if r.changed() {
                    self.comp.c.name = name.to_uppercase().chars().take(32).collect();
                }
                if Pill::new("SAVE").small().enabled(!self.comp.c.is_empty()).show(ui).clicked() {
                    save = true;
                }
                if Pill::new("EXPORT .MID").small().enabled(!self.comp.c.is_empty()).show(ui).clicked() {
                    exp = true;
                }
                if Pill::new("NEW").small().show(ui).clicked() {
                    new_comp = true;
                }
            });
            if let Some(path) = self.comp.exported.clone() {
                ui.add_space(10.0);
                theme::hairline(ui);
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.label(caption("EXPORTED"));
                    ui.label(egui::RichText::new(tilde(&path)).family(theme::label_family()).size(12.5).color(p.text));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if Pill::new("REVEAL").small().show(ui).clicked() {
                            midifile::reveal(&path);
                        }
                    });
                });
            }
            if !self.comp.saved.is_empty() {
                ui.add_space(12.0);
                theme::hairline(ui);
                ui.add_space(10.0);
                ui.label(caption("SAVED TUNES"));
                ui.add_space(4.0);
                for (i, s) in self.comp.saved.iter().enumerate() {
                    ui.horizontal(|ui| {
                        let cur = self.comp.cur_id.as_deref() == Some(s.id.as_str());
                        let (r, _) = ui.allocate_exact_size(Vec2::new(14.0, 26.0), Sense::hover());
                        if cur {
                            ui.painter().circle_filled(r.center(), 3.5, p.accent);
                        } else {
                            ui.painter().circle_stroke(r.center(), 3.0, Stroke::new(1.0, p.line));
                        }
                        ui.label(caption_col(&s.name, p.text));
                        ui.label(caption(&format!("{}  ·  {}/{}  ·  {} MAJOR", s.created, s.time.0, s.time.1, major_key_name(s.key))));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if Pill::new("DELETE").small().show(ui).clicked() {
                                del_saved = Some(i);
                            }
                            if Pill::new("LOAD").small().show(ui).clicked() {
                                load = Some(i);
                            }
                        });
                    });
                }
            }
        });

        // ------------------------------------------------ actions
        if play_toggle {
            if playing {
                self.audio.stop();
                self.comp.play = None;
            } else {
                self.audio.play_events(self.comp.c.events());
                self.comp.play = Some(Instant::now());
            }
        }
        if new_comp {
            self.comp.snapshot();
            self.comp.c = Composition::default();
            self.comp.cur_id = None;
            self.comp.msg = None;
        }
        if save {
            let (id, pretty) = match &self.comp.cur_id {
                Some(id) => (id.clone(), self.comp.saved.iter().find(|s| &s.id == id).map(|s| s.created.clone()).unwrap_or_else(|| stamps().1)),
                None => (stamps().0, stamps().1),
            };
            let s = self.comp.c.to_saved(&id, &pretty);
            let res = if self.progress.dry { Ok(()) } else { compose::save(&s) };
            match res {
                Ok(()) => {
                    self.comp.saved.retain(|x| x.id != id);
                    self.comp.saved.insert(0, s);
                    self.comp.cur_id = Some(id);
                    self.comp.msg = Some(("SAVED".to_string(), true));
                }
                Err(e) => self.comp.msg = Some((format!("SAVE FAILED: {}", e), false)),
            }
        }
        if let Some(i) = load {
            if let Some(s) = self.comp.saved.get(i).cloned() {
                match Composition::from_saved(&s) {
                    Ok(c) => {
                        self.comp.snapshot();
                        self.comp.c = c;
                        self.comp.cur_id = Some(s.id.clone());
                        self.comp.staff = 0;
                        self.comp.msg = Some((format!("LOADED {}", s.name), true));
                        self.audio.stop();
                    }
                    Err(e) => self.comp.msg = Some((format!("COULD NOT LOAD: {}", e), false)),
                }
            }
        }
        if let Some(i) = del_saved {
            if i < self.comp.saved.len() {
                let s = self.comp.saved.remove(i);
                if !self.progress.dry {
                    compose::delete(&s.id);
                }
                if self.comp.cur_id.as_deref() == Some(s.id.as_str()) {
                    self.comp.cur_id = None;
                }
            }
        }
        if exp {
            let bytes = self.comp.c.midi_bytes();
            match midifile::export(&self.comp.c.name, &stamps().0, &bytes) {
                Ok(path) => self.comp.exported = Some(path),
                Err(e) => self.comp.msg = Some((format!("EXPORT FAILED: {}", e), false)),
            }
        }
        // Backspace deletes the last note while no text field has focus
        if !ui.ctx().egui_wants_keyboard_input() && ui.input(|i| i.key_pressed(egui::Key::Backspace)) {
            self.comp.delete();
        }
        if playing {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(30));
        }
    }
}
