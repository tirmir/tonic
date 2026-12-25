//! IMPROVISE: original looping backing patterns and the notes that are safe over them. Pure logic.

use crate::audio::Action;
use crate::singsongs::parse_chord;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Style {
    /// Walking left hand with short chords on beats 2 and 4.
    Blues,
    /// Root and fifth with short chords.
    Pop,
    /// Long chords over a slow broken bass.
    Ballad,
    /// A held fifth.
    Drone,
}

pub struct Backing {
    pub name: &'static str,
    pub blurb: &'static str,
    pub bpm: u32,
    /// One chord per bar of four beats.
    pub bars: &'static [&'static str],
    pub style: Style,
    /// Name of the safe scale and its pitch classes, home note first.
    pub scale: &'static str,
    pub pcs: &'static [u8],
    /// Spell the black keys as flats.
    pub flats: bool,
}

pub const BACKINGS: [Backing; 5] = [
    Backing { name: "12-bar blues in C", blurb: "Three chords in a twelve-bar round. Lean on the blue notes.", bpm: 84, bars: &["C7", "C7", "C7", "C7", "F7", "F7", "C7", "C7", "G7", "F7", "C7", "G7"], style: Style::Blues, scale: "C BLUES SCALE", pcs: &[0, 3, 5, 6, 7, 10], flats: true },
    Backing { name: "I-V-vi-IV in C", blurb: "The pop-song loop. Any white note from the pentatonic sounds at home.", bpm: 80, bars: &["C", "G", "Am", "F"], style: Style::Pop, scale: "C MAJOR PENTATONIC", pcs: &[0, 2, 4, 7, 9], flats: false },
    Backing { name: "I-V-vi-IV in G", blurb: "The same loop a fifth higher.", bpm: 80, bars: &["G", "D", "Em", "C"], style: Style::Pop, scale: "G MAJOR PENTATONIC", pcs: &[7, 9, 11, 2, 4], flats: false },
    Backing { name: "Minor evening", blurb: "A slow loop in A minor with room to breathe.", bpm: 68, bars: &["Am", "F", "Dm", "Em"], style: Style::Ballad, scale: "A MINOR PENTATONIC", pcs: &[9, 0, 2, 4, 7], flats: false },
    Backing { name: "Drone on C", blurb: "One held fifth. Nothing clashes: listen to each note against it.", bpm: 60, bars: &["C", "C", "C", "C"], style: Style::Drone, scale: "C MAJOR PENTATONIC", pcs: &[0, 2, 4, 7, 9], flats: false },
];

pub const HINTS: [&str; 5] = ["Play anything that is lit.", "Use only three notes.", "Leave a gap: play one bar, rest one bar.", "End each phrase on a dotted (chord) note.", "Repeat one short idea, then change its last note."];

/// Seconds of backing queued at once; longer than anyone improvises without a pause.
const QUEUE_SECS: f64 = 1200.0;

/// Pitch classes of the chord in bar `bar`.
pub fn chord_pcs(b: &Backing, bar: usize) -> Vec<u8> {
    match b.style {
        Style::Drone => vec![0, 7],
        _ => parse_chord(b.bars[bar % b.bars.len()]).map(|c| c.pcs).unwrap_or_default(),
    }
}

/// The safe pitch classes; with `three`, just the home note and the next two.
pub fn safe_pcs(b: &Backing, three: bool) -> Vec<u8> {
    b.pcs.iter().copied().take(if three { 3 } else { b.pcs.len() }).collect()
}

/// The keys to tint and the keys to dot between `lo` and `hi`. With `three`, nothing but the
/// three safe notes is lit.
pub fn marks(b: &Backing, bar: usize, three: bool, lo: u8, hi: u8) -> (Vec<u8>, Vec<u8>) {
    let (safe, chord) = (safe_pcs(b, three), chord_pcs(b, bar));
    let lit = |m: &u8| safe.contains(&(m % 12)) || (!three && chord.contains(&(m % 12)));
    let show: Vec<u8> = (lo..=hi).filter(lit).collect();
    let dots = show.iter().copied().filter(|m| chord.contains(&(m % 12))).collect();
    (show, dots)
}

pub fn loop_beats(b: &Backing) -> f64 {
    b.bars.len() as f64 * 4.0
}

/// One pass of the loop as (beat, action). `Mark` carries the bar number.
fn pass(b: &Backing, click: bool) -> Vec<(f64, Action)> {
    let mut ev: Vec<(f64, Action)> = Vec::new();
    let mut note = |at: f64, dur: f64, m: u8, v: f32| {
        ev.push((at, Action::On(m, v)));
        ev.push((at + dur, Action::Off(m)));
    };
    let mut marks = Vec::new();
    for (i, sym) in b.bars.iter().enumerate() {
        let start = i as f64 * 4.0;
        marks.push((start, Action::Mark(i as i32)));
        if click {
            marks.extend((0..4).map(|k| (start + k as f64, Action::Click(k == 0))));
        }
        let Some(c) = parse_chord(sym) else { continue };
        // bass in octave 2, chords in octave 3
        let root = 36 + c.root;
        let third = c.midis[1] - c.midis[0];
        let upper: Vec<u8> = c.midis.iter().map(|&m| if m >= 55 { m - 12 } else { m }).collect();
        match b.style {
            Style::Blues => {
                for (k, step) in [0, third, 7, 9].into_iter().enumerate() {
                    note(start + k as f64, 0.85, root + step, 0.5);
                }
                for k in [1.0, 3.0] {
                    for &m in &upper {
                        note(start + k, 0.45, m, 0.28);
                    }
                }
            }
            Style::Pop => {
                note(start, 1.4, root, 0.55);
                note(start + 1.5, 0.45, root, 0.4);
                note(start + 2.0, 1.8, root + 7, 0.45);
                for k in [1.0, 2.5, 3.0] {
                    for &m in &upper {
                        note(start + k, 0.4, m, 0.27);
                    }
                }
            }
            Style::Ballad => {
                for (k, step) in [0, 7, 12, 7].into_iter().enumerate() {
                    note(start + k as f64, 0.95, root + step, 0.42);
                }
                for &m in &upper {
                    note(start, 3.9, m, 0.24);
                }
            }
            Style::Drone => {
                note(start, 3.98, 36, 0.45);
                note(start, 3.98, 43, 0.35);
            }
        }
    }
    ev.extend(marks);
    ev
}

/// The whole queue in seconds: passes placed end to end on one clock, so there is no seam.
pub fn events(b: &Backing, bpm: u32, click: bool) -> Vec<(f64, Action)> {
    let spb = 60.0 / bpm.max(30) as f64;
    let one = pass(b, click);
    let len = loop_beats(b);
    let passes = (QUEUE_SECS / (len * spb)).ceil() as usize;
    let mut out = Vec::with_capacity(one.len() * passes + 1);
    for p in 0..passes {
        out.extend(one.iter().map(|&(beat, a)| ((p as f64 * len + beat) * spb, a)));
    }
    out.push((passes as f64 * len * spb + 0.2, Action::End));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_bar_parses_and_loops_on_the_beat() {
        for b in &BACKINGS {
            for i in 0..b.bars.len() {
                assert!(parse_chord(b.bars[i]).is_some(), "{}", b.bars[i]);
                assert!(!chord_pcs(b, i).is_empty());
            }
            let one = pass(b, true);
            assert!(one.iter().all(|e| e.0 < loop_beats(b)), "{}: nothing spills past the loop", b.name);
            let ev = events(b, b.bpm, false);
            let spb = 60.0 / b.bpm as f64;
            let marks: Vec<f64> = ev.iter().filter(|e| matches!(e.1, Action::Mark(_))).map(|e| e.0).collect();
            assert!(marks.windows(2).all(|w| (w[1] - w[0] - 4.0 * spb).abs() < 1e-6), "{}: a gap", b.name);
            assert!(*marks.last().unwrap() > QUEUE_SECS - 60.0);
            // every note that starts also ends
            let ons = ev.iter().filter(|e| matches!(e.1, Action::On(..))).count();
            assert_eq!(ons, ev.iter().filter(|e| matches!(e.1, Action::Off(_))).count());
        }
    }

    #[test]
    fn safe_notes_are_original_scales() {
        assert_eq!(safe_pcs(&BACKINGS[1], true), [0, 2, 4]);
        assert_eq!(safe_pcs(&BACKINGS[0], false).len(), 6);
    }

    #[test]
    fn only_three_notes_lights_three_pitch_classes() {
        for b in &BACKINGS {
            for bar in 0..b.bars.len() {
                let (show, dots) = marks(b, bar, true, 48, 84);
                let pcs: std::collections::BTreeSet<u8> = show.iter().map(|m| m % 12).collect();
                assert_eq!(pcs.len(), 3, "{} bar {bar}", b.name);
                assert!(dots.iter().all(|d| show.contains(d)));
            }
        }
    }

    #[test]
    fn c_blues_is_spelled_with_flats() {
        let b = &BACKINGS[0];
        let names: Vec<String> = b.pcs.iter().map(|&p| crate::music::midi_pc_name(60 + p as i32, b.flats)).collect();
        assert_eq!(names, ["C", "E♭", "F", "G♭", "G", "B♭"]);
    }
}
