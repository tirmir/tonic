//! Draws a `Score` with the egui painter.

use crate::music::{key_sig_map, SpelledNote, FLAT_ORDER, SHARP_ORDER};
use crate::score::{Clef, Event, Score};
use crate::theme::{self, pal};
use eframe::egui::{self, epaint::CubicBezierShape, Align2, Color32, CornerRadius, FontFamily, FontId, Painter, Pos2, Rect, Sense, Shape, Stroke, Vec2};
use std::collections::HashMap;

pub struct StaffOpts<'a> {
    pub id: &'a str,
    /// distance between staff lines in points
    pub ls: f32,
    pub highlight: Option<usize>,
    /// per-onset result colours (Some(true) = hit, Some(false) = miss)
    pub results: &'a [Option<bool>],
    pub labels: bool,
    /// Shade this beat span (A-B loop).
    pub loop_span: Option<(f32, f32)>,
    /// Report clicks (beat of the nearest note, staff and diatonic step under the pointer).
    pub pick: bool,
    /// Editing mode: no final double bar, room after the last note, steady staff height.
    pub open_end: bool,
    pub ghost: Option<Ghost>,
    /// Scroll so this beat is in view whenever it changes (editing).
    pub scroll_to: Option<f32>,
    /// Continuous playback position in beats (a running clock): the staff glides with it.
    pub follow_beat: Option<f32>,
    /// Draw bar-lines but not the time signature ("which time signature?" questions).
    pub hide_time: bool,
    /// Text under each event of the first staff (rests included, empty = none): sargam syllables.
    pub texts: Option<&'a [String]>,
    /// Draw finger numbers where the score has them: above a treble staff, below a bass staff.
    pub fingers: bool,
    /// A staff drawn faintly (the hand the app is playing).
    pub dim_staff: Option<usize>,
}

/// A translucent note that follows the pointer where the next note would go (composer).
#[derive(Clone)]
pub struct Ghost {
    /// Beat at which the next note on each staff would start.
    pub ends: Vec<f32>,
    pub beats: f32,
    pub rest: bool,
    /// Accidental override (None = follow the key signature).
    pub acc: Option<i8>,
}

/// What a click on the staff means.
#[derive(Clone, Copy, Debug)]
pub struct StaffPick {
    pub beat: f32,
    pub staff: usize,
    /// Diatonic step (C4 = 28).
    pub dia: i32,
}

impl<'a> StaffOpts<'a> {
    pub fn new(id: &'a str) -> Self {
        StaffOpts { id, ls: 11.0, highlight: None, results: &[], labels: false, loop_span: None, pick: false, open_end: false, ghost: None, scroll_to: None, follow_beat: None, hide_time: false, texts: None, fingers: true, dim_staff: None }
    }
    pub fn loop_span(mut self, s: Option<(f32, f32)>) -> Self {
        self.loop_span = s;
        self
    }
    pub fn pick(mut self, p: bool) -> Self {
        self.pick = p;
        self
    }
    pub fn open_end(mut self, o: bool) -> Self {
        self.open_end = o;
        self
    }
    pub fn scroll_to(mut self, b: Option<f32>) -> Self {
        self.scroll_to = b;
        self
    }
    pub fn follow_beat(mut self, b: Option<f32>) -> Self {
        self.follow_beat = b;
        self
    }
    pub fn ghost(mut self, g: Option<Ghost>) -> Self {
        self.ghost = g;
        self
    }
    pub fn hide_time(mut self, h: bool) -> Self {
        self.hide_time = h;
        self
    }
    pub fn ls(mut self, ls: f32) -> Self {
        self.ls = ls;
        self
    }
    pub fn highlight(mut self, h: Option<usize>) -> Self {
        self.highlight = h;
        self
    }
    pub fn results(mut self, r: &'a [Option<bool>]) -> Self {
        self.results = r;
        self
    }
    pub fn texts(mut self, t: Option<&'a [String]>) -> Self {
        self.texts = t;
        self
    }
    pub fn fingers(mut self, f: bool) -> Self {
        self.fingers = f;
        self
    }
    pub fn dim_staff(mut self, s: Option<usize>) -> Self {
        self.dim_staff = s;
        self
    }
    pub fn labels(mut self, l: bool) -> Self {
        self.labels = l;
        self
    }
}

const TREBLE_SIZE: f32 = 7.4; // in line spaces
const TREBLE_DY: f32 = 0.0;
const BASS_SIZE: f32 = 4.6;
const BASS_DY: f32 = 0.0;
/// Diatonic step (C4 = 28) of the bottom staff line. Alto: F3, middle line C4. Tenor: D3, fourth line C4.
pub const ALTO_BOTTOM_DIA: i32 = 24;
pub const TENOR_BOTTOM_DIA: i32 = 22;

/// Diatonic step of the bottom line of a clef's staff.
pub fn clef_bottom_dia(c: Clef) -> i32 {
    Geom { clef: c, top_y: 0.0, ls: 1.0 }.bottom_dia()
}

/// Vertical position of a note (diatonic step) on a staff whose top line is at `top_y`.
pub fn note_y(clef: Clef, top_y: f32, ls: f32, dia: i32) -> f32 {
    Geom { clef, top_y, ls }.dia_y(dia)
}

/// Where the C clef sign is centred (the line that is middle C), measured from the top line in spaces.
pub fn c_clef_line(clef: Clef) -> Option<f32> {
    match clef {
        Clef::Alto => Some(2.0),
        Clef::Tenor => Some(1.0),
        _ => None,
    }
}

struct Geom {
    clef: Clef,
    top_y: f32,
    ls: f32,
}

impl Geom {
    fn bottom_y(&self) -> f32 {
        if self.clef == Clef::Rhythm {
            self.top_y
        } else {
            self.top_y + 4.0 * self.ls
        }
    }
    fn mid_y(&self) -> f32 {
        if self.clef == Clef::Rhythm {
            self.top_y
        } else {
            self.top_y + 2.0 * self.ls
        }
    }
    fn bottom_dia(&self) -> i32 {
        match self.clef {
            Clef::Treble => 30,
            Clef::Bass => 18,
            Clef::Alto => ALTO_BOTTOM_DIA,
            Clef::Tenor => TENOR_BOTTOM_DIA,
            Clef::Rhythm => 34,
        }
    }
    fn dia_y(&self, dia: i32) -> f32 {
        if self.clef == Clef::Rhythm {
            return self.top_y;
        }
        self.bottom_y() - (dia - self.bottom_dia()) as f32 * self.ls / 2.0
    }
}

struct Lay {
    ls: f32,
    x0: f32,
    ppb: f32,
    pad: f32,
    bars: Vec<f32>,
    total: f32,
    /// Editing layout: positions never use the final-barline special case.
    open: bool,
    right_end: f32,
    /// Extra room for accidentals: (beat, cumulative points), one knot per onset, ascending.
    extra: Vec<(f32, f32)>,
    /// Bar-line beats that need the line further left than usual: (beat, distance before the note).
    leads: Vec<(f32, f32)>,
    /// How far each onset reaches to the left of its beat position (heads and accidentals).
    lefts: Vec<(f32, f32)>,
}

/// Gap kept between a notehead and the accidental of the following note, in line spaces.
const ACC_GAP: f32 = 0.2;
/// Usual distance from a bar-line to the note after it, in line spaces.
const BAR_LEAD: f32 = 1.15;

impl Lay {
    fn k(&self, t: f32) -> usize {
        self.bars.iter().filter(|&&b| b <= t + 0.001).count()
    }
    /// Accidental room accumulated up to and including beat `t`.
    fn cum(&self, t: f32) -> f32 {
        let i = self.extra.partition_point(|k| k.0 <= t + 0.001);
        if i == 0 { 0.0 } else { self.extra[i - 1].1 }
    }
    /// `cum` ramped between onsets, so that it never jumps.
    fn cum_cont(&self, t: f32) -> f32 {
        let i = self.extra.partition_point(|k| k.0 <= t);
        if i == 0 {
            return self.extra.first().map(|k| k.1).unwrap_or(0.0);
        }
        let (a, ca) = self.extra[i - 1];
        match self.extra.get(i) {
            Some(&(b, cb)) => ca + (cb - ca) * ((t - a) / (b - a).max(0.001)).clamp(0.0, 1.0),
            None => ca,
        }
    }
    fn x(&self, t: f32) -> f32 {
        let kk = if !self.open && (t - self.total).abs() < 0.001 { self.bars.len() + 1 } else { self.k(t) };
        self.x0 + t * self.ppb + kk as f32 * self.pad + self.cum(t)
    }
    /// Like `x` but the per-bar padding ramps in smoothly across each bar, so a steadily
    /// advancing beat gives a steadily advancing x.
    fn x_cont(&self, t: f32) -> f32 {
        let k = self.k(t);
        let prev = if k == 0 { 0.0 } else { self.bars[k - 1] };
        let next = self.bars.get(k).copied().unwrap_or(self.total.max(prev + 0.001));
        let frac = ((t - prev) / (next - prev).max(0.001)).clamp(0.0, 1.0);
        self.x0 + t * self.ppb + (k as f32 + frac) * self.pad + self.cum_cont(t)
    }
    fn bar_x(&self, t: f32) -> f32 {
        let lead = self.leads.iter().find(|l| (l.0 - t).abs() < 0.001).map(|l| l.1).unwrap_or(BAR_LEAD * self.ls);
        self.x(t) - lead
    }
    fn left_of(&self, t: f32) -> f32 {
        self.lefts.iter().find(|l| (l.0 - t).abs() < 0.001).map(|l| l.1).unwrap_or(0.62 * self.ls)
    }
}

/// Which notes of a chord (sorted by pitch) show an accidental, given what is already in force
/// in this bar; updates `state`.
fn shown_accidentals(notes: &[SpelledNote], state: &mut HashMap<(u8, i8), i8>, ksig: &[i8; 7]) -> Vec<bool> {
    notes
        .iter()
        .map(|n| {
            let cur = state.get(&(n.letter, n.octave)).copied().unwrap_or(ksig[n.letter as usize]);
            let show = n.acc != cur;
            if show {
                state.insert((n.letter, n.octave), n.acc);
            }
            show
        })
        .collect()
}

/// How far one event reaches left and right of its beat position, with `n_acc` accidentals.
fn event_extent(g: &Geom, e: &Event, beam: Option<(bool, f32)>, n_acc: usize) -> (f32, f32) {
    let ls = g.ls;
    let wb = written(e.beats);
    if e.is_rest() {
        let r = if is_dotted(wb) { 1.1 * ls } else { 0.6 * ls };
        return (0.6 * ls, r);
    }
    let rx = if wb >= 4.0 { 0.72 * ls } else { 0.62 * ls };
    let up = beam.map(|b| b.0).unwrap_or_else(|| stem_up(g, e));
    let mut d: Vec<i32> = e.notes.iter().map(|n| n.diatonic()).collect();
    d.sort();
    let second = d.windows(2).any(|w| w[1] - w[0] == 1);
    let shift = if second { 2.0 * rx * 0.92 } else { 0.0 };
    let mut left = rx + if up { 0.0 } else { shift };
    let mut right = rx + if up { shift } else { 0.0 };
    if n_acc > 0 && g.clef != Clef::Rhythm {
        left += 0.85 * ls + (n_acc - 1) as f32 * ls + 0.5 * ls;
    }
    if is_dotted(wb) {
        right += 0.55 * ls + 0.17 * ls + 0.4;
    }
    if up && beam.is_none() && wb < 4.0 && flags_for(wb) > 0 {
        right = right.max(0.93 * rx + 1.25 * ls);
    }
    (left, right)
}

/// Per event of one staff: (start beat, left reach, right reach, has an accidental).
fn extents(g: &Geom, events: &[Event], bars: &[f32], ksig: &[i8; 7]) -> Vec<(f32, f32, f32, bool)> {
    let beams = beam_groups(g, events);
    let mut state = HashMap::new();
    let (mut t, mut next_bar) = (0.0f32, 0usize);
    let mut out = Vec::with_capacity(events.len());
    for (i, e) in events.iter().enumerate() {
        while next_bar < bars.len() && bars[next_bar] <= t + 0.001 {
            state.clear();
            next_bar += 1;
        }
        let mut notes = e.notes.clone();
        notes.sort_by_key(|n| n.diatonic());
        let n_acc = if g.clef == Clef::Rhythm { 0 } else { shown_accidentals(&notes, &mut state, ksig).iter().filter(|&&s| s).count() };
        let (l, r) = event_extent(g, e, beams.get(i).copied().flatten(), n_acc);
        out.push((t, l, r, n_acc > 0));
        t += e.beats;
    }
    out
}

/// Make room before every note that carries an accidental, on both staves together so that
/// notes sharing a beat stay in line. `ghosts` are beats where the composer has an accidental armed.
fn space_accidentals(score: &Score, lay: &mut Lay, ghosts: &[f32]) {
    let ls = lay.ls;
    let ksig = key_sig_map(score.key);
    let staves: Vec<Vec<(f32, f32, f32, bool)>> = score
        .staves
        .iter()
        .map(|st| extents(&Geom { clef: st.clef, top_y: 0.0, ls }, &st.events, &lay.bars, &ksig))
        .collect();
    let mut beats: Vec<f32> = staves.iter().flatten().map(|e| e.0).chain(ghosts.iter().copied()).collect();
    beats.sort_by(|a, b| a.partial_cmp(b).unwrap());
    beats.dedup_by(|a, b| (*a - *b).abs() < 0.001);
    lay.extra.clear();
    lay.leads.clear();
    lay.lefts.clear();
    let mut cum = 0.0f32;
    for &t in &beats {
        let here = |s: &Vec<(f32, f32, f32, bool)>| s.iter().find(|e| (e.0 - t).abs() < 0.001).copied();
        let ghost = ghosts.iter().any(|g| (g - t).abs() < 0.001);
        let ghost_left = if ghost { Some(1.97 * ls) } else { None };
        let acc_left = staves.iter().filter_map(here).filter(|e| e.3).map(|e| e.1).chain(ghost_left).fold(0.0f32, f32::max);
        let barline = lay.bars.iter().any(|b| (b - t).abs() < 0.001);
        let lead = if barline { (acc_left + 0.25 * ls).max(BAR_LEAD * ls) } else { BAR_LEAD * ls };
        let widened = barline && lead > BAR_LEAD * ls + 0.001;
        // position without the room being decided here
        let at = lay.x(t) - lay.cum(t) + cum;
        let mut add = 0.0f32;
        for s in &staves {
            let now = here(s);
            let prev = s.iter().rev().find(|e| e.0 < t - 0.001);
            let needs = now.map(|e| e.3).unwrap_or(false) || ghost || widened;
            if !needs {
                continue;
            }
            match prev {
                Some(p) => {
                    let gap = at - lay.x(p.0);
                    let want = if widened {
                        p.2 + 0.25 * ls + lead
                    } else {
                        p.2 + ACC_GAP * ls + now.map(|e| e.1).unwrap_or(acc_left)
                    };
                    add = add.max(want - gap);
                }
                None => add = add.max(now.map(|e| e.1).unwrap_or(acc_left) - 1.2 * ls),
            }
        }
        cum += add;
        lay.extra.push((t, cum));
        if widened {
            lay.leads.push((t, lead));
        }
        let left = staves.iter().filter_map(here).map(|e| e.1).fold(0.0f32, f32::max);
        lay.lefts.push((t, left));
    }
}

/// Scroll position that puts an onset in the first note's slot, so that no notehead rests half
/// hidden under the pinned header. `at_end` snaps forwards, so the last notes stay visible.
fn snap_scroll(lay: &Lay, onsets: &[crate::score::Onset], target: f32, at_end: bool) -> f32 {
    if target <= 0.5 {
        return 0.0;
    }
    let slot = |t: f32| (lay.x(t) - lay.x0 - (lay.left_of(t) - 0.62 * lay.ls)).max(0.0);
    let all = onsets.iter().map(|o| slot(o.start));
    let found = if at_end {
        all.filter(|&p| p >= target - 0.5).fold(None, |a: Option<f32>, p| Some(a.map_or(p, |a| a.min(p))))
    } else {
        all.filter(|&p| p <= target + 0.5).fold(None, |a: Option<f32>, p| Some(a.map_or(p, |a| a.max(p))))
    };
    found.unwrap_or(if at_end { target } else { 0.0 })
}

fn is_dotted(b: f32) -> bool {
    [0.375f32, 0.75, 1.5, 3.0, 6.0].iter().any(|d| (d - b).abs() < 0.01)
}

/// Is this duration a triplet value (1/6, 1/3, 2/3, 4/3 or 8/3 of a beat)?
pub fn is_triplet(b: f32) -> bool {
    let n = (b * 12.0).round();
    (b * 12.0 - n).abs() < 0.05 && matches!(n as i32, 2 | 4 | 8 | 16 | 32)
}

/// The note value as written: a triplet eighth (1/3 beat) is drawn as an eighth.
fn written(b: f32) -> f32 {
    if is_triplet(b) {
        b * 1.5
    } else {
        b
    }
}

pub fn flags_for(b: f32) -> usize {
    let b = written(b);
    if b >= 1.0 {
        0
    } else if b >= 0.49 {
        1
    } else {
        2
    }
}

fn stem_up(geom: &Geom, e: &Event) -> bool {
    if geom.clef == Clef::Rhythm {
        return true;
    }
    let mid_dia = geom.bottom_dia() + 4;
    let avg: f32 = e.notes.iter().map(|n| n.diatonic() as f32).sum::<f32>() / e.notes.len().max(1) as f32;
    avg < mid_dia as f32
}

fn pitch_extent(geom: &Geom, staff_events: &[Event]) -> (i32, i32) {
    let top_dia = geom.bottom_dia() + 8;
    let mut hi = top_dia;
    let mut lo = geom.bottom_dia();
    for e in staff_events {
        if e.notes.is_empty() || geom.clef == Clef::Rhythm {
            continue;
        }
        let up = stem_up(geom, e);
        let mx = e.notes.iter().map(|n| n.diatonic()).max().unwrap();
        let mn = e.notes.iter().map(|n| n.diatonic()).min().unwrap();
        hi = hi.max(mx);
        lo = lo.min(mn);
        if e.beats < 4.0 {
            let room = if is_triplet(e.beats) { 9 } else { 7 };
            if up {
                hi = hi.max(mx + room);
            } else {
                lo = lo.min(mn - room);
            }
        }
    }
    (lo, hi)
}

/// Vertical distance between stacked finger numbers, in line spaces.
const FINGER_ROW: f32 = 1.2;

/// Where the stem of `e` ends, relative to the same origin as `g.top_y`.
fn stem_tip(g: &Geom, e: &Event, up: bool) -> f32 {
    let lo_y = e.notes.iter().map(|n| g.dia_y(n.diatonic())).fold(f32::MAX, f32::min);
    let hi_y = e.notes.iter().map(|n| g.dia_y(n.diatonic())).fold(f32::MIN, f32::max);
    if up {
        (lo_y - 3.5 * g.ls).min(g.mid_y())
    } else {
        (hi_y + 3.5 * g.ls).max(g.mid_y())
    }
}

/// Per event, the triplet bracket it sits under or over: (bracket above, bracket y).
fn triplet_edges(g: &Geom, events: &[Event]) -> Vec<Option<(bool, f32)>> {
    let mut out = vec![None; events.len()];
    let mut i = 0;
    while i < events.len() {
        if !is_triplet(events[i].beats) {
            i += 1;
            continue;
        }
        let mut j = i;
        while j < events.len() && is_triplet(events[j].beats) {
            j += 1;
        }
        let mut k = i;
        while k + 3 <= j {
            let grp: Vec<&Event> = events[k..k + 3].iter().collect();
            let b = bracket_line(g, &grp);
            for o in &mut out[k..k + 3] {
                *o = Some(b);
            }
            k += 3;
        }
        i = j;
    }
    out
}

/// Finger numbers of one staff: per event, (centre y, finger) relative to the same origin as
/// `g.top_y`. They go above a treble staff and below a bass staff, outside the note heads, stems,
/// beams and triplet brackets, the highest note's number on top.
fn finger_marks(g: &Geom, events: &[Event], beams: &[Option<(bool, f32)>]) -> Vec<Vec<(f32, u8)>> {
    let ls = g.ls;
    let below = g.clef == Clef::Bass;
    let trip = triplet_edges(g, events);
    events
        .iter()
        .enumerate()
        .map(|(ei, e)| {
            if e.fingers.is_empty() || g.clef == Clef::Rhythm {
                return vec![];
            }
            let mut notes: Vec<(i32, u8)> = e.notes.iter().enumerate().map(|(i, n)| (n.diatonic(), e.finger(i))).collect();
            // nearest to the staff first: lowest note when above, highest when below
            notes.sort_by_key(|n| if below { -n.0 } else { n.0 });
            let beam = beams.get(ei).copied().flatten();
            let up = beam.map(|b| b.0).unwrap_or_else(|| stem_up(g, e));
            let side = if below { 1.0 } else { -1.0 };
            let outer = |a: f32, b: f32| if below { a.max(b) } else { a.min(b) };
            let mut edge = if below { g.bottom_y() } else { g.top_y };
            for n in &e.notes {
                edge = outer(edge, g.dia_y(n.diatonic()) + side * 0.5 * ls);
            }
            if written(e.beats) < 4.0 && up != below {
                edge = outer(edge, beam.map(|b| b.1).unwrap_or_else(|| stem_tip(g, e, up)));
            }
            if let Some((above_bracket, y)) = trip[ei] {
                if above_bracket != below {
                    edge = outer(edge, y + side * 0.7 * ls);
                }
            }
            let first = edge + side * 0.8 * ls;
            notes.iter().filter(|n| n.1 > 0).enumerate().map(|(row, n)| (first + side * row as f32 * FINGER_ROW * ls, n.1)).collect()
        })
        .collect()
}

/// Room (in line spaces) the finger numbers need above the top line and below the bottom line.
fn finger_room(g: &Geom, events: &[Event]) -> (f32, f32) {
    let beams = beam_groups(g, events);
    let (mut above, mut below) = (0.0f32, 0.0f32);
    for (y, _) in finger_marks(g, events, &beams).into_iter().flatten() {
        above = above.max((g.top_y - y) / g.ls + 0.8);
        below = below.max((y - g.bottom_y()) / g.ls + 0.8);
    }
    (above, below)
}

pub fn score_height(score: &Score, ls: f32, labels: bool) -> f32 {
    let (_, h) = stack(score, ls, labels, false, true, 0.0);
    h
}

/// Returns staff geometries and total height.
fn stack(score: &Score, ls: f32, labels: bool, roomy: bool, fingers: bool, top: f32) -> (Vec<Geom>, f32) {
    let mut geoms = Vec::new();
    let mut y = top;
    let n = score.staves.len();
    let mut prev_below = 0.0;
    for (i, st) in score.staves.iter().enumerate() {
        let mut g = Geom { clef: st.clef, top_y: 0.0, ls };
        let (above, below) = if st.clef == Clef::Rhythm {
            (3.0, 3.0)
        } else {
            let (mut lo, mut hi) = pitch_extent(&g, &st.events);
            if roomy {
                lo = lo.min(g.bottom_dia() - 5);
                hi = hi.max(g.bottom_dia() + 13);
            }
            let above = ((hi - (g.bottom_dia() + 8)) as f32 / 2.0 + 1.3).max(1.8);
            let below = (((g.bottom_dia() - lo) as f32 / 2.0) + 1.3).max(1.8);
            (above, below)
        };
        let trip = st.events.iter().any(|e| is_triplet(e.beats));
        let (above, below) = if trip { (above + 2.2, below + 2.2) } else { (above, below) };
        let (fa, fb) = if fingers { finger_room(&g, &st.events) } else { (0.0, 0.0) };
        let (above, below) = (above.max(fa), below.max(fb));
        let below = if labels { below + 1.6 } else { below };
        let gap = if i == 0 { above } else { (prev_below + above).max(4.5) };
        y += gap * ls;
        g.top_y = y;
        y += if st.clef == Clef::Rhythm { 0.0 } else { 4.0 * ls };
        prev_below = below;
        geoms.push(g);
    }
    y += prev_below * ls;
    let _ = n;
    (geoms, y - top)
}

/// Draws the score. With `pick` set, returns what a click landed on.
pub fn show(ui: &mut egui::Ui, score: &Score, o: &StaffOpts) -> Option<StaffPick> {
    let ls = o.ls;
    let p = pal();
    let onsets = score.onsets();
    let total = score.total_beats();
    let mut bars = score.barlines();
    if o.open_end && score.time.is_some() && total > 0.001 {
        let bl = score.bar_len();
        if ((total / bl) - (total / bl).round()).abs() * bl < 0.001 {
            bars.push(total);
        }
    }
    // header width
    let rhythm_only = score.staves.iter().all(|s| s.clef == Clef::Rhythm);
    let nacc = score.key.unsigned_abs() as usize;
    let mut x = 0.8 * ls + brace_indent(score.staves.len(), ls);
    if !rhythm_only {
        x += 3.4 * ls;
    }
    if nacc > 0 && !rhythm_only {
        x += nacc as f32 * 1.05 * ls + 0.6 * ls;
    }
    if score.time.is_some() && !o.hide_time {
        x += 2.8 * ls;
    }
    let x0 = x + 1.6 * ls;
    let ppb = 4.0 * ls;
    let mut lay = Lay { ls, x0, ppb, pad: 2.0 * ls, bars, total, open: o.open_end, right_end: 0.0, extra: vec![], leads: vec![], lefts: vec![] };
    let armed: Vec<f32> = o.ghost.as_ref().filter(|g| g.acc.is_some() && !g.rest).map(|g| g.ends.clone()).unwrap_or_default();
    space_accidentals(score, &mut lay, &armed);
    let end_beat = o.ghost.as_ref().map(|g| g.ends.iter().copied().fold(total, f32::max)).unwrap_or(total);
    let width = if o.open_end { lay.x(end_beat) + 6.0 * ls } else { lay.x(total) + 0.6 * ls };
    let (geoms, height) = stack(score, ls, o.labels || o.texts.is_some(), o.open_end, o.fingers, 0.0);
    let avail = ui.available_width();
    lay.right_end = width.max(avail) - 0.3 * ls;

    // smooth scrolling: our own position, eased every frame, drawn with a translated painter
    let max_scroll = (width - avail).max(0.0);
    let sid = ui.scope_id().with(("staffscroll", o.id));
    let mut st: ScrollState = ui.data(|d| d.get_temp(sid)).unwrap_or(ScrollState { pos: f32::NAN, goal: f32::NAN });
    let follow = o.follow_beat.is_some();
    let target = if let Some(b) = o.follow_beat {
        lay.x_cont(b) - avail * 0.35
    } else if let Some(h) = o.highlight {
        onsets.get(h).map(|on| lay.x(on.start) - avail * 0.35).unwrap_or(0.0)
    } else if let Some(b) = o.scroll_to {
        let tx = lay.x(b);
        if tx > avail - 6.0 * ls { tx - avail * 0.75 } else { 0.0 }
    } else {
        0.0
    }
    .clamp(0.0, max_scroll);
    // at rest (not gliding with a clock) stop on a note boundary
    let target = if follow { target } else { snap_scroll(&lay, &onsets, target, target >= max_scroll - 0.5) };
    let max_pos = max_scroll.max(target);
    let dt = ui.ctx().input(|i| i.stable_dt).clamp(0.0, 0.1);
    if st.pos.is_nan() {
        st = ScrollState { pos: target, goal: target };
    }
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(avail, height), if o.pick { Sense::click() } else { Sense::hover() });
    // manual scrolling (wheel / trackpad) when nothing is driving the staff
    if !follow && resp.hovered() && max_scroll > 0.0 {
        let dx = ui.ctx().input(|i| i.smooth_scroll_delta.x);
        if dx != 0.0 {
            st.pos = (st.pos - dx).clamp(0.0, max_pos);
            st.goal = target;
        }
    }
    if follow || (target - st.goal).abs() > 0.01 || (target - st.pos).abs() > 0.1 {
        st.goal = target;
        st.pos = scroll_step(st.pos, target, dt, follow);
    }
    st.pos = st.pos.clamp(0.0, max_pos);
    ui.data_mut(|d| d.insert_temp(sid, st));
    if follow || (target - st.pos).abs() > 0.1 {
        ui.ctx().request_repaint();
    }
    let out = (|| -> Option<StaffPick> {
        let org = Pos2::new(rect.min.x - st.pos, rect.min.y);
        let painter = ui.painter_at(rect);
        draw(&painter, org, score, o, &lay, &geoms, &onsets, height, st.pos);
        // staff and diatonic step under the pointer
        let under = |pos: Pos2| -> Option<(usize, i32)> {
            let y = pos.y - rect.min.y;
            let (si, g) = geoms.iter().enumerate().min_by(|a, b| (a.1.mid_y() - y).abs().partial_cmp(&(b.1.mid_y() - y).abs()).unwrap())?;
            if g.clef == Clef::Rhythm {
                return None;
            }
            let dia = g.bottom_dia() + ((g.bottom_y() - y) / (ls / 2.0)).round() as i32;
            Some((si, dia.clamp(g.bottom_dia() - 8, g.bottom_dia() + 16)))
        };
        let hover = if o.ghost.is_some() { resp.hover_pos().and_then(|p| under(p).map(|u| (p, u))) } else { None };
        if let (Some(gh), Some((_, (si, dia)))) = (&o.ghost, hover) {
            draw_ghost(&painter, org, score, gh, &lay, &geoms[si], si, dia);
        }
        if o.pick && resp.clicked() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let x = pos.x - org.x;
                let beat = onsets.iter().min_by(|a, b| (lay.x(a.start) - x).abs().partial_cmp(&(lay.x(b.start) - x).abs()).unwrap()).map(|n| n.start).unwrap_or(0.0);
                if let Some((staff, dia)) = under(pos) {
                    return Some(StaffPick { beat, staff, dia });
                }
            }
        }
        None
    })();
    let _ = p;
    out
}

#[derive(Clone, Copy)]
struct ScrollState {
    pos: f32,
    goal: f32,
}

/// One frame of staff scrolling. Exponential smoothing (no overshoot, frame-rate independent):
/// gentle while following a clock (constant velocity with a small constant lag), a touch faster
/// for note-by-note moves, and quicker still for backward jumps (restart / loop) instead of a snap.
fn scroll_step(pos: f32, target: f32, dt: f32, follow: bool) -> f32 {
    let k = if target < pos { 14.0 } else if follow { 7.0 } else { 9.0 };
    pos + (target - pos) * (1.0 - (-dt * k).exp())
}

fn staff_color() -> Color32 {
    let p = pal();
    p.muted.gamma_multiply(if theme::is_dark() { 0.85 } else { 0.9 })
}

fn draw(painter: &Painter, org: Pos2, score: &Score, o: &StaffOpts, lay: &Lay, geoms: &[Geom], onsets: &[crate::score::Onset], height: f32, sticky: f32) {
    let p = pal();
    let ls = lay.ls;
    let off = org.to_vec2();
    let lines = Stroke::new(1.0, staff_color());
    let ink = p.text;
    let right = if lay.open { lay.right_end } else { lay.x(lay.total) - 1.15 * ls };
    let left = org.x;
    let indent = brace_indent(geoms.len(), ls);
    // right edge of the pinned header once scrolled: notes reaching it are not drawn
    let header_end = (sticky > 0.5).then_some(left + sticky + lay.x0 - 1.0 * ls);
    let rhythm_only = geoms.iter().all(|g| g.clef == Clef::Rhythm);

    // A-B loop band
    if let Some((a, b)) = o.loop_span {
        let xa = lay.bar_x(a) + off.x;
        let xb = if b >= lay.total - 0.001 { lay.x(lay.total) - 0.5 * ls } else { lay.bar_x(b) } + off.x;
        let r = Rect::from_min_max(Pos2::new(xa, org.y + 0.2 * ls), Pos2::new(xb, org.y + height - 0.2 * ls));
        painter.rect_filled(r, CornerRadius::same(6), p.accent.gamma_multiply(if theme::is_dark() { 0.10 } else { 0.07 }));
        painter.line_segment([Pos2::new(xa, r.top()), Pos2::new(xa, r.bottom())], Stroke::new(1.2, p.accent));
        painter.line_segment([Pos2::new(xb, r.top()), Pos2::new(xb, r.bottom())], Stroke::new(1.2, p.accent));
        theme::paint_label(painter, Pos2::new(xa + 5.0, r.top() + 6.0), Align2::LEFT_CENTER, "A", 9.0, p.accent);
        theme::paint_label(painter, Pos2::new(xb - 5.0, r.top() + 6.0), Align2::RIGHT_CENTER, "B", 9.0, p.accent);
    }

    // highlight band behind the current onset
    if let Some(h) = o.highlight {
        if let Some(on) = onsets.get(h) {
            let cx = lay.x(on.start) + off.x;
            let r = Rect::from_min_max(Pos2::new(cx - 1.0 * ls, org.y + 0.3 * ls), Pos2::new(cx + 1.0 * ls, org.y + height - 0.3 * ls));
            painter.rect_filled(r, CornerRadius::same(8), p.accent.gamma_multiply(0.16));
        }
    }

    // staves
    for g in geoms {
        if g.clef == Clef::Rhythm {
            let y = g.top_y + off.y;
            painter.line_segment([Pos2::new(left + 0.4 * ls, y), Pos2::new(right + off.x, y)], lines);
        } else {
            for i in 0..5 {
                let y = g.top_y + i as f32 * ls + off.y;
                painter.line_segment([Pos2::new(left + 0.4 * ls + indent, y), Pos2::new(right + off.x, y)], lines);
            }
        }
    }
    let top_of = |g: &Geom| if g.clef == Clef::Rhythm { g.top_y - ls } else { g.top_y };
    let bot_of = |g: &Geom| if g.clef == Clef::Rhythm { g.top_y + ls } else { g.top_y + 4.0 * ls };
    let first = &geoms[0];
    let last = &geoms[geoms.len() - 1];

    // barlines
    let ytop = top_of(first) + off.y;
    let ybot = bot_of(last) + off.y;
    let bl = Stroke::new(1.0, ink.gamma_multiply(0.8));
    if geoms.len() > 1 {
        for &b in &lay.bars {
            let x = lay.bar_x(b) + off.x;
            painter.line_segment([Pos2::new(x, ytop), Pos2::new(x, ybot)], bl);
        }
    } else {
        for &b in &lay.bars {
            let x = lay.bar_x(b) + off.x;
            painter.line_segment([Pos2::new(x, ytop), Pos2::new(x, ybot)], bl);
        }
    }
    if !lay.open {
        let x = lay.bar_x(lay.total) + off.x;
        painter.line_segment([Pos2::new(x - 0.45 * ls, ytop), Pos2::new(x - 0.45 * ls, ybot)], Stroke::new(1.0, ink));
        painter.line_segment([Pos2::new(x + 0.1 * ls, ytop), Pos2::new(x + 0.1 * ls, ybot)], Stroke::new(3.0, ink));
    }

    // onset lookup
    let onset_of = |t: f32| onsets.iter().position(|on| (on.start - t).abs() < 0.001);
    let color_for = |t: f32| -> Color32 {
        match onset_of(t) {
            Some(i) => {
                if o.highlight == Some(i) {
                    p.accent
                } else {
                    match o.results.get(i).copied().flatten() {
                        Some(true) => ink,
                        Some(false) => p.accent,
                        None => ink,
                    }
                }
            }
            None => ink,
        }
    };

    // notes
    let ksig = key_sig_map(score.key);
    for (si, st) in score.staves.iter().enumerate() {
        let g = &geoms[si];
        let mut t = 0.0f32;
        let mut state: HashMap<(u8, i8), i8> = HashMap::new();
        let mut next_bar = 0usize;
        let beams = beam_groups(g, &st.events);
        let dim = o.dim_staff == Some(si);
        let staff_ink = if dim { ink.gamma_multiply(0.3) } else { ink };
        let marks = if o.fingers { finger_marks(g, &st.events, &beams) } else { vec![] };
        let fing_below = if o.fingers { finger_room(g, &st.events).1 } else { 0.0 };
        let label_below = stack_below(g, &st.events, ls).max(fing_below + 0.9);
        for (ei, e) in st.events.iter().enumerate() {
            while next_bar < lay.bars.len() && lay.bars[next_bar] <= t + 0.001 {
                state.clear();
                next_bar += 1;
            }
            let cx = lay.x(t) + off.x;
            let col = if dim { staff_ink } else { color_for(t) };
            let col = match header_end {
                Some(end) => {
                    let n_acc = if st.clef == Clef::Rhythm { 0 } else {
                        let mut notes = e.notes.clone();
                        notes.sort_by_key(|n| n.diatonic());
                        shown_accidentals(&notes, &mut state.clone(), &ksig).iter().filter(|&&s| s).count()
                    };
                    let reach = event_extent(g, e, beams.get(ei).copied().flatten(), n_acc).0;
                    let vis = ((cx - reach - end) / (0.35 * ls)).clamp(0.0, 1.0);
                    if vis <= 0.0 {
                        // still keeps its accidental in force for the rest of the bar
                        let mut notes = e.notes.clone();
                        notes.sort_by_key(|n| n.diatonic());
                        shown_accidentals(&notes, &mut state, &ksig);
                        t += e.beats;
                        continue;
                    }
                    col.gamma_multiply(vis)
                }
                None => col,
            };
            for &(y, f) in marks.get(ei).into_iter().flatten() {
                painter.text(Pos2::new(cx, y + off.y), Align2::CENTER_CENTER, f.to_string(), FontId::new((ls * 1.2).max(10.0), theme::label_family()), col);
            }
            if e.is_rest() {
                draw_rest(painter, g, cx, off.y, e.beats, ls, col);
            } else {
                draw_event(painter, g, e, cx, off.y, ls, col, &ksig, &mut state, st.clef == Clef::Rhythm, beams.get(ei).copied().flatten());
                if let (Some(tx), 0) = (o.texts, si) {
                    if let Some(txt) = tx.get(ei).filter(|x| !x.is_empty()) {
                        let ly = g.bottom_y() + off.y + (label_below - 0.3) * ls;
                        let now = o.highlight.and_then(|h| onsets.get(h)).map(|on| (on.start - t).abs() < 0.001).unwrap_or(false);
                        painter.text(Pos2::new(cx, ly), Align2::CENTER_CENTER, txt, FontId::new(11.5, FontFamily::Proportional), if now { p.accent } else { p.text });
                    }
                } else if o.labels && e.notes.len() == 1 && st.clef != Clef::Rhythm {
                    let ly = g.bottom_y() + off.y + (label_below - 0.3) * ls;
                    theme::paint_label(painter, Pos2::new(cx, ly), Align2::CENTER_CENTER, &e.notes[0].pc_name(), 10.0, p.muted);
                }
            }
            t += e.beats;
        }
        draw_triplets(painter, g, &st.events, lay, off, staff_ink);
        draw_beams(painter, g, &st.events, &beams, lay, off, ls, staff_ink);
    }
    // pinned header (clefs, key, time): follows the left edge of the visible area when scrolled
    let header = |left: f32| {
        if geoms.len() > 1 {
            let ytop = top_of(first) + off.y;
            let ybot = bot_of(last) + off.y;
            let x = left + 0.4 * ls + indent;
            painter.line_segment([Pos2::new(x, ytop), Pos2::new(x, ybot)], Stroke::new(1.2, ink));
            draw_brace(painter, x - 0.35 * ls, ytop, ybot, ls, ink);
        } else if !rhythm_only {
            let x = left + 0.4 * ls;
            let ytop = top_of(first) + off.y;
            let ybot = bot_of(first) + off.y;
            painter.line_segment([Pos2::new(x, ytop), Pos2::new(x, ybot)], Stroke::new(1.0, staff_color()));
        }

        // clefs, key and time signature
        for g in geoms {
            let by = g.bottom_y() + off.y;
            let cx0 = left + 0.9 * ls + indent;
            match g.clef {
                Clef::Treble => {
                    let size = TREBLE_SIZE * ls;
                    // G line is second from bottom
                    let gy = by - ls + TREBLE_DY * ls;
                    painter.text(Pos2::new(cx0, gy), Align2::LEFT_CENTER, "\u{1D11E}", FontId::new(size, FontFamily::Proportional), ink);
                }
                Clef::Bass => {
                    let size = BASS_SIZE * ls;
                    let fy = g.top_y + ls + off.y + BASS_DY * ls;
                    painter.text(Pos2::new(cx0, fy + 0.0), Align2::LEFT_CENTER, "\u{1D122}", FontId::new(size, FontFamily::Proportional), ink);
                }
                Clef::Alto | Clef::Tenor => {
                    // C clef: its centre sits on the line that is middle C
                    let cy = g.top_y + c_clef_line(g.clef).unwrap_or(2.0) * ls + off.y;
                    draw_c_clef(painter, Pos2::new(cx0, cy), ls, ink);
                }
                Clef::Rhythm => {}
            }
            let mut kx = left + indent + 0.9 * ls + if g.clef == Clef::Rhythm { 0.0 } else { 3.4 * ls };
            if score.key != 0 && g.clef != Clef::Rhythm {
                let sharps = score.key > 0;
                for i in 0..score.key.unsigned_abs() as usize {
                    let (letter, tdia) = if sharps {
                        let l = SHARP_ORDER[i];
                        (l, [38, 35, 39, 36, 33, 37, 34][i])
                    } else {
                        let l = FLAT_ORDER[i];
                        (l, [34, 37, 33, 36, 32, 35, 31][i])
                    };
                    let _ = letter;
                    let dia = match g.clef {
                        Clef::Treble => tdia,
                        Clef::Alto => tdia - 7,
                        Clef::Tenor => {
                            let d = tdia - 14;
                            if d < 23 {
                                d + 7
                            } else {
                                d
                            }
                        }
                        _ => tdia - 14,
                    };
                    let y = g.dia_y(dia) + off.y;
                    if sharps {
                        draw_sharp(painter, Pos2::new(kx + 0.4 * ls, y), ls, ink);
                    } else {
                        draw_flat(painter, Pos2::new(kx + 0.35 * ls, y), ls, ink);
                    }
                    kx += 1.05 * ls;
                }
                kx += 0.6 * ls;
            }
            if let Some((n, d)) = score.time.filter(|_| !o.hide_time) {
                let tx = kx + 0.9 * ls;
                let f = FontId::new(ls * 2.7, FontFamily::Proportional);
                let (y1, y2) = if g.clef == Clef::Rhythm {
                    (g.top_y - ls * 1.0, g.top_y + ls * 1.0)
                } else {
                    (g.top_y + ls * 1.0, g.top_y + ls * 3.0)
                };
                painter.text(Pos2::new(tx, y1 + off.y), Align2::CENTER_CENTER, n.to_string(), f.clone(), ink);
                painter.text(Pos2::new(tx, y2 + off.y), Align2::CENTER_CENTER, d.to_string(), f, ink);
            }
        }


    };
    if sticky > 0.5 {
        let hx0 = left + sticky;
        let hend = hx0 + lay.x0 - 1.0 * ls;
        // the whole height: finger numbers and ledger notes must not show through the header
        let r = Rect::from_min_max(Pos2::new(hx0 - 1.0, org.y), Pos2::new(hend, org.y + height));
        painter.rect_filled(r, 0.0, p.surface);
        for g in geoms {
            if g.clef == Clef::Rhythm {
                let y = g.top_y + off.y;
                painter.line_segment([Pos2::new(hx0, y), Pos2::new(hend, y)], lines);
            } else {
                for i in 0..5 {
                    let y = g.top_y + i as f32 * ls + off.y;
                    painter.line_segment([Pos2::new(hx0 + indent + 0.4 * ls, y), Pos2::new(hend, y)], lines);
                }
            }
        }
    }
    header(left + sticky);
}


/// Per event: Some((stem up, beam y relative to the page origin minus offset)) when the event is
/// part of a beamed pair/group of eighths or sixteenths inside one beat.
fn beam_groups(g: &Geom, events: &[Event]) -> Vec<Option<(bool, f32)>> {
    let mut out = vec![None; events.len()];
    if g.clef == Clef::Rhythm {
        return out;
    }
    let beamable = |e: &Event| !e.is_rest() && !is_triplet(e.beats) && !is_dotted(e.beats) && written(e.beats) < 1.0 && flags_for(written(e.beats)) >= 1;
    let mut starts = Vec::with_capacity(events.len());
    let mut t = 0.0f32;
    for e in events {
        starts.push(t);
        t += e.beats;
    }
    let mut i = 0;
    while i < events.len() {
        if !beamable(&events[i]) {
            i += 1;
            continue;
        }
        let beat = (starts[i] + 0.001).floor();
        let mut j = i + 1;
        while j < events.len() && beamable(&events[j]) && (starts[j] + 0.001).floor() == beat {
            j += 1;
        }
        if j - i >= 2 {
            let mid = g.mid_y();
            let (mut lo_dia, mut hi_dia, mut sum, mut n) = (i32::MAX, i32::MIN, 0.0f32, 0.0f32);
            for e in &events[i..j] {
                for nt in &e.notes {
                    lo_dia = lo_dia.min(nt.diatonic());
                    hi_dia = hi_dia.max(nt.diatonic());
                    sum += nt.diatonic() as f32;
                    n += 1.0;
                }
            }
            let up = sum / n.max(1.0) < (g.bottom_dia() + 4) as f32;
            let tip = if up { (g.dia_y(hi_dia) - 3.5 * g.ls).min(mid) } else { (g.dia_y(lo_dia) + 3.5 * g.ls).max(mid) };
            for k in i..j {
                out[k] = Some((up, tip));
            }
        }
        i = j.max(i + 1);
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn draw_beams(painter: &Painter, g: &Geom, events: &[Event], beams: &[Option<(bool, f32)>], lay: &Lay, off: Vec2, ls: f32, col: Color32) {
    let mut starts = Vec::with_capacity(events.len());
    let mut t = 0.0f32;
    for e in events {
        starts.push(t);
        t += e.beats;
    }
    let _ = g;
    let rx = 0.62 * ls;
    let thick = 0.5 * ls;
    let mut i = 0;
    while i < events.len() {
        let Some((up, tip)) = beams[i] else {
            i += 1;
            continue;
        };
        let mut j = i + 1;
        while j < events.len() && beams[j].is_some() && (starts[j] + 0.001).floor() == (starts[i] + 0.001).floor() {
            j += 1;
        }
        let sx = |k: usize| lay.x(starts[k]) + off.x + if up { rx * 0.93 } else { -rx * 0.93 };
        let y = tip + off.y;
        let dir = if up { 1.0 } else { -1.0 };
        let bar = |painter: &Painter, x0: f32, x1: f32, row: usize| {
            let ya = y + dir * row as f32 * 0.85 * ls;
            let (a, b) = if up { (ya, ya + thick) } else { (ya - thick, ya) };
            painter.rect_filled(Rect::from_min_max(Pos2::new(x0 - 0.65, a), Pos2::new(x1 + 0.65, b)), 0.0, col);
        };
        bar(painter, sx(i), sx(j - 1), 0);
        // secondary beam over runs of sixteenths (a lone one gets a short stub)
        let mut k = i;
        while k < j {
            if flags_for(written(events[k].beats)) >= 2 {
                let mut m = k + 1;
                while m < j && flags_for(written(events[m].beats)) >= 2 {
                    m += 1;
                }
                if m - k >= 2 {
                    bar(painter, sx(k), sx(m - 1), 1);
                } else if k > i {
                    bar(painter, sx(k) - 0.9 * ls, sx(k), 1);
                } else {
                    bar(painter, sx(k), sx(k) + 0.9 * ls, 1);
                }
                k = m;
            } else {
                k += 1;
            }
        }
        i = j;
    }
}

/// A small "3" with a bracket over (or under) each run of three triplet notes or rests.
fn draw_triplets(painter: &Painter, g: &Geom, events: &[Event], lay: &Lay, off: Vec2, col: Color32) {
    let ls = lay.ls;
    let mut t = 0.0f32;
    let mut run: Vec<(f32, &Event)> = Vec::new();
    let flush = |run: &mut Vec<(f32, &Event)>| {
        for grp in run.chunks(3) {
            if grp.len() == 3 {
                triplet_bracket(painter, g, grp, lay, off, col);
            }
        }
        run.clear();
    };
    for e in events {
        if is_triplet(e.beats) {
            run.push((t, e));
        } else {
            flush(&mut run);
        }
        t += e.beats;
    }
    flush(&mut run);
    let _ = ls;
}

fn triplet_bracket(painter: &Painter, g: &Geom, grp: &[(f32, &Event)], lay: &Lay, off: Vec2, col: Color32) {
    let ls = lay.ls;
    let events: Vec<&Event> = grp.iter().map(|g| g.1).collect();
    let (up, y) = bracket_line(g, &events);
    let y = y + off.y;
    let sx = if up { 0.55 * ls } else { -0.55 * ls };
    let x0 = lay.x(grp[0].0) + off.x + sx;
    let x1 = lay.x(grp[2].0) + off.x + sx;
    let xm = (x0 + x1) / 2.0;
    let hook = if up { 0.55 * ls } else { -0.55 * ls };
    let st = Stroke::new(1.1, col);
    let gap = 0.7 * ls;
    painter.line_segment([Pos2::new(x0, y + hook), Pos2::new(x0, y)], st);
    painter.line_segment([Pos2::new(x0, y), Pos2::new(xm - gap, y)], st);
    painter.line_segment([Pos2::new(xm + gap, y), Pos2::new(x1, y)], st);
    painter.line_segment([Pos2::new(x1, y), Pos2::new(x1, y + hook)], st);
    painter.text(Pos2::new(xm, y), Align2::CENTER_CENTER, "3", FontId::new(ls * 1.35, FontFamily::Proportional), col);
}

/// (bracket above, its y relative to the same origin as `g.top_y`) for a triplet group.
fn bracket_line(g: &Geom, grp: &[&Event]) -> (bool, f32) {
    let ls = g.ls;
    let up = grp.iter().find(|e| !e.is_rest()).map(|e| stem_up(g, e)).unwrap_or(true);
    let mid = g.mid_y();
    let mut y = if up { f32::MAX } else { f32::MIN };
    for e in grp {
        let (top, bot) = if e.is_rest() {
            (mid - 1.4 * ls, mid + 1.4 * ls)
        } else {
            let top_y = e.notes.iter().map(|n| g.dia_y(n.diatonic())).fold(f32::MAX, f32::min);
            let bot_y = e.notes.iter().map(|n| g.dia_y(n.diatonic())).fold(f32::MIN, f32::max);
            // stem tip as drawn in draw_event
            if written(e.beats) < 4.0 {
                ((bot_y - 3.5 * ls).min(mid).min(top_y), (top_y + 3.5 * ls).max(mid).max(bot_y))
            } else {
                (top_y, bot_y)
            }
        };
        y = if up { y.min(top) } else { y.max(bot) };
    }
    // keep clear of the staff
    (up, if up { y.min(g.top_y) - 0.9 * ls } else { y.max(g.bottom_y()) + 0.9 * ls })
}

/// A C clef centred on `c` (the line that is middle C): two bars and two bowls, 4 spaces tall.
fn draw_c_clef(painter: &Painter, c: Pos2, ls: f32, col: Color32) {
    let top = c.y - 2.0 * ls;
    let bot = c.y + 2.0 * ls;
    let x = c.x;
    // thick and thin bars
    painter.rect_filled(Rect::from_min_max(Pos2::new(x, top), Pos2::new(x + 0.5 * ls, bot)), 0.0, col);
    painter.line_segment([Pos2::new(x + 0.82 * ls, top), Pos2::new(x + 0.82 * ls, bot)], Stroke::new(1.3, col));
    // bowls meet at the centre line, opening to the left
    let st = Stroke::new(1.9, col);
    let bx = x + 1.0 * ls;
    let upper = CubicBezierShape::from_points_stroke(
        [Pos2::new(bx, c.y - 0.12 * ls), Pos2::new(bx + 1.9 * ls, c.y - 0.1 * ls), Pos2::new(bx + 2.1 * ls, c.y - 2.05 * ls), Pos2::new(bx + 0.55 * ls, c.y - 1.85 * ls)],
        false,
        Color32::TRANSPARENT,
        st,
    );
    let lower = CubicBezierShape::from_points_stroke(
        [Pos2::new(bx, c.y + 0.12 * ls), Pos2::new(bx + 1.9 * ls, c.y + 0.1 * ls), Pos2::new(bx + 2.1 * ls, c.y + 2.05 * ls), Pos2::new(bx + 0.55 * ls, c.y + 1.85 * ls)],
        false,
        Color32::TRANSPARENT,
        st,
    );
    painter.add(Shape::CubicBezier(upper));
    painter.add(Shape::CubicBezier(lower));
    painter.circle_filled(Pos2::new(bx + 0.45 * ls, c.y - 1.78 * ls), 0.2 * ls, col);
    painter.circle_filled(Pos2::new(bx + 0.45 * ls, c.y + 1.78 * ls), 0.2 * ls, col);
}

#[allow(clippy::too_many_arguments)]
fn draw_ghost(painter: &Painter, org: Pos2, score: &Score, gh: &Ghost, lay: &Lay, g: &Geom, si: usize, dia: i32) {
    let p = pal();
    let ls = lay.ls;
    let beat = gh.ends.get(si).copied().unwrap_or(0.0);
    let cx = lay.x(beat) + org.x;
    let col = p.accent.gamma_multiply(0.6);
    if gh.rest {
        draw_rest(painter, g, cx, org.y, gh.beats, ls, col);
        return;
    }
    let letter = dia.rem_euclid(7) as u8;
    let acc = gh.acc.unwrap_or(key_sig_map(score.key)[letter as usize]);
    let note = SpelledNote::new(letter, acc, dia.div_euclid(7) as i8);
    let e = Event { notes: vec![note], beats: gh.beats, fingers: vec![] };
    let mut state: HashMap<(u8, i8), i8> = HashMap::new();
    draw_event(painter, g, &e, cx, org.y, ls, col, &key_sig_map(score.key), &mut state, false, None);
    theme::paint_label(painter, Pos2::new(cx + 2.0 * ls, g.dia_y(dia) + org.y), Align2::LEFT_CENTER, &note.name(), 9.5, p.accent);
}

fn stack_below(g: &Geom, events: &[Event], _ls: f32) -> f32 {
    let (lo, _) = pitch_extent(g, events);
    (((g.bottom_dia() - lo) as f32 / 2.0) + 1.3).max(1.8) + 0.9
}

/// Room kept left of a two-staff system so the brace is drawn in full.
fn brace_indent(staves: usize, ls: f32) -> f32 {
    if staves > 1 { 1.1 * ls } else { 0.0 }
}

fn draw_brace(painter: &Painter, x: f32, ytop: f32, ybot: f32, ls: f32, color: Color32) {
    let ymid = (ytop + ybot) / 2.0;
    let w = 1.1 * ls;
    let st = Stroke::new(1.6, color);
    let upper = CubicBezierShape::from_points_stroke(
        [Pos2::new(x, ytop), Pos2::new(x - w, ytop + (ymid - ytop) * 0.35), Pos2::new(x + w * 0.3, ymid - (ymid - ytop) * 0.35), Pos2::new(x - w, ymid)],
        false,
        Color32::TRANSPARENT,
        st,
    );
    let lower = CubicBezierShape::from_points_stroke(
        [Pos2::new(x - w, ymid), Pos2::new(x + w * 0.3, ymid + (ybot - ymid) * 0.35), Pos2::new(x - w, ybot - (ybot - ymid) * 0.35), Pos2::new(x, ybot)],
        false,
        Color32::TRANSPARENT,
        st,
    );
    painter.add(Shape::CubicBezier(upper));
    painter.add(Shape::CubicBezier(lower));
}

fn ellipse(c: Pos2, rx: f32, ry: f32, rot: f32) -> Vec<Pos2> {
    let (s, co) = rot.sin_cos();
    (0..28)
        .map(|i| {
            let a = i as f32 / 28.0 * std::f32::consts::TAU;
            let (x, y) = (rx * a.cos(), ry * a.sin());
            Pos2::new(c.x + x * co - y * s, c.y + x * s + y * co)
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn draw_event(
    painter: &Painter,
    g: &Geom,
    e: &Event,
    cx: f32,
    oy: f32,
    ls: f32,
    col: Color32,
    ksig: &[i8; 7],
    state: &mut HashMap<(u8, i8), i8>,
    rhythm: bool,
    beam: Option<(bool, f32)>,
) {
    let up = beam.map(|b| b.0).unwrap_or_else(|| stem_up(g, e));
    let wb = written(e.beats);
    let filled = wb < 2.0;
    let whole = wb >= 4.0;
    let has_stem = wb < 4.0;
    let (rx, ry, rot) = if whole { (0.72 * ls, 0.5 * ls, 0.0) } else { (0.62 * ls, 0.46 * ls, -0.38) };
    let mut notes: Vec<SpelledNote> = e.notes.clone();
    notes.sort_by_key(|n| n.diatonic());
    // notehead x offsets for seconds
    let mut xs = vec![cx; notes.len()];
    for i in 1..notes.len() {
        if notes[i].diatonic() - notes[i - 1].diatonic() == 1 && xs[i - 1] == cx {
            xs[i] = if up { cx + 2.0 * rx * 0.92 } else { cx - 2.0 * rx * 0.92 };
        }
    }
    let ys: Vec<f32> = notes.iter().map(|n| g.dia_y(n.diatonic()) + oy).collect();
    let mut acc_col = 0;
    let shown = if rhythm { vec![false; notes.len()] } else { shown_accidentals(&notes, state, ksig) };
    // accidentals clear every head, including one set to the left of the stem
    let head_left = xs.iter().copied().fold(cx, f32::min) - rx;
    for (i, n) in notes.iter().enumerate() {
        let c = Pos2::new(xs[i], ys[i]);
        // ledger lines
        if !rhythm {
            let d = n.diatonic();
            let bottom = g.bottom_dia();
            let top = bottom + 8;
            let hw = 1.05 * ls;
            let mut l = bottom - 2;
            while l >= d {
                let y = g.dia_y(l) + oy;
                painter.line_segment([Pos2::new(cx - hw, y), Pos2::new(cx + hw, y)], Stroke::new(1.0, col));
                l -= 2;
            }
            let mut l = top + 2;
            while l <= d {
                let y = g.dia_y(l) + oy;
                painter.line_segment([Pos2::new(cx - hw, y), Pos2::new(cx + hw, y)], Stroke::new(1.0, col));
                l += 2;
            }
        }
        // head
        let pts = ellipse(c, rx, ry, rot);
        if filled {
            painter.add(Shape::convex_polygon(pts, col, Stroke::NONE));
        } else {
            painter.add(Shape::closed_line(pts, Stroke::new(if whole { 2.0 } else { 1.7 }, col)));
        }
        // accidental
        if shown[i] {
            let ax = head_left - 0.85 * ls - acc_col as f32 * 1.0 * ls;
            match n.acc {
                1 => draw_sharp(painter, Pos2::new(ax, c.y), ls, col),
                -1 => draw_flat(painter, Pos2::new(ax, c.y), ls, col),
                0 => draw_natural(painter, Pos2::new(ax, c.y), ls, col),
                2 => {
                    painter.text(Pos2::new(ax, c.y), Align2::CENTER_CENTER, "×", FontId::proportional(ls * 1.8), col);
                }
                _ => draw_flat(painter, Pos2::new(ax, c.y), ls, col),
            }
            acc_col += 1;
        }
        // dot
        if is_dotted(wb) {
            let on_line = rhythm || (n.diatonic() - g.bottom_dia()).rem_euclid(2) == 0;
            let dy = if on_line { -ls / 2.0 } else { 0.0 };
            painter.circle_filled(Pos2::new(xs[i] + rx + 0.55 * ls, c.y + dy), 0.17 * ls + 0.4, col);
        }
    }
    // stem
    if has_stem {
        let lo_y = ys[ys.len() - 1].min(ys[0]);
        let hi_y = ys[ys.len() - 1].max(ys[0]);
        let mid = g.mid_y() + oy;
        let sw = Stroke::new(1.3, col);
        let (sx, y_from, tip) = if up {
            let tip = (lo_y - 3.5 * ls).min(mid);
            (cx + rx * 0.93, hi_y, tip)
        } else {
            let tip = (hi_y + 3.5 * ls).max(mid);
            (cx - rx * 0.93, lo_y, tip)
        };
        let tip = beam.map(|b| b.1 + oy).unwrap_or(tip);
        painter.line_segment([Pos2::new(sx, y_from), Pos2::new(sx, tip)], sw);
        let nf = if beam.is_some() { 0 } else { flags_for(wb) };
        for f in 0..nf {
            let d = f as f32 * 0.85 * ls;
            let (y0, dir) = if up { (tip + d, 1.0) } else { (tip - d, -1.0) };
            let pts = [
                Pos2::new(sx, y0),
                Pos2::new(sx + 0.15 * ls, y0 + dir * 0.9 * ls),
                Pos2::new(sx + 1.25 * ls, y0 + dir * 1.2 * ls),
                Pos2::new(sx + 0.85 * ls, y0 + dir * 2.5 * ls),
            ];
            painter.add(Shape::CubicBezier(CubicBezierShape::from_points_stroke(pts, false, Color32::TRANSPARENT, Stroke::new(1.7, col))));
        }
    }
}

fn draw_rest(painter: &Painter, g: &Geom, cx: f32, oy: f32, beats: f32, ls: f32, col: Color32) {
    let beats = written(beats);
    let top = g.top_y + oy;
    let mid = g.mid_y() + oy;
    let w = 1.15 * ls;
    let st = Stroke::new(1.7, col);
    if beats >= 4.0 {
        // hangs from the 4th line (second from top)
        let y = if g.clef == Clef::Rhythm { mid } else { top + ls };
        painter.rect_filled(Rect::from_min_size(Pos2::new(cx - w / 2.0, y), Vec2::new(w, 0.5 * ls)), 0.0, col);
    } else if beats >= 2.0 {
        let y = mid;
        painter.rect_filled(Rect::from_min_size(Pos2::new(cx - w / 2.0, y - 0.5 * ls), Vec2::new(w, 0.5 * ls)), 0.0, col);
    } else if beats >= 1.0 {
        let pts = vec![
            Pos2::new(cx + 0.25 * ls, mid - 1.4 * ls),
            Pos2::new(cx - 0.35 * ls, mid - 0.8 * ls),
            Pos2::new(cx + 0.3 * ls, mid - 0.2 * ls),
            Pos2::new(cx - 0.3 * ls, mid + 0.45 * ls),
            Pos2::new(cx + 0.15 * ls, mid + 0.8 * ls),
            Pos2::new(cx - 0.35 * ls, mid + 1.0 * ls),
            Pos2::new(cx - 0.1 * ls, mid + 1.35 * ls),
        ];
        painter.add(Shape::line(pts, Stroke::new(2.0, col)));
    } else {
        let n = if beats >= 0.49 { 1 } else { 2 };
        for i in 0..n {
            let y = mid - 0.4 * ls + i as f32 * 0.9 * ls;
            painter.circle_filled(Pos2::new(cx - 0.25 * ls, y), 0.26 * ls, col);
            painter.line_segment([Pos2::new(cx - 0.05 * ls, y + 0.1 * ls), Pos2::new(cx + 0.35 * ls, y - 0.5 * ls)], st);
            painter.line_segment([Pos2::new(cx + 0.35 * ls, y - 0.5 * ls), Pos2::new(cx - 0.0 * ls, y + 0.9 * ls)], Stroke::new(1.4, col));
        }
    }
    if is_dotted(beats) {
        painter.circle_filled(Pos2::new(cx + 0.9 * ls, mid - 0.25 * ls), 0.17 * ls + 0.4, col);
    }
}

pub fn draw_sharp(painter: &Painter, c: Pos2, ls: f32, col: Color32) {
    let s = Stroke::new(1.2, col);
    for dx in [-0.18, 0.2] {
        painter.line_segment([Pos2::new(c.x + dx * ls, c.y - 1.05 * ls), Pos2::new(c.x + dx * ls, c.y + 1.05 * ls)], s);
    }
    let b = Stroke::new(2.4, col);
    painter.line_segment([Pos2::new(c.x - 0.5 * ls, c.y - 0.12 * ls), Pos2::new(c.x + 0.5 * ls, c.y - 0.5 * ls)], b);
    painter.line_segment([Pos2::new(c.x - 0.5 * ls, c.y + 0.5 * ls), Pos2::new(c.x + 0.5 * ls, c.y + 0.12 * ls)], b);
}

pub fn draw_flat(painter: &Painter, c: Pos2, ls: f32, col: Color32) {
    let s = Stroke::new(1.3, col);
    let x0 = c.x - 0.22 * ls;
    painter.line_segment([Pos2::new(x0, c.y - 1.7 * ls), Pos2::new(x0, c.y + 0.55 * ls)], s);
    let bowl = CubicBezierShape::from_points_stroke(
        [Pos2::new(x0, c.y + 0.55 * ls), Pos2::new(x0 + 0.9 * ls, c.y + 0.1 * ls), Pos2::new(x0 + 0.75 * ls, c.y - 0.9 * ls), Pos2::new(x0, c.y - 0.25 * ls)],
        false,
        Color32::TRANSPARENT,
        Stroke::new(1.5, col),
    );
    painter.add(Shape::CubicBezier(bowl));
}

pub fn draw_natural(painter: &Painter, c: Pos2, ls: f32, col: Color32) {
    let s = Stroke::new(1.2, col);
    let xa = c.x - 0.22 * ls;
    let xb = c.x + 0.22 * ls;
    painter.line_segment([Pos2::new(xa, c.y - 1.2 * ls), Pos2::new(xa, c.y + 0.6 * ls)], s);
    painter.line_segment([Pos2::new(xb, c.y - 0.6 * ls), Pos2::new(xb, c.y + 1.2 * ls)], s);
    let b = Stroke::new(2.2, col);
    painter.line_segment([Pos2::new(xa, c.y - 0.3 * ls), Pos2::new(xb, c.y - 0.5 * ls)], b);
    painter.line_segment([Pos2::new(xa, c.y + 0.5 * ls), Pos2::new(xb, c.y + 0.3 * ls)], b);
}


#[cfg(test)]
mod tests {
    use super::*;

    fn run_scroll(fps: f32, secs: f32, follow: bool) -> Vec<f32> {
        let (mut pos, v) = (0.0f32, 120.0f32);
        let mut out = vec![];
        let n = (fps * secs) as usize;
        for i in 1..=n {
            let t = i as f32 / fps;
            let target = if follow { v * t } else { 300.0 };
            pos = scroll_step(pos, target, 1.0 / fps, follow);
            out.push(pos);
        }
        out
    }

    #[test]
    fn scroll_is_monotonic_and_never_overshoots() {
        for fps in [30.0, 60.0, 120.0] {
            let v = run_scroll(fps, 2.0, false);
            assert!(v.windows(2).all(|w| w[1] >= w[0]));
            assert!(v.iter().all(|&p| p <= 300.0));
            assert!((v.last().unwrap() - 300.0).abs() < 0.5, "converges");
            // backward jump eases, never goes past the target
            let mut p = 500.0f32;
            for _ in 0..(fps as usize) {
                let n = scroll_step(p, 100.0, 1.0 / fps, false);
                assert!(n <= p && n >= 100.0);
                p = n;
            }
            assert!(p < 101.0);
        }
    }

    #[test]
    fn scroll_is_frame_rate_independent_and_steady_when_following() {
        let at = |fps: f32| *run_scroll(fps, 1.0, false).last().unwrap();
        assert!((at(30.0) - at(120.0)).abs() < 0.01 && (at(60.0) - at(120.0)).abs() < 0.01);
        for fps in [30.0, 60.0, 120.0] {
            let v = run_scroll(fps, 3.0, true);
            // after the start-up transient, per-frame steps are constant (= velocity / fps)
            let steps: Vec<f32> = v.windows(2).skip((fps * 1.5) as usize).map(|w| w[1] - w[0]).collect();
            let want = 120.0 / fps;
            assert!(steps.iter().all(|s| (s - want).abs() < want * 0.01), "{fps}: {steps:?}");
        }
    }

    #[test]
    fn x_cont_is_continuous_across_barlines() {
        let lay = Lay { ls: 10.0, x0: 50.0, ppb: 40.0, pad: 20.0, bars: vec![4.0, 8.0], total: 12.0, open: false, right_end: 0.0, extra: vec![], leads: vec![], lefts: vec![] };
        let mut prev = lay.x_cont(0.0);
        let mut t = 0.0;
        while t < 12.0 {
            t += 0.05;
            let x = lay.x_cont(t);
            assert!(x >= prev && x - prev < 0.05 * 40.0 + 0.05 * 20.0 / 4.0 + 0.01, "t={t}");
            prev = x;
        }
    }

    use crate::music::SpelledNote;

    fn layout(score: &Score, ls: f32) -> Lay {
        let mut lay = Lay { ls, x0: 100.0, ppb: 4.0 * ls, pad: 2.0 * ls, bars: score.barlines(), total: score.total_beats(), open: false, right_end: 0.0, extra: vec![], leads: vec![], lefts: vec![] };
        space_accidentals(score, &mut lay, &[]);
        lay
    }

    /// Every accidental starts to the right of the note (and bar-line) before it on its staff.
    /// Returns how many accidentals were checked.
    fn check_accidentals(score: &Score) -> usize {
        let ls = 11.0;
        let lay = layout(score, ls);
        let ksig = key_sig_map(score.key);
        let mut n = 0;
        for st in &score.staves {
            let ev = extents(&Geom { clef: st.clef, top_y: 0.0, ls }, &st.events, &lay.bars, &ksig);
            for w in ev.windows(2) {
                let (p, e) = (w[0], w[1]);
                if !e.3 {
                    continue;
                }
                n += 1;
                let acc_left = lay.x(e.0) - e.1;
                let prev_right = lay.x(p.0) + p.2;
                assert!(acc_left >= prev_right - 0.01, "beat {}: accidental at {acc_left} over note ending {prev_right}", e.0);
                if lay.bars.iter().any(|b| (b - e.0).abs() < 0.001) {
                    let bar = lay.bar_x(e.0);
                    assert!(bar <= acc_left + 0.01 && bar >= prev_right - 0.01, "beat {}: bar-line through an accidental", e.0);
                }
            }
        }
        // still continuous and never going backwards for the playback glide
        let mut prev = lay.x_cont(0.0);
        let mut t = 0.0;
        while t < lay.total {
            t += 0.01;
            let x = lay.x_cont(t);
            assert!(x >= prev - 0.001 && x - prev < 3.0 * ls, "t={t}: {prev} to {x}");
            prev = x;
        }
        n
    }

    #[test]
    fn fur_elise_accidentals_never_overlap_the_previous_note() {
        let lesson = crate::hilton::review_unit().lessons.into_iter().find(|x| x.id == "bh.18").expect("Fur Elise lesson");
        let mut checked = 0;
        for step in &lesson.steps {
            if let crate::curriculum::Step::Play(p) = step {
                if let Some(s) = &p.score {
                    checked += check_accidentals(s);
                }
            }
        }
        assert!(checked >= 6, "{checked}");
    }

    #[test]
    fn dense_semiquavers_with_accidentals_get_room_on_both_staves() {
        let s = Score::new(Clef::Treble, "C5s C#5s D5s D#5s E5s F#5s F5s F#5s G5e G#4e A4s Bb4s B4s C#5s | Db5s C5s Cb5s B4s F#4+A#4+C#5q G#4h")
            .staff(Clef::Bass, "C3q D3e D#3e E3q F#3s G3s G#3s A3s | Bb2h F#3h");
        assert!(check_accidentals(&s) > 15);
        // without accidentals nothing moves
        let plain = Score::new(Clef::Treble, "C5s D5s E5s F5s G5q A5q B5q | C6w");
        let lay = layout(&plain, 11.0);
        assert!(lay.extra.iter().all(|k| k.1 == 0.0) && lay.leads.is_empty());
    }

    #[test]
    fn scrolling_rests_on_a_note_boundary() {
        let s = Score::new(Clef::Treble, "C4q D4q E4q F4q | G4q A4q B4q C5q");
        let lay = layout(&s, 11.0);
        let on = s.onsets();
        assert_eq!(snap_scroll(&lay, &on, 0.3, false), 0.0);
        assert_eq!(snap_scroll(&lay, &on, 12.0, false), 0.0);
        let p = snap_scroll(&lay, &on, lay.x(2.0) - lay.x0 + 9.0, false);
        assert!((p - (lay.x(2.0) - lay.x0)).abs() < 0.01);
        assert!(snap_scroll(&lay, &on, p + 9.0, true) >= p + 9.0);
    }

    #[test]
    fn finger_numbers_sit_outside_the_staff_and_the_stems() {
        let ls = 10.0;
        let marks = |clef, dsl: &str| {
            let s = Score::new(clef, dsl);
            let g = Geom { clef, top_y: 0.0, ls };
            let beams = beam_groups(&g, &s.staves[0].events);
            (finger_marks(&g, &s.staves[0].events, &beams), s)
        };
        // right hand: above the top line and above an up stem; chord numbers keep pitch order
        let (m, _) = marks(Clef::Treble, "C4^1q E4^2e G4^3e C4^1+E4^3+G4^5q");
        assert!(m.iter().flatten().all(|p| p.0 < 0.0), "{m:?}");
        assert_eq!(m[3].iter().map(|p| p.1).collect::<Vec<_>>(), [1, 3, 5]);
        assert!(m[3].windows(2).all(|w| w[1].0 < w[0].0));
        let stem = |dsl: &str| {
            let (m, s) = marks(Clef::Treble, dsl);
            let g = Geom { clef: Clef::Treble, top_y: 0.0, ls };
            (m[0][0].0, stem_tip(&g, &s.staves[0].events[0], true))
        };
        let (n, tip) = stem("A4^1q");
        assert!(n < tip - 0.5 * ls);
        // left hand: below the bottom line, lowest note furthest down
        let (m, _) = marks(Clef::Bass, "C3^5q C3^5+E3^3+G3^1q B3^1q");
        assert!(m.iter().flatten().all(|p| p.0 > 4.0 * ls), "{m:?}");
        assert_eq!(m[1].iter().map(|p| p.1).collect::<Vec<_>>(), [1, 3, 5]);
        assert!(m[1].windows(2).all(|w| w[1].0 > w[0].0));
        // clear of a triplet bracket
        let (m, s) = marks(Clef::Treble, "C4^1et D4^2et E4^3et");
        let g = Geom { clef: Clef::Treble, top_y: 0.0, ls };
        let br = bracket_line(&g, &s.staves[0].events.iter().collect::<Vec<_>>());
        assert!(br.0 && m.iter().flatten().all(|p| p.0 < br.1 - 0.5 * ls));
        // room is reserved for them
        let a = Score::new(Clef::Treble, "C6q D6q");
        let b = Score::new(Clef::Treble, "C6^4q D6^5q");
        assert!(score_height(&b, ls, false) > score_height(&a, ls, false));
    }

    fn dia(s: &str) -> i32 {
        SpelledNote::parse(s).unwrap().diatonic()
    }

    /// Diatonic step of the n-th line (0 = bottom) or space.
    #[test]
    fn clef_line_and_space_mapping() {
        // treble: E4 G4 B4 D5 F5 on lines
        let tb = clef_bottom_dia(Clef::Treble);
        for (i, n) in ["E4", "G4", "B4", "D5", "F5"].iter().enumerate() {
            assert_eq!(dia(n), tb + 2 * i as i32, "treble line {i}");
        }
        // bass: G2 B2 D3 F3 A3
        let bb = clef_bottom_dia(Clef::Bass);
        for (i, n) in ["G2", "B2", "D3", "F3", "A3"].iter().enumerate() {
            assert_eq!(dia(n), bb + 2 * i as i32, "bass line {i}");
        }
        // alto: F3 A3 C4 E4 G4, middle C on the middle line
        let ab = clef_bottom_dia(Clef::Alto);
        for (i, n) in ["F3", "A3", "C4", "E4", "G4"].iter().enumerate() {
            assert_eq!(dia(n), ab + 2 * i as i32, "alto line {i}");
        }
        assert_eq!(dia("C4"), ab + 4);
        // alto spaces: G3 B3 D4 F4
        for (i, n) in ["G3", "B3", "D4", "F4"].iter().enumerate() {
            assert_eq!(dia(n), ab + 1 + 2 * i as i32, "alto space {i}");
        }
        // tenor: D3 F3 A3 C4 E4, middle C on the fourth line
        let tn = clef_bottom_dia(Clef::Tenor);
        for (i, n) in ["D3", "F3", "A3", "C4", "E4"].iter().enumerate() {
            assert_eq!(dia(n), tn + 2 * i as i32, "tenor line {i}");
        }
        assert_eq!(dia("C4"), tn + 6);
        // the geometry puts middle C at the right height
        let g = Geom { clef: Clef::Alto, top_y: 100.0, ls: 10.0 };
        assert!((g.dia_y(dia("C4")) - 120.0).abs() < 1e-4);
        let g = Geom { clef: Clef::Tenor, top_y: 100.0, ls: 10.0 };
        assert!((g.dia_y(dia("C4")) - 110.0).abs() < 1e-4);
    }

    #[test]
    fn triplet_values_are_drawn_as_their_written_note() {
        assert!(is_triplet(1.0 / 3.0) && is_triplet(2.0 / 3.0) && is_triplet(1.0 / 6.0) && is_triplet(4.0 / 3.0));
        for b in [0.25f32, 0.5, 0.75, 1.0, 1.5, 2.0, 3.0, 4.0, 0.375] {
            assert!(!is_triplet(b), "{b}");
        }
        assert_eq!(flags_for(1.0 / 3.0), 1, "eighth triplet: one flag");
        assert_eq!(flags_for(2.0 / 3.0), 0, "quarter triplet: no flag");
        assert_eq!(flags_for(1.0 / 6.0), 2, "sixteenth triplet: two flags");
        assert_eq!(flags_for(0.5), 1);
        assert_eq!(flags_for(0.25), 2);
        assert_eq!(flags_for(1.0), 0);
    }
}
