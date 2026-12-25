//! Standard textbook fingerings for scales and root-position arpeggios, ascending from the
//! tonic. For the descent, reverse the list. Keys where the convention is less settled return
//! `None` rather than a guess.
//!
//! Put the result on a score with `Score::with_fingers(staff, &fingers)`, or write it into a
//! `play` step as `C4^1`.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ScaleKind {
    Major,
    HarmonicMinor,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ChordKind {
    Major,
    Minor,
}

/// Right- and left-hand fingers, one per note, lowest note first.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Fingering {
    pub rh: Vec<u8>,
    pub lh: Vec<u8>,
}

/// One hand's pattern: the first finger, the finger on each degree inside the run (index 0 =
/// a tonic in the middle of the run) and the finger on the very top note.
struct Hand {
    first: u8,
    cycle: &'static [u8],
    top: u8,
}

impl Hand {
    fn run(&self, octaves: u8) -> Vec<u8> {
        let n = self.cycle.len() * octaves as usize;
        (0..=n)
            .map(|i| match i {
                0 => self.first,
                i if i == n => self.top,
                i => self.cycle[i % self.cycle.len()],
            })
            .collect()
    }
}

const fn hand(first: u8, cycle: &'static [u8], top: u8) -> Hand {
    Hand { first, cycle, top }
}

/// The C major pattern, shared by most white-key scales.
const RH_C: Hand = hand(1, &[1, 2, 3, 1, 2, 3, 4], 5);
const LH_C: Hand = hand(5, &[1, 4, 3, 2, 1, 3, 2], 1);
const RH_F: Hand = hand(1, &[1, 2, 3, 4, 1, 2, 3], 4);
/// B major and B minor, left hand.
const LH_B: Hand = hand(4, &[1, 3, 2, 1, 4, 3, 2], 1);
/// B flat, E flat, A flat and D flat major (and C sharp minor), left hand.
const LH_FLAT: Hand = hand(3, &[3, 2, 1, 4, 3, 2, 1], 3);
const LH_FSHARP: Hand = hand(4, &[4, 3, 2, 1, 3, 2, 1], 4);
/// F sharp and C sharp minor, right hand.
const RH_SHARP_MINOR: Hand = hand(3, &[3, 4, 1, 2, 3, 1, 2], 3);

/// Fingering of a scale over 1 or 2 octaves. `tonic` is a pitch class (0 = C .. 11 = B).
pub fn scale(tonic: u8, kind: ScaleKind, octaves: u8) -> Option<Fingering> {
    if !(1..=2).contains(&octaves) {
        return None;
    }
    let (rh, lh) = match (kind, tonic % 12) {
        (ScaleKind::Major, 0 | 7 | 2 | 9 | 4) => (RH_C, LH_C),
        (ScaleKind::Major, 5) => (RH_F, LH_C),
        (ScaleKind::Major, 11) => (RH_C, LH_B),
        // B flat
        (ScaleKind::Major, 10) => (hand(4, &[4, 1, 2, 3, 1, 2, 3], 4), LH_FLAT),
        // E flat
        (ScaleKind::Major, 3) => (hand(3, &[3, 1, 2, 3, 4, 1, 2], 3), LH_FLAT),
        // A flat
        (ScaleKind::Major, 8) => (hand(3, &[3, 4, 1, 2, 3, 1, 2], 3), LH_FLAT),
        // D flat
        (ScaleKind::Major, 1) => (hand(2, &[2, 3, 1, 2, 3, 4, 1], 2), LH_FLAT),
        // F sharp / G flat
        (ScaleKind::Major, 6) => (hand(2, &[2, 3, 4, 1, 2, 3, 1], 2), LH_FSHARP),
        // A, E, D, G, C minor
        (ScaleKind::HarmonicMinor, 9 | 4 | 2 | 7 | 0) => (RH_C, LH_C),
        (ScaleKind::HarmonicMinor, 5) => (RH_F, LH_C),
        (ScaleKind::HarmonicMinor, 11) => (RH_C, LH_B),
        // F sharp minor
        (ScaleKind::HarmonicMinor, 6) => (RH_SHARP_MINOR, LH_FSHARP),
        // C sharp minor
        (ScaleKind::HarmonicMinor, 1) => (RH_SHARP_MINOR, LH_FLAT),
        _ => return None,
    };
    Some(Fingering { rh: rh.run(octaves), lh: lh.run(octaves) })
}

/// Fingering of a root-position arpeggio (1-3-5-8 ...) over 1 or 2 octaves. Only triads with a
/// white-key root are given.
pub fn arpeggio(tonic: u8, kind: ChordKind, octaves: u8) -> Option<Fingering> {
    if !(1..=2).contains(&octaves) {
        return None;
    }
    let rh = hand(1, &[1, 2, 3], 5);
    // the left hand's second note takes 3 instead of 4 in D, A, E and B major
    let lh4 = hand(5, &[1, 4, 2], 1);
    let lh3 = hand(5, &[1, 3, 2], 1);
    let lh = match (kind, tonic % 12) {
        (ChordKind::Major, 0 | 5 | 7) => lh4,
        (ChordKind::Major, 2 | 4 | 9 | 11) => lh3,
        (ChordKind::Minor, 0 | 2 | 4 | 5 | 7 | 9 | 11) => lh4,
        _ => return None,
    };
    Some(Fingering { rh: rh.run(octaves), lh: lh.run(octaves) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn major_scales_as_taught() {
        for pc in [0, 7, 2, 9, 4] {
            let f = scale(pc, ScaleKind::Major, 1).unwrap();
            assert_eq!(f.rh, [1, 2, 3, 1, 2, 3, 4, 5]);
            assert_eq!(f.lh, [5, 4, 3, 2, 1, 3, 2, 1]);
        }
        let f = scale(5, ScaleKind::Major, 1).unwrap();
        assert_eq!((f.rh, f.lh), (vec![1, 2, 3, 4, 1, 2, 3, 4], vec![5, 4, 3, 2, 1, 3, 2, 1]));
        let c = scale(0, ScaleKind::Major, 2).unwrap();
        assert_eq!(c.rh, [1, 2, 3, 1, 2, 3, 4, 1, 2, 3, 1, 2, 3, 4, 5]);
        assert_eq!(c.lh, [5, 4, 3, 2, 1, 3, 2, 1, 4, 3, 2, 1, 3, 2, 1]);
        let b = scale(11, ScaleKind::Major, 1).unwrap();
        assert_eq!(b.lh, [4, 3, 2, 1, 4, 3, 2, 1]);
        let bb = scale(10, ScaleKind::Major, 1).unwrap();
        assert_eq!((bb.rh, bb.lh), (vec![4, 1, 2, 3, 1, 2, 3, 4], vec![3, 2, 1, 4, 3, 2, 1, 3]));
        assert_eq!(scale(3, ScaleKind::Major, 1).unwrap().rh, [3, 1, 2, 3, 4, 1, 2, 3]);
    }

    #[test]
    fn arpeggios_as_taught() {
        let c = arpeggio(0, ChordKind::Major, 2).unwrap();
        assert_eq!((c.rh, c.lh), (vec![1, 2, 3, 1, 2, 3, 5], vec![5, 4, 2, 1, 4, 2, 1]));
        assert_eq!(arpeggio(2, ChordKind::Major, 1).unwrap().lh, [5, 3, 2, 1]);
        assert_eq!(arpeggio(9, ChordKind::Minor, 1).unwrap().lh, [5, 4, 2, 1]);
        assert!(arpeggio(1, ChordKind::Major, 1).is_none());
        assert!(arpeggio(0, ChordKind::Major, 3).is_none());
    }

    #[test]
    fn every_fingering_is_complete_and_playable() {
        let mut n = 0;
        for pc in 0..12u8 {
            for oct in 1..=2u8 {
                for (f, steps) in [ScaleKind::Major, ScaleKind::HarmonicMinor]
                    .into_iter()
                    .map(|k| (scale(pc, k, oct), 7))
                    .chain([ChordKind::Major, ChordKind::Minor].into_iter().map(|k| (arpeggio(pc, k, oct), 3)))
                {
                    let Some(f) = f else { continue };
                    n += 1;
                    for run in [&f.rh, &f.lh] {
                        assert_eq!(run.len(), steps * oct as usize + 1, "{pc}");
                        assert!(run.iter().all(|x| (1..=5).contains(x)), "{pc} {run:?}");
                        assert!(run.windows(2).all(|w| w[0] != w[1]), "repeated finger: {pc} {run:?}");
                    }
                }
            }
        }
        assert!(n > 50);
    }
}

/// Plausibility of the fingering written into the songs and lessons.
#[cfg(test)]
mod content_tests {
    use crate::curriculum::{all_units, Step};
    use crate::score::{Clef, Score};

    /// One moment in one hand: (midi, finger), empty = rest or unfingered.
    type Line = Vec<Vec<(u8, u8)>>;

    /// Places where two different neighbouring notes share a finger because the hand moves:
    /// (piece, staff, index of the second event, reason).
    const SHIFTS: &[(&str, usize, usize, &str)] = &[
        ("twinkle", 0, 7, "the hand settles back into C position during the held G"),
        ("twinkle", 0, 35, "the same move when the opening returns"),
        ("auclair", 0, 33, "the thumb returns from the low G to middle C"),
    ];

    fn line(sc: &Score, staff: usize) -> Line {
        sc.staves[staff]
            .events
            .iter()
            .map(|e| e.notes.iter().enumerate().filter(|(i, _)| e.finger(*i) > 0).map(|(i, n)| (n.midi() as u8, e.finger(i))).collect())
            .collect()
    }

    /// `name` is looked up in SHIFTS; `left` says which hand plays.
    fn check(name: &str, staff: usize, left: bool, l: &Line) {
        for (i, ev) in l.iter().enumerate() {
            let mut v = ev.clone();
            v.sort();
            assert!(v.iter().all(|n| (1..=5).contains(&n.1)), "{name}: finger out of range {v:?}");
            assert!(v.windows(2).all(|w| if left { w[0].1 > w[1].1 } else { w[0].1 < w[1].1 }), "{name} event {i}: chord fingers out of order {v:?}");
            if i == 0 {
                continue;
            }
            if let ([a], [b]) = (l[i - 1].as_slice(), ev.as_slice()) {
                let allowed = SHIFTS.iter().any(|s| s.0 == name && s.1 == staff && s.2 == i);
                assert!(a.0 == b.0 || a.1 != b.1 || allowed, "{name} staff {staff}: finger {} on two different notes at event {i}", b.1);
            }
        }
    }

    #[test]
    fn songs_are_fingered_plausibly() {
        for s in crate::songs::all_songs() {
            for (i, st) in s.score.staves.iter().enumerate() {
                check(s.id, i, st.clef == Clef::Bass, &line(&s.score, i));
            }
        }
    }

    #[test]
    fn songs_are_fully_fingered_except_the_known_gaps() {
        for s in crate::songs::all_songs() {
            for (i, st) in s.score.staves.iter().enumerate() {
                let missing = st.events.iter().filter(|e| !e.is_rest() && (e.fingers.len() != e.notes.len() || e.fingers.contains(&0))).count();
                let expected = match (s.id, i) {
                    ("greensleeves", 0) => st.events.iter().filter(|e| !e.is_rest()).count(),
                    _ => 0,
                };
                assert_eq!(missing, expected, "{} staff {i}", s.id);
            }
        }
    }

    #[test]
    fn lesson_steps_are_fingered_plausibly() {
        let mut checked = 0;
        for u in all_units() {
            for l in &u.lessons {
                for (n, step) in l.steps.iter().enumerate() {
                    let name = format!("{} step {n}", l.id);
                    let score = match step {
                        Step::Play(p) => p.score.as_ref(),
                        Step::Info(i) => i.score.as_ref(),
                        _ => None,
                    };
                    if let Some(sc) = score.filter(|s| s.has_fingers()) {
                        // whole songs shown in lessons are covered by the song test
                        if crate::songs::all_songs().iter().any(|s| s.score.onsets().len() == sc.onsets().len() && s.score.total_beats() == sc.total_beats()) {
                            continue;
                        }
                        checked += 1;
                        for (i, st) in sc.staves.iter().enumerate() {
                            check(&name, i, st.clef == Clef::Bass, &line(sc, i));
                        }
                    }
                    if let Step::Play(p) = step {
                        if p.fingers.iter().any(|f| !f.is_empty()) {
                            checked += 1;
                            assert_eq!(p.fingers.len(), p.targets.len());
                            assert!(p.fingers.iter().zip(&p.targets).all(|(f, t)| f.len() == t.len()), "{name}: partly fingered");
                            // no staff here: below middle C is the left hand, and it stays so
                            let left = p.targets[0][0] < 60;
                            check(&name, 0, left, &p.fingers);
                        }
                    }
                }
            }
        }
        assert!(checked > 20, "{checked}");
    }
}
