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

pub fn mary() -> Score {
    Score::new(
        Clef::Treble,
        "E4q D4q C4q D4q | E4q E4q E4h | D4q D4q D4h | E4q G4q G4h | E4q D4q C4q D4q | E4q E4q E4q E4q | D4q D4q E4q D4q | C4w",
    )
}

pub const ODE_RH: &str = "E4q E4q F4q G4q | G4q F4q E4q D4q | C4q C4q D4q E4q | E4q. D4e D4h | E4q E4q F4q G4q | G4q F4q E4q D4q | C4q C4q D4q E4q | D4q. C4e C4h";
pub const ODE_LH: &str = "C3w | G3w | C3w | G3w | C3w | G3w | C3w | G3h C3h";

pub fn ode_rh() -> Score {
    Score::new(Clef::Treble, ODE_RH)
}

pub fn ode_both() -> Score {
    Score::new(Clef::Treble, ODE_RH).staff(Clef::Bass, ODE_LH)
}

pub fn twinkle() -> Score {
    Score::new(
        Clef::Treble,
        "C4q C4q G4q G4q | A4q A4q G4h | F4q F4q E4q E4q | D4q D4q C4h | G4q G4q F4q F4q | E4q E4q D4h | G4q G4q F4q F4q | E4q E4q D4h | C4q C4q G4q G4q | A4q A4q G4h | F4q F4q E4q E4q | D4q D4q C4h",
    )
}

pub fn jingle() -> Score {
    Score::new(
        Clef::Treble,
        "E4q E4q E4h | E4q E4q E4h | E4q G4q C4q. D4e | E4w | F4q F4q F4q. F4e | F4q E4q E4q E4e E4e | E4q D4q D4q E4q | D4h G4h",
    )
}

pub fn saints() -> Score {
    Score::new(
        Clef::Treble,
        "rq C4q E4q F4q | G4h. rq | rq C4q E4q F4q | G4h. rq | rq C4q E4q F4q | G4q E4q C4q E4q | D4h. rq | rq E4q E4q D4q | C4w",
    )
}

pub fn au_clair() -> Score {
    Score::new(
        Clef::Treble,
        "C4q C4q C4q D4q | E4h D4h | C4q E4q D4q D4q | C4w | C4q C4q C4q D4q | E4h D4h | C4q E4q D4q D4q | C4w | D4q D4q D4q D4q | A4h A4h | D4q C4q B4q A4q | G4w | C4q C4q C4q D4q | E4h D4h | C4q E4q D4q D4q | C4w",
    )
}

pub fn lightly_row() -> Score {
    Score::new(
        Clef::Treble,
        "G4q E4q E4h | F4q D4q D4h | C4q D4q E4q F4q | G4q G4q G4h | G4q E4q E4q E4q | F4q D4q D4q D4q | C4q E4q G4q G4q | E4w",
    )
}

pub fn brahms() -> Score {
    Score::new(
        Clef::Treble,
        "E4e E4e | G4h E4e E4e | G4h E4e G4e | C5h B4q | A4h F4q | E4h D4q | C4h.",
    )
    .time(3, 4)
    .pickup(1.0)
}

pub fn minuet() -> Score {
    Score::new(
        Clef::Treble,
        "D5q G4e A4e B4e C5e | D5q G4q G4q | E5q C5e D5e E5e F#5e | G5q G4q G4q | C5q D5e C5e B4e A4e | B4q C5e B4e A4e G4e | F#4q G4e A4e B4e G4e | A4h.",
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
    .staff(Clef::Bass, "rq | A2h. | A2h. | G2h. | G2h. | C3h. | A2h. | E3h. | A2h.")
}

pub fn amazing_grace() -> Score {
    Score::new(
        Clef::Treble,
        "G4q | C5h E5e C5e | E5h D5q | C5h A4q | G4h G4q | C5h E5e C5e | E5h D5q | G5h. | G5h.",
    )
    .time(3, 4)
    .pickup(1.0)
    .staff(Clef::Bass, "rq | C3h. | C3h. | F3h. | C3h. | C3h. | C3h. | G3h. | G3h.")
}

pub fn all_songs() -> Vec<Song> {
    vec![
        Song { id: "mary", title: "Mary Had a Little Lamb", composer: "Traditional", blurb: "Three notes in a row, then a leap. A gentle first melody.", level: "Beginner", bpm: 92.0, score: mary() },
        Song { id: "twinkle", title: "Twinkle, Twinkle, Little Star", composer: "Traditional", blurb: "Your first fifth, played again and again.", level: "Beginner", bpm: 92.0, score: twinkle() },
        Song { id: "lightly", title: "Lightly Row", composer: "Traditional", blurb: "Steps and skips around middle C.", level: "Beginner", bpm: 92.0, score: lightly_row() },
        Song { id: "ode", title: "Ode to Joy", composer: "Beethoven", blurb: "Right hand melody with a simple left hand.", level: "Beginner", bpm: 96.0, score: ode_both() },
        Song { id: "auclair", title: "Au Clair de la Lune", composer: "Traditional French", blurb: "A quiet tune that uses just five notes.", level: "Beginner", bpm: 88.0, score: au_clair() },
        Song { id: "jingle", title: "Jingle Bells (chorus)", composer: "James Lord Pierpont", blurb: "Repeated notes and a lively skip.", level: "Beginner", bpm: 108.0, score: jingle() },
        Song { id: "saints", title: "When the Saints Go Marching In", composer: "Traditional", blurb: "Starts with a rest. Count it!", level: "Beginner", bpm: 104.0, score: saints() },
        Song { id: "brahms", title: "Brahms' Lullaby (opening)", composer: "Johannes Brahms", blurb: "A rocking waltz that begins on a pickup.", level: "Elementary", bpm: 84.0, score: brahms() },
        Song { id: "minuet", title: "Minuet in G (opening)", composer: "Christian Petzold", blurb: "A graceful dance in G major with one sharp.", level: "Elementary", bpm: 100.0, score: minuet() },
        Song { id: "greensleeves", title: "Greensleeves (opening)", composer: "Traditional English", blurb: "A haunting tune in A minor with a bass line.", level: "Intermediate", bpm: 88.0, score: greensleeves() },
        Song { id: "grace", title: "Amazing Grace", composer: "Traditional hymn", blurb: "A hymn in C with a simple bass line.", level: "Intermediate", bpm: 76.0, score: amazing_grace() },
    ]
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
    fn minuet_key_and_length() {
        let m = minuet();
        assert_eq!(m.key, 1);
        assert_eq!(m.total_beats(), 24.0);
        assert_eq!(mary().total_beats(), 32.0);
        assert_eq!(amazing_grace().pickup, 1.0);
        assert_eq!(amazing_grace().total_beats(), 25.0);
    }
}
