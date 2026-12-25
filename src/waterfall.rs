//! Falling-notes view for songs. Sits directly above the on-screen keyboard and shares its
//! key geometry, so every bar lines up with the key it will be played on.

use crate::keyboard_view::snap_range;
use crate::music::is_black;
use crate::score::Score;
use crate::theme::{self, pal};
use eframe::egui::{self, Align2, Color32, CornerRadius, Pos2, Rect, Sense, Stroke, Ui, Vec2};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WNote {
    pub start: f32,
    pub dur: f32,
    pub midi: u8,
    /// 0 = first staff (right hand), 1 = second staff (left hand)
    pub hand: u8,
    /// Index into `Score::onsets()`.
    pub onset: usize,
    /// 0 = no fingering.
    pub finger: u8,
}

pub fn notes_of(score: &Score) -> Vec<WNote> {
    let onsets = score.onsets();
    let mut out = Vec::new();
    for (si, st) in score.staves.iter().enumerate() {
        let mut t = 0.0f32;
        for e in &st.events {
            for (i, n) in e.notes.iter().enumerate() {
                let onset = onsets.iter().position(|o| (o.start - t).abs() < 0.001).unwrap_or(0);
                out.push(WNote { start: t, dur: e.beats, midi: n.midi() as u8, hand: si.min(1) as u8, onset, finger: e.finger(i) });
            }
            t += e.beats;
        }
    }
    out
}

/// (start, end) beat of every bar. The pickup, if any, is bar 1.
pub fn bar_spans(score: &Score) -> Vec<(f32, f32)> {
    let total = score.total_beats();
    let mut starts = vec![0.0f32];
    starts.extend(score.barlines());
    let mut v = Vec::new();
    for (i, &s) in starts.iter().enumerate() {
        let e = starts.get(i + 1).copied().unwrap_or(total);
        v.push((s, e));
    }
    v
}

pub fn bar_of_beat(spans: &[(f32, f32)], beat: f32) -> usize {
    spans.iter().position(|&(s, e)| beat >= s - 0.001 && beat < e - 0.001).unwrap_or(if beat < 0.0 { 0 } else { spans.len().saturating_sub(1) })
}

/// Horizontal extent of a key inside a keyboard of `width` that starts at `left`. Mirrors
/// `keyboard_view::show`: white keys share the width, black keys straddle the boundary.
pub fn key_span(left: f32, width: f32, lo: u8, hi: u8, midi: u8) -> Option<(f32, f32, bool)> {
    let (lo, hi) = snap_range(lo, hi);
    if midi < lo || midi > hi {
        return None;
    }
    let nwhite = (lo..=hi).filter(|&m| !is_black(m as i32)).count().max(1);
    let ww = width / nwhite as f32;
    let whites_before = (lo..midi).filter(|&m| !is_black(m as i32)).count() as f32;
    if is_black(midi as i32) {
        let bw = ww * 0.62;
        let cx = left + whites_before * ww;
        Some((cx - bw / 2.0, cx + bw / 2.0, true))
    } else {
        Some((left + whites_before * ww, left + (whites_before + 1.0) * ww, false))
    }
}

pub struct WfData {
    pub notes: Vec<WNote>,
    pub spans: Vec<(f32, f32)>,
    pub lo: u8,
    pub hi: u8,
    /// Beat currently at the keyboard edge (may be negative during a count-in).
    pub pos: f32,
    /// Onset index drawn in the accent colour.
    pub cur: Option<usize>,
    /// Looped bars (inclusive, zero-based).
    pub looped: Option<(usize, usize)>,
    /// A first bar has been picked and the second is awaited.
    pub pending: bool,
    pub height: f32,
    /// Print finger numbers in bars that have room.
    pub fingers: bool,
    /// The hand the app plays, drawn faintly.
    pub dim_hand: Option<u8>,
}

const WINDOW_BEATS: f32 = 7.0;

fn tones() -> (Color32, Color32) {
    if theme::is_dark() {
        (Color32::from_rgb(0xEE, 0xEE, 0xEC), Color32::from_rgb(0x86, 0x86, 0x84))
    } else {
        (Color32::from_rgb(0x1A, 0x1A, 0x1A), Color32::from_rgb(0xA2, 0xA2, 0x9E))
    }
}

/// Draw the waterfall; returns a bar index if the user clicked one.
pub fn show(ui: &mut Ui, d: &WfData) -> Option<usize> {
    let p = pal();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), d.height), Sense::click());
    let painter = ui.painter_at(rect);
    let rr = CornerRadius { nw: 10, ne: 10, sw: 0, se: 0 };
    painter.rect_filled(rect, rr, p.bg);
    let bottom = rect.bottom();
    let ppb = rect.height() / WINDOW_BEATS;
    let y_of = |beat: f32| bottom - (beat - d.pos) * ppb;
    let (lo, hi) = snap_range(d.lo, d.hi);

    // key columns: black keys as faint stripes, an octave guide at every C
    for m in lo..=hi {
        if let Some((x0, x1, black)) = key_span(rect.left(), rect.width(), lo, hi, m) {
            if black {
                painter.rect_filled(Rect::from_min_max(Pos2::new(x0, rect.top()), Pos2::new(x1, bottom)), 0.0, p.raised.gamma_multiply(0.55));
            }
            if m % 12 == 0 {
                painter.line_segment([Pos2::new(x0, rect.top()), Pos2::new(x0, bottom)], Stroke::new(1.0, p.line));
            }
        }
    }

    // loop band
    if let Some((a, b)) = d.looped {
        if let (Some(sa), Some(sb)) = (d.spans.get(a), d.spans.get(b)) {
            let (ya, yb) = (y_of(sa.0), y_of(sb.1));
            let band = Rect::from_min_max(Pos2::new(rect.left(), yb.max(rect.top())), Pos2::new(rect.right(), ya.min(bottom)));
            if band.height() > 0.0 {
                painter.rect_filled(band, 0.0, p.accent.gamma_multiply(if theme::is_dark() { 0.10 } else { 0.07 }));
            }
            for (y, lab) in [(ya, "A"), (yb, "B")] {
                if y >= rect.top() && y <= bottom {
                    painter.line_segment([Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)], Stroke::new(1.2, p.accent));
                    theme::paint_label(&painter, Pos2::new(rect.right() - 10.0, y + if lab == "A" { -8.0 } else { 8.0 }), Align2::RIGHT_CENTER, lab, 10.0, p.accent);
                }
            }
        }
    }

    // bar lines with numbers
    for (i, &(s, _)) in d.spans.iter().enumerate() {
        let y = y_of(s);
        if y >= rect.top() && y <= bottom {
            painter.line_segment([Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)], Stroke::new(1.0, p.line));
            theme::paint_label(&painter, Pos2::new(rect.left() + 8.0, y - 7.0), Align2::LEFT_CENTER, &(i + 1).to_string(), 9.0, p.muted);
        }
    }

    // notes
    let (rh, lh) = tones();
    for n in &d.notes {
        let Some((x0, x1, black)) = key_span(rect.left(), rect.width(), lo, hi, n.midi) else { continue };
        let y1 = y_of(n.start);
        let y0 = y_of(n.start + n.dur);
        if y1 < rect.top() || y0 > bottom {
            continue;
        }
        let inset = if black { 1.0 } else { 2.0 };
        let r = Rect::from_min_max(Pos2::new(x0 + inset, y0 + 1.5), Pos2::new(x1 - inset, y1 - 1.5));
        if r.height() < 2.0 {
            continue;
        }
        let dim = d.dim_hand == Some(n.hand);
        let cur = !dim && d.cur == Some(n.onset);
        let col = if cur { p.accent } else if n.hand == 0 { rh } else { lh };
        let col = if dim { col.gamma_multiply(0.28) } else { col };
        painter.rect_filled(r, CornerRadius::same(4), col);
        if black && !cur {
            // keep black-key notes distinguishable: a thin outline in the page colour
            painter.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, p.bg), egui::StrokeKind::Inside);
        }
        if d.fingers && n.finger > 0 && !dim && r.height() >= 12.0 && r.width() >= 9.0 {
            // at the bottom of the bar, where it meets the key
            let c = Pos2::new(r.center().x, r.bottom().min(bottom) - 6.5);
            if c.y - 5.0 >= r.top().max(rect.top()) {
                let ink = if cur { Color32::WHITE } else { p.bg };
                painter.text(c, Align2::CENTER_CENTER, n.finger.to_string(), egui::FontId::new(10.0, theme::label_family()), ink);
            }
        }
    }
    // hit line where the notes meet the keys
    painter.line_segment([Pos2::new(rect.left(), bottom - 0.5), Pos2::new(rect.right(), bottom - 0.5)], Stroke::new(1.5, p.accent.gamma_multiply(0.8)));
    // legend
    if d.notes.iter().any(|n| n.hand == 1) {
        for (i, (col, lab)) in [(rh, "RIGHT"), (lh, "LEFT")].into_iter().enumerate() {
            let c = Pos2::new(rect.right() - 150.0 + i as f32 * 70.0, rect.top() + 12.0);
            painter.circle_filled(c, 3.5, col);
            theme::paint_label(&painter, Pos2::new(c.x + 8.0, c.y), Align2::LEFT_CENTER, lab, 9.0, p.muted);
        }
    }
    if d.pending {
        theme::paint_label(&painter, Pos2::new(rect.center().x, rect.top() + 12.0), Align2::CENTER_CENTER, "CLICK THE END BAR", 9.5, p.accent);
    }

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let beat = d.pos + (bottom - pos.y) / ppb;
            return Some(bar_of_beat(&d.spans, beat));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::score::Clef;

    #[test]
    fn bars_and_notes_of_a_score() {
        let s = Score::new(Clef::Treble, "C4q D4q E4h | F4w").staff(Clef::Bass, "C3w | F2w");
        let sp = bar_spans(&s);
        assert_eq!(sp, vec![(0.0, 4.0), (4.0, 8.0)]);
        assert_eq!(bar_of_beat(&sp, 0.0), 0);
        assert_eq!(bar_of_beat(&sp, 3.99), 0);
        assert_eq!(bar_of_beat(&sp, 4.0), 1);
        assert_eq!(bar_of_beat(&sp, 99.0), 1);
        let n = notes_of(&s);
        assert_eq!(n.len(), 6);
        assert!(n.iter().any(|x| x.hand == 1 && x.midi == 48 && x.onset == 0));
    }

    #[test]
    fn pickup_makes_a_short_first_bar() {
        let s = crate::songs::brahms();
        let sp = bar_spans(&s);
        assert_eq!(sp[0], (0.0, 1.0));
        assert_eq!(sp[1], (1.0, 4.0));
    }

    #[test]
    fn key_spans_follow_the_keyboard() {
        // C4..B4: 7 white keys across 700 px
        let c = key_span(0.0, 700.0, 60, 71, 60).unwrap();
        assert_eq!((c.0, c.1, c.2), (0.0, 100.0, false));
        let e = key_span(0.0, 700.0, 60, 71, 64).unwrap();
        assert_eq!((e.0, e.1), (200.0, 300.0));
        // C#4 straddles the C/D boundary
        let cs = key_span(0.0, 700.0, 60, 71, 61).unwrap();
        assert!(cs.2 && ((cs.0 + cs.1) / 2.0 - 100.0).abs() < 1e-3);
        assert!(key_span(0.0, 700.0, 60, 71, 72).is_none());
    }
}
