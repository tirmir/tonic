//! TECHNIQUE: content and pure logic (no UI).
//!
//! Four sections: hand independence, warm-ups, pedalling and touch. Exercises are generic
//! patterns written for Tonic. Every threshold used to judge playing is a named constant here.

use crate::fingering::{self, ChordKind, ScaleKind};
use crate::music::{chord_index, scale_index, spell_chord, spell_scale, SpelledNote, CHORDS, SCALES};
use crate::perf;
use crate::score::{Clef, Event, HandChoice, Score, Staff};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const SAFETY: &str = "Keep your hands loose. If anything hurts, stop and rest.";

// ------------------------------------------------------------------ thresholds

/// Share of notes (per hand, percent) needed to pass a level stage played at your own pace.
pub const PACE_NOTES_PASS: u32 = 90;
/// Largest mean gap between the hands (ms) that passes BOTH at your own pace.
pub const PACE_SYNC_PASS_MS: f32 = 120.0;
/// IN TIME pass marks: notes and timing per hand, and the gap between the hands.
pub const TIMED_NOTES_PASS: u32 = 85;
pub const TIMED_TIMING_PASS: u32 = 70;
pub const TIMED_SYNC_PASS_MS: f32 = 80.0;
/// A consistent lead or lag bigger than this is named in the tip.
pub const SYNC_LEAD_MS: f32 = 30.0;
/// Below this mean gap the hands count as landing together.
pub const SYNC_GOOD_MS: f32 = 50.0;
/// The tempo ladder of a level, as percentages of its target tempo.
pub const RUNGS: [u32; 3] = [70, 85, 100];
/// A legato hand holds the middle note at least this fraction of its written length.
pub const LEVEL_LEGATO_MIN: f32 = 0.80;
/// A staccato hand holds the middle note at most this fraction of its written length.
pub const LEVEL_STACCATO_MAX: f32 = 0.60;
/// The loud hand must beat the soft hand by this fraction of your own soft-to-loud range.
pub const LEVEL_LOUD_GAP: f32 = 0.35;
/// How far from its beat (seconds) a key press can be and still count for that note.
pub const MATCH_WINDOW_S: f64 = 0.35;

pub const WARM_START_BPM: u32 = 50;
pub const WARM_MIN_BPM: u32 = 40;
pub const WARM_MAX_BPM: u32 = 160;
pub const TEMPO_STEP: u32 = 4;
/// A clean pass: at least this accuracy and no more than `CLEAN_SPREAD` unevenness.
pub const CLEAN_ACCURACY: u32 = 95;
pub const CLEAN_SPREAD: f32 = 0.14;
pub const CLEAN_SPREAD_FLOOR_MS: f32 = 45.0;
/// A poor pass: below this accuracy or above `POOR_SPREAD` unevenness.
pub const POOR_ACCURACY: u32 = 80;
pub const POOR_SPREAD: f32 = 0.25;
pub const POOR_SPREAD_FLOOR_MS: f32 = 90.0;
/// Poor passes in a row before the tempo drops.
pub const POOR_LIMIT: u32 = 2;

/// Pedal released this long (s) before the new chord still counts as connected.
pub const PEDAL_EARLY_OK: f64 = 0.12;
/// Pedal must come up within this time after the new chord.
pub const PEDAL_LIFT_MAX: f64 = 0.45;
/// ... and be down again within this time after the new chord.
pub const PEDAL_REPRESS_MAX: f64 = 0.90;
/// No lift at all up to this long after the chord means the sound blurred.
pub const PEDAL_BLUR_AFTER: f64 = 1.20;
/// A lift this long before the new chord (s) is looked for as the cause of a gap.
pub const PEDAL_GAP_LOOKBACK: f64 = 1.20;
/// How far from a cue (s) a press or lift may be.
pub const PEDAL_CUE_TOL: f64 = 0.45;
/// Hold exercise: the pedal must be down within this time after the chord.
pub const PEDAL_CATCH_MAX: f64 = 1.20;
/// ... and stay down until this long after the chord.
pub const PEDAL_HOLD_S: f64 = 3.0;

/// Legato: the biggest silent gap and the biggest overlap between two notes (s).
pub const LEGATO_MAX_GAP: f64 = 0.06;
pub const LEGATO_MAX_OVERLAP: f64 = 0.18;
/// Staccato: longest hold as a fraction of one beat.
pub const STACCATO_MAX_BEAT: f64 = 0.50;
/// Share of joins or notes that must be right.
pub const TOUCH_PASS: u32 = 75;
/// Loudness on your own scale (0 = your soft, 1 = your loud).
pub const LOUD_MIN: f32 = 0.70;
pub const SOFT_MAX: f32 = 0.30;
/// Crescendo / diminuendo: fitted change from first to last note.
pub const SLOPE_MIN: f32 = 0.40;
/// Even touch: largest spread (standard deviation) on your own scale.
pub const EVEN_MAX_SPREAD: f32 = 0.18;
/// Calibration is rejected when soft and loud are closer than this (raw velocity 0..1).
pub const CALIB_MIN_RANGE: f32 = 0.12;
pub const CALIB_NOTES: usize = 5;

// ------------------------------------------------------------------ independence

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Art {
    Legato,
    Staccato,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Force {
    Loud,
    Soft,
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Demand {
    pub art: Option<Art>,
    pub force: Option<Force>,
}

pub struct Level {
    pub no: u32,
    pub title: &'static str,
    pub goal: &'static str,
    pub bpm: u32,
    pub rh: &'static str,
    pub lh: &'static str,
    pub rh_demand: Demand,
    pub lh_demand: Demand,
}

impl Level {
    pub fn score(&self) -> Score {
        Score::new(Clef::Treble, self.rh).staff(Clef::Bass, self.lh)
    }
    /// Tempo of rung `i` (0-based).
    pub fn rung_bpm(&self, i: usize) -> u32 {
        (self.bpm * RUNGS[i.min(RUNGS.len() - 1)] + 50) / 100
    }
    /// Does the level ask for loud and soft, which only a MIDI keyboard can show?
    pub fn needs_velocity(&self) -> bool {
        self.rh_demand.force.is_some() || self.lh_demand.force.is_some()
    }
}

const ANY: Demand = Demand { art: None, force: None };
const LEGATO: Demand = Demand { art: Some(Art::Legato), force: None };
const STACCATO: Demand = Demand { art: Some(Art::Staccato), force: None };
const LOUD: Demand = Demand { art: None, force: Some(Force::Loud) };
const SOFT: Demand = Demand { art: None, force: Some(Force::Soft) };

#[allow(clippy::too_many_arguments)]
const fn lv(no: u32, title: &'static str, goal: &'static str, bpm: u32, rh: &'static str, lh: &'static str, rh_demand: Demand, lh_demand: Demand) -> Level {
    Level { no, title, goal, bpm, rh, lh, rh_demand, lh_demand }
}

pub const LEVELS: [Level; 14] = [
    lv(
        1,
        "Together, an octave apart",
        "Both hands play the same notes and land at the same instant.",
        66,
        "C4^1q D4^2q E4^3q F4^4q | G4^5q F4^4q E4^3q D4^2q | C4^1q E4^3q G4^5q E4^3q | C4^1w",
        "C3^5q D3^4q E3^3q F3^2q | G3^1q F3^2q E3^3q D3^4q | C3^5q E3^3q G3^1q E3^3q | C3^5w",
        ANY,
        ANY,
    ),
    lv(
        2,
        "Mirror from middle C",
        "Both thumbs start on middle C. The hands move apart and come back.",
        63,
        "C4^1q D4^2q E4^3q F4^4q | G4^5q F4^4q E4^3q D4^2q | C4^1q E4^3q G4^5q E4^3q | C4^1w",
        "C4^1q B3^2q A3^3q G3^4q | F3^5q G3^4q A3^3q B3^2q | C4^1q A3^3q F3^5q A3^3q | C4^1w",
        ANY,
        ANY,
    ),
    lv(
        3,
        "Left holds, right moves",
        "Keep the left key down for the whole bar while the right hand walks.",
        66,
        "E4^3q F4^4q G4^5q E4^3q | D4^2q E4^3q F4^4q D4^2q | C4^1q D4^2q E4^3q F4^4q | E4^3h C4^1h",
        "C3^5w | G3^1w | E3^3w | C3^5w",
        ANY,
        LEGATO,
    ),
    lv(
        4,
        "Right holds, left moves",
        "The same idea swapped: a still right hand over a walking left.",
        66,
        "C4^1w | G4^5w | E4^3w | C4^1w",
        "E3^3q F3^2q G3^1q E3^3q | D3^4q E3^3q F3^2q D3^4q | C3^5q D3^4q E3^3q F3^2q | E3^3h C3^5h",
        LEGATO,
        ANY,
    ),
    lv(
        5,
        "Steady left, slow right",
        "The left hand walks in quarters while the right changes twice a bar.",
        69,
        "E4^3h G4^5h | C4^1h E4^3h | F4^4h D4^2h | E4^3h C4^1h",
        "C3^5q E3^3q G3^1q E3^3q | C3^5q E3^3q G3^1q E3^3q | D3^4q F3^2q G3^1q F3^2q | C3^5q E3^3q G3^1q C3^5q",
        ANY,
        ANY,
    ),
    lv(
        6,
        "Steady right, slow left",
        "Swapped: quarters on top, one change every two beats underneath.",
        69,
        "C4^1q E4^3q G4^5q E4^3q | C4^1q E4^3q G4^5q E4^3q | D4^2q F4^4q G4^5q F4^4q | E4^3q D4^2q C4^1q E4^3q",
        "C3^5h E3^3h | G3^1h E3^3h | F3^2h D3^4h | E3^3h C3^5h",
        ANY,
        ANY,
    ),
    lv(
        7,
        "Two notes to one, right hand",
        "Two even right notes for every left note.",
        58,
        "C4^1e D4^2e E4^3e F4^4e G4^5e F4^4e E4^3e D4^2e | C4^1e D4^2e E4^3e F4^4e G4^5q E4^3q | F4^4e E4^3e D4^2e E4^3e F4^4e E4^3e D4^2e F4^4e | E4^3e D4^2e C4^1e D4^2e C4^1h",
        "C3^5q G3^1q E3^3q G3^1q | C3^5q G3^1q E3^3q G3^1q | D3^4q G3^1q D3^4q G3^1q | C3^5q E3^3q C3^5h",
        ANY,
        ANY,
    ),
    lv(
        8,
        "Two notes to one, left hand",
        "Swapped: the left hand runs while the right hand steps.",
        58,
        "E4^3q G4^5q F4^4q D4^2q | E4^3q G4^5q F4^4q D4^2q | C4^1q E4^3q D4^2q F4^4q | E4^3q D4^2q C4^1h",
        "C3^5e D3^4e E3^3e F3^2e G3^1e F3^2e E3^3e D3^4e | C3^5e D3^4e E3^3e F3^2e G3^1q E3^3q | F3^2e E3^3e D3^4e E3^3e F3^2e E3^3e D3^4e F3^2e | E3^3e D3^4e C3^5e D3^4e C3^5h",
        ANY,
        ANY,
    ),
    lv(
        9,
        "A tune over fifths and broken chords",
        "Let the left hand keep the harmony going under a five-finger tune.",
        66,
        "E4^3q E4^3q G4^5h | F4^4q D4^2q E4^3h | E4^3q G4^5q E4^3q C4^1q | D4^2w | E4^3q F4^4q G4^5h | G4^5q F4^4q E4^3h | D4^2q F4^4q E4^3q D4^2q | C4^1w",
        "C3^5+G3^1h C3^5+G3^1h | B2^5+G3^1h C3^5+G3^1h | C3^5q E3^3q G3^1q E3^3q | B2^5q D3^3q G3^1q D3^3q | C3^5+G3^1h C3^5+G3^1h | C3^5q E3^3q G3^1q E3^3q | B2^5q D3^3q G3^1q D3^3q | C3^5+G3^1w",
        ANY,
        ANY,
    ),
    lv(
        10,
        "Off the beat",
        "The left hand marks each beat. The right answers halfway between.",
        60,
        "re E4^3e re G4^5e re E4^3e re G4^5e | re F4^4e re D4^2e re F4^4e re D4^2e | re E4^3e re G4^5e re F4^4e re D4^2e | re E4^3e re D4^2e C4^1h",
        "C3^5q G3^1q C3^5q G3^1q | D3^4q G3^1q D3^4q G3^1q | C3^5q G3^1q D3^4q G3^1q | C3^5q G3^1q C3^5h",
        ANY,
        ANY,
    ),
    lv(
        11,
        "Smooth right, short left",
        "Join the right notes. Let each left note spring straight back up.",
        63,
        "C4^1q D4^2q E4^3q F4^4q | G4^5q F4^4q E4^3q D4^2q | E4^3q F4^4q G4^5q E4^3q | D4^2h C4^1h",
        "C3^5q G3^1q C3^5q G3^1q | B2^5q G3^1q B2^5q G3^1q | C3^5q G3^1q C3^5q G3^1q | B2^5q G3^1q C3^5q G3^1q",
        LEGATO,
        STACCATO,
    ),
    lv(
        12,
        "Short right, smooth left",
        "Swapped: a bouncing right hand over a joined left.",
        63,
        "C4^1q E4^3q G4^5q E4^3q | F4^4q D4^2q F4^4q D4^2q | E4^3q C4^1q E4^3q G4^5q | D4^2q D4^2q C4^1h",
        "C3^5q D3^4q E3^3q F3^2q | G3^1q F3^2q E3^3q D3^4q | C3^5q D3^4q E3^3q F3^2q | G3^1h C3^5h",
        STACCATO,
        LEGATO,
    ),
    lv(
        13,
        "Loud tune, soft support",
        "Sing with the right hand and keep the left one quiet.",
        63,
        "E4^3q F4^4q G4^5h | F4^4q E4^3q D4^2h | C4^1q D4^2q E4^3q F4^4q | E4^3h C4^1h",
        "C3^5q E3^3q G3^1q E3^3q | B2^5q D3^3q G3^1q D3^3q | C3^5q E3^3q G3^1q E3^3q | B2^5q G3^1q C3^5h",
        LOUD,
        SOFT,
    ),
    lv(
        14,
        "Three against two",
        "Three even right notes while the left plays two. They meet on each beat.",
        46,
        "C4^1et D4^2et E4^3et F4^4et E4^3et D4^2et C4^1et D4^2et E4^3et G4^5q | F4^4et E4^3et D4^2et E4^3et F4^4et G4^5et F4^4et E4^3et D4^2et E4^3q | C4^1et E4^3et G4^5et E4^3et C4^1et E4^3et G4^5et F4^4et E4^3et D4^2q | E4^3et D4^2et C4^1et D4^2et E4^3et D4^2et C4^1h",
        "C3^5e G3^1e C3^5e G3^1e C3^5e G3^1e C3^5q | D3^4e G3^1e D3^4e G3^1e D3^4e G3^1e C3^5q | C3^5e G3^1e C3^5e G3^1e C3^5e G3^1e D3^4q | C3^5e G3^1e D3^4e G3^1e C3^5h",
        ANY,
        ANY,
    ),
];

// ------------------------------------------------------------------ warm-ups

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WarmGroup {
    Five,
    Major,
    Minor,
    Contrary,
    Arpeggio,
}

impl WarmGroup {
    pub const ALL: [WarmGroup; 5] = [WarmGroup::Five, WarmGroup::Major, WarmGroup::Minor, WarmGroup::Contrary, WarmGroup::Arpeggio];
    pub fn label(self) -> &'static str {
        match self {
            WarmGroup::Five => "FIVE FINGERS",
            WarmGroup::Major => "MAJOR SCALES",
            WarmGroup::Minor => "MINOR SCALES",
            WarmGroup::Contrary => "CONTRARY",
            WarmGroup::Arpeggio => "ARPEGGIOS",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Warm {
    pub id: String,
    pub group: WarmGroup,
    pub title: String,
    /// Treble = right hand, bass = left hand.
    pub score: Score,
}

const MAJOR_ROOTS: [(&str, i8); 12] = [("C", 0), ("Db", -5), ("D", 2), ("Eb", -3), ("E", 4), ("F", -1), ("F#", 6), ("G", 1), ("Ab", -4), ("A", 3), ("Bb", -2), ("B", 5)];
const MINOR_ROOTS: [(&str, i8); 12] = [("C", -3), ("C#", 4), ("D", -1), ("Eb", -6), ("E", 1), ("F", -4), ("F#", 3), ("G", -2), ("G#", 5), ("A", 0), ("Bb", -5), ("B", 2)];

fn root(name: &str, octave: i8) -> SpelledNote {
    SpelledNote::parse(&format!("{name}{octave}")).expect("root name")
}

/// Scale degrees of `name` upwards from `start` over `octaves`.
fn run(start: SpelledNote, kind: &str, octaves: u8) -> Vec<SpelledNote> {
    let def = &SCALES[scale_index(kind)];
    let mut v = vec![start];
    for o in 0..octaves as i8 {
        let base = SpelledNote::new(start.letter, start.acc, start.octave + o);
        v.extend(spell_scale(base, def).into_iter().skip(1));
    }
    v
}

fn arp(start: SpelledNote, kind: &str, octaves: u8) -> Vec<SpelledNote> {
    let def = &CHORDS[chord_index(kind)];
    let mut v = Vec::new();
    for o in 0..octaves as i8 {
        v.extend(spell_chord(SpelledNote::new(start.letter, start.acc, start.octave + o), def));
    }
    v.push(SpelledNote::new(start.letter, start.acc, start.octave + octaves as i8));
    v
}

/// The list followed by itself reversed, without repeating the turning point.
fn there_and_back<T: Clone>(v: &[T]) -> Vec<T> {
    let mut out = v.to_vec();
    out.extend(v.iter().rev().skip(1).cloned());
    out
}

/// Eighth notes, with the last note held to the end of its 4/4 bar.
fn line(notes: &[SpelledNote], fingers: &[u8]) -> Vec<Event> {
    let n = notes.len();
    let body = (n - 1) as f32 * 0.5;
    let mut last = 4.0 - body % 4.0;
    if last < 1.0 {
        last += 4.0;
    }
    notes
        .iter()
        .zip(fingers)
        .enumerate()
        .map(|(i, (&note, &f))| Event { notes: vec![note], beats: if i + 1 == n { last } else { 0.5 }, fingers: vec![f] })
        .collect()
}

fn pair(rh: (&[SpelledNote], &[u8]), lh: (&[SpelledNote], &[u8]), key: i8) -> Score {
    Score { staves: vec![Staff { clef: Clef::Treble, events: line(rh.0, rh.1) }, Staff { clef: Clef::Bass, events: line(lh.0, lh.1) }], time: Some((4, 4)), key, pickup: 0.0 }
}

fn pc(name: &str) -> u8 {
    (root(name, 4).midi() % 12) as u8
}

fn five_finger(name: &str, key: i8) -> Warm {
    let rh = there_and_back(&run(root(name, 4), "Major", 1)[..5]);
    let lh = there_and_back(&run(root(name, 3), "Major", 1)[..5]);
    let score = pair((&rh, &there_and_back(&[1, 2, 3, 4, 5])), (&lh, &there_and_back(&[5, 4, 3, 2, 1])), key);
    let shown = root(name, 4).pc_name();
    Warm { id: format!("five:{name}"), group: WarmGroup::Five, title: format!("{shown} five-finger pattern"), score }
}

fn scale_warm(minor: bool, name: &str, key: i8, octaves: u8) -> Option<Warm> {
    let (kind, fk) = if minor { ("Harmonic minor", ScaleKind::HarmonicMinor) } else { ("Major", ScaleKind::Major) };
    let f = fingering::scale(pc(name), fk, octaves)?;
    let rh = there_and_back(&run(root(name, 4), kind, octaves));
    let lh = there_and_back(&run(root(name, 4 - octaves as i8), kind, octaves));
    let score = pair((&rh, &there_and_back(&f.rh)), (&lh, &there_and_back(&f.lh)), key);
    let shown = root(name, 4).pc_name();
    let word = if minor { "harmonic minor" } else { "major" };
    Some(Warm {
        id: format!("{}:{name}:{octaves}", if minor { "minor" } else { "major" }),
        group: if minor { WarmGroup::Minor } else { WarmGroup::Major },
        title: format!("{shown} {word}, {octaves} octave{}", if octaves > 1 { "s" } else { "" }),
        score,
    })
}

/// Both thumbs share the tonic; the hands move away from each other and back.
fn contrary(minor: bool, name: &str, key: i8, octaves: u8) -> Option<Warm> {
    let (kind, fk) = if minor { ("Harmonic minor", ScaleKind::HarmonicMinor) } else { ("Major", ScaleKind::Major) };
    let f = fingering::scale(pc(name), fk, octaves)?;
    let rh = there_and_back(&run(root(name, 4), kind, octaves));
    let mut down = run(root(name, 4 - octaves as i8), kind, octaves);
    down.reverse();
    let lh = there_and_back(&down);
    let mut lf = f.lh.clone();
    lf.reverse();
    let score = pair((&rh, &there_and_back(&f.rh)), (&lh, &there_and_back(&lf)), key);
    let shown = root(name, 4).pc_name();
    let word = if minor { "harmonic minor" } else { "major" };
    Some(Warm {
        id: format!("contrary:{}:{name}:{octaves}", if minor { "minor" } else { "major" }),
        group: WarmGroup::Contrary,
        title: format!("{shown} {word} contrary, {octaves} octave{}", if octaves > 1 { "s" } else { "" }),
        score,
    })
}

fn arpeggio_warm(minor: bool, name: &str, key: i8, octaves: u8) -> Option<Warm> {
    let (kind, ck) = if minor { ("Minor", ChordKind::Minor) } else { ("Major", ChordKind::Major) };
    let f = fingering::arpeggio(pc(name), ck, octaves)?;
    let rh = there_and_back(&arp(root(name, 4), kind, octaves));
    let lh = there_and_back(&arp(root(name, 4 - octaves as i8), kind, octaves));
    let score = pair((&rh, &there_and_back(&f.rh)), (&lh, &there_and_back(&f.lh)), key);
    let shown = root(name, 4).pc_name();
    let word = if minor { "minor" } else { "major" };
    Some(Warm {
        id: format!("arp:{}:{name}:{octaves}", word),
        group: WarmGroup::Arpeggio,
        title: format!("{shown} {word} arpeggio, {octaves} octave{}", if octaves > 1 { "s" } else { "" }),
        score,
    })
}

/// Every warm-up, easiest keys first. Keys without a settled fingering are left out.
pub fn warmups() -> Vec<Warm> {
    let mut v: Vec<Warm> = [("C", 0), ("G", 1), ("D", 2), ("F", -1), ("A", 3)].into_iter().map(|(n, k)| five_finger(n, k)).collect();
    // circle-of-fifths order from C outwards
    const ORDER: [usize; 12] = [0, 7, 5, 2, 10, 9, 3, 4, 8, 11, 1, 6];
    const MINOR_ORDER: [usize; 12] = [9, 4, 2, 11, 7, 6, 0, 1, 5, 8, 10, 3];
    for oct in 1..=2 {
        v.extend(ORDER.iter().filter_map(|&i| scale_warm(false, MAJOR_ROOTS[i].0, MAJOR_ROOTS[i].1, oct)));
    }
    for oct in 1..=2 {
        v.extend(MINOR_ORDER.iter().filter_map(|&i| scale_warm(true, MINOR_ROOTS[i].0, MINOR_ROOTS[i].1, oct)));
    }
    for oct in 1..=2 {
        v.extend([("C", 0), ("G", 1), ("D", 2)].into_iter().filter_map(|(n, k)| contrary(false, n, k, oct)));
        v.extend(contrary(true, "A", 0, oct));
    }
    for oct in 1..=2 {
        v.extend([("C", 0), ("G", 1), ("F", -1), ("D", 2), ("A", 3), ("E", 4)].into_iter().filter_map(|(n, k)| arpeggio_warm(false, n, k, oct)));
        v.extend([("A", 0), ("D", -1), ("E", 1)].into_iter().filter_map(|(n, k)| arpeggio_warm(true, n, k, oct)));
    }
    v
}

/// The 3-minute daily warm-up: the same list all day, a different one tomorrow.
pub fn daily(day: i64) -> Vec<(String, HandChoice)> {
    const FIVE: [&str; 5] = ["five:C", "five:G", "five:D", "five:F", "five:A"];
    const SCALE: [&str; 9] = ["major:C:1", "major:G:1", "minor:A:1", "major:D:1", "major:F:1", "minor:E:1", "major:A:1", "minor:D:1", "major:E:1"];
    const ARP: [&str; 6] = ["arp:major:C:1", "arp:minor:A:1", "arp:major:G:1", "arp:minor:D:1", "arp:major:F:1", "arp:minor:E:1"];
    let at = |l: &[&str]| l[day.rem_euclid(l.len() as i64) as usize].to_string();
    let (a, b, c) = (at(&FIVE), at(&SCALE), at(&ARP));
    [a, b, c].into_iter().flat_map(|id| [(id.clone(), HandChoice::Right), (id, HandChoice::Left)]).collect()
}

// ------------------------------------------------------------------ takes (notes and timing)

/// One note the player is expected to play.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Expected {
    pub midi: u8,
    /// Written start and length in beats.
    pub start: f32,
    pub beats: f32,
    /// 0 = right hand, 1 = left hand.
    pub hand: usize,
    pub finger: u8,
    /// The other hand plays the same key at the same moment: one press serves both.
    pub shared: bool,
}

/// The notes of `score` that `choice` asks the player for, in time order.
pub fn expected(score: &Score, choice: HandChoice) -> Vec<Expected> {
    let mut v: Vec<Expected> = Vec::new();
    for (si, st) in score.staves.iter().enumerate() {
        if !choice.plays(si) {
            continue;
        }
        let mut t = 0.0f32;
        for e in &st.events {
            for (i, n) in e.notes.iter().enumerate() {
                v.push(Expected { midi: n.midi() as u8, start: t, beats: e.beats, hand: si.min(1), finger: e.finger(i), shared: false });
            }
            t += e.beats;
        }
    }
    v.sort_by(|a, b| a.start.partial_cmp(&b.start).unwrap().then(a.midi.cmp(&b.midi)));
    for i in 0..v.len() {
        for j in 0..v.len() {
            if i != j && v[i].midi == v[j].midi && (v[i].start - v[j].start).abs() < 0.001 {
                v[i].shared = true;
            }
        }
    }
    v
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Press {
    pub midi: u8,
    /// Seconds from the start of the take (negative = during the count-in).
    pub t: f64,
    /// Only known for MIDI keyboards.
    pub vel: Option<f32>,
    pub off: Option<f64>,
}

/// One play-through being recorded.
#[derive(Clone, Debug)]
pub struct Take {
    /// `Some` = against the click at this tempo; `None` = the take waits for the right keys.
    pub bpm: Option<f32>,
    pub exp: Vec<Expected>,
    /// For each expected note: the press that played it.
    pub hit: Vec<Option<usize>>,
    pub wrongs: Vec<u32>,
    pub presses: Vec<Press>,
}

impl Take {
    pub fn new(exp: Vec<Expected>, bpm: Option<f32>) -> Take {
        let n = exp.len();
        Take { bpm, exp, hit: vec![None; n], wrongs: vec![0; n], presses: vec![] }
    }

    /// Seconds after the start at which expected note `i` falls (click mode).
    pub fn due(&self, i: usize) -> f64 {
        self.exp[i].start as f64 * 60.0 / self.bpm.unwrap_or(60.0) as f64
    }

    pub fn length_beats(&self) -> f32 {
        self.exp.iter().map(|e| e.start + e.beats).fold(0.0, f32::max)
    }

    /// Wait mode: the first note not played yet.
    pub fn cursor(&self) -> Option<usize> {
        self.hit.iter().position(|h| h.is_none())
    }

    /// The keys to press next (wait mode) with their fingers.
    pub fn waiting_for(&self) -> Vec<(u8, u8)> {
        let Some(c) = self.cursor() else { return vec![] };
        let at = self.exp[c].start;
        self.exp.iter().zip(&self.hit).filter(|(e, h)| h.is_none() && (e.start - at).abs() < 0.001).map(|(e, _)| (e.midi, e.finger)).collect()
    }

    pub fn done_waiting(&self) -> bool {
        self.cursor().is_none()
    }

    pub fn press(&mut self, t: f64, midi: u8, vel: Option<f32>) -> bool {
        let pi = self.presses.len();
        self.presses.push(Press { midi, t, vel, off: None });
        let target = match self.bpm {
            Some(_) => {
                // the nearest unplayed note of this key, within the window
                (0..self.exp.len())
                    .filter(|&i| self.hit[i].is_none() && self.exp[i].midi == midi && (self.due(i) - t).abs() <= MATCH_WINDOW_S)
                    .min_by(|&a, &b| (self.due(a) - t).abs().partial_cmp(&(self.due(b) - t).abs()).unwrap())
            }
            None => self.cursor().and_then(|c| {
                let at = self.exp[c].start;
                (c..self.exp.len()).find(|&i| self.hit[i].is_none() && self.exp[i].midi == midi && (self.exp[i].start - at).abs() < 0.001)
            }),
        };
        match target {
            Some(i) => {
                let at = self.exp[i].start;
                for j in 0..self.exp.len() {
                    if self.hit[j].is_none() && self.exp[j].midi == midi && (self.exp[j].start - at).abs() < 0.001 {
                        self.hit[j] = Some(pi);
                    }
                }
                true
            }
            None => {
                // blame the wrong key on the hand that was nearest to it
                let near = (0..self.exp.len())
                    .filter(|&i| self.hit[i].is_none())
                    .min_by(|&a, &b| {
                        let key = |i: usize| {
                            let when = match self.bpm {
                                Some(_) => (self.due(i) - t).abs(),
                                None => self.exp[i].start as f64,
                            };
                            ((when * 4.0).round() as i64, (self.exp[i].midi as i32 - midi as i32).abs())
                        };
                        key(a).cmp(&key(b))
                    });
                if let Some(i) = near {
                    self.wrongs[i] += 1;
                }
                false
            }
        }
    }

    pub fn release(&mut self, t: f64, midi: u8) {
        if let Some(p) = self.presses.iter_mut().rev().find(|p| p.midi == midi && p.off.is_none()) {
            p.off = Some(t);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct HandScore {
    pub notes: u32,
    pub timing: Option<u32>,
    pub missed: u32,
    pub wrong: u32,
    /// Middle value of held length / written length (click mode only).
    pub held: Option<f32>,
    /// Mean MIDI velocity.
    pub vel: Option<f32>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct SyncStat {
    pub mean_abs_ms: f32,
    /// Positive = the left hand lands after the right.
    pub left_lag_ms: f32,
    pub pairs: usize,
}

/// How closely the hands land together. Each pair is (right time, left time) in seconds.
pub fn hand_sync(pairs: &[(f64, f64)]) -> Option<SyncStat> {
    if pairs.is_empty() {
        return None;
    }
    let n = pairs.len() as f64;
    let abs = pairs.iter().map(|(r, l)| (l - r).abs()).sum::<f64>() / n;
    let lag = pairs.iter().map(|(r, l)| l - r).sum::<f64>() / n;
    Some(SyncStat { mean_abs_ms: (abs * 1000.0) as f32, left_lag_ms: (lag * 1000.0) as f32, pairs: pairs.len() })
}

pub fn sync_tip(s: &SyncStat) -> &'static str {
    if s.left_lag_ms > SYNC_LEAD_MS {
        "Your left hand arrives late. Get it over the next key early."
    } else if s.left_lag_ms < -SYNC_LEAD_MS {
        "Your left hand arrives early. Let both fingers drop together."
    } else if s.mean_abs_ms > SYNC_GOOD_MS {
        "The hands take turns leading. Slow down and drop both as one."
    } else {
        "Your hands land together. Lovely."
    }
}

fn median(mut v: Vec<f32>) -> Option<f32> {
    if v.is_empty() {
        return None;
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    Some(v[v.len() / 2])
}

fn mean(v: &[f32]) -> Option<f32> {
    (!v.is_empty()).then(|| v.iter().sum::<f32>() / v.len() as f32)
}

fn spread(v: &[f32]) -> f32 {
    let Some(m) = mean(v) else { return 0.0 };
    (v.iter().map(|x| (x - m) * (x - m)).sum::<f32>() / v.len() as f32).sqrt()
}

#[derive(Clone, Debug, PartialEq)]
pub struct Outcome {
    pub hands: [Option<HandScore>; 2],
    pub sync: Option<SyncStat>,
    /// Percent of notes right, counting extra keys against it.
    pub accuracy: u32,
    /// Unevenness against the click: spread of early/late, in ms.
    pub spread_ms: Option<f32>,
    /// Spread of MIDI velocity.
    pub vel_spread: Option<f32>,
    pub notes_per_sec: Option<f32>,
}

pub fn evaluate(take: &Take) -> Outcome {
    let bpm = take.bpm.unwrap_or(80.0);
    let spb = 60.0 / bpm as f64;
    let press = |i: usize| take.hit[i].map(|p| take.presses[p]);
    let hands = [0usize, 1].map(|h| {
        let idx: Vec<usize> = (0..take.exp.len()).filter(|&i| take.exp[i].hand == h).collect();
        if idx.is_empty() {
            return None;
        }
        // one entry per written moment of this hand (a chord counts once)
        let mut played: Vec<perf::Played> = Vec::new();
        for &i in &idx {
            let t = press(i).map(|p| p.t);
            let vel = press(i).and_then(|p| p.vel);
            let ok = t.is_some() && take.wrongs[i] == 0;
            match played.last_mut() {
                Some(last) if (last.start - take.exp[i].start).abs() < 0.001 => {
                    last.t = match (last.t, t) {
                        (Some(a), Some(b)) => Some(a.min(b)),
                        _ => None,
                    };
                    last.wrongs += take.wrongs[i];
                    last.hit &= ok;
                }
                _ => played.push(perf::Played { start: take.exp[i].start, t, vel, wrongs: take.wrongs[i], hit: ok }),
            }
        }
        let mode = if take.bpm.is_some() { perf::Mode::InTime } else { perf::Mode::Wait };
        let report = perf::evaluate(&perf::Ctx { bpm, mode, bar_len: Some(4.0), pickup: 0.0, target: None }, &played);
        let held = take.bpm.and_then(|_| {
            median(idx.iter().filter_map(|&i| press(i).and_then(|p| p.off.map(|off| ((off - p.t) / (take.exp[i].beats as f64 * spb)) as f32))).collect())
        });
        let vels: Vec<f32> = idx.iter().filter_map(|&i| press(i).and_then(|p| p.vel)).collect();
        Some(HandScore {
            notes: report.notes,
            timing: report.timing,
            missed: idx.iter().filter(|&&i| take.hit[i].is_none()).count() as u32,
            wrong: idx.iter().map(|&i| take.wrongs[i]).sum(),
            held,
            vel: mean(&vels),
        })
    });
    let mut pairs = Vec::new();
    for i in 0..take.exp.len() {
        let e = take.exp[i];
        if e.hand != 0 || e.shared {
            continue;
        }
        let other = (0..take.exp.len()).find(|&j| take.exp[j].hand == 1 && !take.exp[j].shared && (take.exp[j].start - e.start).abs() < 0.001);
        if let (Some(r), Some(l)) = (press(i), other.and_then(press)) {
            pairs.push((r.t, l.t));
        }
    }
    let clean = (0..take.exp.len()).filter(|&i| take.hit[i].is_some() && take.wrongs[i] == 0).count();
    let accuracy = (clean * 100 / take.exp.len().max(1)) as u32;
    let offsets: Vec<f32> = match take.bpm {
        Some(_) => (0..take.exp.len()).filter_map(|i| press(i).map(|p| ((p.t - take.due(i)) * 1000.0) as f32)).collect(),
        None => vec![],
    };
    let vels: Vec<f32> = take.presses.iter().filter_map(|p| p.vel).collect();
    // speed: distinct moments played per second
    let mut times: Vec<(f32, f64)> = (0..take.exp.len()).filter_map(|i| press(i).map(|p| (take.exp[i].start, p.t))).collect();
    times.dedup_by(|a, b| (a.0 - b.0).abs() < 0.001);
    let notes_per_sec = match (times.first(), times.last()) {
        (Some(a), Some(b)) if b.1 - a.1 > 0.2 => Some(((times.len() - 1) as f64 / (b.1 - a.1)) as f32),
        _ => None,
    };
    Outcome {
        hands,
        sync: hand_sync(&pairs),
        accuracy,
        spread_ms: (offsets.len() >= 3).then(|| spread(&offsets)),
        vel_spread: (vels.len() >= 3).then(|| spread(&vels)),
        notes_per_sec,
    }
}

// ------------------------------------------------------------------ level judging

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stage {
    Right,
    Left,
    Both,
    /// Against the click, at rung 0..3 of the tempo ladder.
    Timed(usize),
}

impl Stage {
    pub fn hands(self) -> HandChoice {
        match self {
            Stage::Right => HandChoice::Right,
            Stage::Left => HandChoice::Left,
            _ => HandChoice::Both,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Verdict {
    pub passed: bool,
    pub tip: String,
}

const HAND_WORD: [&str; 2] = ["right", "left"];

/// Did this take pass the stage? `calib` scales the loud/soft demand to the player's range.
pub fn judge_level(level: &Level, stage: Stage, o: &Outcome, calib: Calibration) -> Verdict {
    let fail = |tip: String| Verdict { passed: false, tip };
    let timed = matches!(stage, Stage::Timed(_));
    let need = if timed { TIMED_NOTES_PASS } else { PACE_NOTES_PASS };
    for (h, s) in o.hands.iter().enumerate() {
        let Some(s) = s else { continue };
        if s.notes < need {
            return fail(format!("The {} hand needs cleaner notes. Play it alone once more, slowly.", HAND_WORD[h]));
        }
    }
    if let (Some(sync), Stage::Both | Stage::Timed(_)) = (o.sync, stage) {
        let limit = if timed { TIMED_SYNC_PASS_MS } else { PACE_SYNC_PASS_MS };
        if sync.mean_abs_ms > limit {
            return fail(sync_tip(&sync).to_string());
        }
    }
    if timed {
        for (h, s) in o.hands.iter().enumerate() {
            let Some(s) = s else { continue };
            if s.timing.map(|t| t < TIMED_TIMING_PASS).unwrap_or(true) {
                return fail(format!("The {} hand wandered from the click. Count aloud and try again.", HAND_WORD[h]));
            }
        }
        for (h, d) in [level.rh_demand, level.lh_demand].into_iter().enumerate() {
            let Some(s) = o.hands[h] else { continue };
            match (d.art, s.held) {
                (Some(Art::Legato), held) if held.map(|x| x < LEVEL_LEGATO_MIN).unwrap_or(true) => {
                    return fail(format!("Hold the {} hand notes longer, each one until the next.", HAND_WORD[h]));
                }
                (Some(Art::Staccato), held) if held.map(|x| x > LEVEL_STACCATO_MAX).unwrap_or(true) => {
                    return fail(format!("Make the {} hand notes shorter and springier.", HAND_WORD[h]));
                }
                _ => {}
            }
        }
        if level.needs_velocity() {
            let loud_hand = usize::from(level.lh_demand.force == Some(Force::Loud));
            let v = |h: usize| o.hands[h].and_then(|s| s.vel);
            let (Some(loud), Some(soft)) = (v(loud_hand), v(1 - loud_hand)) else {
                return fail("A MIDI keyboard is needed to judge loud and soft.".to_string());
            };
            if loud - soft < LEVEL_LOUD_GAP * (calib.loud - calib.soft) {
                return fail(format!("Bring out the {} hand more and float the {} one.", HAND_WORD[loud_hand], HAND_WORD[1 - loud_hand]));
            }
        }
    }
    let tip = match o.sync {
        Some(s) => sync_tip(&s).to_string(),
        None => "Clean and clear. On to the next step.".to_string(),
    };
    Verdict { passed: true, tip }
}

// ------------------------------------------------------------------ adaptive tempo

#[derive(Serialize, Deserialize, Default, Clone, Copy, PartialEq, Debug)]
#[serde(default)]
pub struct TempoState {
    /// 0 = not set yet.
    pub bpm: u32,
    /// Fastest clean pass.
    pub best: u32,
    /// Poor passes in a row.
    pub poor: u32,
}

impl TempoState {
    pub fn current(&self) -> u32 {
        if self.bpm == 0 {
            WARM_START_BPM
        } else {
            self.bpm
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pass {
    Clean,
    Fair,
    Poor,
}

/// Grade a pass played against the click. `interval_ms` is the written gap between notes.
pub fn grade(accuracy: u32, spread_ms: Option<f32>, interval_ms: f32) -> Pass {
    let clean = (CLEAN_SPREAD * interval_ms).max(CLEAN_SPREAD_FLOOR_MS);
    let poor = (POOR_SPREAD * interval_ms).max(POOR_SPREAD_FLOOR_MS);
    let spread = spread_ms.unwrap_or(f32::MAX);
    if accuracy < POOR_ACCURACY || spread > poor {
        Pass::Poor
    } else if accuracy >= CLEAN_ACCURACY && spread <= clean {
        Pass::Clean
    } else {
        Pass::Fair
    }
}

/// Move the tempo after a pass played at `state.current()`.
pub fn adapt(mut state: TempoState, pass: Pass) -> TempoState {
    let bpm = state.current();
    state.bpm = bpm;
    match pass {
        Pass::Clean => {
            state.best = state.best.max(bpm);
            state.bpm = (bpm + TEMPO_STEP).min(WARM_MAX_BPM);
            state.poor = 0;
        }
        Pass::Fair => state.poor = 0,
        Pass::Poor => {
            state.poor += 1;
            if state.poor >= POOR_LIMIT {
                state.bpm = bpm.saturating_sub(TEMPO_STEP).max(WARM_MIN_BPM);
                state.poor = 0;
            }
        }
    }
    state
}

// ------------------------------------------------------------------ pedalling

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PedalKind {
    /// Press and lift when told.
    Cue,
    /// Catch one chord and hold it.
    Hold,
    /// Change the pedal just after each new chord.
    Legato,
}

pub struct PedalEx {
    pub id: &'static str,
    pub title: &'static str,
    pub blurb: &'static str,
    pub how: &'static str,
    pub kind: PedalKind,
    /// Chords to play, in order (empty for the cue exercise). Names as in the score DSL.
    pub chords: &'static [(&'static str, &'static str)],
}

const C: (&str, &str) = ("C", "C4^1+E4^3+G4^5");
const F: (&str, &str) = ("F", "C4^1+F4^3+A4^5");
const G: (&str, &str) = ("G", "B3^1+D4^2+G4^5");
const AM: (&str, &str) = ("Am", "C4^1+E4^2+A4^5");

pub const PEDALS: [PedalEx; 5] = [
    PedalEx { id: "pedal:cue", title: "Down and up on cue", blurb: "Get to know the pedal: press and lift on the count.", how: "Press on PRESS, lift on LIFT. Keep your heel resting on the floor.", kind: PedalKind::Cue, chords: &[] },
    PedalEx { id: "pedal:hold", title: "Hold one chord", blurb: "Play, catch it with the pedal, then let your hands go.", how: "Play the chord, press the pedal, take your hand off the keys, and lift when told.", kind: PedalKind::Hold, chords: &[C, F, G] },
    PedalEx { id: "pedal:legato2", title: "Legato pedal, two chords", blurb: "Join two chords with no gap and no blur.", how: "Play the next chord, THEN lift and press again straight away. Down after the hands.", kind: PedalKind::Legato, chords: &[C, F, C, F, C] },
    PedalEx { id: "pedal:legato4", title: "Legato pedal, four chords", blurb: "C, F, G and home again, each one clean.", how: "Hands first, then the foot: up and down again just after each new chord.", kind: PedalKind::Legato, chords: &[C, F, G, C] },
    PedalEx { id: "pedal:legato6", title: "Legato pedal, longer line", blurb: "A longer run of changes with A minor added.", how: "Listen for the old chord stopping just as the new one rings.", kind: PedalKind::Legato, chords: &[C, AM, F, G, AM, F, G, C] },
];

/// Cue exercise: (seconds, press) from the start, after a 4-beat count at 60.
pub fn cue_times() -> Vec<(f64, bool)> {
    (0..4).flat_map(|i| [(4.0 + i as f64 * 4.0, true), (6.0 + i as f64 * 4.0, false)]).collect()
}

/// A pedal movement: (seconds, down).
pub type Move = (f64, bool);

fn down_at(moves: &[Move], start_down: bool, t: f64) -> bool {
    moves.iter().rev().find(|m| m.0 <= t).map(|m| m.1).unwrap_or(start_down)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Change {
    Clean,
    /// The pedal never came up: two chords ran together.
    Blurred,
    /// The pedal was up before the new chord sounded.
    Gap,
    /// Lifted or pressed again too long after the chord.
    Late,
}

impl Change {
    pub fn label(self) -> &'static str {
        match self {
            Change::Clean => "CLEAN",
            Change::Blurred => "BLURRED",
            Change::Gap => "GAP",
            Change::Late => "LATE",
        }
    }
    pub fn tip(self) -> &'static str {
        match self {
            Change::Clean => "Smooth changes. That is the legato pedal.",
            Change::Blurred => "The pedal stayed down, so chords ran together. Lift after each new chord.",
            Change::Gap => "The pedal came up too soon and left a hole. Wait until the new chord sounds.",
            Change::Late => "The change came late. Lift as the chord lands, then press again at once.",
        }
    }
}

/// Judge the pedal change for a new chord that sounded at `chord`.
pub fn classify_change(moves: &[Move], start_down: bool, chord: f64, previous_chord: Option<f64>) -> Change {
    let early = chord - PEDAL_EARLY_OK;
    let from = previous_chord.map(|p| p + PEDAL_LIFT_MAX + 0.05).unwrap_or(f64::MIN).max(chord - PEDAL_GAP_LOOKBACK);
    let lifted_early = moves.iter().any(|m| !m.1 && m.0 >= from && m.0 < early);
    if lifted_early || !down_at(moves, start_down, early) {
        return Change::Gap;
    }
    let Some(lift) = moves.iter().find(|m| !m.1 && m.0 >= early) else { return Change::Blurred };
    if lift.0 > chord + PEDAL_BLUR_AFTER {
        return Change::Blurred;
    }
    if lift.0 > chord + PEDAL_LIFT_MAX {
        return Change::Late;
    }
    match moves.iter().find(|m| m.1 && m.0 >= lift.0) {
        Some(p) if p.0 <= chord + PEDAL_REPRESS_MAX => Change::Clean,
        _ => Change::Late,
    }
}

/// For each cue: how far off (s) the matching press or lift was, or `None` if missed.
pub fn judge_cues(moves: &[Move], cues: &[Move]) -> Vec<Option<f64>> {
    let mut used = vec![false; moves.len()];
    cues.iter()
        .map(|&(t, down)| {
            let best = (0..moves.len())
                .filter(|&i| !used[i] && moves[i].1 == down && (moves[i].0 - t).abs() <= PEDAL_CUE_TOL)
                .min_by(|&a, &b| (moves[a].0 - t).abs().partial_cmp(&(moves[b].0 - t).abs()).unwrap())?;
            used[best] = true;
            Some(moves[best].0 - t)
        })
        .collect()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hold {
    Held,
    /// The pedal was not down soon enough.
    NotCaught,
    LiftedEarly,
    /// The keys stayed down the whole time, so the pedal did no work.
    KeysStayedDown,
}

/// Judge one held chord. `keys_up` = when the player let go of the keys.
pub fn judge_hold(moves: &[Move], start_down: bool, chord: f64, keys_up: Option<f64>) -> Hold {
    let caught = if down_at(moves, start_down, chord) {
        Some(chord)
    } else {
        moves.iter().find(|m| m.1 && m.0 >= chord && m.0 <= chord + PEDAL_CATCH_MAX).map(|m| m.0)
    };
    let Some(caught) = caught else { return Hold::NotCaught };
    let end = chord + PEDAL_HOLD_S;
    if moves.iter().any(|m| !m.1 && m.0 > caught && m.0 < end) {
        return Hold::LiftedEarly;
    }
    match keys_up {
        Some(k) if k < end - 0.5 => Hold::Held,
        _ => Hold::KeysStayedDown,
    }
}

// ------------------------------------------------------------------ touch

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TouchKind {
    Legato,
    Staccato,
    Loud,
    Soft,
    Crescendo,
    Diminuendo,
    Even,
}

impl TouchKind {
    pub fn needs_velocity(self) -> bool {
        !matches!(self, TouchKind::Legato | TouchKind::Staccato)
    }
}

pub struct TouchEx {
    pub id: &'static str,
    pub kind: TouchKind,
    pub title: &'static str,
    pub how: &'static str,
    /// Right-hand line in the score DSL.
    pub dsl: &'static str,
    /// Click tempo while playing (0 = no click).
    pub bpm: u32,
}

pub const TOUCHES: [TouchEx; 7] = [
    TouchEx { id: "touch:legato", kind: TouchKind::Legato, title: "Legato", how: "Join the notes: let go of one as the next goes down.", dsl: "C4^1q D4^2q E4^3q F4^4q | G4^5q F4^4q E4^3q D4^2q | C4^1w", bpm: 0 },
    TouchEx { id: "touch:staccato", kind: TouchKind::Staccato, title: "Staccato", how: "One note per click, each shorter than half a beat.", dsl: "C4^1q E4^3q G4^5q E4^3q | C4^1q E4^3q G4^5q E4^3q | C4^1w", bpm: 72 },
    TouchEx { id: "touch:loud", kind: TouchKind::Loud, title: "Loud", how: "A full, strong sound on every note, with a relaxed arm.", dsl: "C4^1q D4^2q E4^3q F4^4q | G4^5w", bpm: 0 },
    TouchEx { id: "touch:soft", kind: TouchKind::Soft, title: "Soft", how: "As quiet as you can while every key still speaks.", dsl: "G4^5q F4^4q E4^3q D4^2q | C4^1w", bpm: 0 },
    TouchEx { id: "touch:cresc", kind: TouchKind::Crescendo, title: "Crescendo", how: "Start quietly and grow a little with each note.", dsl: "C4^1q D4^2q E4^3q F4^1q | G4^2q A4^3q B4^4q C5^5q", bpm: 0 },
    TouchEx { id: "touch:dim", kind: TouchKind::Diminuendo, title: "Diminuendo", how: "Start strongly and fade a little with each note.", dsl: "C5^5q B4^4q A4^3q G4^2q | F4^1q E4^3q D4^2q C4^1q", bpm: 0 },
    TouchEx { id: "touch:even", kind: TouchKind::Even, title: "Even touch", how: "Every note the same strength, thumb and little finger alike.", dsl: "C4^1q D4^2q E4^3q F4^4q | G4^5q F4^4q E4^3q D4^2q | C4^1w", bpm: 0 },
];

/// The player's own soft and loud, as raw velocity 0..1.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub struct Calibration {
    pub soft: f32,
    pub loud: f32,
}

impl Default for Calibration {
    fn default() -> Self {
        Calibration { soft: 0.35, loud: 0.75 }
    }
}

impl Calibration {
    /// From a few soft and a few loud notes; `None` when they are too alike to tell apart.
    pub fn from_notes(soft: &[f32], loud: &[f32]) -> Option<Calibration> {
        let (soft, loud) = (median(soft.to_vec())?, median(loud.to_vec())?);
        (loud - soft >= CALIB_MIN_RANGE).then_some(Calibration { soft, loud })
    }
    /// 0 = your soft, 1 = your loud.
    pub fn scale(&self, v: f32) -> f32 {
        (v - self.soft) / (self.loud - self.soft).max(0.01)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct TouchNote {
    pub on: f64,
    pub off: Option<f64>,
    pub vel: f32,
}

#[derive(Clone, PartialEq, Debug)]
pub struct TouchResult {
    pub score: u32,
    pub passed: bool,
    pub tip: String,
}

fn res(score: u32, passed: bool, good: &str, bad: &str) -> TouchResult {
    TouchResult { score: score.min(100), passed, tip: if passed { good } else { bad }.to_string() }
}

fn pct(good: usize, total: usize) -> u32 {
    (good * 100 / total.max(1)) as u32
}

/// Fitted change from the first to the last value (least squares).
fn rise(v: &[f32]) -> f32 {
    let n = v.len();
    if n < 2 {
        return 0.0;
    }
    let mx = (n - 1) as f32 / 2.0;
    let my = v.iter().sum::<f32>() / n as f32;
    let num: f32 = v.iter().enumerate().map(|(i, y)| (i as f32 - mx) * (y - my)).sum();
    let den: f32 = (0..n).map(|i| (i as f32 - mx) * (i as f32 - mx)).sum();
    num / den * (n - 1) as f32
}

/// `beat` = seconds per beat for staccato.
pub fn judge_touch(kind: TouchKind, notes: &[TouchNote], calib: Calibration, beat: f64) -> TouchResult {
    let levels: Vec<f32> = notes.iter().map(|n| calib.scale(n.vel)).collect();
    match kind {
        TouchKind::Legato => {
            let (mut good, mut gaps, mut laps) = (0, 0, 0);
            for w in notes.windows(2) {
                // a key still down has not left a gap; measure overlap up to now
                let off = w[0].off.unwrap_or(f64::MAX);
                let gap = w[1].on - off;
                if gap > LEGATO_MAX_GAP {
                    gaps += 1;
                } else if -gap > LEGATO_MAX_OVERLAP {
                    laps += 1;
                } else {
                    good += 1;
                }
            }
            let s = pct(good, notes.len().saturating_sub(1));
            let bad = if gaps >= laps { "Small silences crept in. Hold each key until the next one sounds." } else { "Notes rang into each other. Lift as the next key goes down." };
            res(s, s >= TOUCH_PASS, "Smoothly joined.", bad)
        }
        TouchKind::Staccato => {
            let good = notes.iter().filter(|n| n.off.map(|o| o - n.on <= STACCATO_MAX_BEAT * beat).unwrap_or(false)).count();
            let s = pct(good, notes.len());
            res(s, s >= TOUCH_PASS, "Crisp and light.", "Some notes lingered. Let the key push your finger straight back up.")
        }
        TouchKind::Loud => {
            let s = pct(levels.iter().filter(|&&x| x >= LOUD_MIN).count(), notes.len());
            res(s, s >= TOUCH_PASS, "A full, strong sound.", "Not quite your loud yet. Let the arm's weight into the keys.")
        }
        TouchKind::Soft => {
            let s = pct(levels.iter().filter(|&&x| x <= SOFT_MAX).count(), notes.len());
            res(s, s >= TOUCH_PASS, "Beautifully quiet.", "A little strong. Keep your fingers close and press gently.")
        }
        TouchKind::Crescendo | TouchKind::Diminuendo => {
            let sign = if kind == TouchKind::Crescendo { 1.0 } else { -1.0 };
            let r = rise(&levels) * sign;
            let steps = levels.windows(2).filter(|w| (w[1] - w[0]) * sign > -0.08).count();
            let s = pct(steps, notes.len().saturating_sub(1));
            let ok = r >= SLOPE_MIN && s >= TOUCH_PASS;
            let bad = if r < SLOPE_MIN { "The change was too small to hear. Make the two ends further apart." } else { "The overall shape is there. Smooth out the bumps." };
            res(s, ok, "A clear, gradual change.", bad)
        }
        TouchKind::Even => {
            let sp = spread(&levels);
            let s = (100.0 - sp * 100.0).clamp(0.0, 100.0) as u32;
            res(s, sp <= EVEN_MAX_SPREAD, "Very even.", "Some fingers were louder than others. Listen for the thumb and the weaker fingers.")
        }
    }
}

// ------------------------------------------------------------------ progress

#[derive(Serialize, Deserialize, Default, Clone, Copy, PartialEq, Debug)]
#[serde(default)]
pub struct LevelRecord {
    pub right: bool,
    pub left: bool,
    pub both: bool,
    /// Tempo rungs cleared, 0..=3.
    pub rungs: u32,
    pub best_bpm: u32,
    pub best_sync_ms: Option<u32>,
}

impl LevelRecord {
    pub fn passed(&self) -> bool {
        self.rungs as usize >= RUNGS.len()
    }
    pub fn done(&self, s: Stage) -> bool {
        match s {
            Stage::Right => self.right,
            Stage::Left => self.left,
            Stage::Both => self.both,
            Stage::Timed(i) => self.rungs as usize > i,
        }
    }
}

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct TechniqueProgress {
    pub levels: BTreeMap<u32, LevelRecord>,
    pub warm: BTreeMap<String, TempoState>,
    /// Pedal and touch exercise ids that have been passed.
    pub passed: BTreeSet<String>,
    pub calib: Option<Calibration>,
    /// Days ("YYYY-MM-DD") on which the daily warm-up was finished.
    pub daily_done: BTreeSet<String>,
    /// Section name to the day it was last practised.
    pub last: BTreeMap<String, String>,
    /// A real pedal has been seen at least once.
    pub pedal_seen: bool,
}

pub const SEC_HANDS: &str = "hands";
pub const SEC_WARM: &str = "warm";
pub const SEC_PEDAL: &str = "pedal";
pub const SEC_TOUCH: &str = "touch";

impl TechniqueProgress {
    pub fn levels_passed(&self) -> usize {
        self.levels.values().filter(|r| r.passed()).count()
    }
    /// The first level not passed yet.
    pub fn next_level(&self) -> u32 {
        LEVELS.iter().map(|l| l.no).find(|n| !self.levels.get(n).map(|r| r.passed()).unwrap_or(false)).unwrap_or(LEVELS.len() as u32)
    }
    /// Record a level take that passed.
    pub fn pass_level(&mut self, level: &Level, stage: Stage, sync: Option<SyncStat>) {
        let r = self.levels.entry(level.no).or_default();
        match stage {
            Stage::Right => r.right = true,
            Stage::Left => r.left = true,
            Stage::Both => r.both = true,
            Stage::Timed(i) => {
                r.rungs = r.rungs.max(i as u32 + 1);
                r.best_bpm = r.best_bpm.max(level.rung_bpm(i));
            }
        }
        if let Some(s) = sync {
            let ms = s.mean_abs_ms.round() as u32;
            r.best_sync_ms = Some(r.best_sync_ms.map_or(ms, |b| b.min(ms)));
        }
    }
    pub fn best_level_bpm(&self) -> u32 {
        self.levels.values().map(|r| r.best_bpm).max().unwrap_or(0)
    }
    pub fn best_warm_bpm(&self) -> u32 {
        self.warm.values().map(|t| t.best).max().unwrap_or(0)
    }
}

#[cfg(test)]
#[path = "technique_tests.rs"]
mod tests;
