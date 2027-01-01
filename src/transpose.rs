//! TRANSPOSE: move a sing-along song by -6..+6 semitones, with the spelling of the new key, and
//! help choose a key that suits a voice. Pure logic.

use crate::music::SpelledNote;
use crate::singsongs::{parse_chord, SingSong};

pub const RANGE: i8 = 6;

/// Keys a beginner meets, by pitch class: the spelling with the fewer sharps or flats.
const MAJOR: [&str; 12] = ["C", "Db", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];
const MINOR: [&str; 12] = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "G#", "A", "Bb", "B"];
const MAJOR_FIFTHS: [i8; 12] = [0, -5, 2, -3, 4, -1, 6, 1, -4, 3, -2, 5];

fn tonic(name: &str) -> SpelledNote {
    SpelledNote::parse(&format!("{name}4")).expect("bad key name")
}

fn pc(n: SpelledNote) -> usize {
    n.midi().rem_euclid(12) as usize
}

/// The tonic the chart is written in, and whether it is minor.
fn taught(song: &SingSong) -> (SpelledNote, bool) {
    match song.key.strip_suffix('m') {
        Some(k) => (tonic(k), true),
        None => (tonic(song.key), false),
    }
}

fn moved(song: &SingSong, shift: i8) -> (SpelledNote, bool) {
    let (t, minor) = taught(song);
    if shift == 0 {
        return (t, minor);
    }
    let to = (pc(t) as i32 + shift as i32).rem_euclid(12) as usize;
    (tonic(if minor { MINOR[to] } else { MAJOR[to] }), minor)
}

/// Key signature of the song's key after the shift (sharps positive).
pub fn fifths(song: &SingSong, shift: i8) -> i8 {
    let (t, minor) = moved(song, shift);
    // a minor key shares its signature with the major three semitones up
    let major = (pc(t) + if minor { 3 } else { 0 }) % 12;
    let f = MAJOR_FIFTHS[major];
    // E flat minor is written with six flats
    if minor && major == 6 && t.acc < 0 {
        -6
    } else {
        f
    }
}

pub fn prefers_flats(song: &SingSong, shift: i8) -> bool {
    fifths(song, shift) < 0
}

/// "C", "D♭", "F♯m".
pub fn key_name(song: &SingSong, shift: i8) -> String {
    let (t, minor) = moved(song, shift);
    format!("{}{}", t.pc_name(), if minor { "m" } else { "" })
}

/// Move a note from the taught key into the shifted one, keeping its place in the key.
pub fn note(n: SpelledNote, song: &SingSong, shift: i8) -> SpelledNote {
    if shift == 0 {
        return n;
    }
    let (from, _) = taught(song);
    let (to, _) = moved(song, shift);
    let mut steps = (to.letter as i32 - from.letter as i32).rem_euclid(7);
    if shift < 0 && steps != 0 {
        steps -= 7;
    }
    let out = n.spell_above(shift as i32, steps);
    if out.acc.abs() > 1 {
        SpelledNote::from_midi(out.midi(), prefers_flats(song, shift))
    } else {
        out
    }
}

/// A chord symbol such as "F#m" moved by `shift`. Unchanged at 0.
pub fn symbol(sym: &str, song: &SingSong, shift: i8) -> String {
    if shift == 0 || parse_chord(sym).is_none() {
        return sym.to_string();
    }
    let at = if matches!(sym.chars().nth(1), Some('#') | Some('b')) { 2 } else { 1 };
    let (root, quality) = sym.split_at(at);
    let mut r = note(tonic(root), song, shift);
    // a beginner is better served by F than by E sharp
    let white_twin = matches!((r.letter, r.acc), (2, 1) | (6, 1) | (0, -1) | (3, -1));
    if white_twin {
        r = SpelledNote::from_midi(r.midi(), prefers_flats(song, shift));
    }
    format!("{}{}", r.pc_name().replace('♭', "b").replace('♯', "#"), quality)
}

// ------------------------------------------------------------------ choosing a key

/// (lowest, highest) melody note of a tune as written.
pub fn melody_range(song: &SingSong) -> Option<(u8, u8)> {
    let m = song.melody_score()?;
    let notes: Vec<i32> = m.staves[0].events.iter().flat_map(|e| e.notes.iter().map(|n| n.midi())).collect();
    Some((*notes.iter().min()? as u8, *notes.iter().max()? as u8))
}

/// The shift that best seats a tune spanning `tune` inside the voice `voice`, singing in
/// whichever octave suits. The flag says whether all of it fits.
pub fn fit(tune: (u8, u8), voice: (u8, u8)) -> (i8, bool) {
    let mut best = (i32::MAX, i32::MIN, 0i8);
    for shift in -RANGE..=RANGE {
        for octave in -3i32..=3 {
            let lo = tune.0 as i32 + shift as i32 + 12 * octave;
            let hi = tune.1 as i32 + shift as i32 + 12 * octave;
            let out = (voice.0 as i32 - lo).max(0) + (hi - voice.1 as i32).max(0);
            // room to spare at the tighter end
            let spare = (lo - voice.0 as i32).min(voice.1 as i32 - hi);
            let better = out < best.0 || out == best.0 && (spare > best.1 || spare == best.1 && shift.abs() < best.2.abs());
            if better {
                best = (out, spare, shift);
            }
        }
    }
    (best.2, best.0 == 0)
}

/// How awkward a chord is for a beginner's right hand: 0 all white keys, up to 3.
fn awkward(sym: &str) -> u32 {
    let Some(c) = parse_chord(sym) else { return 3 };
    let black = c.midis.iter().filter(|&&m| crate::music::is_black(m as i32)).count();
    match (black, crate::music::is_black(c.midis[0] as i32)) {
        (0, _) => 0,
        (_, false) if black == 1 => 1,
        (_, false) => 2,
        _ => 3,
    }
}

/// Total awkwardness of the song's distinct chords in a key.
pub fn cost(song: &SingSong, shift: i8) -> u32 {
    let mut seen: Vec<String> = Vec::new();
    for s in song.slots_in(shift) {
        if !seen.contains(&s.chord.name) {
            seen.push(s.chord.name);
        }
    }
    seen.iter().map(|n| awkward(&n.replace('♭', "b").replace('♯', "#"))).sum()
}

/// How many of the song's different chords need a black key, and how many there are.
pub fn black_chords(song: &SingSong, shift: i8) -> (usize, usize) {
    let mut seen: Vec<String> = Vec::new();
    for s in song.slots_in(shift) {
        if !seen.contains(&s.chord.name) {
            seen.push(s.chord.name);
        }
    }
    let black = seen.iter().filter(|n| parse_chord(&n.replace('♭', "b").replace('♯', "#")).is_some_and(|c| c.midis.iter().any(|&m| crate::music::is_black(m as i32)))).count();
    (black, seen.len())
}

/// A key one semitone from `near` with fewer black-key chords, if there is one.
pub fn easier_neighbour(song: &SingSong, near: i8) -> Option<i8> {
    let limit = black_chords(song, near).0;
    [near - 1, near + 1]
        .into_iter()
        .filter(|s| s.abs() <= RANGE && black_chords(song, *s).0 < limit)
        .min_by_key(|&s| (black_chords(song, s).0, cost(song, s)))
}

/// Keys within two semitones of `near` that are no harder than it, easiest first (up to 3).
pub fn easiest(song: &SingSong, near: i8) -> Vec<i8> {
    let limit = cost(song, near);
    let mut v: Vec<i8> = (near - 2..=near + 2).filter(|s| s.abs() <= RANGE && *s != near && cost(song, *s) < limit).collect();
    v.sort_by_key(|&s| (cost(song, s), (s - near).abs()));
    v.truncate(3);
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::singsongs::{find, SONGS};

    fn names(id: &str, shift: i8) -> Vec<String> {
        let mut v: Vec<String> = Vec::new();
        for s in find(id).unwrap().slots_in(shift) {
            if !v.contains(&s.chord.name) {
                v.push(s.chord.name);
            }
        }
        v
    }

    #[test]
    fn flat_keys_are_spelled_with_flats() {
        assert_eq!(key_name(find("tumitna").unwrap(), 1), "D♭");
        assert_eq!(names("tumitna", 1), ["D♭", "B♭m", "G♭", "A♭"]);
        assert_eq!(names("tumitna", -2), ["B♭", "Gm", "E♭", "F"]);
        assert_eq!(names("tumitna", 2), ["D", "Bm", "G", "A"]);
        assert_eq!(names("resham", -2), ["F", "Gm", "C"]);
        // six semitones either way give the same chords, and no E sharp or C flat
        assert_eq!(names("tumitna", 6), names("tumitna", -6));
        for s in SONGS {
            for shift in -RANGE..=RANGE {
                for n in names(s.id, shift) {
                    assert!(!["E♯", "B♯", "C♭", "F♭"].iter().any(|x| n.starts_with(x)) && !n.contains('𝄪') && !n.contains('𝄫'), "{} {shift}: {n}", s.id);
                    assert!(!(n.contains('♭') && n.contains('♯')), "{n}");
                }
            }
        }
    }

    #[test]
    fn every_key_moves_every_chord_by_the_same_amount() {
        for s in SONGS {
            let base = s.slots();
            for shift in -RANGE..=RANGE {
                let moved = s.slots_in(shift);
                assert_eq!(moved.len(), base.len(), "{} {shift}", s.id);
                for (a, b) in base.iter().zip(&moved) {
                    assert_eq!((a.chord.root as i32 + shift as i32).rem_euclid(12), b.chord.root as i32, "{} {shift}", s.id);
                    assert_eq!(a.chord.pcs.len(), b.chord.pcs.len());
                }
            }
        }
    }

    #[test]
    fn melody_and_sa_move_together() {
        for s in SONGS.iter().filter(|s| s.melody.is_some()) {
            let base = s.melody_score().unwrap();
            let sa0 = s.sa_note_in(0).unwrap().midi();
            for shift in -RANGE..=RANGE {
                let m = s.melody_score_in(shift).unwrap();
                let sa = s.sa_note_in(shift).unwrap().midi();
                assert_eq!(sa, sa0 + shift as i32);
                for (a, b) in base.staves[0].events.iter().zip(&m.staves[0].events) {
                    for (x, y) in a.notes.iter().zip(&b.notes) {
                        assert_eq!(x.midi() + shift as i32, y.midi(), "{} {shift}", s.id);
                        assert_eq!(crate::sargam::label_for(x.midi(), sa0), crate::sargam::label_for(y.midi(), sa));
                    }
                }
                crate::songs::check_score(&s.full_score_in(shift)).unwrap();
            }
        }
        // in D flat the tune is written with flats under a five-flat signature
        let m = find("jana").unwrap().melody_score_in(1).unwrap();
        assert_eq!(m.key, -5);
        assert_eq!(m.staves[0].events[0].notes[0].name(), "D♭4");
    }

    #[test]
    fn fitting_a_voice() {
        // a tune from C to A, a low voice from A to E: up or down until it sits inside
        let (shift, fits) = fit((60, 69), (45, 60));
        assert!(fits);
        let lo = 60 + shift as i32;
        assert!((-3..=3).any(|o| lo + 12 * o >= 45 && lo + 9 + 12 * o <= 60), "{shift}");
        // wider than the voice: still the closest, and says so
        assert!(!fit((60, 79), (60, 65)).1);
        // already centred: stay put
        assert_eq!(fit((60, 64), (58, 66)), (0, true));
    }

    #[test]
    fn easier_keys_are_offered_near_a_hard_one() {
        let s = find("tumitna").unwrap();
        assert_eq!(cost(s, 0), 0);
        let v = easiest(s, 1);
        assert_eq!(v.first(), Some(&0), "{v:?}");
        assert!(easiest(s, 0).is_empty());
    }
}
