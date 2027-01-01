//! CHORD CHANGES: chord pairs and loops, close-position voicings, and judging. Pure logic.

use crate::singsongs::{parse_chord, Chord, SingSong};

pub const PAIRS: [(&str, &str); 8] = [("C", "G"), ("C", "Am"), ("Am", "F"), ("F", "G"), ("Dm", "G"), ("G", "Em"), ("D", "A"), ("E", "Am")];
pub const LOOPS: [[&str; 4]; 4] = [["C", "G", "Am", "F"], ["C", "Am", "F", "G"], ["C", "Am", "Dm", "G"], ["G", "Em", "C", "D"]];

/// Length of the one-minute test, seconds.
pub const MINUTE: f64 = 60.0;
/// A key pressed this recently still counts as part of the chord (for the mouse).
const RECENT: f64 = 0.35;
/// In time: how early and how late (beats) a change may land.
pub const EARLY_BEATS: f64 = 0.5;
pub const LATE_BEATS: f64 = 1.0;
/// Changes made at each speed in the in-time run.
pub const PER_STAGE: usize = 8;
pub const STAGES: [u32; 2] = [4, 2];

pub fn set_name(chords: &[String]) -> String {
    chords.join("-")
}

/// A pair written the way the list writes it, whichever way round it is asked for.
pub fn pair_name(a: &str, b: &str) -> (String, String) {
    for (x, y) in PAIRS {
        if x == b && y == a {
            return (x.into(), y.into());
        }
    }
    (a.into(), b.into())
}

/// The changes a song asks for, most frequent first: (chord, chord, times).
pub fn song_pairs(song: &SingSong) -> Vec<(String, String, usize)> {
    let mut out: Vec<(String, String, usize)> = Vec::new();
    let symbols: Vec<String> = song
        .sections
        .iter()
        .flat_map(|s| crate::singsongs::parse_bars(s.chords).unwrap_or_default().into_iter().flatten())
        .map(|x| x.0)
        .filter(|s| parse_chord(s).is_some())
        .collect();
    for w in symbols.windows(2) {
        if w[0] == w[1] {
            continue;
        }
        let same = |p: &(String, String, usize)| (p.0 == w[0] && p.1 == w[1]) || (p.0 == w[1] && p.1 == w[0]);
        match out.iter_mut().find(|p| same(p)) {
            Some(p) => p.2 += 1,
            None => {
                let (a, b) = pair_name(&w[0], &w[1]);
                out.push((a, b, 1));
            }
        }
    }
    out.sort_by(|a, b| b.2.cmp(&a.2));
    out
}

#[derive(Clone, Debug, PartialEq)]
pub struct Voicing {
    pub chord: Chord,
    /// Keys from the bottom up, right hand.
    pub midis: Vec<u8>,
    pub inversion: usize,
    pub fingers: Vec<u8>,
}

fn inversions(c: &Chord) -> Vec<(usize, Vec<u8>)> {
    let n = c.midis.len();
    let mut out = Vec::new();
    for inv in 0..n {
        for octave in [0u8, 12, 24] {
            let mut v: Vec<u8> = (0..n).map(|i| c.midis[(inv + i) % n] + octave + if inv + i >= n { 12 } else { 0 }).collect();
            v.sort();
            if v[0] >= 55 && v[n - 1] <= 79 {
                out.push((inv, v));
            }
        }
    }
    out
}

fn distance(a: &[u8], b: &[u8]) -> u32 {
    let mean = |v: &[u8]| v.iter().map(|&x| x as f32).sum::<f32>() / v.len() as f32;
    if a.len() == b.len() {
        a.iter().zip(b).map(|(&x, &y)| (x as i32 - y as i32).unsigned_abs()).sum()
    } else {
        ((mean(a) - mean(b)).abs() * a.len() as f32) as u32
    }
}

/// Close-position voicings that keep the right hand as still as possible through the set. The
/// first chord is in root position near middle C.
pub fn voicings(symbols: &[String]) -> Vec<Voicing> {
    let mut out: Vec<Voicing> = Vec::new();
    for s in symbols {
        let Some(chord) = parse_chord(s) else { continue };
        let all = inversions(&chord);
        let pick = match out.last() {
            None => all.iter().filter(|v| v.0 == 0).min_by_key(|v| (v.1[0] as i32 - 60).abs()),
            Some(prev) => all.iter().min_by_key(|v| (distance(&prev.midis, &v.1), (v.1[0] as i32 - 60).abs())),
        };
        let Some((inversion, midis)) = pick.cloned() else { continue };
        let fingers: Vec<u8> = match (midis.len(), inversion) {
            (3, 1) => vec![1, 2, 5],
            (3, _) => vec![1, 3, 5],
            (4, 0) => vec![1, 2, 3, 5],
            (4, _) => vec![1, 2, 4, 5],
            (n, _) => (1..=n as u8).collect(),
        };
        out.push(Voicing { chord, midis, inversion, fingers });
    }
    out
}

pub fn inversion_name(i: usize) -> &'static str {
    ["ROOT POSITION", "1ST INVERSION", "2ND INVERSION", "3RD INVERSION"][i.min(3)]
}

fn pc_name(pc: u8, flats: bool) -> String {
    crate::music::midi_pc_name(60 + pc as i32, flats)
}

/// Whether these chords are spelled with flats (C7 is, for its B flat). Sharps otherwise.
pub fn chords_prefer_flats<'a>(chords: impl IntoIterator<Item = &'a Chord>) -> bool {
    chords.into_iter().find_map(|c| crate::music::flats_of(&c.spelled())).unwrap_or(false)
}

/// Notes the two chords share, by name.
pub fn common_tones(a: &Chord, b: &Chord) -> Vec<String> {
    let flats = chords_prefer_flats([a, b]);
    a.pcs.iter().filter(|p| b.pcs.contains(p)).map(|&p| pc_name(p, flats)).collect()
}

/// Left hand and right hand together: the lowest key is the chord's own note, and the keys
/// above it make the whole chord, in any order and octave.
pub fn bass_and_chord(keys: &[u8], want: &Chord) -> bool {
    let Some(&low) = keys.iter().min() else { return false };
    low % 12 == want.root && !want.pcs.is_empty() && want.pcs.iter().all(|&pc| keys.iter().any(|&k| k > low && k % 12 == pc))
}

/// What is under the fingers, and whether it makes the wanted chord (in any inversion).
#[derive(Default, Clone)]
pub struct Matcher {
    held: Vec<u8>,
    recent: Vec<(u8, f64)>,
    /// How long a key let go still counts, when longer than `RECENT`.
    window: f64,
}

impl Matcher {
    /// A more forgiving matcher, for a learner who may be clicking the keys one by one.
    pub fn forgiving(window: f64) -> Matcher {
        Matcher { window, ..Default::default() }
    }
    fn recency(&self) -> f64 {
        self.window.max(RECENT)
    }
    /// The keys held or only just let go.
    fn keys(&self, t: f64) -> Vec<u8> {
        let mut v = self.held.clone();
        v.extend(self.recent.iter().filter(|r| t - r.1 < self.recency()).map(|r| r.0));
        v.sort();
        v.dedup();
        v
    }
    /// The bass note under the whole chord (see `bass_and_chord`).
    pub fn matches_bass(&self, t: f64, want: &Chord) -> bool {
        bass_and_chord(&self.keys(t), want)
    }
    /// Returns false when the key pressed is not a tone of `want`.
    pub fn press(&mut self, t: f64, midi: u8, want: &Chord) -> bool {
        self.held.retain(|&k| k != midi);
        self.held.push(midi);
        let keep = self.recency();
        self.recent.retain(|r| r.0 != midi && t - r.1 < keep);
        self.recent.push((midi, t));
        want.pcs.contains(&(midi % 12))
    }
    pub fn release(&mut self, midi: u8) {
        self.held.retain(|&k| k != midi);
    }
    /// Forget short taps, keep keys still held (common tones stay down).
    pub fn next(&mut self) {
        self.recent.clear();
    }
    pub fn matches(&self, t: f64, want: &Chord) -> bool {
        let has = |pc: u8| self.held.iter().any(|k| k % 12 == pc) || self.recent.iter().any(|r| r.0 % 12 == pc && t - r.1 < self.recency());
        !want.pcs.is_empty() && want.pcs.iter().all(|&pc| has(pc))
    }
}

/// The one-minute test: play the next chord of the set as soon as you can, round and round.
pub struct Minute {
    pub set: Vec<Voicing>,
    pub at: usize,
    pub done_chords: u32,
    pub changes: u32,
    pub clean: u32,
    wrong: bool,
    keys: Matcher,
}

impl Minute {
    pub fn new(set: Vec<Voicing>) -> Minute {
        Minute { set, at: 0, done_chords: 0, changes: 0, clean: 0, wrong: false, keys: Matcher::default() }
    }
    /// A key went down. Returns Some(clean) when it completes the wanted chord.
    pub fn press(&mut self, t: f64, midi: u8) -> Option<bool> {
        let want = &self.set[self.at].chord;
        if !self.keys.press(t, midi, want) {
            self.wrong = true;
        }
        if !self.keys.matches(t, want) {
            return None;
        }
        let clean = !self.wrong;
        // the first chord is the starting position, not a change
        if self.done_chords > 0 {
            self.changes += 1;
            self.clean += clean as u32;
        }
        self.done_chords += 1;
        self.wrong = false;
        self.at = (self.at + 1) % self.set.len();
        self.keys.next();
        Some(clean)
    }
    pub fn release(&mut self, midi: u8) {
        self.keys.release(midi);
    }
}

/// One chord of the in-time run.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Slot {
    pub chord: usize,
    pub start: f64,
    pub beats: u32,
}

/// The starting chord, then `PER_STAGE` changes every 4 beats and `PER_STAGE` every 2.
pub fn schedule(len: usize) -> Vec<Slot> {
    let mut out = vec![Slot { chord: 0, start: 0.0, beats: STAGES[0] }];
    let mut t = STAGES[0] as f64;
    for &beats in &STAGES {
        for _ in 0..PER_STAGE {
            out.push(Slot { chord: out.len() % len.max(1), start: t, beats });
            t += beats as f64;
        }
    }
    out
}

pub struct InTime {
    pub set: Vec<Voicing>,
    pub slots: Vec<Slot>,
    pub hit: Vec<Option<bool>>,
    wrong: Vec<bool>,
    keys: Matcher,
    /// The left hand's bass note is wanted too.
    bass: bool,
    /// The slot of the last key, when a new chord starts from a clean slate.
    at: Option<usize>,
}

impl InTime {
    pub fn new(set: Vec<Voicing>) -> InTime {
        let slots = schedule(set.len());
        let n = slots.len();
        InTime { set, slots, hit: vec![None; n], wrong: vec![false; n], keys: Matcher::default(), bass: false, at: None }
    }
    /// A run of one speed: the starting chord, then `changes` changes of `beats` beats.
    /// `window` is in the same seconds as `press`.
    pub fn steady(set: Vec<Voicing>, beats: u32, changes: usize, bass: bool, window: f64) -> InTime {
        let n = changes + 1;
        let slots: Vec<Slot> = (0..n).map(|i| Slot { chord: i % set.len().max(1), start: (i as u32 * beats) as f64, beats }).collect();
        InTime { set, slots, hit: vec![None; n], wrong: vec![false; n], keys: Matcher::forgiving(window), bass, at: Some(0) }
    }
    pub fn end(&self) -> f64 {
        self.slots.last().map(|s| s.start + s.beats as f64).unwrap_or(0.0)
    }
    /// The slot a key pressed at `beat` belongs to: the next one from a little before it starts.
    pub fn slot_at(&self, beat: f64) -> Option<usize> {
        self.slots.iter().rposition(|s| s.start - EARLY_BEATS <= beat)
    }
    pub fn press(&mut self, t: f64, beat: f64, midi: u8) {
        let Some(i) = self.slot_at(beat) else { return };
        let want = &self.set[self.slots[i].chord].chord;
        if self.at.is_some_and(|at| at != i) {
            self.keys.next();
            self.at = Some(i);
        }
        let ok = self.keys.press(t, midi, want);
        if self.hit[i].is_some() {
            return;
        }
        if !ok {
            self.wrong[i] = true;
        }
        let made = if self.bass { self.keys.matches_bass(t, want) } else { self.keys.matches(t, want) };
        if beat <= self.slots[i].start + LATE_BEATS && made {
            self.hit[i] = Some(!self.wrong[i]);
        }
    }
    pub fn release(&mut self, midi: u8) {
        self.keys.release(midi);
    }
    /// Mark the slots whose window has closed as missed.
    pub fn advance(&mut self, beat: f64) {
        for (i, s) in self.slots.iter().enumerate() {
            if self.hit[i].is_none() && beat > s.start + LATE_BEATS {
                self.hit[i] = Some(false);
            }
        }
    }
    /// (changes on time and clean, changes in all) at one speed; the starting chord is left out.
    pub fn score(&self, beats: u32) -> (u32, u32) {
        let v: Vec<_> = self.slots.iter().zip(&self.hit).skip(1).filter(|(s, _)| s.beats == beats).collect();
        (v.iter().filter(|x| *x.1 == Some(true)).count() as u32, v.len() as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(s: &[&str]) -> Vec<String> {
        s.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn voicings_move_as_little_as_possible() {
        let v = voicings(&set(&["C", "G"]));
        assert_eq!(v[0].midis, vec![60, 64, 67]);
        assert_eq!((v[1].midis.clone(), v[1].inversion, v[1].fingers.clone()), (vec![59, 62, 67], 1, vec![1, 2, 5]));
        let v = voicings(&set(&["C", "Am"]));
        assert_eq!(v[1].midis, vec![60, 64, 69]);
        assert_eq!(common_tones(&v[0].chord, &v[1].chord), ["C", "E"]);
        for (a, b) in PAIRS {
            let v = voicings(&set(&[a, b]));
            assert_eq!(v.len(), 2, "{a}-{b}");
            assert!(v.iter().all(|x| x.midis.windows(2).all(|w| w[1] > w[0] && w[1] - w[0] <= 6) && x.midis[2] - x.midis[0] < 12));
        }
    }

    #[test]
    fn any_inversion_counts_and_wrong_notes_spoil_the_change() {
        let mut m = Minute::new(voicings(&set(&["C", "Am"])));
        assert_eq!(m.press(0.0, 67), None);
        assert_eq!(m.press(0.01, 72), None);
        assert_eq!(m.press(0.02, 76), Some(true), "second inversion, an octave up");
        assert_eq!(m.changes, 0, "the first chord is not a change");
        m.release(67);
        // C and E stay down, only A moves
        assert_eq!(m.press(1.0, 69), Some(true));
        assert_eq!((m.changes, m.clean), (1, 1));
        m.release(69);
        m.release(72);
        m.release(76);
        assert_eq!(m.press(2.0, 61), None);
        m.release(61);
        assert_eq!(m.press(3.0, 60), None);
        assert_eq!(m.press(3.0, 64), None);
        assert_eq!(m.press(3.0, 67), Some(false));
        assert_eq!((m.changes, m.clean), (2, 1));
    }

    #[test]
    fn in_time_run_changes_every_four_then_two_beats() {
        let s = schedule(2);
        assert_eq!(s.len(), 1 + 2 * PER_STAGE);
        assert_eq!((s[1].start, s[1].beats, s[1].chord), (4.0, 4, 1));
        assert_eq!(s[9].beats, 2);
        assert_eq!(s[10].start - s[9].start, 2.0);
        let mut r = InTime::new(voicings(&set(&["C", "G"])));
        for m in [60, 64, 67] {
            r.press(0.0, 0.0, m);
        }
        for m in [60, 64, 67] {
            r.release(m);
        }
        for m in [59, 62, 67] {
            r.press(3.8, 3.8, m);
        }
        assert_eq!((r.hit[0], r.hit[1]), (Some(true), Some(true)));
        r.advance(10.0);
        assert_eq!(r.hit[2], Some(false));
        assert_eq!(r.score(4), (1, 8));
    }

    #[test]
    fn any_inversion_counts_with_the_bass_underneath() {
        let am = parse_chord("Am").unwrap();
        for right in [[57u8, 60, 64], [60, 64, 69], [64, 69, 72]] {
            let mut keys = vec![45u8];
            keys.extend(right);
            assert!(bass_and_chord(&keys, &am), "{keys:?}");
            assert!(!bass_and_chord(&right, &am), "no bass: {right:?}");
        }
        // the wrong note at the bottom, or the bass with half a chord
        assert!(!bass_and_chord(&[48, 57, 60, 64], &am));
        assert!(!bass_and_chord(&[45, 60, 64], &am));
        assert!(!bass_and_chord(&[], &am));
        // on the computer keys both hands fit in one octave
        assert!(bass_and_chord(&[60, 64, 67, 72], &parse_chord("C").unwrap()));
    }

    #[test]
    fn a_steady_run_wants_both_hands_and_forgets_the_last_chord() {
        let mut r = InTime::steady(voicings(&set(&["C", "Am"])), 4, 3, true, 1.5);
        assert_eq!((r.slots.len(), r.slots[3].start, r.slots[3].chord), (4, 12.0, 1));
        for m in [36, 60, 64, 67] {
            r.press(0.0, 0.0, m);
            r.release(m);
        }
        assert_eq!(r.hit[0], Some(true));
        // the right hand alone is not enough, even with C's bass only just let go
        for m in [60, 64, 69] {
            r.press(4.0, 4.0, m);
        }
        assert_eq!(r.hit[1], None);
        r.press(4.5, 4.5, 45);
        assert_eq!(r.hit[1], Some(true));
    }

    #[test]
    fn a_chart_gives_its_changes() {
        let song = crate::singsongs::find("railgaree").unwrap();
        let p = song_pairs(song);
        assert!(p.iter().any(|x| (x.0.as_str(), x.1.as_str()) == ("C", "G")), "{p:?}");
        assert!(p.iter().all(|x| x.0 != x.1));
        assert!(p.windows(2).all(|w| w[0].2 >= w[1].2));
        for s in crate::singsongs::SONGS {
            for (a, b, _) in song_pairs(s) {
                assert_eq!(voicings(&set(&[&a, &b])).len(), 2, "{}: {a}-{b}", s.title);
            }
        }
    }
}
