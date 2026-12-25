//! "Nothing"-inspired theme: monochrome + one red accent, dot-matrix type.

use eframe::egui::{
    self, text::LayoutJob, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Painter,
    Pos2, Rect, Response, RichText, Sense, Stroke, StrokeKind, TextFormat, Ui, Vec2,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

static DARK: AtomicBool = AtomicBool::new(true);

pub fn is_dark() -> bool {
    DARK.load(Ordering::Relaxed)
}
pub fn set_dark(d: bool) {
    DARK.store(d, Ordering::Relaxed);
}

#[derive(Clone, Copy)]
pub struct Pal {
    pub bg: Color32,
    pub surface: Color32,
    pub raised: Color32,
    pub line: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub key_white: Color32,
    pub key_black: Color32,
}

pub const ACCENT: Color32 = Color32::from_rgb(0xD7, 0x19, 0x21);

pub fn pal() -> Pal {
    if is_dark() {
        Pal {
            bg: Color32::from_rgb(0, 0, 0),
            surface: Color32::from_rgb(0x0E, 0x0E, 0x0E),
            raised: Color32::from_rgb(0x1A, 0x1A, 0x1A),
            line: Color32::from_rgb(0x2A, 0x2A, 0x2A),
            text: Color32::from_rgb(0xF2, 0xF2, 0xF2),
            muted: Color32::from_rgb(0x7C, 0x7C, 0x7C),
            accent: ACCENT,
            key_white: Color32::from_rgb(0xE9, 0xE9, 0xE6),
            key_black: Color32::from_rgb(0x1E, 0x1E, 0x1E),
        }
    } else {
        Pal {
            bg: Color32::from_rgb(0xF0, 0xF0, 0xEE),
            surface: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            raised: Color32::from_rgb(0xE6, 0xE6, 0xE3),
            line: Color32::from_rgb(0xD9, 0xD9, 0xD6),
            text: Color32::from_rgb(0x0A, 0x0A, 0x0A),
            muted: Color32::from_rgb(0x8C, 0x8C, 0x8C),
            accent: ACCENT,
            key_white: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            key_black: Color32::from_rgb(0x14, 0x14, 0x14),
        }
    }
}

pub fn label_family() -> FontFamily {
    FontFamily::Name("label".into())
}

fn load_font(path: &str) -> Option<FontData> {
    let bytes = std::fs::read(path).ok()?;
    if bytes.len() < 1000 {
        return None;
    }
    Some(FontData::from_owned(bytes))
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let mut label_chain: Vec<String> = Vec::new();
    let mut prop_chain: Vec<String> = Vec::new();
    if let Some(d) = load_font("/System/Library/Fonts/SFNSMono.ttf") {
        fonts.font_data.insert("sfmono".into(), Arc::new(d));
        label_chain.push("sfmono".into());
    }
    if let Some(d) = load_font("/System/Library/Fonts/SFNS.ttf") {
        fonts.font_data.insert("sfns".into(), Arc::new(d));
        prop_chain.push("sfns".into());
    }
    let have_symbols = if let Some(d) = load_font("/System/Library/Fonts/Apple Symbols.ttf") {
        fonts.font_data.insert("symbols".into(), Arc::new(d));
        true
    } else {
        false
    };
    // default chains
    let mono_default = fonts.families.get(&FontFamily::Monospace).cloned().unwrap_or_default();
    let prop_default = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    label_chain.extend(mono_default.iter().cloned());
    prop_chain.extend(prop_default.iter().cloned());
    let mut mono_chain: Vec<String> = Vec::new();
    if fonts.font_data.contains_key("sfmono") {
        mono_chain.push("sfmono".into());
    }
    mono_chain.extend(mono_default.iter().cloned());
    if have_symbols {
        for c in [&mut label_chain, &mut prop_chain, &mut mono_chain] {
            c.push("symbols".into());
        }
    }
    fonts.families.insert(FontFamily::Proportional, prop_chain);
    fonts.families.insert(FontFamily::Monospace, mono_chain);
    fonts.families.insert(label_family(), label_chain);
    ctx.set_fonts(fonts);
}

pub fn apply_style(ctx: &egui::Context) {
    let p = pal();
    let mut v = if is_dark() { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.panel_fill = p.bg;
    v.window_fill = p.surface;
    v.extreme_bg_color = p.surface;
    v.faint_bg_color = p.surface;
    v.window_stroke = Stroke::new(1.0, p.line);
    v.selection.bg_fill = p.accent.gamma_multiply(0.45);
    v.selection.stroke = Stroke::new(1.0, p.accent);
    v.hyperlink_color = p.accent;
    let r = CornerRadius::same(10);
    for (w, fill) in [
        (&mut v.widgets.noninteractive, p.surface),
        (&mut v.widgets.inactive, p.raised),
        (&mut v.widgets.hovered, p.raised),
        (&mut v.widgets.active, p.raised),
        (&mut v.widgets.open, p.raised),
    ] {
        w.bg_fill = fill;
        w.weak_bg_fill = fill;
        w.corner_radius = r;
        w.fg_stroke = Stroke::new(1.0, p.text);
        w.bg_stroke = Stroke::new(1.0, p.line);
    }
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, p.muted);
    v.widgets.active.bg_stroke = Stroke::new(1.0, p.accent);
    // egui picks visuals by its own notion of theme; give both slots our palette so
    // SYSTEM / LIGHT / DARK in Tonic always wins over the OS appearance.
    ctx.set_visuals_of(egui::Theme::Dark, v.clone());
    ctx.set_visuals_of(egui::Theme::Light, v);
    ctx.all_styles_mut(|s| {
        use egui::TextStyle::*;
        s.text_styles.insert(Heading, FontId::new(26.0, FontFamily::Proportional));
        s.text_styles.insert(Body, FontId::new(15.0, FontFamily::Proportional));
        s.text_styles.insert(Button, FontId::new(13.0, label_family()));
        s.text_styles.insert(Small, FontId::new(11.0, label_family()));
        s.text_styles.insert(Monospace, FontId::new(13.0, FontFamily::Monospace));
        s.spacing.item_spacing = Vec2::new(10.0, 10.0);
        s.spacing.button_padding = Vec2::new(14.0, 7.0);
        s.spacing.slider_width = 180.0;
        s.interaction.tooltip_delay = 0.2;
    });
}

// ----------------------------------------------------------------------------
// Dot matrix font

const fn g(r: [u8; 7]) -> [u8; 7] {
    r
}

pub fn glyph(c: char) -> [u8; 7] {
    let c = match c {
        '♯' => '#',
        'a'..='z' => c.to_ascii_uppercase(),
        _ => c,
    };
    match c {
        'A' => g([0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001]),
        'B' => g([0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110]),
        'C' => g([0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110]),
        'D' => g([0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110]),
        'E' => g([0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111]),
        'F' => g([0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000]),
        'G' => g([0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01111]),
        'H' => g([0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001]),
        'I' => g([0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110]),
        'J' => g([0b00111, 0b00010, 0b00010, 0b00010, 0b00010, 0b10010, 0b01100]),
        'K' => g([0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001]),
        'L' => g([0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111]),
        'M' => g([0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001]),
        'N' => g([0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001]),
        'O' => g([0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110]),
        'P' => g([0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000]),
        'Q' => g([0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101]),
        'R' => g([0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001]),
        'S' => g([0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110]),
        'T' => g([0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100]),
        'U' => g([0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110]),
        'V' => g([0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100]),
        'W' => g([0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b10101, 0b01010]),
        'X' => g([0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001]),
        'Y' => g([0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100]),
        'Z' => g([0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111]),
        '0' => g([0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110]),
        '1' => g([0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110]),
        '2' => g([0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b01000, 0b11111]),
        '3' => g([0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110]),
        '4' => g([0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010]),
        '5' => g([0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110]),
        '6' => g([0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110]),
        '7' => g([0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000]),
        '8' => g([0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110]),
        '9' => g([0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100]),
        '-' => g([0, 0, 0, 0b11111, 0, 0, 0]),
        '.' => g([0, 0, 0, 0, 0, 0b01100, 0b01100]),
        ',' => g([0, 0, 0, 0, 0b01100, 0b00100, 0b01000]),
        ':' => g([0, 0b01100, 0b01100, 0, 0b01100, 0b01100, 0]),
        '/' => g([0b00001, 0b00010, 0b00010, 0b00100, 0b01000, 0b01000, 0b10000]),
        '%' => g([0b11001, 0b11010, 0b00010, 0b00100, 0b01000, 0b01011, 0b10011]),
        '!' => g([0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0, 0b00100]),
        '?' => g([0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0, 0b00100]),
        '#' => g([0b01010, 0b01010, 0b11111, 0b01010, 0b11111, 0b01010, 0b01010]),
        '\'' => g([0b00100, 0b00100, 0b01000, 0, 0, 0, 0]),
        '+' => g([0, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0]),
        '&' => g([0b01100, 0b10010, 0b10100, 0b01000, 0b10101, 0b10010, 0b01101]),
        '♭' => g([0b10000, 0b10000, 0b10110, 0b11001, 0b10001, 0b11001, 0b10110]),
        '<' => g([0b00010, 0b00100, 0b01000, 0b10000, 0b01000, 0b00100, 0b00010]),
        '>' => g([0b01000, 0b00100, 0b00010, 0b00001, 0b00010, 0b00100, 0b01000]),
        _ => [0; 7],
    }
}

pub fn dot_width(text: &str, cell: f32) -> f32 {
    let n = text.chars().count() as f32;
    if n == 0.0 {
        0.0
    } else {
        (n * 6.0 - 1.0) * cell
    }
}

pub fn dot_height(cell: f32) -> f32 {
    7.0 * cell
}

/// Paint dot-matrix text with its top-left at `pos`.
pub fn dot_text(painter: &Painter, pos: Pos2, text: &str, cell: f32, color: Color32, unlit: Option<Color32>) -> Rect {
    let r = cell * 0.40;
    for (i, ch) in text.chars().enumerate() {
        let gl = glyph(ch);
        let ox = pos.x + i as f32 * 6.0 * cell;
        for (row, bits) in gl.iter().enumerate() {
            for col in 0..5 {
                let lit = bits & (1 << (4 - col)) != 0;
                let c = Pos2::new(ox + (col as f32 + 0.5) * cell, pos.y + (row as f32 + 0.5) * cell);
                if lit {
                    painter.circle_filled(c, r, color);
                } else if let Some(u) = unlit {
                    painter.circle_filled(c, r * 0.45, u);
                }
            }
        }
    }
    Rect::from_min_size(pos, Vec2::new(dot_width(text, cell), dot_height(cell)))
}

/// Allocate space and paint dot-matrix text.
pub fn dot_label(ui: &mut Ui, text: &str, cell: f32, color: Color32) -> Response {
    let size = Vec2::new(dot_width(text, cell).max(1.0), dot_height(cell));
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    dot_text(ui.painter(), rect.min, text, cell, color, None);
    resp
}

/// Dot text as heading in the default ink colour.
pub fn dot_heading(ui: &mut Ui, text: &str, cell: f32) -> Response {
    dot_label(ui, text, cell, pal().text)
}

/// Dot text sized to fit within `max_w`.
pub fn fit_cell(text: &str, desired: f32, max_w: f32) -> f32 {
    let w = dot_width(text, 1.0);
    if w * desired <= max_w {
        desired
    } else {
        (max_w / w).max(1.5)
    }
}

// ----------------------------------------------------------------------------
// Text helpers

pub fn label_job(text: &str, size: f32, color: Color32, spacing: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.append(
        &text.to_uppercase(),
        0.0,
        TextFormat { font_id: FontId::new(size, label_family()), color, extra_letter_spacing: spacing, ..Default::default() },
    );
    job
}

/// Mono, uppercase, letter-spaced caption text.
pub fn caption(text: &str) -> RichText {
    RichText::new(text.to_uppercase()).family(label_family()).size(11.0).extra_letter_spacing(1.3).color(pal().muted)
}

pub fn caption_col(text: &str, color: Color32) -> RichText {
    RichText::new(text.to_uppercase()).family(label_family()).size(11.0).extra_letter_spacing(1.3).color(color)
}

pub fn mlabel(ui: &mut Ui, text: &str) -> Response {
    ui.add(egui::Label::new(caption(text)).selectable(false))
}

pub fn body(text: &str) -> RichText {
    RichText::new(text).size(15.5).color(pal().text)
}

pub fn muted(text: &str) -> RichText {
    RichText::new(text).size(14.0).color(pal().muted)
}

pub fn title(text: &str, size: f32) -> RichText {
    RichText::new(text).size(size).strong().color(pal().text)
}

/// Paint letter-spaced uppercase label text at a position.
pub fn paint_label(painter: &Painter, pos: Pos2, anchor: Align2, text: &str, size: f32, color: Color32) -> Rect {
    let galley = painter.layout_job(label_job(text, size, color, size * 0.11));
    let rect = anchor.anchor_size(pos, galley.size());
    painter.galley(rect.min, galley, color);
    rect
}

/// Render text with **bold** spans, wrapped to the available width.
pub fn rich_paragraph(ui: &mut Ui, text: &str, size: f32) {
    let p = pal();
    let mut job = LayoutJob::default();
    job.wrap.max_width = ui.available_width();
    for (i, part) in text.split("**").enumerate() {
        let bold = i % 2 == 1;
        job.append(
            part,
            0.0,
            TextFormat {
                font_id: FontId::new(size, FontFamily::Proportional),
                color: if bold { p.text } else { p.text.gamma_multiply(0.86) },
                underline: Stroke::NONE,
                extra_letter_spacing: if bold { 0.15 } else { 0.0 },
                line_height: Some(size * 1.5),
                ..Default::default()
            },
        );
    }
    ui.add(egui::Label::new(job).selectable(false));
}

// ----------------------------------------------------------------------------
// Widgets

#[derive(Clone, Copy, PartialEq)]
pub enum PillKind {
    Primary,
    Accent,
    Outline,
    Ghost,
}

pub struct Pill<'a> {
    text: &'a str,
    kind: PillKind,
    small: bool,
    enabled: bool,
    selected: bool,
    min_w: f32,
    as_written: bool,
}

impl<'a> Pill<'a> {
    pub fn new(text: &'a str) -> Self {
        Pill { text, kind: PillKind::Outline, small: false, enabled: true, selected: false, min_w: 0.0, as_written: false }
    }
    pub fn primary(text: &'a str) -> Self {
        Self::new(text).kind(PillKind::Primary)
    }
    pub fn accent(text: &'a str) -> Self {
        Self::new(text).kind(PillKind::Accent)
    }
    pub fn kind(mut self, k: PillKind) -> Self {
        self.kind = k;
        self
    }
    /// Keep the case of the label (roman numerals: "vi" is not "VI").
    pub fn as_written(mut self) -> Self {
        self.as_written = true;
        self
    }
    pub fn small(mut self) -> Self {
        self.small = true;
        self
    }
    pub fn enabled(mut self, e: bool) -> Self {
        self.enabled = e;
        self
    }
    pub fn selected(mut self, s: bool) -> Self {
        self.selected = s;
        self
    }
    pub fn width(mut self, w: f32) -> Self {
        self.min_w = w;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let p = pal();
        let size = if self.small { 10.5 } else { 12.0 };
        let h = if self.small { 26.0 } else { 38.0 };
        let padx = if self.small { 12.0 } else { 20.0 };
        let kind = if self.selected { PillKind::Primary } else { self.kind };
        let (fill, fg, stroke) = match kind {
            PillKind::Primary => (p.text, p.bg, Stroke::NONE),
            PillKind::Accent => (p.accent, Color32::WHITE, Stroke::NONE),
            PillKind::Outline => (Color32::TRANSPARENT, p.text, Stroke::new(1.0, p.line)),
            PillKind::Ghost => (Color32::TRANSPARENT, p.text, Stroke::NONE),
        };
        let (fill, fg) = if self.enabled { (fill, fg) } else { (Color32::TRANSPARENT, p.muted.gamma_multiply(0.7)) };
        let stroke = if self.enabled || kind != PillKind::Outline { stroke } else { Stroke::new(1.0, p.line) };
        let mut job = label_job(self.text, size, fg, 1.4);
        if self.as_written {
            // same length for the ASCII labels this is used with, so the section range holds
            job.text = self.text.to_string();
        }
        let galley = ui.painter().layout_job(job);
        let w = (galley.size().x + padx * 2.0).max(self.min_w);
        let sense = if self.enabled { Sense::click() } else { Sense::hover() };
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), sense);
        let hov = resp.hovered() && self.enabled;
        if hov {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let rr = CornerRadius::same((h / 2.0) as u8);
        let fill = if hov && fill != Color32::TRANSPARENT { fill.gamma_multiply(0.88) } else { fill };
        ui.painter().rect_filled(rect, rr, fill);
        if stroke != Stroke::NONE {
            let s = if hov { Stroke::new(1.0, p.muted) } else { stroke };
            ui.painter().rect_stroke(rect, rr, s, StrokeKind::Inside);
        }
        if kind == PillKind::Ghost && hov {
            ui.painter().rect_filled(rect, rr, p.raised);
        }
        let pos = rect.center() - galley.size() * 0.5;
        ui.painter().galley(pos, galley, fg);
        resp
    }
}

pub fn card_frame() -> egui::Frame {
    let p = pal();
    egui::Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0, p.line))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::same(20))
}

pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        add(ui)
    })
}

pub fn hairline(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(r, 0.0, pal().line);
}

#[derive(Clone, Copy, PartialEq)]
pub enum DotState {
    Done,
    Next,
    Todo,
}

pub fn status_dot(painter: &Painter, c: Pos2, state: DotState, r: f32) {
    let p = pal();
    match state {
        DotState::Done => {
            painter.circle_filled(c, r, p.text);
        }
        DotState::Next => {
            painter.circle_filled(c, r, p.accent);
        }
        DotState::Todo => {
            painter.circle_stroke(c, r - 0.5, Stroke::new(1.0, p.muted));
        }
    }
}

/// Subtle dot-grid texture.
pub fn dot_grid(painter: &Painter, rect: Rect, spacing: f32) {
    let p = pal();
    let col = if is_dark() { Color32::from_rgb(0x26, 0x26, 0x26) } else { Color32::from_rgb(0xD2, 0xD2, 0xCE) };
    let painter = painter.with_clip_rect(rect);
    let mut y = rect.top() + spacing * 0.5;
    while y < rect.bottom() {
        let mut x = rect.left() + spacing * 0.5;
        while x < rect.right() {
            painter.circle_filled(Pos2::new(x, y), 1.1, col);
            x += spacing;
        }
        y += spacing;
    }
    let _ = p;
}

/// Callout with a red dot.
pub fn callout(ui: &mut Ui, label: &str, text: &str) {
    let p = pal();
    egui::Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0, p.line))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::new(8.0, 14.0), Sense::hover());
                ui.painter().circle_filled(r.center(), 3.5, p.accent);
                ui.label(caption_col(label, p.text));
            });
            rich_paragraph(ui, text, 14.5);
        });
}
