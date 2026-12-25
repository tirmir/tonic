//! PLAY BY EAR: short phrases to hear and play back. Pure logic; a phrase depends only on the
//! level and the seed.

use crate::drills::INTERVALS;

pub const LEVELS: [(&str, &str); 7] = [
    ("Neighbours", "2 or 3 notes, step by step. The first note is shown. Any octave."),
    ("Longer steps", "3 to 5 notes, step by step in C position. Any octave."),
    ("Small leaps", "4 or 5 notes that sometimes skip. Any octave."),
    ("Left hanging", "Phrases that do not end on the home note. Same octave as you hear."),
    ("Minor", "A minor: the home note is A. Same octave."),
    ("Rhythm too", "Play the notes and their rhythm. Same octave."),
    ("Chord roots", "Hear a few chords and play the bottom note of each. Any octave."),
];

/// C position, C4 to A4.
const MAJOR: [u8; 6] = [60, 62, 64, 65, 67, 69];
/// A minor position, A3 to E4.
const MINOR: [u8; 5] = [57, 59, 60, 62, 64];
/// Chords in C: (root in octave 3, third, fifth).
const CHORDS: [[u8; 3]; 6] = [[48, 52, 55], [53, 57, 60], [55, 59, 62], [57, 60, 64], [50, 53, 57], [52, 55, 59]];
const RHYTHMS: [&[f32]; 5] = [&[1.0, 1.0, 2.0], &[0.5, 0.5, 1.0, 2.0], &[1.0, 0.5, 0.5, 2.0], &[2.0, 1.0, 1.0], &[1.0, 1.0, 0.5, 0.5, 1.0]];
/// How far (as a share) a played gap may stray from the written one.
pub const RHYTHM_TOL: f64 = 0.33;

#[derive(Clone, PartialEq, Debug)]
pub struct Phrase {
    pub level: usize,
    pub seed: u64,
    /// Notes to play back (for chord roots, the roots).
    pub notes: Vec<u8>,
    pub beats: Vec<f32>,
    /// Chords to sound, at the chord-root level only.
    pub chords: Vec<[u8; 3]>,
}

impl Phrase {
    pub fn any_octave(&self) -> bool {
        self.level <= 2 || self.level == 6
    }
    pub fn first_given(&self) -> bool {
        self.level == 0
    }
    pub fn rhythm(&self) -> bool {
        self.level == 5
    }
    pub fn home(&self) -> u8 {
        if self.level == 4 { 57 } else { 60 }
    }
}

fn walk(rng: &mut fastrand::Rng, pool: &[u8], len: usize, leap: i32) -> Vec<u8> {
    let n = pool.len() as i32;
    let mut at = rng.i32(0..n.min(5));
    let mut out = vec![pool[at as usize]];
    while out.len() < len {
        let step = rng.i32(1..=leap) * if rng.bool() { 1 } else { -1 };
        if (0..n).contains(&(at + step)) {
            at += step;
            out.push(pool[at as usize]);
        }
    }
    out
}

pub fn generate(level: usize, seed: u64) -> Phrase {
    let level = level.min(LEVELS.len() - 1);
    let mut rng = fastrand::Rng::with_seed(seed.wrapping_mul(31).wrapping_add(level as u64));
    let mut chords = vec![];
    let mut beats = vec![];
    let notes = match level {
        0 => {
            let len = rng.usize(2..=3);
            walk(&mut rng, &MAJOR[..5], len, 1)
        }
        1 => {
            let len = rng.usize(3..=5);
            walk(&mut rng, &MAJOR[..5], len, 1)
        }
        2 => {
            let len = rng.usize(4..=5);
            walk(&mut rng, &MAJOR, len, 3)
        }
        3 => loop {
            let len = rng.usize(4..=5);
            let v = walk(&mut rng, &MAJOR, len, 2);
            if v.last().map(|n| n % 12) != Some(0) {
                break v;
            }
        },
        4 => {
            let len = rng.usize(4..=5);
            walk(&mut rng, &MINOR, len, 2)
        }
        5 => {
            beats = RHYTHMS[rng.usize(0..RHYTHMS.len())].to_vec();
            walk(&mut rng, &MAJOR[..5], beats.len(), 2)
        }
        _ => {
            let len = rng.usize(3..=4);
            let mut pick = vec![0usize];
            while pick.len() < len {
                let c = rng.usize(0..CHORDS.len());
                if pick.last() != Some(&c) {
                    pick.push(c);
                }
            }
            chords = pick.iter().map(|&i| CHORDS[i]).collect();
            chords.iter().map(|c| c[0]).collect()
        }
    };
    if beats.is_empty() {
        beats = vec![if level == 6 { 2.0 } else { 1.0 }; notes.len()];
    }
    Phrase { level, seed, notes, beats, chords }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Judged {
    /// Per expected note.
    pub right: Vec<bool>,
    /// Rhythm level only.
    pub rhythm: Option<bool>,
}

impl Judged {
    pub fn all_right(&self) -> bool {
        self.right.iter().all(|&r| r) && self.rhythm != Some(false)
    }
}

/// `played` holds (seconds, key) in order; missing or extra notes count against.
pub fn judge(p: &Phrase, played: &[(f64, u8)]) -> Judged {
    let same = |a: u8, b: u8| if p.any_octave() { a % 12 == b % 12 } else { a == b };
    let right: Vec<bool> = p.notes.iter().enumerate().map(|(i, &n)| played.get(i).map(|x| same(x.1, n)).unwrap_or(false)).collect();
    let rhythm = p.rhythm().then(|| rhythm_ok(&p.beats, &played.iter().map(|x| x.0).collect::<Vec<_>>()));
    Judged { right, rhythm }
}

/// Gaps between onsets must keep the written proportions, at whatever speed was chosen.
pub fn rhythm_ok(beats: &[f32], times: &[f64]) -> bool {
    if times.len() != beats.len() || beats.len() < 2 {
        return false;
    }
    let gaps: Vec<f64> = times.windows(2).map(|w| w[1] - w[0]).collect();
    let want: Vec<f64> = beats[..beats.len() - 1].iter().map(|&b| b as f64).collect();
    let speed = gaps.iter().sum::<f64>() / want.iter().sum::<f64>();
    speed > 0.0 && gaps.iter().zip(&want).all(|(g, w)| (g / (w * speed) - 1.0).abs() <= RHYTHM_TOL)
}

fn interval_tag(a: u8, b: u8) -> Option<String> {
    let d = (a as i32 - b as i32).abs();
    let near = match d {
        1 => 2,
        3 => 4,
        8 => 9,
        x => x,
    };
    INTERVALS.iter().find(|x| x.0 == near).map(|x| format!("interval:{}", x.1))
}

/// What to tell spaced review: (tag, got it) for each step of the phrase.
pub fn review_tags(p: &Phrase, j: &Judged) -> Vec<(String, bool)> {
    if p.level == 6 {
        return vec![];
    }
    (1..p.notes.len()).filter_map(|i| interval_tag(p.notes[i - 1], p.notes[i]).map(|t| (t, j.right[i]))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_same_phrase() {
        for l in 0..LEVELS.len() {
            assert_eq!(generate(l, 42), generate(l, 42));
            assert!((0..20).any(|s| generate(l, s).notes != generate(l, 42).notes));
        }
    }

    #[test]
    fn levels_keep_their_promises() {
        for seed in 0..300 {
            let p = generate(0, seed);
            assert!((2..=3).contains(&p.notes.len()));
            for l in 0..2 {
                let p = generate(l, seed);
                let pos = |n: u8| MAJOR.iter().position(|&x| x == n).unwrap() as i32;
                assert!(p.notes.windows(2).all(|w| (pos(w[0]) - pos(w[1])).abs() == 1), "{p:?}");
                assert!(p.notes.iter().all(|n| (60..=67).contains(n)) && p.notes.len() <= 5);
            }
            assert_ne!(generate(3, seed).notes.last().unwrap() % 12, 0);
            assert!(generate(4, seed).notes.iter().all(|n| MINOR.contains(n)));
            let r = generate(5, seed);
            assert_eq!(r.notes.len(), r.beats.len());
            let c = generate(6, seed);
            assert_eq!(c.notes, c.chords.iter().map(|x| x[0]).collect::<Vec<_>>());
            for l in 0..LEVELS.len() {
                assert!(generate(l, seed).notes.iter().all(|n| (36..=96).contains(n)));
            }
        }
    }

    #[test]
    fn octave_rules_and_rhythm() {
        let p = generate(1, 7);
        let up: Vec<(f64, u8)> = p.notes.iter().enumerate().map(|(i, &n)| (i as f64, n + 12)).collect();
        assert!(judge(&p, &up).all_right(), "any octave early on");
        let p = generate(3, 7);
        let up: Vec<(f64, u8)> = p.notes.iter().enumerate().map(|(i, &n)| (i as f64, n + 12)).collect();
        assert!(!judge(&p, &up).all_right());
        assert!(!judge(&p, &up[..2]).all_right());
        assert!(rhythm_ok(&[1.0, 0.5, 0.5, 2.0], &[0.0, 0.8, 1.2, 1.6]));
        assert!(!rhythm_ok(&[1.0, 0.5, 0.5, 2.0], &[0.0, 0.5, 1.0, 1.5]));
        assert!(!rhythm_ok(&[1.0, 1.0], &[0.0]));
    }

    #[test]
    fn misses_become_review_tags_the_drills_understand() {
        for seed in 0..50 {
            for l in 0..6 {
                let p = generate(l, seed);
                let j = judge(&p, &[]);
                for (t, ok) in review_tags(&p, &j) {
                    assert!(!ok);
                    assert!(crate::drills::step_for_tag(&t).is_some(), "{t}");
                }
            }
        }
    }
}
