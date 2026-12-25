//! Toolkit screen: circle of fifths, scale & chord explorer, metronome, glossary.

use crate::app::App;
use crate::glossary::TERMS;
use crate::input::Source;
use crate::keyboard_view::{self, KbOpts};
use crate::music::*;
use crate::score::{Clef, Score};
use crate::screens::page;
use crate::staff_view::{self, StaffOpts};
use crate::theme::{self, caption, pal, Pill, PillKind};
use eframe::egui::{self, Align2, Pos2, Sense, Stroke, Ui, Vec2};
use std::time::Instant;

pub struct ToolState {
    pub tab: usize,
    pub circle_sel: usize,
    pub root_idx: usize,
    pub chord_mode: bool,
    pub scale_idx: usize,
    pub chord_idx: usize,
    pub bpm: f32,
    pub beats: u32,
    pub metro_on: bool,
    pub taps: Vec<Instant>,
    pub glossary_q: String,
    pub last_count: u32,
    pub pulse_at: Instant,
}

impl Default for ToolState {
    fn default() -> Self {
        ToolState {
            tab: 0,
            circle_sel: 0,
            root_idx: 0,
            chord_mode: false,
            scale_idx: 0,
            chord_idx: 0,
            bpm: 100.0,
            beats: 4,
            metro_on: false,
            taps: vec![],
            glossary_q: String::new(),
            last_count: 0,
            pulse_at: Instant::now(),
        }
    }
}

const ROOTS: [(&str, u8, i8); 14] = [
    ("C", 0, 0),
    ("D♭", 1, -1),
    ("D", 1, 0),
    ("E♭", 2, -1),
    ("E", 2, 0),
    ("F", 3, 0),
    ("F♯", 3, 1),
    ("G♭", 4, -1),
    ("G", 4, 0),
    ("A♭", 5, -1),
    ("A", 5, 0),
    ("B♭", 6, -1),
    ("B", 6, 0),
    ("C♯", 0, 1),
];

const TABS: [&str; 4] = ["CIRCLE OF FIFTHS", "SCALES & CHORDS", "METRONOME", "GLOSSARY"];

impl App {
    #[allow(clippy::too_many_arguments)]
    fn mini_keys(&mut self, ui: &mut Ui, id: &str, lo: u8, hi: u8, show: &[(u8, String)], height: f32, flats: bool) {
        let mut evs = Vec::new();
        {
            let input = &self.input;
            let held = |m: u8| input.is_held(m);
            let o = KbOpts { id, lo, hi, names: self.names, pc_keys: false, pc_base: input.pc_base, show, hints: &[], fingers: &[], held: &held, height, prefer_flats: flats };
            evs = keyboard_view::show(ui, &o);
        }
        for e in evs {
            self.input.push(e.midi, e.down, 0.72, Source::Mouse);
        }
    }

    pub fn screen_toolkit(&mut self, ui: &mut Ui) {
        page(ui, |ui| {
            crate::screens::page_head(ui, "TOOLS FOR THINKING AND PRACTISING", "TOOLKIT");
            ui.horizontal_wrapped(|ui| {
                for (i, t) in TABS.iter().enumerate() {
                    if Pill::new(t).small().selected(self.tool.tab == i).show(ui).clicked() {
                        if self.tool.tab == 2 && i != 2 {
                            // keep the metronome running only on its own tab
                            self.audio.metronome_stop();
                            self.tool.metro_on = false;
                        }
                        self.tool.tab = i;
                    }
                }
            });
            ui.add_space(14.0);
            match self.tool.tab {
                0 => self.tab_circle(ui),
                1 => self.tab_explorer(ui),
                2 => self.tab_metronome(ui),
                _ => self.tab_glossary(ui),
            }
        });
    }

    // ------------------------------------------------------------ circle

    fn tab_circle(&mut self, ui: &mut Ui) {
        let p = pal();
        let keys = circle_keys();
        let sel0 = self.tool.circle_sel.min(11);
        let wide = ui.available_width() >= 900.0;
        if wide {
            let total = ui.available_width();
            let mut sel = sel0;
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(430.0);
                    sel = draw_circle(ui, sel);
                });
                ui.vertical(|ui| {
                    ui.set_width((total - 430.0 - 20.0).max(300.0));
                    self.tool.circle_sel = sel;
                    self.circle_details(ui, sel);
                });
            });
            self.tool.circle_sel = sel;
        } else {
            let sel = draw_circle(ui, sel0);
            self.tool.circle_sel = sel;
            ui.add_space(10.0);
            self.circle_details(ui, sel);
        }
    }

    fn circle_details(&mut self, ui: &mut Ui, sel: usize) {
        let keys = circle_keys();
        let p = pal();
        let _ = p;
        let k = keys[sel];
        let scale = spell_scale(k.tonic, &SCALES[0]);
        let mids: Vec<u8> = scale.iter().map(|n| n.midi() as u8).collect();
        let chords: Vec<(&str, usize)> = vec![("I", 0), ("IV", 3), ("V", 4)];
        let sig_text = match k.fifths {
            0 => "NO SHARPS OR FLATS".to_string(),
            n if n > 0 => format!("{} SHARP{}", n, if n == 1 { "" } else { "S" }),
            n => format!("{} FLAT{}", -n, if n == -1 { "" } else { "S" }),
        };
        theme::card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(theme::title(&format!("{} major", k.tonic.pc_name()), 22.0));
                ui.add_space(10.0);
                ui.label(caption(&sig_text));
                ui.add_space(10.0);
                ui.label(caption(&format!("RELATIVE MINOR: {} MINOR", minor_key_name(k.fifths))));
            });
            ui.add_space(8.0);
            let sc = Score::from_notes(Clef::Treble, &scale, 1.0).key(k.fifths);
            staff_view::show(ui, &sc, &StaffOpts::new("circle").ls(11.0).highlight(self.audio.seq_index()));
            ui.add_space(8.0);
            let marks: Vec<(u8, String)> = mids.iter().enumerate().map(|(i, &m)| (m, if i == 7 { "1".to_string() } else { (i + 1).to_string() })).collect();
            let lo = (mids[0] / 12 * 12).max(36);
            self.mini_keys(ui, "circle-kb", lo, lo + 24, &marks, 110.0, k.fifths < 0);
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                if Pill::new("▶ PLAY SCALE").kind(PillKind::Accent).small().show(ui).clicked() {
                    self.audio.play_line(&mids, 0.7, 0.3);
                }
                for (rn, deg) in &chords {
                    let root = scale[*deg];
                    let notes: Vec<u8> = spell_chord(root, &CHORDS[0]).iter().map(|n| n.midi() as u8).collect();
                    if Pill::new(&format!("{}  {}", rn, root.pc_name())).small().show(ui).clicked() {
                        self.audio.play_chord(&notes, 0.7, 1.5);
                    }
                }
            });
            ui.add_space(6.0);
            ui.label(theme::muted("Primary chords I, IV and V built on the scale. Click one to hear it.").size(13.0));
        });
    }

    // ------------------------------------------------------------ explorer

    fn tab_explorer(&mut self, ui: &mut Ui) {
        let p = pal();
        let (rname, rl, ra) = ROOTS[self.tool.root_idx.min(ROOTS.len() - 1)];
        let root = SpelledNote::new(rl, ra, 4);
        let mut ri = self.tool.root_idx;
        let mut chord_mode = self.tool.chord_mode;
        let mut si = self.tool.scale_idx;
        let mut ci = self.tool.chord_idx;
        theme::card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(caption("ROOT"));
                egui::ComboBox::from_id_salt("root").selected_text(rname).width(70.0).show_ui(ui, |ui| {
                    for (i, r) in ROOTS.iter().enumerate() {
                        ui.selectable_value(&mut ri, i, r.0);
                    }
                });
                ui.add_space(8.0);
                if Pill::new("SCALE").small().selected(!chord_mode).show(ui).clicked() {
                    chord_mode = false;
                }
                if Pill::new("CHORD").small().selected(chord_mode).show(ui).clicked() {
                    chord_mode = true;
                }
                ui.add_space(8.0);
                if chord_mode {
                    egui::ComboBox::from_id_salt("chordtype").selected_text(CHORDS[ci].name).width(170.0).show_ui(ui, |ui| {
                        for (i, c) in CHORDS.iter().enumerate() {
                            ui.selectable_value(&mut ci, i, c.name);
                        }
                    });
                } else {
                    egui::ComboBox::from_id_salt("scaletype").selected_text(SCALES[si].name).width(170.0).show_ui(ui, |ui| {
                        for (i, s) in SCALES.iter().enumerate() {
                            ui.selectable_value(&mut si, i, s.name);
                        }
                    });
                }
            });
        });
        self.tool.root_idx = ri;
        self.tool.chord_mode = chord_mode;
        self.tool.scale_idx = si;
        self.tool.chord_idx = ci;
        let (rname, rl, ra) = ROOTS[ri.min(ROOTS.len() - 1)];
        let root = if (rl, ra) == (root.letter, root.acc) { root } else { SpelledNote::new(rl, ra, 4) };
        let (notes, labels, title): (Vec<SpelledNote>, Vec<String>, String) = if chord_mode {
            let def = &CHORDS[ci];
            (spell_chord(root, def), def.tones.iter().map(|t| (t.1 + 1).to_string()).collect(), format!("{}{}  {}", rname, def.symbol, def.name))
        } else {
            let def = &SCALES[si];
            let n = spell_scale(root, def);
            let mut labs: Vec<String> = (1..=def.degrees.len()).map(|d| d.to_string()).collect();
            labs.push("1".to_string());
            (n, labs, format!("{} {}", rname, def.name))
        };
        ui.add_space(10.0);
        theme::card(ui, |ui| {
            ui.label(theme::title(&title, 22.0));
            ui.add_space(2.0);
            let names = notes.iter().map(|n| n.pc_name()).collect::<Vec<_>>().join("  ");
            ui.label(theme::caption_col(&names, p.accent));
            ui.add_space(8.0);
            let sc = if chord_mode { Score::from_chords(Clef::Treble, &[notes.clone()], 4.0) } else { Score::from_notes(Clef::Treble, &notes, 1.0) };
            staff_view::show(ui, &sc, &StaffOpts::new("explorer").ls(11.0).highlight(self.audio.seq_index()));
            ui.add_space(8.0);
            let mids: Vec<u8> = notes.iter().map(|n| n.midi() as u8).collect();
            let marks: Vec<(u8, String)> = mids.iter().zip(labels.iter()).map(|(&m, l)| (m, l.clone())).collect();
            let top = mids.iter().copied().max().unwrap_or(72);
            let hi = if top > 83 { 96 } else { 84 };
            self.mini_keys(ui, "explorer-kb", 60, hi, &marks, 120.0, flats_of(&notes).unwrap_or(false));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if Pill::new(if chord_mode { "▶ PLAY CHORD" } else { "▶ PLAY SCALE" }).kind(PillKind::Accent).small().show(ui).clicked() {
                    if chord_mode {
                        self.audio.play_chord(&mids, 0.7, 1.8);
                    } else {
                        self.audio.play_line(&mids, 0.7, 0.3);
                    }
                }
                if chord_mode && Pill::new("▶ ARPEGGIO").small().show(ui).clicked() {
                    self.audio.play_line(&mids, 0.7, 0.4);
                }
                ui.label(theme::muted("Numbers on the keys show scale degrees (chords: the interval number above the root).").size(12.5));
            });
        });
    }

    // ------------------------------------------------------------ metronome

    fn tab_metronome(&mut self, ui: &mut Ui) {
        let p = pal();
        let (count, beat, on) = self.audio.metro_state();
        if count != self.tool.last_count {
            self.tool.last_count = count;
            self.tool.pulse_at = Instant::now();
        }
        let mut restart = false;
        let mut bpm = self.tool.bpm;
        let mut beats = self.tool.beats;
        let mut taps = std::mem::take(&mut self.tool.taps);
        let mut toggle = false;
        theme::card(ui, |ui| {
            ui.label(caption("TEMPO"));
            ui.add_space(8.0);
            let txt = format!("{}", bpm as i32);
            let cell = 12.0;
            let (r, _) = ui.allocate_exact_size(Vec2::new(theme::dot_width("000", cell), theme::dot_height(cell)), Sense::hover());
            let off = theme::dot_width("000", cell) - theme::dot_width(&txt, cell);
            theme::dot_text(ui.painter(), Pos2::new(r.min.x + off, r.min.y), &txt, cell, p.text, Some(p.raised));
            ui.label(caption("BEATS PER MINUTE"));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                for (label, d) in [("−5", -5.0f32), ("−1", -1.0), ("+1", 1.0), ("+5", 5.0)] {
                    if Pill::new(label).small().show(ui).clicked() {
                        bpm = (bpm + d).clamp(40.0, 208.0);
                        restart = true;
                    }
                }
                ui.add_space(8.0);
                if ui.add(egui::Slider::new(&mut bpm, 40.0..=208.0).show_value(false)).changed() {
                    restart = true;
                }
            });
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.label(caption("BEATS PER BAR"));
                for b in [2u32, 3, 4, 6] {
                    if Pill::new(&b.to_string()).small().selected(beats == b).show(ui).clicked() {
                        beats = b;
                        restart = true;
                    }
                }
            });
            ui.add_space(16.0);
            // pulsing dots
            let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 56.0), Sense::hover());
            let el = self.tool.pulse_at.elapsed().as_secs_f32();
            for i in 0..beats {
                let c = Pos2::new(rect.left() + 28.0 + i as f32 * 56.0, rect.center().y);
                let current = on && beat == i;
                let pulse = if current { (1.0 - el / 0.3).clamp(0.0, 1.0) } else { 0.0 };
                if current {
                    ui.painter().circle_filled(c, 14.0 + 8.0 * pulse, p.accent.gamma_multiply(0.18 + 0.3 * pulse));
                    ui.painter().circle_filled(c, 11.0, p.accent);
                } else {
                    let col = if i == 0 { p.text } else { p.muted };
                    ui.painter().circle_stroke(c, 10.0, Stroke::new(1.0, col));
                }
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let label = if on { "■ STOP" } else { "▶ START" };
                if Pill::new(label).kind(PillKind::Accent).width(130.0).show(ui).clicked() {
                    toggle = true;
                }
                if Pill::new("TAP TEMPO").show(ui).clicked() {
                    let now = Instant::now();
                    if let Some(last) = taps.last() {
                        if now.duration_since(*last).as_secs_f32() > 2.5 {
                            taps.clear();
                        }
                    }
                    taps.push(now);
                    if taps.len() > 6 {
                        taps.remove(0);
                    }
                    if taps.len() >= 2 {
                        let span = taps.last().unwrap().duration_since(taps[0]).as_secs_f32();
                        let avg = span / (taps.len() - 1) as f32;
                        if avg > 0.0 {
                            bpm = (60.0 / avg).round().clamp(40.0, 208.0);
                            restart = true;
                        }
                    }
                }
            });
            ui.add_space(6.0);
            ui.label(theme::muted("Tap the button along with a beat to measure its tempo. The first dot is the strong beat.").size(12.5));
        });
        self.tool.taps = taps;
        self.tool.bpm = bpm;
        self.tool.beats = beats;
        if toggle {
            if on {
                self.audio.metronome_stop();
                self.tool.metro_on = false;
            } else {
                self.audio.metronome_start(60.0 / bpm as f64, beats);
                self.tool.metro_on = true;
            }
        } else if restart && on {
            self.audio.metronome_start(60.0 / bpm as f64, beats);
        }
        self.tool.metro_on = self.tool.metro_on && (on || toggle);
    }

    // ------------------------------------------------------------ glossary

    fn tab_glossary(&mut self, ui: &mut Ui) {
        let p = pal();
        ui.add(egui::TextEdit::singleline(&mut self.tool.glossary_q).hint_text("Search terms…").desired_width(360.0));
        ui.add_space(10.0);
        let q = self.tool.glossary_q.to_lowercase();
        let mut shown = 0;
        theme::card(ui, |ui| {
            for (term, def) in TERMS {
                if !q.is_empty() && !term.to_lowercase().contains(&q) && !def.to_lowercase().contains(&q) {
                    continue;
                }
                shown += 1;
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(190.0);
                        ui.label(theme::title(term, 14.5));
                    });
                    ui.vertical(|ui| {
                        ui.label(theme::muted(def).size(14.0).color(p.text.gamma_multiply(0.8)));
                    });
                });
                ui.add_space(2.0);
                theme::hairline(ui);
                ui.add_space(2.0);
            }
            if shown == 0 {
                ui.label(theme::muted("No matching terms."));
            }
        });
    }
}

fn draw_circle(ui: &mut Ui, sel_in: usize) -> usize {
    let p = pal();
    let keys = circle_keys();
    let mut sel = sel_in;
    let side = 400.0f32.min(ui.available_width());
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(side), Sense::click());
    let c = rect.center();
    let ro = side * 0.37;
    let ri = side * 0.24;
    ui.painter().circle_stroke(c, ro, Stroke::new(1.0, p.line));
    ui.painter().circle_stroke(c, ri, Stroke::new(1.0, p.line));
    let pos_of = |i: usize, r: f32| {
        let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::TAU / 12.0;
        Pos2::new(c.x + a.cos() * r, c.y + a.sin() * r)
    };
    if resp.clicked() {
        if let Some(pp) = resp.interact_pointer_pos() {
            let mut best: Option<(usize, f32)> = None;
            for i in 0..12 {
                for r in [ro, ri] {
                    let d = pos_of(i, r).distance(pp);
                    if d < 26.0 && best.map(|b| d < b.1).unwrap_or(true) {
                        best = Some((i, d));
                    }
                }
            }
            if let Some((i, _)) = best {
                sel = i;
            }
        }
    }
    for (i, k) in keys.iter().enumerate() {
        let active = i == sel;
        let po = pos_of(i, ro);
        ui.painter().circle_filled(po, 22.0, if active { p.accent } else { p.surface });
        ui.painter().circle_stroke(po, 22.0, Stroke::new(1.0, if active { p.accent } else { p.line }));
        ui.painter().text(po, Align2::CENTER_CENTER, k.tonic.pc_name(), egui::FontId::new(15.0, theme::label_family()), if active { egui::Color32::WHITE } else { p.text });
        let pi = pos_of(i, ri);
        ui.painter().circle_filled(pi, 17.0, if active { p.raised } else { p.bg });
        ui.painter().circle_stroke(pi, 17.0, Stroke::new(1.0, if active { p.text } else { p.line }));
        ui.painter().text(pi, Align2::CENTER_CENTER, minor_key_name(k.fifths).to_lowercase(), egui::FontId::new(12.0, theme::label_family()), if active { p.text } else { p.muted });
        let sig = match k.fifths {
            0 => "0".to_string(),
            n if n > 0 => format!("{}♯", n),
            n => format!("{}♭", -n),
        };
        theme::paint_label(ui.painter(), pos_of(i, ro + 40.0), Align2::CENTER_CENTER, &sig, 10.0, p.muted);
    }
    let name = keys[sel].tonic.pc_name();
    let cell = 5.0;
    let (w, h) = (theme::dot_width(&name, cell), theme::dot_height(cell));
    theme::dot_text(ui.painter(), Pos2::new(c.x - w / 2.0, c.y - h / 2.0 - 8.0), &name, cell, p.text, None);
    theme::paint_label(ui.painter(), Pos2::new(c.x, c.y + h / 2.0 + 6.0), Align2::CENTER_CENTER, "MAJOR", 10.0, p.muted);
    sel
}

