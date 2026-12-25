//! The graded half of the songbook: the level table and the songs written for it.
//!
//! All tunes are traditional or by composers dead for more than 70 years. Melodies were
//! compared with the source named above each song; the left-hand parts are our own unless
//! a comment says otherwise. Note values are sometimes doubled to make the page easier to read.

use crate::score::{Clef, Score};
use crate::songs::Song;

/// (level, heading, what the level teaches, song ids in the order to learn them).
pub const LEVELS: [(u8, &str, &str, &[&str]); 6] = [
    (
        1,
        "ONE HAND AT A TIME",
        "Single-hand tunes, and tunes passed from hand to hand that never sound together.",
        &["mary", "hotcross", "jacques", "twinkle", "lightly", "rowboat", "auclair", "jingle", "saints"],
    ),
    (2, "HOLD AND PLAY", "The left hand holds one long note while the right hand sings.", &["alouette", "michael", "ode", "silentnight", "grace", "greensleeves"]),
    (3, "INTERVALS AND CHORDS", "Simple left-hand shapes changed at the right moment, and one right-hand waltz with dotted rhythms and wider leaps.", &["londonbridge", "susanna", "scarborough", "brahms"]),
    (4, "A MOVING LEFT HAND", "The left hand walks in quarter notes and broken chords.", &["auralee", "canon", "joy"]),
    (5, "TWO VOICES", "Lines of their own, wider reaches and hand shifts. The minuet comes first with the right hand alone, then with both.", &["jacquesround", "musette", "minuet", "minuetboth"]),
    (6, "CLASSICAL PIECES", "Short openings from the piano repertoire.", &["prelude", "candeur", "clementi", "minuetgm"]),
];

/// The level a song belongs to.
pub fn level_of(id: &str) -> Option<u8> {
    LEVELS.iter().find(|l| l.3.contains(&id)).map(|l| l.0)
}

/// The song to suggest to this learner; the Songbook and the daily plan share it.
pub fn suggested(progress: &crate::progress::Progress) -> Option<&'static str> {
    next_song(|id| progress.song_hands.get(id).is_some_and(|b| b.both.is_some()))
}

/// The first song, in level order, not yet finished with both hands.
pub fn next_song(done: impl Fn(&str) -> bool) -> Option<&'static str> {
    LEVELS.iter().flat_map(|l| l.3.iter().copied()).find(|id| !done(id))
}

fn two(rh: &str, lh: &str) -> Score {
    Score::new(Clef::Treble, rh).staff(Clef::Bass, lh)
}

// Source (pitches): https://www.skoove.com/blog/hot-cross-buns-piano-tutorial/
fn hot_cross() -> Score {
    two(
        "E4^3q D4^2q C4^1h | rw | C4^1e C4^1e C4^1e C4^1e D4^2e D4^2e D4^2e D4^2e | rw | rw | E4^3q D4^2q C4^1h | rw | E4^3q D4^2q C4^1h",
        "rw | E3^3q D3^4q C3^5h | rw | E3^3q D3^4q C3^5h | E3^3q D3^4q C3^5h | rw | C3^5e C3^5e C3^5e C3^5e D3^4e D3^4e D3^4e D3^4e | rw",
    )
}

// Source: https://en.wikipedia.org/wiki/Fr%C3%A8re_Jacques
fn jacques() -> Score {
    two(
        "C4^1q D4^2q E4^3q C4^1q | rw | E4^3q F4^4q G4^5h | rw | G4^4e A4^5e G4^4e F4^3e E4^2q C4^1q | rw | C4^2q G3^1q C4^2h | rw",
        "rw | C3^5q D3^4q E3^3q C3^5q | rw | E3^3q F3^2q G3^1h | rw | G3^2e A3^1e G3^2e F3^3e E3^4q C3^5q | rw | C3^1q G2^5q C3^1h",
    )
}

// Source: https://en.wikipedia.org/wiki/Row,_Row,_Row_Your_Boat (6/8 written as two bars of 3/4)
fn row_boat() -> Score {
    two(
        "C4^1h. | C4^1h. | rh. | rh. | E4^3h D4^2q | E4^3h F4^4q | rh. | rh. | C5^5q C5^5q C5^5q | G4^2q G4^2q G4^2q | rh. | rh. | G4^5h F4^4q | E4^3h D4^2q | rh. | rh.",
        "rh. | rh. | C3^5h D3^4q | E3^3h. | rh. | rh. | G3^1h. | G3^1h. | rh. | rh. | E3^3q E3^3q E3^3q | C3^5q C3^5q C3^5q | rh. | rh. | C3^5h. | C3^5h.",
    )
    .time(3, 4)
}

// Source: https://en.wikipedia.org/wiki/Alouette_(song) (opening, G major)
fn alouette() -> Score {
    two(
        "G4^3q. A4^4e B4^5q B4^5q | A4^4e G4^3e A4^4e B4^5e G4^3q D4^1q | G4^3q. A4^4e B4^5q B4^5q | A4^4e G4^3e A4^4e B4^5e G4^3h",
        "G2^5w | D3^1h G2^5h | G2^5w | D3^1h G2^5h",
    )
    .key(1)
}

// Source: https://en.wikipedia.org/wiki/Michael,_Row_the_Boat_Ashore
fn michael() -> Score {
    two(
        "C4^1q E4^2q | G4^4q. E4^2e G4^4q A4^5q | G4^4h E4^2q G4^4q | A4^5w | G4^4h E4^2q G4^4q | G4^5q. E4^3e F4^4q E4^3q | D4^2h C4^1q D4^2q | E4^3h D4^2h | C4^1w",
        "rh | C3^5w | C3^5w | F3^2w | C3^5w | C3^5w | G3^1w | C3^5h G3^1h | C3^5w",
    )
    .pickup(2.0)
}

// Source: https://www.mutopiaproject.org/ftp/GruberFX/stille-nacht/ (transposed from G to C)
fn silent_night() -> Score {
    two(
        "G4^4q. A4^5e G4^4q | E4^2h. | G4^4q. A4^5e G4^4q | E4^2h. | D5^4h D5^4q | B4^2h. | C5^4h C5^4q | G4^1h. | A4^3h A4^3q | C5^5q. B4^4e A4^3q | G4^2q. A4^3e G4^2q | E4^1h. | A4^3h A4^3q | C5^5q. B4^4e A4^3q | G4^2q. A4^3e G4^2q | E4^1h. | D5^3h D5^3q | F5^5q. D5^3e B4^1q | C5^2h. | E5^4h. | C5^5q G4^2q E4^1q | G4^5q. F4^4e D4^2q | C4^1h.",
        "C3^5h. | C3^5h. | C3^5h. | C3^5h. | G3^1h. | G3^1h. | C3^5h. | C3^5h. | F3^2h. | F3^2h. | C3^5h. | C3^5h. | F3^2h. | F3^2h. | C3^5h. | C3^5h. | G3^1h. | G3^1h. | C3^5h. | C3^5h. | C3^5h. | G3^1h. | C3^5h.",
    )
    .time(3, 4)
}

// Source: https://en.wikipedia.org/wiki/London_Bridge_Is_Falling_Down (F major, moved to C)
fn london_bridge() -> Score {
    two(
        "G4^4q. A4^5e G4^4q F4^3q | E4^2q F4^3q G4^4h | D4^1q E4^2q F4^3h | E4^2q F4^3q G4^4h | G4^4q. A4^5e G4^4q F4^3q | E4^2q F4^3q G4^4h | D4^2h G4^5h | E4^3q C4^1h.",
        "C3^5+G3^1w | C3^5+G3^1w | B2^5+G3^1w | C3^5+G3^1w | C3^5+G3^1w | C3^5+G3^1w | B2^5+G3^1w | C3^5+G3^1w",
    )
}

// Source: https://de.wikibooks.org/wiki/Liederbuch/_Oh_Susanna (G major, moved to C)
fn susanna() -> Score {
    two(
        "C4^1e D4^2e | E4^3q G4^4q G4^4q. A4^5e | G4^4q E4^2q C4^1q. D4^2e | E4^3q E4^3q D4^2q C4^1q | D4^2h. C4^1e D4^2e | E4^3q G4^4q G4^4q. A4^5e | G4^4q E4^2q C4^1q. D4^2e | E4^3q E4^3q D4^2q D4^2q | C4^1h. rq | F4^2h F4^2h | A4^4q A4^4h A4^4q | G4^3q G4^3q E4^2q C4^1q | D4^2h. C4^1e D4^2e | E4^3q G4^4q G4^4q. A4^5e | G4^4q E4^2q C4^1q. D4^2e | E4^3q E4^3q D4^2q D4^2q | C4^1h. rq",
        "rq | C3^5+G3^1w | C3^5+G3^1w | C3^5+G3^1w | B2^5+G3^1w | C3^5+G3^1w | C3^5+G3^1w | C3^5+G3^1h B2^5+G3^1h | C3^5+G3^1w | C3^5+A3^1w | C3^5+A3^1w | C3^5+G3^1w | B2^5+G3^1w | C3^5+G3^1w | C3^5+G3^1w | C3^5+G3^1h B2^5+G3^1h | C3^5+G3^1w",
    )
    .pickup(1.0)
}

// Source: https://de.wikibooks.org/wiki/Liederbuch/_Scarborough_Fair (6/8 written in 3/4)
fn scarborough() -> Score {
    two(
        "D4^1h D4^1q | A4^5q A4^5q A4^5q | E4^2q. F4^3e E4^2q | D4^1h. | rq A4^3q C5^4q | D5^5h C5^4q | A4^2q B4^3q G4^1q | A4^2h. | A4^2q rq D5^5q | D5^5h D5^5q | C5^4h A4^2q | A4^5q G4^4q F4^3q | E4^2h. | D4^1h A4^5q | G4^4h F4^3q | E4^2q D4^1q C4^2q | D4^1h.",
        "D3^5+A3^1h. | D3^5+A3^1h. | C3^5+G3^1h. | D3^5+A3^1h. | D3^5+A3^1h. | D3^5+A3^1h. | G2^5+D3^1h. | A2^5+E3^1h. | D3^5+A3^1h. | D3^5+A3^1h. | C3^5+G3^1h. | D3^5+A3^1h. | C3^5+G3^1h. | D3^5+A3^1h. | C3^5+G3^1h. | C3^5+G3^1h. | D3^5+A3^1h.",
    )
    .time(3, 4)
}

// Source: https://en.wikipedia.org/wiki/Aura_Lea (G major, moved to C)
fn aura_lee() -> Score {
    let rh = "G4^1q C5^4q B4^3q C5^4q | D5^5q A4^2q D5^5h | C5^4q B4^3q A4^2q B4^3q | C5^4h rh | G4^1q C5^4q B4^3q C5^4q | D5^5q A4^2q D5^5h | C5^4q B4^3q A4^2q B4^3q | C5^4w";
    let lh = "C3^5q E3^3q G3^1q E3^3q | D3^5q F#3^3q A3^1q F#3^3q | G2^5q B2^3q D3^2q B2^3q | C3^5q E3^3q G3^1q E3^3q | C3^5q E3^3q G3^1q E3^3q | D3^5q F#3^3q A3^1q F#3^3q | G2^5q B2^3q D3^2q B2^3q | C3^5q E3^3q G3^1h";
    two(rh, lh)
}

// Source: https://en.wikipedia.org/wiki/Pachelbel%27s_Canon (violin and bass, D major moved to C)
fn canon() -> Score {
    two(
        "E5^5q D5^4q C5^3q B4^2q | A4^3q G4^2q A4^3q B4^4q | C5^5q B4^4q A4^3q G4^1q | F4^3q E4^2q F4^3q D4^1q | C5^5w",
        "C3^5q G3^2q A3^1q E3^3q | F3^2q C3^5q F3^2q G3^1q | C3^5q G3^2q A3^1q E3^3q | F3^2q C3^5q F3^2q G3^1q | C3^5w",
    )
}

// Source: https://en.wikipedia.org/wiki/Joy_to_the_World (Mason 1839, D major moved to C)
fn joy() -> Score {
    two(
        "C5^5h B4^4q. A4^3e | G4^2h. F4^1q | E4^3h D4^2h | C4^1h. G4^2q | A4^3h. A4^3q | B4^4h. B4^4q | C5^5w",
        "C3^5q E3^3q G3^1q E3^3q | E3^3q G3^1q E3^3q D3^4q | C3^5q G3^1q G2^5q B2^3q | C3^5q E3^3q G3^1q E3^3q | F3^2q A3^1q F3^2q C3^4q | G2^5q B2^3q D3^2q G3^1q | C3^5q E3^3q G3^1q C3^5q",
    )
}

// Source: https://en.wikipedia.org/wiki/Fr%C3%A8re_Jacques (the same tune as a round)
fn jacques_round() -> Score {
    two(
        "C4^1q D4^2q E4^3q C4^1q | C4^1q D4^2q E4^3q C4^1q | E4^3q F4^4q G4^5h | E4^3q F4^4q G4^5h | G4^4e A4^5e G4^4e F4^3e E4^2q C4^1q | G4^4e A4^5e G4^4e F4^3e E4^2q C4^1q | C4^2q G3^1q C4^2h | C4^2q G3^1q C4^2h | C4^2q G3^1q C4^2h | C4^2q G3^1q C4^2h",
        "rw | rw | C3^5q D3^4q E3^3q C3^5q | C3^5q D3^4q E3^3q C3^5q | E3^3q F3^2q G3^1h | E3^3q F3^2q G3^1h | G3^2e A3^1e G3^2e F3^3e E3^4q C3^5q | G3^2e A3^1e G3^2e F3^3e E3^4q C3^5q | C3^1q G2^5q C3^1h | C3^1q G2^5q C3^1h",
    )
}

// Source: https://www.mutopiaproject.org/ftp/BachJS/BWVAnh126/anna-magdalena-22/ (bars 1-8,
// both hands, note values doubled)
fn musette() -> Score {
    two(
        "A5^5h G5^4e F#5^3e E5^2e D5^1e | A5^5h G5^4e F#5^3e E5^2e D5^1e | F#4^2e G4^3e A4^4q G4^3q F#4^2q | E4^1q A4^4q F#4^2q D4^1q | A5^5h G5^4e F#5^3e E5^2e D5^1e | A5^5h G5^4e F#5^3e E5^2e D5^1e | F#4^2e G4^3e A4^4q G4^3q F#4^2q | E4^1q A4^4q D4^1h",
        "D2^5q D3^1q D2^5q D3^1q | D2^5q D3^1q D2^5q D3^1q | F#3^3e G3^2e A3^1q G3^2q F#3^3q | E3^4q A3^1q F#3^2q D3^4q | D2^5q D3^1q D2^5q D3^1q | D2^5q D3^1q D2^5q D3^1q | F#3^3e G3^2e A3^1q G3^2q F#3^3q | E3^4q A3^1q D3^5h",
    )
    .key(2)
}

// Source: https://www.mutopiaproject.org/ftp/BachJS/BWVAnh114/anna-magdalena-04/ (bars 1-8;
// the first left-hand chord and the rest of the bass are from the same edition)
fn minuet_both() -> Score {
    crate::songs::minuet().staff(
        Clef::Bass,
        "G3^5+B3^3+D4^1h A3^4q | B3^3h. | C4^2h. | B3^3h. | A3^4h. | G3^5h. | D4^1q B3^3q G3^5q | D4^1q D3^5e C4^2e B3^3e A3^4e",
    )
}

// Source: https://en.wikipedia.org/wiki/Prelude_and_Fugue_in_C_major,_BWV_846 (bars 1-4,
// simplified: eighth notes for sixteenths, the two left-hand voices struck together)
fn prelude() -> Score {
    two(
        "rq G4^1e C5^2e E5^4e G4^1e C5^2e E5^4e | rq A4^1e D5^2e F5^4e A4^1e D5^2e F5^4e | rq G4^1e D5^3e F5^5e G4^1e D5^3e F5^5e | rq G4^1e C5^2e E5^4e G4^1e C5^2e E5^4e",
        "C4^3+E4^1w | C4^2+D4^1w | B3^3+D4^1w | C4^3+E4^1w",
    )
}

// Source: https://www.mutopiaproject.org/ftp/BurgmullerJFF/O100/25EF-01/ (bars 1-8)
fn candeur() -> Score {
    two(
        "G5^5e E5^3e D5^2e C5^1e G5^5e E5^3e D5^2e C5^1e | C6^5e A5^3e G5^2e F5^1e C6^5e A5^3e G5^2e F5^1e | G5^5e E5^3e D5^2e C5^1e B4^2e C5^1e E5^3e F5^4e | G5^5e E5^3e D5^2e C5^1e B4^2e C5^1e D5^2e E5^3e | G5^5e F5^4e E5^3e D5^2e G5^5e F5^4e E5^3e D5^2e | F5^4e E5^3e D5^2e C5^1e F5^4e E5^3e D5^2e C5^1e | B4^3e A4^2e C5^4e B4^3e D5^5e C5^4e B4^3e A4^2e | G4^1e B4^2e C5^3e D5^4e G5^5q rq",
        "C3^5+E3^3+G3^1w | C3^5+F3^2+A3^1w | C3^5+E3^3+G3^1w | C3^5+E3^3+G3^1w | B2^5+F3^2+G3^1w | C3^5+E3^3+G3^1w | D3^5+F#3^3+C4^1w | G3^5+B3^3h. rq",
    )
}

// Source: https://www.mutopiaproject.org/ftp/ClementiM/O36/sonatina-1/ (bars 1-4, both hands)
fn clementi() -> Score {
    two(
        "C5^3q E5^4e C5^3e G4^1q G4^1q | C5^2q E5^3e C5^2e G4^1q G5^5q | F5^4e E5^3e D5^2e C5^1e B4^2e C5^1e B4^2e C5^1e | D5^4e C5^3e B4^2e A4^1e G4^2q rq",
        "C3^5q rq rh | C3^5q rq rh | C3^5q rq C3^5q rq | G2^5q rq G3^1e F3^2e E3^3e D3^4e",
    )
}

// Source: https://www.mutopiaproject.org/ftp/BachJS/BWVAnh115/anna-magdalena-05/ (bars 1-8,
// both hands)
fn minuet_g_minor() -> Score {
    two(
        "Bb5^4q A5^3q G5^2q | A5^5q D5^1q D5^1q | G5^5q G4^1e A4^2e Bb4^3e C5^4e | D5^5h. | Eb5^4q F5^5e Eb5^4e D5^3e C5^2e | D5^4q Eb5^5e D5^4e C5^3e Bb4^2e | C5^3q D5^4e C5^3e Bb4^2e C5^3e | A4^1h.",
        "G3^1h. | F3^2h. | Eb3^3h. | D3^4q D4^1e C4^2e Bb3^3e A3^4e | G3^5+Bb3^3h A3^4q | Bb3^3h G3^5q | A3^2q F#3^4q G3^3q | D3^5q D4^1e C4^2e Bb3^3e A3^4e",
    )
    .time(3, 4)
    .key(-2)
}

pub fn songs() -> Vec<Song> {
    let s = |id, title, composer, blurb, bpm, score| {
        let level = match level_of(id) {
            Some(1 | 2) => "Beginner",
            Some(3 | 4) => "Elementary",
            _ => "Intermediate",
        };
        Song { id, title, composer, blurb, level, bpm, score }
    };
    vec![
        s("hotcross", "Hot Cross Buns", "Traditional", "Three notes, passed between the hands. Keep the waiting hand ready.", 84.0, hot_cross()),
        s("jacques", "Frère Jacques", "Traditional French", "Each hand echoes the other, one bar at a time.", 92.0, jacques()),
        s("rowboat", "Row, Row, Row Your Boat", "Traditional", "Hand over the tune smoothly while you count in three.", 120.0, row_boat()),
        s("alouette", "Alouette (opening)", "Traditional French", "Hold a long bass note under a lively tune in G.", 92.0, alouette()),
        s("michael", "Michael, Row the Boat Ashore", "Traditional spiritual", "Start with a pickup and keep the bass held for the whole bar.", 92.0, michael()),
        s("silentnight", "Silent Night", "Franz Xaver Gruber", "A slow waltz: one bass note to each bar, sung gently.", 84.0, silent_night()),
        s("londonbridge", "London Bridge", "Traditional", "Two left-hand intervals: feel which finger moves.", 96.0, london_bridge()),
        s("susanna", "Oh! Susanna", "Stephen Foster", "Three left-hand shapes under a bouncy tune.", 100.0, susanna()),
        s("scarborough", "Scarborough Fair", "Traditional English", "Open fifths in the left hand under an old Dorian melody.", 96.0, scarborough()),
        s("auralee", "Aura Lee", "George R. Poulton", "Broken chords in even quarter notes, with one F sharp.", 80.0, aura_lee()),
        s("canon", "Canon in C (theme)", "Johann Pachelbel", "A walking bass against a stepping melody.", 72.0, canon()),
        s("joy", "Joy to the World (opening)", "Lowell Mason", "Scales in the right hand over a walking left hand.", 84.0, joy()),
        s("jacquesround", "Frère Jacques as a Round", "Traditional French", "The left hand follows two bars behind. Listen to both voices.", 80.0, jacques_round()),
        s("musette", "Musette in D (opening)", "From the Anna Magdalena Bach notebook", "Leaping octaves in the bass and a quick shift of the right hand.", 76.0, musette()),
        s("minuetboth", "Minuet in G (both hands)", "Christian Petzold", "Add the bass line to the minuet and let each hand breathe.", 92.0, minuet_both()),
        s("prelude", "Prelude in C (opening)", "J. S. Bach", "Even broken chords. Change shape without a bump.", 66.0, prelude()),
        s("candeur", "La Candeur (opening)", "Friedrich Burgmüller", "Flowing right-hand eighths over quiet held chords.", 88.0, candeur()),
        s("clementi", "Sonatina in C, Op. 36 No. 1 (opening)", "Muzio Clementi", "Crisp classical playing: short bass notes and a running scale.", 96.0, clementi()),
        s("minuetgm", "Minuet in G minor", "Christian Petzold", "Two independent lines in a minor key.", 88.0, minuet_g_minor()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::songs::{all_songs, check_score};

    const OLD: [&str; 11] = ["mary", "twinkle", "lightly", "ode", "auclair", "jingle", "saints", "brahms", "minuet", "greensleeves", "grace"];

    #[test]
    fn ids_are_unique_and_old_ones_survive() {
        let ids: Vec<&str> = all_songs().iter().map(|s| s.id).collect();
        let set: std::collections::BTreeSet<&str> = ids.iter().copied().collect();
        assert_eq!(set.len(), ids.len());
        assert!(OLD.iter().all(|id| set.contains(id)));
    }

    #[test]
    fn every_song_is_in_exactly_one_level() {
        let placed: Vec<&str> = LEVELS.iter().flat_map(|l| l.3.iter().copied()).collect();
        let set: std::collections::BTreeSet<&str> = placed.iter().copied().collect();
        assert_eq!(set.len(), placed.len(), "a song is in two levels");
        assert_eq!(set, all_songs().iter().map(|s| s.id).collect());
    }

    #[test]
    fn bars_range_and_stretch() {
        for s in all_songs() {
            check_score(&s.score).unwrap_or_else(|e| panic!("{}: {}", s.id, e));
            // chords: a sixth at most through level 3, an octave at most after that
            let limit = if level_of(s.id).unwrap() <= 3 { 9 } else { 12 };
            for st in &s.score.staves {
                for e in &st.events {
                    let m: Vec<i32> = e.notes.iter().map(|n| n.midi() as i32).collect();
                    assert!(m.iter().all(|m| (36..=96).contains(m)), "{}: {m:?}", s.id);
                    if let (Some(lo), Some(hi)) = (m.iter().min(), m.iter().max()) {
                        assert!(hi - lo <= limit, "{}: stretch {m:?}", s.id);
                    }
                }
            }
        }
    }

    #[test]
    fn hands_match_the_level() {
        for s in songs() {
            let level = level_of(s.id).unwrap();
            assert!(s.score.two_handed(), "{}", s.id);
            // do the two hands ever sound at once, struck or held?
                let spans: Vec<Vec<(f32, f32)>> = s
                    .score
                    .staves
                    .iter()
                    .map(|st| {
                        let mut t = 0.0;
                        let mut v = vec![];
                        for e in &st.events {
                            if !e.is_rest() {
                                v.push((t, t + e.beats));
                            }
                            t += e.beats;
                        }
                        v
                    })
                    .collect();
            let together = spans[0].iter().any(|a| spans[1].iter().any(|b| a.0 + 0.001 < b.1 && b.0 + 0.001 < a.1));
            assert_eq!(together, level > 1, "{}", s.id);
        }
    }

    #[test]
    fn well_known_tunes_open_correctly() {
        let all = all_songs();
        for (id, want) in [
            ("mary", &[64, 62, 60, 62][..]),
            ("hotcross", &[64, 62, 60]),
            ("jacques", &[60, 62, 64, 60]),
            ("rowboat", &[60, 60, 60, 62, 64]),
            ("london bridge", &[67, 69, 67, 65, 64, 65, 67]),
            ("susanna", &[60, 62, 64, 67, 67, 69, 67]),
            ("silentnight", &[67, 69, 67, 64]),
            ("joy", &[72, 71, 69, 67, 65, 64, 62, 60]),
            ("brahms", &[64, 64, 67, 64, 64, 67, 64, 67, 72]),
            ("grace", &[67, 72, 76, 72, 76, 74, 72, 69, 67]),
            ("canon", &[76, 74, 72, 71, 69, 67, 69, 71]),
            ("minuetgm", &[82, 81, 79, 81, 74, 74]),
            ("clementi", &[72, 76, 72, 67, 67]),
        ] {
            let id = id.replace(' ', "");
            let s = all.iter().find(|s| s.id == id).unwrap();
            let got: Vec<i32> = if level_of(s.id) == Some(1) && s.score.two_handed() {
                // the tune is shared between the hands, an octave apart: compare note names
                s.score.onsets().iter().map(|o| 60 + o.notes[0].0 as i32 % 12).take(want.len()).collect()
            } else {
                s.score.staves[0].events.iter().filter_map(|e| e.notes.first().map(|n| n.midi() as i32)).take(want.len()).collect()
            };
            assert_eq!(got, want, "{id}");
        }
    }

    #[test]
    fn suggests_the_first_unfinished_song() {
        assert_eq!(next_song(|_| false), Some("mary"));
        assert_eq!(next_song(|id| id == "mary"), Some("hotcross"));
        assert_eq!(next_song(|_| true), None);
    }

    #[test]
    fn hard_one_hand_pieces_are_not_suggested_early() {
        assert_eq!(level_of("brahms"), Some(3));
        assert_eq!(level_of("minuet"), Some(5));
        let five = LEVELS[4].3;
        let at = five.iter().position(|&i| i == "minuet").unwrap();
        assert_eq!(five[at + 1], "minuetboth");
    }
}
