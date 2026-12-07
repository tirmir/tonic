//! Tiny score model plus a text DSL parser.
//!
//! DSL: tokens separated by spaces; `|` is ignored. A token is
//! `PITCH[+PITCH...]DUR[.]` or a rest `rDUR[.]`. Durations: w h q e s; a
//! trailing `t` makes a triplet value (`et` = one third of a beat), `..` double-dots.
//! For the Rhythm clef, tokens are only durations (`q q h rq e e`).

use crate::music::SpelledNote;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Clef {
    Treble,
    Bass,
    /// C clef on the middle line.
    Alto,
    /// C clef on the fourth line.
    Tenor,
    Rhythm,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    /// Empty = rest.
    pub notes: Vec<SpelledNote>,
    pub beats: f32,
}

impl Event {
    pub fn is_rest(&self) -> bool {
        self.notes.is_empty()
    }
}

#[derive(Clone, Debug)]
pub struct Staff {
    pub clef: Clef,
    pub events: Vec<Event>,
}

#[derive(Clone, Debug)]
pub struct Score {
    pub staves: Vec<Staff>,
    pub time: Option<(u8, u8)>,
    pub key: i8,
    pub pickup: f32,
}

/// All notes that begin at the same moment, across staves.
#[derive(Clone, Debug)]
pub struct Onset {
    pub start: f32,
    /// (midi, beats)
    pub notes: Vec<(u8, f32)>,
}

impl Onset {
    pub fn midis(&self) -> Vec<u8> {
        let mut v: Vec<u8> = self.notes.iter().map(|n| n.0).collect();
        v.sort();
        v.dedup();
        v
    }
    pub fn dur(&self) -> f32 {
        self.notes.iter().map(|n| n.1).fold(f32::MAX, f32::min)
    }
}

fn dur_of(c: char) -> Option<f32> {
    Some(match c {
        'w' => 4.0,
        'h' => 2.0,
        'q' => 1.0,
        'e' => 0.5,
        's' => 0.25,
        _ => return None,
    })
}

/// Split a trailing duration off a token. Forms: `q`, `q.` (dotted), `q..`
/// (double dotted), `qt` / `qt.` (triplet: two thirds of the value).
fn split_dur(tok: &str) -> Result<(&str, f32), String> {
    let mut body = tok;
    let mut dots = 0;
    while let Some(b) = body.strip_suffix('.') {
        body = b;
        dots += 1;
    }
    let triplet = match body.strip_suffix('t') {
        Some(b) => {
            body = b;
            true
        }
        None => false,
    };
    if dots > 2 {
        return Err(format!("too many dots in {tok:?}"));
    }
    let last = body.chars().last().ok_or_else(|| format!("empty token {tok:?}"))?;
    let mut d = dur_of(last).ok_or_else(|| format!("bad duration in {tok:?}"))?;
    let rest = &body[..body.len() - last.len_utf8()];
    d *= [1.0, 1.5, 1.75][dots];
    if triplet {
        d *= 2.0 / 3.0;
    }
    Ok((rest, d))
}

pub fn parse_events(clef: Clef, dsl: &str) -> Result<Vec<Event>, String> {
    let mut out = Vec::new();
    let toks: Vec<&str> = dsl.split_whitespace().collect();
    let mut i = 0;
    while i < toks.len() {
        let tok = toks[i];
        i += 1;
        if tok == "|" {
            continue;
        }
        // tolerate "r q" written with a space
        let joined;
        let tok = if tok == "r" && i < toks.len() {
            joined = format!("r{}", toks[i]);
            i += 1;
            joined.as_str()
        } else {
            tok
        };
        let (rest, beats) = split_dur(tok)?;
        if clef == Clef::Rhythm {
            if rest == "r" {
                out.push(Event { notes: vec![], beats });
            } else if rest.is_empty() {
                out.push(Event { notes: vec![SpelledNote::new(6, 0, 4)], beats });
            } else {
                return Err(format!("bad rhythm token {tok:?}"));
            }
            continue;
        }
        if rest == "r" {
            out.push(Event { notes: vec![], beats });
            continue;
        }
        let mut notes = Vec::new();
        for p in rest.split('+') {
            notes.push(SpelledNote::parse(p).ok_or_else(|| format!("bad pitch {p:?} in {tok:?}"))?);
        }
        out.push(Event { notes, beats });
    }
    Ok(out)
}

impl Score {
    /// Single-staff, 4/4, key of C.
    pub fn new(clef: Clef, dsl: &str) -> Score {
        let events = parse_events(clef, dsl).unwrap_or_else(|e| panic!("score parse error: {e} in {dsl:?}"));
        Score { staves: vec![Staff { clef, events }], time: Some((4, 4)), key: 0, pickup: 0.0 }
    }

    pub fn time(mut self, n: u8, d: u8) -> Score {
        self.time = Some((n, d));
        self
    }
    pub fn no_time(mut self) -> Score {
        self.time = None;
        self
    }
    pub fn key(mut self, k: i8) -> Score {
        self.key = k;
        self
    }
    pub fn pickup(mut self, p: f32) -> Score {
        self.pickup = p;
        self
    }
    pub fn staff(mut self, clef: Clef, dsl: &str) -> Score {
        let events = parse_events(clef, dsl).unwrap_or_else(|e| panic!("score parse error: {e} in {dsl:?}"));
        self.staves.push(Staff { clef, events });
        self
    }

    /// Build a single-staff score from a list of notes of equal length.
    pub fn from_notes(clef: Clef, notes: &[SpelledNote], beats: f32) -> Score {
        let events = notes.iter().map(|&n| Event { notes: vec![n], beats }).collect();
        Score { staves: vec![Staff { clef, events }], time: None, key: 0, pickup: 0.0 }
    }

    /// Build a single-staff score with one chord (block) per event.
    pub fn from_chords(clef: Clef, chords: &[Vec<SpelledNote>], beats: f32) -> Score {
        let events = chords.iter().map(|c| Event { notes: c.clone(), beats }).collect();
        Score { staves: vec![Staff { clef, events }], time: None, key: 0, pickup: 0.0 }
    }

    pub fn bar_len(&self) -> f32 {
        match self.time {
            Some((n, d)) => n as f32 * 4.0 / d as f32,
            None => f32::MAX,
        }
    }

    pub fn total_beats(&self) -> f32 {
        self.staves
            .iter()
            .map(|s| s.events.iter().map(|e| e.beats).sum::<f32>())
            .fold(0.0, f32::max)
    }

    /// Times of the internal barlines (not including the final one).
    pub fn barlines(&self) -> Vec<f32> {
        let mut v = Vec::new();
        if self.time.is_none() {
            return v;
        }
        let total = self.total_beats();
        let bl = self.bar_len();
        let mut t = if self.pickup > 0.0 { self.pickup } else { bl };
        while t < total - 0.001 {
            v.push(t);
            t += bl;
        }
        v
    }

    pub fn onsets(&self) -> Vec<Onset> {
        let mut raw: Vec<(f32, u8, f32)> = Vec::new();
        for st in &self.staves {
            let mut t = 0.0;
            for e in &st.events {
                for n in &e.notes {
                    raw.push((t, n.midi() as u8, e.beats));
                }
                t += e.beats;
            }
        }
        raw.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap().then(a.1.cmp(&b.1)));
        let mut out: Vec<Onset> = Vec::new();
        for (t, m, d) in raw {
            match out.last_mut() {
                Some(o) if (o.start - t).abs() < 0.001 => o.notes.push((m, d)),
                _ => out.push(Onset { start: t, notes: vec![(m, d)] }),
            }
        }
        out
    }

    /// Does this score use flats in its key (for note naming)?
    pub fn prefers_flats(&self) -> bool {
        self.key < 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_basic() {
        let s = Score::new(Clef::Treble, "E4q E4q F4q G4q | C4+E4+G4h r q");
        assert_eq!(s.staves[0].events.len(), 6);
        assert!(s.staves[0].events[4].notes.len() == 3);
    }

    #[test]
    fn parse_rests_and_dots() {
        let e = parse_events(Clef::Treble, "rq rh. E4q. D4e").unwrap();
        assert!(e[0].is_rest());
        assert_eq!(e[1].beats, 3.0);
        assert_eq!(e[2].beats, 1.5);
        assert_eq!(e[3].beats, 0.5);
        let r = parse_events(Clef::Rhythm, "q q h rq e e").unwrap();
        assert_eq!(r.len(), 6);
        assert!(r[3].is_rest());
        assert!(parse_events(Clef::Treble, "Z9q").is_err());
    }

    #[test]
    fn triplets_and_double_dots() {
        let e = parse_events(Clef::Treble, "C4et D4et E4et G4qt r qt. C4h.. C4q..").unwrap();
        let third = 1.0 / 3.0;
        assert!((e[0].beats - third).abs() < 1e-5);
        assert!((e[3].beats - 2.0 / 3.0).abs() < 1e-5);
        assert!((e[0].beats + e[1].beats + e[2].beats - 1.0).abs() < 1e-5);
        assert!(e[4].is_rest() && (e[4].beats - 1.0).abs() < 1e-5);
        assert_eq!(e[5].beats, 3.5);
        assert_eq!(e[6].beats, 1.75);
        assert!(parse_events(Clef::Treble, "C4q...").is_err());
        let r = parse_events(Clef::Rhythm, "et et et rst s").unwrap();
        assert_eq!(r.len(), 5);
        assert!(r[3].is_rest());
    }

    #[test]
    fn onsets_group_staves() {
        let s = Score::new(Clef::Treble, "E4q E4q F4h").staff(Clef::Bass, "C3h G3h");
        let o = s.onsets();
        assert_eq!(o.len(), 3);
        assert_eq!(o[0].midis(), vec![48, 64]);
        assert_eq!(o[2].start, 2.0);
        assert_eq!(o[2].midis(), vec![55, 65]);
    }
}
