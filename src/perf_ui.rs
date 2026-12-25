//! Result card shown after a played step or song: NOTES / TIMING / DYNAMICS and one tip.

use crate::perf::{Mode, Report};
use crate::theme::{self, caption, pal};
use eframe::egui::{self, Align2, Pos2, Sense, Stroke, Ui, Vec2};

/// One column: caption, big dot-matrix percentage (or a muted note) and a row of ten dots.
fn column(ui: &mut Ui, cap: &str, value: Option<u32>, none_text: &str) {
    let p = pal();
    ui.label(caption(cap));
    ui.add_space(8.0);
    let cell = 4.5;
    let h = theme::dot_height(cell);
    match value {
        Some(v) => {
            let txt = format!("{}%", v);
            let col = if v < 60 { p.accent } else { p.text };
            let (r, _) = ui.allocate_exact_size(Vec2::new(theme::dot_width(&txt, cell), h), Sense::hover());
            theme::dot_text(ui.painter(), r.min, &txt, cell, col, None);
            ui.add_space(8.0);
            let (r, _) = ui.allocate_exact_size(Vec2::new(10.0 * 11.0, 8.0), Sense::hover());
            let lit = ((v as f32 / 10.0).round() as usize).min(10);
            for i in 0..10 {
                let c = Pos2::new(r.left() + 4.0 + i as f32 * 11.0, r.center().y);
                if i < lit {
                    ui.painter().circle_filled(c, 3.0, col);
                } else {
                    ui.painter().circle_stroke(c, 2.5, Stroke::new(1.0, p.line));
                }
            }
        }
        None => {
            let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width().max(60.0), h), Sense::hover());
            theme::paint_label(ui.painter(), Pos2::new(r.left(), r.center().y), Align2::LEFT_CENTER, none_text, 11.0, p.muted);
            ui.add_space(8.0);
            let (r, _) = ui.allocate_exact_size(Vec2::new(10.0 * 11.0, 8.0), Sense::hover());
            for i in 0..10 {
                let c = Pos2::new(r.left() + 4.0 + i as f32 * 11.0, r.center().y);
                ui.painter().circle_filled(c, 1.2, p.line);
            }
        }
    }
}

/// `hand` names the hand that was practised in a two-hand piece ("LEFT HAND").
pub fn card(ui: &mut Ui, rep: &Report, hand: Option<&str>) {
    let p = pal();
    theme::card(ui, |ui| {
        ui.horizontal(|ui| {
            match hand {
                Some(h) => ui.label(caption(&format!("HOW THAT WENT  ·  {}", h))),
                None => ui.label(caption("HOW THAT WENT")),
            };
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(caption(match rep.mode {
                    Mode::InTime => "IN TIME",
                    Mode::Wait => "WAIT MODE",
                }));
            });
        });
        ui.add_space(12.0);
        ui.columns(3, |cols| {
            column(&mut cols[0], "NOTES", Some(rep.notes), "");
            let t_none = match rep.mode {
                Mode::Wait => "— (PLAY IN TIME)",
                Mode::InTime => "— (TOO FEW NOTES)",
            };
            column(&mut cols[1], "TIMING", rep.timing, t_none);
            column(&mut cols[2], "DYNAMICS", rep.dynamics, "— (MIDI ONLY)");
        });
        ui.add_space(12.0);
        theme::hairline(ui);
        ui.add_space(10.0);
        ui.horizontal_top(|ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::new(12.0, 20.0), Sense::hover());
            ui.painter().circle_filled(Pos2::new(r.center().x, r.top() + 10.0), 3.5, p.accent);
            ui.vertical(|ui| {
                ui.label(caption("TIP"));
                ui.add_space(2.0);
                ui.label(egui::RichText::new(&rep.tip).size(15.5).color(p.text));
            });
        });
    });
}
