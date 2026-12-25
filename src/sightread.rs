//! Sight-reading generator: short new melodies at the learner's level.
//!
//! Deterministic for a given `(level, seed)`. Melodies are mostly stepwise with the odd small
//! leap, stay inside the level's range and key signature, fill whole bars exactly, and end on
//! the tonic. Levels are unlocked by completed lessons (see `unlocked_level`).

use crate::music::{key_sig_map, major_key_name, tonic_for_fifths, SpelledNote};
use crate::score::{parse_events, Clef, Event, Score, Staff};
use std::collections::BTreeSet;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hands {
    Treble,
    Bass,
    Both,
}

pub struct Level {
    pub n: u8,
    pub name: &'static str,
    /// Lesson ids that must be completed (together with the needs of every earlier level).
    pub needs: &'static [&'static str],
    pub hands: Hands,
    /// Diatonic range of the melody (C4 = 28), inclusive.
    pub lo: i32,
    pub hi: i32,
    pub times: &'static [(u8, u8)],
    pub bars: (usize, usize),
    pub keys: &'static [i8],
    pub whole: bool,
    pub dotted_half: bool,
    pub eighths: bool,
    pub dotted_quarter: bool,
    /// Largest allowed leap in diatonic steps (2 = a third).
    pub leap: i32,
    pub bpm: f32,
}

const C4: i32 = 28;
const C3: i32 = 21;

pub const LEVELS: &[Level] = &[
    Level { n: 1, name: "FIRST FIVE NOTES", needs: &[], hands: Hands::Treble, lo: C4, hi: C4 + 4, times: &[(4, 4)], bars: (2, 2), keys: &[0], whole: false, dotted_half: false, eighths: false, dotted_quarter: false, leap: 2, bpm: 60.0 },
    Level { n: 2, name: "THE OCTAVE", needs: &["3.1"], hands: Hands::Treble, lo: C4, hi: C4 + 7, times: &[(4, 4)], bars: (2, 3), keys: &[0], whole: true, dotted_half: false, eighths: false, dotted_quarter: false, leap: 2, bpm: 64.0 },
    Level { n: 3, name: "THREE-FOUR TIME", needs: &["2.4", "3.4"], hands: Hands::Treble, lo: C4, hi: C4 + 7, times: &[(4, 4), (3, 4)], bars: (3, 3), keys: &[0], whole: true, dotted_half: true, eighths: false, dotted_quarter: false, leap: 3, bpm: 66.0 },
    Level { n: 4, name: "BASS CLEF", needs: &["3.2"], hands: Hands::Bass, lo: C3, hi: C3 + 7, times: &[(4, 4), (3, 4)], bars: (3, 3), keys: &[0], whole: true, dotted_half: true, eighths: false, dotted_quarter: false, leap: 3, bpm: 66.0 },
    Level { n: 5, name: "ONE SHARP OR FLAT", needs: &["6.3", "6.4"], hands: Hands::Treble, lo: C4, hi: C4 + 8, times: &[(4, 4), (3, 4)], bars: (4, 4), keys: &[1, -1], whole: true, dotted_half: true, eighths: false, dotted_quarter: false, leap: 3, bpm: 68.0 },
    Level { n: 6, name: "EIGHTH NOTES", needs: &["10.1"], hands: Hands::Treble, lo: C4, hi: C4 + 9, times: &[(4, 4), (3, 4)], bars: (4, 4), keys: &[0, 1, -1], whole: true, dotted_half: true, eighths: true, dotted_quarter: false, leap: 3, bpm: 70.0 },
    Level { n: 7, name: "MORE KEYS", needs: &["6.5", "10.2"], hands: Hands::Treble, lo: C4, hi: C4 + 10, times: &[(4, 4), (3, 4)], bars: (4, 4), keys: &[1, -1, 2, -2], whole: true, dotted_half: true, eighths: true, dotted_quarter: true, leap: 4, bpm: 72.0 },
    Level { n: 8, name: "BOTH HANDS", needs: &["4.5"], hands: Hands::Both, lo: C4, hi: C4 + 9, times: &[(4, 4), (3, 4)], bars: (4, 4), keys: &[0, 1, -1], whole: true, dotted_half: true, eighths: true, dotted_quarter: false, leap: 3, bpm: 60.0 },
];

pub fn max_level() -> u8 {
    LEVELS.len() as u8
}

pub fn level(n: u8) -> &'static Level {
    &LEVELS[(n.clamp(1, max_level()) - 1) as usize]
}

/// Highest level whose needs (and those of all earlier levels) are completed.
pub fn unlocked_level(completed: &BTreeSet<String>) -> u8 {
    let mut best = 1;
    for l in LEVELS {
        if l.needs.iter().all(|id| completed.contains(*id)) {
            best = l.n;
        } else {
            break;
        }
    }
    best
}

#[derive(Clone, Debug)]
pub struct Melody {
    pub level: u8,
    pub score: Score,
    pub bpm: f32,
    pub key: i8,
    pub time: (u8, u8),
    pub bars: usize,
}

impl Melody {
    pub fn describe(&self) -> String {
        let l = level(self.level);
        let clef = match l.hands {
            Hands::Treble => "TREBLE",
            Hands::Bass => "BASS",
            Hands::Both => "BOTH HANDS",
        };
        format!("{} · {} MAJOR · {}/{} · {} BARS", clef, major_key_name(self.key).to_uppercase(), self.time.0, self.time.1, self.bars)
    }
}

fn pats(l: &Level, time: (u8, u8), last: bool) -> Vec<&'static str> {
    let mut v: Vec<&'static str> = Vec::new();
    if time == (3, 4) {
        if last {
            v.extend(["h.", "q h"]);
            if !l.dotted_half {
                v.clear();
                v.push("q q q");
            }
        } else {
            v.extend(["q q q", "h q", "q h"]);
            if l.dotted_half {
                v.push("h.");
            }
            if l.eighths {
                v.extend(["q e e q", "e e q q", "q q e e"]);
            }
        }
    } else if last {
        v.extend(["h h", "q q h"]);
        if l.whole {
            v.extend(["w", "w"]);
        }
    } else {
        v.extend(["q q q q", "h q q", "q q h", "h h"]);
        if l.eighths {
            v.extend(["q q e e q", "e e e e h", "q e e q q", "e e q q q", "q q q e e"]);
        }
        if l.dotted_quarter {
            v.extend(["q. e q q", "q q q. e", "h q. e", "q. e h"]);
        }
    }
    v
}

fn beats_of(p: &str) -> Vec<f32> {
    parse_events(Clef::Rhythm, p).unwrap_or_default().iter().map(|e| e.beats).collect()
}

fn note_at(d: i32, key: i8) -> SpelledNote {
    let letter = d.rem_euclid(7) as u8;
    SpelledNote::new(letter, key_sig_map(key)[letter as usize], d.div_euclid(7) as i8)
}

/// Which chord roots (degrees 0, 3, 4 above the tonic) contain this scale degree.
fn root_for(degree: i32, prefer_v: bool) -> i32 {
    let d = degree.rem_euclid(7);
    let in_i = [0, 2, 4].contains(&d);
    let in_iv = [3, 5, 0].contains(&d);
    let in_v = [4, 6, 1].contains(&d);
    if prefer_v && in_v {
        4
    } else if in_i {
        0
    } else if in_iv {
        3
    } else if in_v {
        4
    } else {
        0
    }
}

fn attempt(l: &Level, rng: &mut fastrand::Rng) -> Option<Melody> {
    let key = l.keys[rng.usize(0..l.keys.len())];
    let time = l.times[rng.usize(0..l.times.len())];
    let bars = rng.usize(l.bars.0..=l.bars.1);
    let bar_len = time.0 as f32 * 4.0 / time.1 as f32;

    // rhythm
    let mut durs: Vec<f32> = Vec::new();
    let mut bar_starts: Vec<usize> = Vec::new();
    for b in 0..bars {
        let ps = pats(l, time, b + 1 == bars);
        let p = ps[rng.usize(0..ps.len())];
        bar_starts.push(durs.len());
        durs.extend(beats_of(p));
    }
    let n = durs.len();
    if n < 5 {
        return None;
    }

    // pitches
    let tl = tonic_for_fifths(key).letter as i32;
    let tonics: Vec<i32> = (l.lo..=l.hi).filter(|d| d.rem_euclid(7) == tl).collect();
    if tonics.is_empty() {
        return None;
    }
    let centre = (l.lo + l.hi) / 2;
    let mut near: Vec<i32> = tonics.clone();
    near.sort_by_key(|d| (d - centre).abs());
    let fin = near[0];
    let starts: Vec<i32> = (l.lo..=l.hi).filter(|d| [0, 2, 4].contains(&(d - tl).rem_euclid(7)) && (d - fin).abs() <= 4).collect();
    let mut d: Vec<i32> = Vec::with_capacity(n);
    d.push(starts[rng.usize(0..starts.len())]);
    let mut last_leap = false;
    for i in 1..n - 2 {
        let prev = d[i - 1];
        let r = rng.f32();
        let mut delta = if last_leap {
            1
        } else if r < 0.10 {
            0
        } else if r < 0.68 {
            1
        } else if r < 0.88 {
            2
        } else if l.leap >= 4 && rng.bool() {
            4
        } else if l.leap >= 3 {
            3
        } else {
            1
        };
        let mut dir = if rng.bool() { 1 } else { -1 };
        if last_leap {
            // answer a leap by stepping back the other way
            dir = if d[i - 1] > d[i.saturating_sub(2)] { -1 } else { 1 };
        }
        // steer back towards the middle of the range near the edges
        if prev - l.lo <= 1 {
            dir = 1;
        } else if l.hi - prev <= 1 {
            dir = -1;
        }
        if i >= 2 && d[i - 1] == d[i - 2] {
            delta = delta.max(1);
        }
        let mut next = prev + dir * delta;
        if next < l.lo || next > l.hi {
            next = prev - dir * delta;
        }
        if next < l.lo || next > l.hi {
            next = prev;
        }
        last_leap = (next - prev).abs() >= 2 && delta >= 2;
        d.push(next);
    }
    // approach the tonic by step, then land on it
    let prev = d[n - 3];
    let mut ap = vec![fin - 1, fin + 1];
    ap.retain(|x| *x >= l.lo && *x <= l.hi);
    ap.sort_by_key(|x| ((x - prev).abs(), rng.u32(..)));
    d.push(ap[0]);
    d.push(fin);

    // quality checks: no oversize leaps, some variety
    if d.windows(2).any(|w| (w[1] - w[0]).abs() > l.leap) {
        return None;
    }
    let mut uniq = d.clone();
    uniq.sort();
    uniq.dedup();
    if uniq.len() < 3 {
        return None;
    }
    if d.windows(3).any(|w| w[0] == w[1] && w[1] == w[2]) {
        return None;
    }

    let clef = if l.hands == Hands::Bass { Clef::Bass } else { Clef::Treble };
    let events: Vec<Event> = d.iter().zip(&durs).map(|(&p, &b)| Event { notes: vec![note_at(p, key)], beats: b, fingers: vec![] }).collect();
    let mut staves = vec![Staff { clef, events }];

    if l.hands == Hands::Both {
        let mut lh: Vec<Event> = Vec::new();
        for b in 0..bars {
            let first = bar_starts[b];
            let deg = (d[first] - tl).rem_euclid(7);
            let root = if b + 1 == bars { 0 } else if b == 0 { 0 } else { root_for(deg, b + 2 == bars) };
            let ld = C3 + (tl + root).rem_euclid(7);
            let beats = bar_len;
            lh.push(Event { notes: vec![note_at(ld, key)], beats, fingers: vec![] });
        }
        staves.push(Staff { clef: Clef::Bass, events: lh });
    }
    let score = Score { staves, time: Some(time), key, pickup: 0.0 };
    Some(Melody { level: l.n, score, bpm: l.bpm, key, time, bars })
}

/// Generate a melody for `level` (1-based). Same inputs, same melody.
pub fn generate(level_no: u8, seed: u64) -> Melody {
    let l = level(level_no);
    let mut rng = fastrand::Rng::with_seed(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (l.n as u64 * 0x1234_5678_9ABC));
    for _ in 0..200 {
        if let Some(m) = attempt(l, &mut rng) {
            return m;
        }
    }
    // unreachable in practice; a safe fallback keeps the app alive
    let mut events: Vec<Event> = ["C4", "D4", "E4", "D4", "C4"].iter().map(|s| Event { notes: vec![SpelledNote::parse(s).unwrap()], beats: 1.0, fingers: vec![] }).collect();
    events.last_mut().unwrap().beats = 3.0;
    Melody { level: l.n, score: Score { staves: vec![Staff { clef: Clef::Treble, events }], time: Some((4, 4)), key: 0, pickup: 0.0 }, bpm: 60.0, key: 0, time: (4, 4), bars: 2 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dia(n: &SpelledNote) -> i32 {
        n.diatonic()
    }

    #[test]
    fn melodies_obey_every_rule() {
        for l in LEVELS {
            for seed in 0..300u64 {
                let m = generate(l.n, seed);
                let sc = &m.score;
                let bar_len = m.time.0 as f32 * 4.0 / m.time.1 as f32;
                // bars sum exactly on every staff
                for st in &sc.staves {
                    let total: f32 = st.events.iter().map(|e| e.beats).sum();
                    assert!((total - bar_len * m.bars as f32).abs() < 1e-4, "L{} seed {} total {}", l.n, seed, total);
                    // and notes never straddle a barline
                    let mut t = 0.0;
                    for e in &st.events {
                        let bar_end = ((t / bar_len + 1e-4).floor() + 1.0) * bar_len;
                        assert!(t + e.beats <= bar_end + 1e-4, "L{} seed {} straddles barline", l.n, seed);
                        t += e.beats;
                    }
                }
                // range and key signature
                let melody = &sc.staves[0];
                let ks = key_sig_map(m.key);
                let mut ds = Vec::new();
                for e in &melody.events {
                    assert_eq!(e.notes.len(), 1);
                    let n = e.notes[0];
                    assert!((l.lo..=l.hi).contains(&dia(&n)), "L{} seed {} out of range {}", l.n, seed, n.name());
                    assert_eq!(n.acc, ks[n.letter as usize], "accidental outside key");
                    ds.push(dia(&n));
                }
                // ends on the tonic
                let last = melody.events.last().unwrap().notes[0];
                let tonic = tonic_for_fifths(m.key);
                assert_eq!((last.letter, last.acc), (tonic.letter, tonic.acc), "L{} seed {}", l.n, seed);
                assert!(melody.events.last().unwrap().beats >= 2.0);
                // leaps are small
                assert!(ds.windows(2).all(|w| (w[1] - w[0]).abs() <= l.leap), "L{} seed {}", l.n, seed);
                // clef / hands
                let want = if l.hands == Hands::Bass { Clef::Bass } else { Clef::Treble };
                assert_eq!(melody.clef, want);
                assert_eq!(sc.staves.len(), if l.hands == Hands::Both { 2 } else { 1 });
                assert!(ds.len() >= 5);
                // time signature allowed
                assert!(l.times.contains(&m.time) && l.keys.contains(&m.key));
            }
        }
    }

    #[test]
    fn mostly_stepwise() {
        let (mut small, mut all) = (0, 0);
        for seed in 0..200u64 {
            let m = generate(5, seed);
            let ds: Vec<i32> = m.score.staves[0].events.iter().map(|e| dia(&e.notes[0])).collect();
            for w in ds.windows(2) {
                all += 1;
                if (w[1] - w[0]).abs() <= 1 {
                    small += 1;
                }
            }
        }
        assert!(small as f32 / all as f32 > 0.6, "{} / {}", small, all);
    }

    #[test]
    fn deterministic_but_varied() {
        let a = generate(6, 42);
        let b = generate(6, 42);
        assert_eq!(format!("{:?}", a.score), format!("{:?}", b.score));
        let mut distinct = BTreeSet::new();
        for s in 0..40u64 {
            distinct.insert(format!("{:?}", generate(6, s).score));
        }
        assert!(distinct.len() > 30, "{}", distinct.len());
    }

    #[test]
    fn both_hands_end_together_on_tonic() {
        for seed in 0..100u64 {
            let m = generate(8, seed);
            let rh = m.score.staves[0].events.last().unwrap().notes[0];
            let lh = m.score.staves[1].events.last().unwrap().notes[0];
            assert_eq!(rh.letter, lh.letter);
            assert_eq!(m.score.staves[1].events.len(), m.bars);
        }
    }

    #[test]
    fn unlocking_follows_lessons() {
        let mut done: BTreeSet<String> = BTreeSet::new();
        assert_eq!(unlocked_level(&done), 1);
        done.insert("3.1".into());
        assert_eq!(unlocked_level(&done), 2);
        // a later level's lessons alone do not skip earlier ones
        done.insert("6.3".into());
        done.insert("6.4".into());
        assert_eq!(unlocked_level(&done), 2);
        for id in ["2.4", "3.4", "3.2"] {
            done.insert(id.into());
        }
        assert_eq!(unlocked_level(&done), 5);
        for id in ["10.1", "6.5", "10.2", "4.5"] {
            done.insert(id.into());
        }
        assert_eq!(unlocked_level(&done), max_level());
    }

    #[test]
    fn level_one_stays_in_c_position() {
        for seed in 0..100u64 {
            let m = generate(1, seed);
            assert_eq!(m.key, 0);
            assert_eq!(m.time, (4, 4));
            for e in &m.score.staves[0].events {
                assert!(e.beats == 1.0 || e.beats == 2.0 || e.beats == 4.0);
                let midi = e.notes[0].midi();
                assert!((60..=67).contains(&midi));
            }
        }
    }

    #[test]
    fn levels_that_name_a_key_signature_use_one() {
        // regression: "LEVEL 5 · ONE SHARP OR FLAT" used to produce C major a third of the time
        for seed in 0..200u64 {
            let m5 = generate(5, seed);
            assert_eq!(m5.key.abs(), 1, "level 5 seed {}", seed);
            assert_eq!(m5.score.key, m5.key);
            let m7 = generate(7, seed);
            assert!(m7.key != 0 && m7.key.abs() <= 2, "level 7 seed {}", seed);
        }
        // and every level's label agrees with its allowed keys
        assert!(level(5).keys.iter().all(|&k| k != 0));
        assert!(level(7).keys.iter().all(|&k| k != 0));
    }

    #[test]
    fn describe_text() {
        let m = generate(5, 3);
        assert!(m.describe().contains("MAJOR") && m.describe().contains("BARS"));
    }
}
