//! On-screen piano keyboard.

use crate::input::PC_LABELS;
use crate::music::{is_black, SpelledNote};
use crate::theme::{self, pal};
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};

pub struct KbOpts<'a> {
    pub id: &'a str,
    pub lo: u8,
    pub hi: u8,
    pub names: bool,
    pub pc_keys: bool,
    pub pc_base: i32,
    /// (midi, label); empty label falls back to the note name
    pub show: &'a [(u8, String)],
    pub hints: &'a [u8],
    /// (midi, finger 1-5), drawn as a numbered dot on keys that are also in `hints`.
    pub fingers: &'a [(u8, u8)],
    pub held: &'a dyn Fn(u8) -> bool,
    pub height: f32,
    pub prefer_flats: bool,
}

pub struct KbEvent {
    pub midi: u8,
    pub down: bool,
}

fn white_count(lo: u8, hi: u8) -> usize {
    (lo..=hi).filter(|&m| !is_black(m as i32)).count()
}

/// Adjust a range so it starts and ends on white keys.
pub fn snap_range(lo: u8, hi: u8) -> (u8, u8) {
    let mut lo = lo;
    let mut hi = hi;
    while is_black(lo as i32) {
        lo -= 1;
    }
    while is_black(hi as i32) {
        hi += 1;
    }
    (lo, hi)
}

pub fn show(ui: &mut egui::Ui, o: &KbOpts) -> Vec<KbEvent> {
    let p = pal();
    let (lo, hi) = snap_range(o.lo, o.hi);
    let nwhite = white_count(lo, hi).max(1);
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, o.height), Sense::hover());
    let resp = ui.interact(rect, ui.id().with(("kb", o.id)), Sense::click_and_drag());
    let painter = ui.painter_at(rect.expand(1.0));
    let ww = rect.width() / nwhite as f32;
    let bw = ww * 0.62;
    let bh = rect.height() * 0.62;

    // geometry
    let mut white_rects: Vec<(u8, Rect)> = Vec::new();
    let mut black_rects: Vec<(u8, Rect)> = Vec::new();
    let mut wi = 0usize;
    for m in lo..=hi {
        if !is_black(m as i32) {
            let r = Rect::from_min_size(Pos2::new(rect.left() + wi as f32 * ww, rect.top()), Vec2::new(ww, rect.height()));
            white_rects.push((m, r));
            wi += 1;
        } else {
            let cx = rect.left() + wi as f32 * ww;
            let r = Rect::from_min_size(Pos2::new(cx - bw / 2.0, rect.top()), Vec2::new(bw, bh));
            black_rects.push((m, r));
        }
    }
    let key_at = |pos: Pos2| -> Option<u8> {
        if !rect.contains(pos) {
            return None;
        }
        for (m, r) in &black_rects {
            if r.contains(pos) {
                return Some(*m);
            }
        }
        for (m, r) in &white_rects {
            if r.contains(pos) {
                return Some(*m);
            }
        }
        None
    };

    // mouse handling
    let id = ui.id().with(("kbactive", o.id));
    let active: Option<u8> = ui.data(|d| d.get_temp(id)).unwrap_or(None);
    let down = resp.is_pointer_button_down_on();
    let pos = ui.input(|i| i.pointer.interact_pos());
    let target = if down { pos.and_then(key_at) } else { None };
    let mut events = Vec::new();
    if target != active {
        if let Some(a) = active {
            events.push(KbEvent { midi: a, down: false });
        }
        if let Some(t) = target {
            events.push(KbEvent { midi: t, down: true });
        }
        ui.data_mut(|d| d.insert_temp(id, target));
    }

    // painting
    let t = ui.input(|i| i.time);
    let show_of = |m: u8| o.show.iter().find(|(k, _)| *k == m);
    let hinted = |m: u8| o.hints.contains(&m);
    let finger_of = |m: u8| o.fingers.iter().find(|f| f.0 == m).map(|f| f.1);
    if !o.hints.is_empty() {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(40));
    }
    let dark_text = Color32::from_rgb(0x1A, 0x1A, 0x1A);
    let font = |s: f32| FontId::new(s, theme::label_family());
    let pc_label = |m: u8| -> Option<&'static str> {
        let off = m as i32 - o.pc_base;
        if o.pc_keys && (0..18).contains(&off) {
            Some(PC_LABELS[off as usize])
        } else {
            None
        }
    };
    let rr = CornerRadius { nw: 0, ne: 0, sw: 6, se: 6 };
    for (m, r) in &white_rects {
        let held = (o.held)(*m);
        let mut fill = p.key_white;
        if held {
            fill = p.accent;
        } else if show_of(*m).is_some() {
            fill = blend(p.key_white, p.accent, 0.30);
        }
        let rr_r = r.shrink2(Vec2::new(0.5, 0.0));
        painter.rect_filled(rr_r, rr, fill);
        painter.rect_stroke(rr_r, rr, Stroke::new(1.0, if theme::is_dark() { Color32::from_rgb(0x55, 0x55, 0x52) } else { p.line }), StrokeKind::Inside);
        let fg = if held { Color32::WHITE } else { dark_text };
        let sp = SpelledNote::from_midi(*m as i32, o.prefer_flats);
        let mut by = r.bottom() - 12.0;
        if let Some((_, lab)) = show_of(*m) {
            let txt = if lab.is_empty() { sp.pc_name() } else { lab.clone() };
            painter.text(Pos2::new(r.center().x, by), Align2::CENTER_CENTER, txt, font(12.0), if held { Color32::WHITE } else { p.accent });
            by -= 16.0;
        } else if o.names {
            painter.text(Pos2::new(r.center().x, by), Align2::CENTER_CENTER, sp.pc_name(), font(10.5), fg.gamma_multiply(0.75));
            by -= 16.0;
        } else if m % 12 == 0 {
            painter.text(Pos2::new(r.center().x, by), Align2::CENTER_CENTER, sp.name(), font(9.5), fg.gamma_multiply(0.55));
            by -= 16.0;
        }
        if hinted(*m) {
            match finger_of(*m) {
                Some(f) => {
                    let rad = (ww * 0.45).min(8.5) + 0.8 * (t * 6.0).sin() as f32;
                    finger_dot(&painter, Pos2::new(r.center().x, by - 2.0), rad, f, held);
                }
                None => {
                    let rad = 4.5 + 1.5 * (t * 6.0).sin() as f32;
                    painter.circle_filled(Pos2::new(r.center().x, by), rad, p.accent);
                }
            }
        }
        if let Some(l) = pc_label(*m) {
            let c = Pos2::new(r.center().x, bh + 16.0);
            painter_chip(&painter, Pos2::new(c.x, rect.top() + c.y), l, held);
        }
    }
    for (m, r) in &black_rects {
        let held = (o.held)(*m);
        let mut fill = p.key_black;
        if held {
            fill = p.accent;
        } else if show_of(*m).is_some() {
            fill = blend(p.key_black, p.accent, 0.55);
        }
        let rr2 = CornerRadius { nw: 0, ne: 0, sw: 4, se: 4 };
        painter.rect_filled(*r, rr2, fill);
        painter.rect_stroke(*r, rr2, Stroke::new(1.0, if theme::is_dark() { Color32::from_rgb(0x44, 0x44, 0x44) } else { Color32::BLACK }), StrokeKind::Inside);
        let sp = SpelledNote::from_midi(*m as i32, o.prefer_flats);
        let mut by = r.bottom() - 11.0;
        if let Some((_, lab)) = show_of(*m) {
            let txt = if lab.is_empty() { sp.pc_name() } else { lab.clone() };
            painter.text(Pos2::new(r.center().x, by), Align2::CENTER_CENTER, txt, font(10.5), Color32::WHITE);
            by -= 15.0;
        } else if o.names && bw > 14.0 {
            painter.text(Pos2::new(r.center().x, by), Align2::CENTER_CENTER, sp.pc_name(), font(9.0), Color32::from_rgb(0xAA, 0xAA, 0xAA));
            by -= 15.0;
        }
        if hinted(*m) {
            match finger_of(*m) {
                Some(f) => {
                    let rad = (bw * 0.5).min(8.0) + 0.8 * (t * 6.0).sin() as f32;
                    finger_dot(&painter, Pos2::new(r.center().x, by - 1.0), rad, f, held);
                }
                None => {
                    let rad = 4.0 + 1.5 * (t * 6.0).sin() as f32;
                    painter.circle_filled(Pos2::new(r.center().x, by), rad, p.accent);
                }
            }
        }
        if let Some(l) = pc_label(*m) {
            painter.text(Pos2::new(r.center().x, r.top() + 14.0), Align2::CENTER_CENTER, l, font(10.0), Color32::from_rgb(0xCC, 0xCC, 0xCC));
        }
    }
    events
}

fn finger_dot(painter: &egui::Painter, c: Pos2, rad: f32, finger: u8, held: bool) {
    let (fill, ink) = if held { (Color32::WHITE, theme::ACCENT) } else { (theme::ACCENT, Color32::WHITE) };
    painter.circle_filled(c, rad, fill);
    painter.circle_stroke(c, rad, Stroke::new(1.0, Color32::WHITE));
    painter.text(c, Align2::CENTER_CENTER, finger.to_string(), FontId::new(11.0, theme::label_family()), ink);
}

fn painter_chip(painter: &egui::Painter, c: Pos2, text: &str, held: bool) {
    let p = pal();
    let r = Rect::from_center_size(c, Vec2::new(18.0, 18.0));
    painter.rect_stroke(r, CornerRadius::same(5), Stroke::new(1.0, if held { Color32::WHITE } else { Color32::from_rgb(0x9A, 0x9A, 0x96) }), StrokeKind::Inside);
    painter.text(c, Align2::CENTER_CENTER, text, FontId::new(10.0, theme::label_family()), if held { Color32::WHITE } else { Color32::from_rgb(0x55, 0x55, 0x52) });
    let _ = p;
}

pub fn blend(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}
