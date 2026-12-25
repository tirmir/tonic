//! Music theory primitives: spelled notes, intervals, scales, chords, keys.

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub struct SpelledNote {
    /// 0..6 = C D E F G A B
    pub letter: u8,
    /// -2..2
    pub acc: i8,
    pub octave: i8,
}

pub const LETTERS: [char; 7] = ['C', 'D', 'E', 'F', 'G', 'A', 'B'];
const LETTER_SEMI: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];

impl SpelledNote {
    pub const fn new(letter: u8, acc: i8, octave: i8) -> Self {
        Self { letter, acc, octave }
    }

    pub fn midi(&self) -> i32 {
        (self.octave as i32 + 1) * 12 + LETTER_SEMI[self.letter as usize] + self.acc as i32
    }

    /// Diatonic index: C4 = 28.
    pub fn diatonic(&self) -> i32 {
        self.octave as i32 * 7 + self.letter as i32
    }

    pub fn parse(s: &str) -> Option<Self> {
        let mut it = s.trim().chars().peekable();
        let l = it.next()?.to_ascii_uppercase();
        let letter = LETTERS.iter().position(|&c| c == l)? as u8;
        let mut acc = 0i8;
        while let Some(&c) = it.peek() {
            match c {
                '#' | '♯' => acc += 1,
                'b' | '♭' => acc -= 1,
                'x' => acc += 2,
                _ => break,
            }
            it.next();
        }
        let rest: String = it.collect();
        let octave: i8 = rest.parse().ok()?;
        Some(Self { letter, acc, octave })
    }

    /// Pitch-class name such as "C", "F♯", "B♭".
    pub fn pc_name(&self) -> String {
        let mut s = String::new();
        s.push(LETTERS[self.letter as usize]);
        s.push_str(acc_str(self.acc));
        s
    }

    /// Full name such as "F♯4".
    pub fn name(&self) -> String {
        format!("{}{}", self.pc_name(), self.octave)
    }

    pub fn from_midi(m: i32, prefer_flats: bool) -> Self {
        let oct = (m.div_euclid(12) - 1) as i8;
        let pc = m.rem_euclid(12) as usize;
        let (letter, acc) = if prefer_flats {
            [(0, 0), (1, -1), (1, 0), (2, -1), (2, 0), (3, 0), (4, -1), (4, 0), (5, -1), (5, 0), (6, -1), (6, 0)][pc]
        } else {
            [(0, 0), (0, 1), (1, 0), (1, 1), (2, 0), (3, 0), (3, 1), (4, 0), (4, 1), (5, 0), (5, 1), (6, 0)][pc]
        };
        Self { letter, acc, octave: oct }
    }

    /// Spell the note that lies `steps` letters and `semis` semitones above `self`.
    pub fn spell_above(&self, semis: i32, steps: i32) -> Self {
        let target = self.diatonic() + steps;
        let letter = target.rem_euclid(7) as u8;
        let octave = target.div_euclid(7) as i8;
        let natural = (octave as i32 + 1) * 12 + LETTER_SEMI[letter as usize];
        let acc = (self.midi() + semis - natural) as i8;
        Self { letter, acc, octave }
    }
}

/// The spelling a group of notes asks for: flats, sharps, or no say (no accidentals).
pub fn flats_of<'a>(notes: impl IntoIterator<Item = &'a SpelledNote>) -> Option<bool> {
    let (mut flat, mut sharp) = (false, false);
    for n in notes {
        flat |= n.acc < 0;
        sharp |= n.acc > 0;
    }
    (flat != sharp).then_some(flat)
}

/// The same for written text: "B♭" or "Db4" ask for flats, "F♯" or "C#4" for sharps. Text that
/// has both, or neither, has no say.
pub fn flats_in_text(text: &str) -> Option<bool> {
    let c: Vec<char> = text.chars().collect();
    // ASCII accidentals only count in note spellings such as "Bb4"
    let ascii = |sign: char| c.windows(3).any(|w| ('A'..='G').contains(&w[0]) && w[1] == sign && w[2].is_ascii_digit());
    let flat = c.contains(&'♭') || ascii('b');
    let sharp = c.contains(&'♯') || ascii('#');
    (flat != sharp).then_some(flat)
}

pub fn acc_str(acc: i8) -> &'static str {
    match acc {
        -2 => "𝄫",
        -1 => "♭",
        1 => "♯",
        2 => "𝄪",
        _ => "",
    }
}

pub fn is_black(midi: i32) -> bool {
    matches!(midi.rem_euclid(12), 1 | 3 | 6 | 8 | 10)
}

/// Name of a MIDI note, with an octave number.
pub fn midi_name(m: i32, prefer_flats: bool) -> String {
    SpelledNote::from_midi(m, prefer_flats).name()
}

pub fn midi_pc_name(m: i32, prefer_flats: bool) -> String {
    SpelledNote::from_midi(m, prefer_flats).pc_name()
}

/// Parse a space separated list such as "C4 E4 G4" into MIDI numbers.
pub fn parse_midis(s: &str) -> Vec<u8> {
    s.split_whitespace()
        .filter_map(|t| SpelledNote::parse(t).map(|n| n.midi() as u8))
        .collect()
}

// ---------- intervals ----------

pub struct IntervalDef {
    pub name: &'static str,
    pub semis: i32,
    pub steps: i32,
}

pub const INTERVALS: [IntervalDef; 13] = [
    IntervalDef { name: "Unison", semis: 0, steps: 0 },
    IntervalDef { name: "Minor 2nd", semis: 1, steps: 1 },
    IntervalDef { name: "Major 2nd", semis: 2, steps: 1 },
    IntervalDef { name: "Minor 3rd", semis: 3, steps: 2 },
    IntervalDef { name: "Major 3rd", semis: 4, steps: 2 },
    IntervalDef { name: "Perfect 4th", semis: 5, steps: 3 },
    IntervalDef { name: "Tritone", semis: 6, steps: 3 },
    IntervalDef { name: "Perfect 5th", semis: 7, steps: 4 },
    IntervalDef { name: "Minor 6th", semis: 8, steps: 5 },
    IntervalDef { name: "Major 6th", semis: 9, steps: 5 },
    IntervalDef { name: "Minor 7th", semis: 10, steps: 6 },
    IntervalDef { name: "Major 7th", semis: 11, steps: 6 },
    IntervalDef { name: "Octave", semis: 12, steps: 7 },
];

pub fn interval_name(semis: i32) -> String {
    let s = semis.abs();
    if s <= 12 {
        INTERVALS[s as usize].name.to_string()
    } else if s < 24 {
        format!("{} + octave", INTERVALS[(s - 12) as usize].name)
    } else {
        "Two octaves+".to_string()
    }
}

// ---------- scales ----------

pub struct ScaleDef {
    pub name: &'static str,
    /// (semitones above root, letter steps above root)
    pub degrees: &'static [(i32, i32)],
}

pub const SCALES: &[ScaleDef] = &[
    ScaleDef { name: "Major", degrees: &[(0, 0), (2, 1), (4, 2), (5, 3), (7, 4), (9, 5), (11, 6)] },
    ScaleDef { name: "Natural minor", degrees: &[(0, 0), (2, 1), (3, 2), (5, 3), (7, 4), (8, 5), (10, 6)] },
    ScaleDef { name: "Harmonic minor", degrees: &[(0, 0), (2, 1), (3, 2), (5, 3), (7, 4), (8, 5), (11, 6)] },
    ScaleDef { name: "Melodic minor", degrees: &[(0, 0), (2, 1), (3, 2), (5, 3), (7, 4), (9, 5), (11, 6)] },
    ScaleDef { name: "Major pentatonic", degrees: &[(0, 0), (2, 1), (4, 2), (7, 4), (9, 5)] },
    ScaleDef { name: "Minor pentatonic", degrees: &[(0, 0), (3, 2), (5, 3), (7, 4), (10, 6)] },
    ScaleDef { name: "Blues", degrees: &[(0, 0), (3, 2), (5, 3), (6, 4), (7, 4), (10, 6)] },
    ScaleDef { name: "Dorian", degrees: &[(0, 0), (2, 1), (3, 2), (5, 3), (7, 4), (9, 5), (10, 6)] },
    ScaleDef { name: "Mixolydian", degrees: &[(0, 0), (2, 1), (4, 2), (5, 3), (7, 4), (9, 5), (10, 6)] },
    ScaleDef { name: "Lydian", degrees: &[(0, 0), (2, 1), (4, 2), (6, 3), (7, 4), (9, 5), (11, 6)] },
    ScaleDef { name: "Phrygian", degrees: &[(0, 0), (1, 1), (3, 2), (5, 3), (7, 4), (8, 5), (10, 6)] },
];

pub fn scale_index(name: &str) -> usize {
    SCALES.iter().position(|s| s.name == name).unwrap_or(0)
}

/// Spell a scale from a root, one octave up, including the closing octave note.
pub fn spell_scale(root: SpelledNote, def: &ScaleDef) -> Vec<SpelledNote> {
    let mut v: Vec<SpelledNote> = def.degrees.iter().map(|&(s, st)| root.spell_above(s, st)).collect();
    v.push(root.spell_above(12, 7));
    v
}

// ---------- chords ----------

pub struct ChordDef {
    pub name: &'static str,
    pub symbol: &'static str,
    pub tones: &'static [(i32, i32)],
}

pub const CHORDS: &[ChordDef] = &[
    ChordDef { name: "Major", symbol: "", tones: &[(0, 0), (4, 2), (7, 4)] },
    ChordDef { name: "Minor", symbol: "m", tones: &[(0, 0), (3, 2), (7, 4)] },
    ChordDef { name: "Diminished", symbol: "dim", tones: &[(0, 0), (3, 2), (6, 4)] },
    ChordDef { name: "Augmented", symbol: "aug", tones: &[(0, 0), (4, 2), (8, 4)] },
    ChordDef { name: "Suspended 2nd", symbol: "sus2", tones: &[(0, 0), (2, 1), (7, 4)] },
    ChordDef { name: "Suspended 4th", symbol: "sus4", tones: &[(0, 0), (5, 3), (7, 4)] },
    ChordDef { name: "Major 7th", symbol: "maj7", tones: &[(0, 0), (4, 2), (7, 4), (11, 6)] },
    ChordDef { name: "Dominant 7th", symbol: "7", tones: &[(0, 0), (4, 2), (7, 4), (10, 6)] },
    ChordDef { name: "Minor 7th", symbol: "m7", tones: &[(0, 0), (3, 2), (7, 4), (10, 6)] },
    ChordDef { name: "Half-diminished", symbol: "m7♭5", tones: &[(0, 0), (3, 2), (6, 4), (10, 6)] },
    ChordDef { name: "Diminished 7th", symbol: "dim7", tones: &[(0, 0), (3, 2), (6, 4), (9, 6)] },
];

pub fn chord_index(name: &str) -> usize {
    CHORDS.iter().position(|s| s.name == name).unwrap_or(0)
}

pub fn spell_chord(root: SpelledNote, def: &ChordDef) -> Vec<SpelledNote> {
    def.tones.iter().map(|&(s, st)| root.spell_above(s, st)).collect()
}

// ---------- keys ----------

#[derive(Clone, Copy, Debug)]
pub struct KeyInfo {
    /// Major-key tonic (octave 4).
    pub tonic: SpelledNote,
    /// Positive = sharps, negative = flats.
    pub fifths: i8,
}

/// Circle of fifths, clockwise from C.
pub fn circle_keys() -> [KeyInfo; 12] {
    let k = |l, a, f| KeyInfo { tonic: SpelledNote::new(l, a, 4), fifths: f };
    [
        k(0, 0, 0),
        k(4, 0, 1),
        k(1, 0, 2),
        k(5, 0, 3),
        k(2, 0, 4),
        k(6, 0, 5),
        k(3, 1, 6),
        k(1, -1, -5),
        k(5, -1, -4),
        k(2, -1, -3),
        k(6, -1, -2),
        k(3, 0, -1),
    ]
}

pub const SHARP_ORDER: [u8; 7] = [3, 0, 4, 1, 5, 2, 6];
pub const FLAT_ORDER: [u8; 7] = [6, 2, 5, 1, 4, 0, 3];

/// Accidental per letter (C D E F G A B) for a key signature.
pub fn key_sig_map(fifths: i8) -> [i8; 7] {
    let mut m = [0i8; 7];
    if fifths > 0 {
        for i in 0..(fifths as usize).min(7) {
            m[SHARP_ORDER[i] as usize] = 1;
        }
    } else if fifths < 0 {
        for i in 0..((-fifths) as usize).min(7) {
            m[FLAT_ORDER[i] as usize] = -1;
        }
    }
    m
}

pub fn major_key_name(fifths: i8) -> String {
    let names = ["C", "G", "D", "A", "E", "B", "F♯", "C♯"];
    let fl = ["C", "F", "B♭", "E♭", "A♭", "D♭", "G♭", "C♭"];
    if fifths >= 0 {
        names[(fifths as usize).min(7)].to_string()
    } else {
        fl[((-fifths) as usize).min(7)].to_string()
    }
}

pub fn minor_key_name(fifths: i8) -> String {
    let names = ["A", "E", "B", "F♯", "C♯", "G♯", "D♯", "A♯"];
    let fl = ["A", "D", "G", "C", "F", "B♭", "E♭", "A♭"];
    if fifths >= 0 {
        names[(fifths as usize).min(7)].to_string()
    } else {
        fl[((-fifths) as usize).min(7)].to_string()
    }
}

/// Major tonic for a given count of sharps/flats.
pub fn tonic_for_fifths(fifths: i8) -> SpelledNote {
    // moving up a fifth each step: 4 letters up, 7 semitones
    let mut n = SpelledNote::new(0, 0, 4);
    if fifths >= 0 {
        for _ in 0..fifths {
            n = n.spell_above(7, 4);
            n.octave = 4;
        }
    } else {
        for _ in 0..(-fifths) {
            n = n.spell_above(5, 3);
            n.octave = 4;
        }
    }
    // normalise octave so the tonic is between C4 and B4
    while n.midi() >= 72 {
        n.octave -= 1;
    }
    while n.midi() < 60 {
        n.octave += 1;
    }
    n
}

// ---------- detection ----------

const PC_NAMES: [&str; 12] = ["C", "C♯", "D", "E♭", "E", "F", "F♯", "G", "A♭", "A", "B♭", "B"];

pub fn pc_label(pc: i32) -> &'static str {
    PC_NAMES[pc.rem_euclid(12) as usize]
}

/// Identify what a set of held MIDI notes is: single note, interval or chord.
pub fn detect(notes: &[u8]) -> Option<String> {
    let mut n: Vec<i32> = notes.iter().map(|&x| x as i32).collect();
    n.sort();
    n.dedup();
    match n.len() {
        0 => None,
        1 => Some(midi_name(n[0], false)),
        2 => {
            let d = n[1] - n[0];
            Some(interval_name(d).to_uppercase())
        }
        _ => {
            let mut pcs: Vec<i32> = n.iter().map(|x| x.rem_euclid(12)).collect();
            pcs.sort();
            pcs.dedup();
            let bass = n[0].rem_euclid(12);
            let mut best: Option<(bool, String)> = None;
            for &root in &pcs {
                for def in CHORDS {
                    if def.tones.len() != pcs.len() {
                        continue;
                    }
                    let mut pat: Vec<i32> = def.tones.iter().map(|&(s, _)| (root + s).rem_euclid(12)).collect();
                    pat.sort();
                    if pat == pcs {
                        let nm = chord_display_name(root, def);
                        let is_root_pos = root == bass;
                        let full = if is_root_pos { nm } else { format!("{} / {}", nm, pc_label(bass)) };
                        match &best {
                            Some((true, _)) => {}
                            Some((false, _)) if !is_root_pos => {}
                            _ => best = Some((is_root_pos, full)),
                        }
                    }
                }
            }
            match best {
                Some((_, s)) => Some(s),
                None => Some(format!("{} NOTES", pcs.len())),
            }
        }
    }
}

fn chord_display_name(root: i32, def: &ChordDef) -> String {
    let r = pc_label(root);
    match def.symbol {
        "" => format!("{} MAJOR", r),
        "m" => format!("{} MINOR", r),
        "dim" => format!("{} DIM", r),
        "aug" => format!("{} AUG", r),
        s => format!("{}{}", r, s.to_uppercase().replace("♭", "♭")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(v: &[SpelledNote]) -> Vec<String> {
        v.iter().map(|n| n.pc_name()).collect()
    }

    #[test]
    fn parse_notes() {
        assert_eq!(SpelledNote::parse("C4").unwrap().midi(), 60);
        assert_eq!(SpelledNote::parse("F#4").unwrap().midi(), 66);
        assert_eq!(SpelledNote::parse("Bb3").unwrap().midi(), 58);
        assert_eq!(SpelledNote::parse("A0").unwrap().midi(), 21);
        assert_eq!(SpelledNote::parse("C4").unwrap().diatonic(), 28);
    }

    #[test]
    fn black_keys_take_their_spelling_from_the_context() {
        for (root, want) in [("F4", "B♭"), ("Bb4", "E♭")] {
            let scale = spell_scale(SpelledNote::parse(root).unwrap(), &SCALES[0]);
            let flats = flats_of(&scale).unwrap_or(false);
            let pc = SpelledNote::parse(&format!("{}4", if want == "B♭" { "Bb" } else { "Eb" })).unwrap().midi();
            assert_eq!(midi_pc_name(pc, flats), want);
        }
        assert_eq!(flats_in_text("C4+Eb4+Gb4"), Some(true));
        assert_eq!(flats_in_text("Play B♭."), Some(true));
        assert_eq!(flats_in_text("C#4 Db4"), None);
        assert_eq!(flats_in_text("Bar 2 begins"), None);
        assert_eq!(flats_of(&[]), None);
    }

    #[test]
    fn f_major_has_b_flat() {
        let f = SpelledNote::parse("F4").unwrap();
        let s = spell_scale(f, &SCALES[0]);
        assert_eq!(names(&s), vec!["F", "G", "A", "B♭", "C", "D", "E", "F"]);
    }

    #[test]
    fn d_major_chord_has_f_sharp() {
        let d = SpelledNote::parse("D4").unwrap();
        assert_eq!(names(&spell_chord(d, &CHORDS[0])), vec!["D", "F♯", "A"]);
    }

    #[test]
    fn e_flat_minor_triad() {
        let e = SpelledNote::parse("Eb4").unwrap();
        assert_eq!(names(&spell_chord(e, &CHORDS[1])), vec!["E♭", "G♭", "B♭"]);
    }

    #[test]
    fn g_major_and_minor_scales() {
        let g = SpelledNote::parse("G4").unwrap();
        assert_eq!(names(&spell_scale(g, &SCALES[0]))[6], "F♯");
        let a = SpelledNote::parse("A4").unwrap();
        let h = spell_scale(a, &SCALES[2]);
        assert_eq!(names(&h)[6], "G♯");
        let e = SpelledNote::parse("E4").unwrap();
        assert_eq!(names(&spell_scale(e, &SCALES[0])), vec!["E", "F♯", "G♯", "A", "B", "C♯", "D♯", "E"]);
    }

    #[test]
    fn key_signatures() {
        let m = key_sig_map(1);
        assert_eq!(m[3], 1);
        assert_eq!(m.iter().filter(|&&x| x != 0).count(), 1);
        let m = key_sig_map(-2);
        assert_eq!(m[6], -1);
        assert_eq!(m[2], -1);
        assert_eq!(m.iter().filter(|&&x| x != 0).count(), 2);
        let m = key_sig_map(3);
        assert_eq!((m[3], m[0], m[4]), (1, 1, 1));
        assert_eq!(major_key_name(-3), "E♭");
        assert_eq!(minor_key_name(2), "B");
        assert_eq!(tonic_for_fifths(-3).pc_name(), "E♭");
        assert_eq!(tonic_for_fifths(4).pc_name(), "E");
    }

    #[test]
    fn detect_chords() {
        assert_eq!(detect(&[60, 64, 67]).unwrap(), "C MAJOR");
        assert_eq!(detect(&[64, 67, 72]).unwrap(), "C MAJOR / E");
        assert_eq!(detect(&[57, 60, 64]).unwrap(), "A MINOR");
        assert_eq!(detect(&[60, 64]).unwrap(), "MAJOR 3RD");
        assert_eq!(detect(&[67, 71, 74, 77]).unwrap(), "G7");
        assert_eq!(detect(&[60]).unwrap(), "C4");
        assert!(detect(&[]).is_none());
    }

    #[test]
    fn interval_table_consistent() {
        let c = SpelledNote::parse("C4").unwrap();
        for iv in INTERVALS.iter() {
            let n = c.spell_above(iv.semis, iv.steps);
            assert_eq!(n.midi() - c.midi(), iv.semis, "{}", iv.name);
            assert_eq!(n.diatonic() - c.diatonic(), iv.steps, "{}", iv.name);
        }
    }
}
