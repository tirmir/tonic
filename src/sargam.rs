//! Indian sargam syllables (Sa Re Ga Ma Pa Dha Ni) for a note, relative to the song's Sa.
//!
//! Komal ("soft", flattened) Re, Ga, Dha and Ni are written with a flat sign, tivra ("sharp")
//! Ma with a sharp sign. Octave marks: a trailing apostrophe is the higher octave, a trailing
//! comma the lower one.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Shuddha,
    Komal,
    Tivra,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Svara {
    pub name: &'static str,
    pub kind: Kind,
    /// Octave relative to the octave that starts on Sa: 0 = same, 1 = higher, -1 = lower.
    pub octave: i32,
}

const TABLE: [(&str, Kind); 12] = [
    ("Sa", Kind::Shuddha),
    ("Re", Kind::Komal),
    ("Re", Kind::Shuddha),
    ("Ga", Kind::Komal),
    ("Ga", Kind::Shuddha),
    ("Ma", Kind::Shuddha),
    ("Ma", Kind::Tivra),
    ("Pa", Kind::Shuddha),
    ("Dha", Kind::Komal),
    ("Dha", Kind::Shuddha),
    ("Ni", Kind::Komal),
    ("Ni", Kind::Shuddha),
];

/// The svara of MIDI note `midi` when Sa is `sa_midi` (any octave).
pub fn svara(midi: i32, sa_midi: i32) -> Svara {
    let d = midi - sa_midi;
    let (name, kind) = TABLE[d.rem_euclid(12) as usize];
    Svara { name, kind, octave: d.div_euclid(12) }
}

/// Display text such as "Ga", "Ni♭", "Ma♯", "Sa'" or "Pa,".
pub fn label(s: Svara) -> String {
    let mut t = s.name.to_string();
    match s.kind {
        Kind::Komal => t.push('♭'),
        Kind::Tivra => t.push('♯'),
        Kind::Shuddha => {}
    }
    for _ in 0..s.octave.max(0) {
        t.push('\'');
    }
    for _ in 0..(-s.octave).max(0) {
        t.push(',');
    }
    t
}

pub fn label_for(midi: i32, sa_midi: i32) -> String {
    label(svara(midi, sa_midi))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::music::SpelledNote;

    fn m(s: &str) -> i32 {
        SpelledNote::parse(s).unwrap().midi()
    }

    #[test]
    fn d_major_scale() {
        let sa = m("D4");
        let got: Vec<String> = ["D4", "E4", "F#4", "G4", "A4", "B4", "C#5", "D5"].iter().map(|n| label_for(m(n), sa)).collect();
        assert_eq!(got, vec!["Sa", "Re", "Ga", "Ma", "Pa", "Dha", "Ni", "Sa'"]);
    }

    #[test]
    fn c_major_chromatic_marks() {
        let sa = m("C4");
        let tivra = svara(m("F#4"), sa);
        assert_eq!((tivra.name, tivra.kind), ("Ma", Kind::Tivra));
        let komal = svara(m("Bb4"), sa);
        assert_eq!((komal.name, komal.kind), ("Ni", Kind::Komal));
        assert_eq!(label_for(m("Bb4"), sa), "Ni♭");
        assert_eq!(label_for(m("F#4"), sa), "Ma♯");
        assert_eq!(label_for(m("Eb4"), sa), "Ga♭");
        assert_eq!(label_for(m("Ab4"), sa), "Dha♭");
        assert_eq!(label_for(m("Db4"), sa), "Re♭");
    }

    #[test]
    fn octave_marks() {
        let sa = m("C4");
        assert_eq!(label_for(m("B3"), sa), "Ni,");
        assert_eq!(label_for(m("G3"), sa), "Pa,");
        assert_eq!(label_for(m("C5"), sa), "Sa'");
        assert_eq!(label_for(m("Bb3"), sa), "Ni♭,");
        assert_eq!(label_for(m("C3"), sa), "Sa,");
    }

    #[test]
    fn works_in_g() {
        let sa = m("G4");
        assert_eq!(label_for(m("B4"), sa), "Ga");
        assert_eq!(label_for(m("C5"), sa), "Ma");
        assert_eq!(label_for(m("F#5"), sa), "Ni");
        assert_eq!(label_for(m("F5"), sa), "Ni♭");
    }
}
