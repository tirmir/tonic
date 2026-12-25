//! Public-domain melodies used by lessons and the songbook.

use crate::score::{Clef, Score};

pub struct Song {
    pub id: &'static str,
    pub title: &'static str,
    pub composer: &'static str,
    pub blurb: &'static str,
    pub level: &'static str,
    pub bpm: f32,
    pub score: Score,
}

// Checked against the two "Mary had a little lamb" settings at musicaviva.com (England).
pub fn mary() -> Score {
    Score::new(
        Clef::Treble,
        "E4^3q D4^2q C4^1q D4^2q | E4^3q E4^3q E4^3h | D4^2q D4^2q D4^2h | E4^3q G4^5q G4^5h | E4^3q D4^2q C4^1q D4^2q | E4^3q E4^3q E4^3q E4^3q | D4^2q D4^2q E4^3q D4^2q | C4^1w",
    )
}

pub const ODE_RH: &str = "E4^3q E4^3q F4^4q G4^5q | G4^5q F4^4q E4^3q D4^2q | C4^1q C4^1q D4^2q E4^3q | E4^3q. D4^2e D4^2h | E4^3q E4^3q F4^4q G4^5q | G4^5q F4^4q E4^3q D4^2q | C4^1q C4^1q D4^2q E4^3q | D4^2q. C4^1e C4^1h";
pub const ODE_LH: &str = "C3^5w | G3^1w | C3^5w | G3^1w | C3^5w | G3^1w | C3^5w | G3^1h C3^5h";

pub fn ode_rh() -> Score {
    Score::new(Clef::Treble, ODE_RH)
}

pub fn ode_both() -> Score {
    Score::new(Clef::Treble, ODE_RH).staff(Clef::Bass, ODE_LH)
}

pub fn twinkle() -> Score {
    Score::new(
        Clef::Treble,
        "C4^1q C4^1q G4^4q G4^4q | A4^5q A4^5q G4^4h | F4^4q F4^4q E4^3q E4^3q | D4^2q D4^2q C4^1h | G4^5q G4^5q F4^4q F4^4q | E4^3q E4^3q D4^2h | G4^5q G4^5q F4^4q F4^4q | E4^3q E4^3q D4^2h | C4^1q C4^1q G4^4q G4^4q | A4^5q A4^5q G4^4h | F4^4q F4^4q E4^3q E4^3q | D4^2q D4^2q C4^1h",
    )
}

pub fn jingle() -> Score {
    Score::new(
        Clef::Treble,
        "E4^3q E4^3q E4^3h | E4^3q E4^3q E4^3h | E4^3q G4^5q C4^1q. D4^2e | E4^3w | F4^4q F4^4q F4^4q. F4^4e | F4^4q E4^3q E4^3q E4^3e E4^3e | E4^3q D4^2q D4^2q E4^3q | D4^2h G4^5h",
    )
}

// Sources (cross-checked, transposed to C, note values doubled): the march in
// https://abcnotation.com/tunePage?a=trillian.mit.edu%2F%7Ejc%2Fmusic%2Fabc%2Fsession%2FSAFD%2Fmarch%2FWhen_the_Saints_Go_Marching_In-G-16-2%2F0000
// and the pipe setting "SAINTMAR" in the same collection (ornaments dropped). Where one holds
// a note across a barline and the other strikes it again (bars 9 and 13), a rest is written.
pub fn saints() -> Score {
    Score::new(
        Clef::Treble,
        "rq C4^1q E4^3q F4^4q | G4^5w | rq C4^1q E4^3q F4^4q | G4^5w | rq C4^1q E4^3q F4^4q | G4^5h E4^3h | C4^1h E4^3h | D4^2w | rh E4^3q D4^2q | C4^1h. C4^1q | E4^3h G4^5h | G4^5q F4^4h. | rh E4^3q F4^4q | G4^5h E4^3h | C4^1h D4^2h | C4^1w",
    )
}

pub fn au_clair() -> Score {
    Score::new(
        Clef::Treble,
        "C4^1q C4^1q C4^1q D4^2q | E4^3h D4^2h | C4^1q E4^3q D4^2q D4^2q | C4^1w | C4^1q C4^1q C4^1q D4^2q | E4^3h D4^2h | C4^1q E4^3q D4^2q D4^2q | C4^1w | D4^5q D4^5q D4^5q D4^5q | A3^2h A3^2h | D4^5q C4^4q B3^3q A3^2q | G3^1w | C4^1q C4^1q C4^1q D4^2q | E4^3h D4^2h | C4^1q E4^3q D4^2q D4^2q | C4^1w",
    )
}

// Source (first eight bars, ending on E): "Lightly Row" in The Everyday Song Book (1927),
// https://abcnotation.com/tunePage?a=trillian.mit.edu%2F%7Ejc%2Fmusic%2Fbook%2FEverydaySongBook%2F097_Lightly_Row%2F0000
pub fn lightly_row() -> Score {
    Score::new(
        Clef::Treble,
        "G4^5q E4^3q E4^3h | F4^4q D4^2q D4^2h | C4^1q D4^2q E4^3q F4^4q | G4^5q G4^5q G4^5h | G4^5q E4^3q E4^3h | F4^4q D4^2q D4^2h | C4^1q E4^3q G4^5q G4^5q | E4^3w",
    )
}

// Source: https://en.wikipedia.org/wiki/Wiegenlied_(Brahms) (E flat, moved to C)
pub fn brahms() -> Score {
    Score::new(
        Clef::Treble,
        "E4^3e E4^3e | G4^5q. E4^3e E4^3q | G4^5q rq E4^1e G4^2e | C5^5q B4^4q. A4^3e | A4^3q G4^2q D4^1e E4^2e | F4^3q D4^1q D4^1e E4^2e | F4^3q rq D4^1e F4^3e | B4^5e A4^4e G4^2q B4^4q | C5^5h.",
    )
    .time(3, 4)
    .pickup(1.0)
}

pub fn minuet() -> Score {
    Score::new(
        Clef::Treble,
        "D5^5q G4^1e A4^2e B4^3e C5^4e | D5^5q G4^1q G4^1q | E5^4q C5^1e D5^2e E5^3e F#5^4e | G5^5q G4^1q G4^1q | C5^4q D5^5e C5^4e B4^3e A4^2e | B4^3q C5^4e B4^3e A4^2e G4^1e | F#4^2q G4^1e A4^2e B4^3e G4^1e | A4^2h.",
    )
    .time(3, 4)
    .key(1)
}

pub fn greensleeves() -> Score {
    Score::new(
        Clef::Treble,
        "A4q | C5h D5q | E5q. F5e E5q | D5h B4q | G4q. A4e B4q | C5h A4q | A4q. G#4e A4q | B4h G#4q | E4h.",
    )
    .time(3, 4)
    .pickup(1.0)
    .staff(Clef::Bass, "rq | A2^4h. | A2^4h. | G2^5h. | G2^5h. | C3^2h. | A2^4h. | E3^1h. | A2^4h.")
}

// Source: https://en.wikipedia.org/wiki/Amazing_Grace (New Britain, Excell; G major, moved to C)
pub fn amazing_grace() -> Score {
    Score::new(
        Clef::Treble,
        "G4^1q | C5^3h E5^5e C5^3e | E5^5h D5^4q | C5^3h A4^2q | G4^1h G4^1q | C5^2h E5^3e C5^2e | E5^3h D5^2q | G5^5h E5^3q | G5^5q. E5^3e G5^5e E5^3e | C5^2h G4^1q | A4^2q. C5^4e C5^4e A4^2e | G4^1h G4^1q | C5^3h E5^5e C5^3e | E5^5h D5^4q | C5^3h.",
    )
    .time(3, 4)
    .pickup(1.0)
    .staff(Clef::Bass, "rq | C3^5h. | G3^1h. | F3^2h. | C3^5h. | C3^5h. | G3^1h. | C3^5h. | C3^5h. | C3^5h. | F3^2h. | C3^5h. | C3^5h. | G3^1h. | C3^5h.")
}

pub fn all_songs() -> Vec<Song> {
    let mut songs = vec![
        Song { id: "mary", title: "Mary Had a Little Lamb", composer: "Traditional", blurb: "Three notes in a row, then a leap. A gentle first melody.", level: "Beginner", bpm: 92.0, score: mary() },
        Song { id: "twinkle", title: "Twinkle, Twinkle, Little Star", composer: "Traditional", blurb: "Your first fifth, played again and again.", level: "Beginner", bpm: 92.0, score: twinkle() },
        Song { id: "lightly", title: "Lightly Row", composer: "Traditional", blurb: "Steps and skips around middle C.", level: "Beginner", bpm: 92.0, score: lightly_row() },
        Song { id: "ode", title: "Ode to Joy", composer: "Beethoven", blurb: "Right hand melody with a simple left hand.", level: "Beginner", bpm: 96.0, score: ode_both() },
        Song { id: "auclair", title: "Au Clair de la Lune", composer: "Traditional French", blurb: "A quiet tune whose middle part dips below middle C.", level: "Beginner", bpm: 88.0, score: au_clair() },
        Song { id: "jingle", title: "Jingle Bells (chorus)", composer: "James Lord Pierpont", blurb: "Repeated notes and a lively skip.", level: "Beginner", bpm: 108.0, score: jingle() },
        Song { id: "saints", title: "When the Saints Go Marching In", composer: "Traditional", blurb: "Starts with a rest. Count it!", level: "Beginner", bpm: 104.0, score: saints() },
        Song { id: "brahms", title: "Brahms' Lullaby (opening)", composer: "Johannes Brahms", blurb: "A rocking waltz that begins on a pickup.", level: "Elementary", bpm: 84.0, score: brahms() },
        Song { id: "minuet", title: "Minuet in G (right hand alone)", composer: "Christian Petzold", blurb: "A graceful dance in G major with one sharp. Learn it here before adding the left hand.", level: "Intermediate", bpm: 100.0, score: minuet() },
        Song { id: "greensleeves", title: "Greensleeves (opening)", composer: "Traditional English", blurb: "A haunting tune in A minor with a bass line.", level: "Intermediate", bpm: 88.0, score: greensleeves() },
        Song { id: "grace", title: "Amazing Grace", composer: "Traditional hymn", blurb: "A hymn in C with a simple bass line.", level: "Intermediate", bpm: 76.0, score: amazing_grace() },
    ];
    songs.extend(crate::songs_b::songs());
    songs
}

/// Check that every staff fills its bars exactly. Returns a description of the first problem.
pub fn check_score(s: &Score) -> Result<(), String> {
    let totals: Vec<f32> = s.staves.iter().map(|st| st.events.iter().map(|e| e.beats).sum()).collect();
    for t in &totals {
        if (t - totals[0]).abs() > 0.001 {
            return Err(format!("staves differ in length: {totals:?}"));
        }
    }
    if s.time.is_some() {
        let bl = s.bar_len();
        let body = totals[0] - s.pickup;
        let bars = body / bl;
        if (bars - bars.round()).abs() > 0.001 {
            return Err(format!("total {} with pickup {} is not a whole number of {}-beat bars", totals[0], s.pickup, bl));
        }
        let bars_t = s.barlines();
        for st in &s.staves {
            let mut t = 0.0;
            for e in &st.events {
                for &b in &bars_t {
                    if t + 0.001 < b && b < t + e.beats - 0.001 {
                        return Err(format!("event at beat {t} crosses barline at {b}"));
                    }
                }
                t += e.beats;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_songs_have_correct_bars() {
        for s in all_songs() {
            check_score(&s.score).unwrap_or_else(|e| panic!("{}: {}", s.title, e));
        }
    }

    #[test]
    fn saints_is_the_full_sixteen_bars() {
        let m: Vec<u8> = saints().onsets().iter().map(|o| o.midis()[0]).collect();
        // rises to G, falls to F, then the last line
        assert_eq!(m[m.len() - 11..], [64, 67, 67, 65, 64, 65, 67, 64, 60, 62, 60][..]);
    }

    #[test]
    fn minuet_key_and_length() {
        let m = minuet();
        assert_eq!(m.key, 1);
        assert_eq!(m.total_beats(), 24.0);
        assert_eq!(mary().total_beats(), 32.0);
        assert_eq!(saints().total_beats(), 64.0);
        assert_eq!(lightly_row().total_beats(), 32.0);
        assert_eq!(amazing_grace().pickup, 1.0);
        assert_eq!(amazing_grace().total_beats(), 43.0);
    }
}
