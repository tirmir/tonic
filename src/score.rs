//! Tiny score model plus a text DSL parser.
//!
//! DSL: tokens separated by spaces; `|` is ignored. A token is
//! `PITCH[+PITCH...]DUR[.]` or a rest `rDUR[.]`. Durations: w h q e s; a
//! trailing `t` makes a triplet value (`et` = one third of a beat), `..` double-dots.
//! For the Rhythm clef, tokens are only durations (`q q h rq e e`).
//!
//! FINGERING (optional): `^1`..`^5` written directly after a pitch, before the duration
//! (1 = thumb, 5 = little finger, either hand). Each note of a chord takes its own:
//! `E4^3q`, `C4^1+E4^3+G4^5h`, `F#4^2e`. Notes without `^` have no fingering. `^` appears
//! nowhere else in the DSL, so unfingered strings parse as before.
//!
//! HANDS: in a two-staff score staff 0 is the right hand and staff 1 the left.
//! `split_hands` divides such a score into the learner's notes and the app's notes.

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
    /// Empty = no fingering, otherwise one entry per note (same order), 0 = none.
    pub fingers: Vec<u8>,
}

impl Event {
    pub fn is_rest(&self) -> bool {
        self.notes.is_empty()
    }
    /// Fingering of note `i`, 0 when not given.
    pub fn finger(&self, i: usize) -> u8 {
        self.fingers.get(i).copied().unwrap_or(0)
    }
}

/// Which hand(s) the learner plays in a two-staff piece.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum HandChoice {
    #[default]
    Both,
    Right,
    Left,
}

impl HandChoice {
    pub const ALL: [HandChoice; 3] = [HandChoice::Both, HandChoice::Right, HandChoice::Left];
    pub fn label(self) -> &'static str {
        match self {
            HandChoice::Both => "BOTH",
            HandChoice::Right => "RIGHT",
            HandChoice::Left => "LEFT",
        }
    }
    /// Does the learner play the notes of staff `staff`?
    pub fn plays(self, staff: usize) -> bool {
        match self {
            HandChoice::Both => true,
            HandChoice::Right => staff == 0,
            HandChoice::Left => staff != 0,
        }
    }
    /// The staff the app plays instead of the learner, if any.
    pub fn app_staff(self) -> Option<usize> {
        match self {
            HandChoice::Both => None,
            HandChoice::Right => Some(1),
            HandChoice::Left => Some(0),
        }
    }
}

/// One note of a hand-split onset.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct HandNote {
    pub midi: u8,
    pub beats: f32,
    /// 0 = no fingering.
    pub finger: u8,
    pub staff: usize,
}

/// One onset divided into the learner's notes and the app's. Aligned with `Score::onsets()`;
/// either list may be empty.
#[derive(Clone, Debug)]
pub struct HandOnset {
    pub start: f32,
    pub yours: Vec<HandNote>,
    pub app: Vec<HandNote>,
}

impl HandOnset {
    /// The keys the learner must press, sorted and without duplicates.
    pub fn midis(&self) -> Vec<u8> {
        let mut v: Vec<u8> = self.yours.iter().map(|n| n.midi).collect();
        v.sort();
        v.dedup();
        v
    }
}

/// Divide a score by staff. A score without two hands is all the learner's. A key that both
/// hands strike together belongs to the learner.
pub fn split_hands(score: &Score, choice: HandChoice) -> Vec<HandOnset> {
    let choice = if score.two_handed() { choice } else { HandChoice::Both };
    let mut out: Vec<HandOnset> = score.onsets().iter().map(|o| HandOnset { start: o.start, yours: vec![], app: vec![] }).collect();
    for (si, st) in score.staves.iter().enumerate() {
        let mut t = 0.0f32;
        for e in &st.events {
            if !e.is_rest() {
                if let Some(o) = out.iter_mut().find(|o| (o.start - t).abs() < 0.001) {
                    for (i, n) in e.notes.iter().enumerate() {
                        let hn = HandNote { midi: n.midi() as u8, beats: e.beats, finger: e.finger(i), staff: si };
                        if choice.plays(si) {
                            o.yours.push(hn);
                        } else {
                            o.app.push(hn);
                        }
                    }
                }
            }
            t += e.beats;
        }
    }
    for o in &mut out {
        let mine = o.midis();
        o.app.retain(|n| !mine.contains(&n.midi));
    }
    out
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
                out.push(Event { notes: vec![], beats, fingers: vec![] });
            } else if rest.is_empty() {
                out.push(Event { notes: vec![SpelledNote::new(6, 0, 4)], beats, fingers: vec![] });
            } else {
                return Err(format!("bad rhythm token {tok:?}"));
            }
            continue;
        }
        if rest == "r" {
            out.push(Event { notes: vec![], beats, fingers: vec![] });
            continue;
        }
        let mut notes = Vec::new();
        let mut fingers = Vec::new();
        for p in rest.split('+') {
            let (p, finger) = match p.split_once('^') {
                Some((p, f)) => match f.parse::<u8>() {
                    Ok(f @ 1..=5) => (p, f),
                    _ => return Err(format!("bad finger {f:?} in {tok:?}")),
                },
                None => (p, 0),
            };
            notes.push(SpelledNote::parse(p).ok_or_else(|| format!("bad pitch {p:?} in {tok:?}"))?);
            fingers.push(finger);
        }
        if fingers.iter().all(|&f| f == 0) {
            fingers.clear();
        }
        out.push(Event { notes, beats, fingers });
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
        let events = notes.iter().map(|&n| Event { notes: vec![n], beats, fingers: vec![] }).collect();
        Score { staves: vec![Staff { clef, events }], time: None, key: 0, pickup: 0.0 }
    }

    /// Build a single-staff score with one chord (block) per event.
    pub fn from_chords(clef: Clef, chords: &[Vec<SpelledNote>], beats: f32) -> Score {
        let events = chords.iter().map(|c| Event { notes: c.clone(), beats, fingers: vec![] }).collect();
        Score { staves: vec![Staff { clef, events }], time: None, key: 0, pickup: 0.0 }
    }

    /// Assign fingerings to one staff's notes in written order (a chord takes one entry per
    /// note, in the order written). Missing or 0 entries leave a note unfingered.
    pub fn with_fingers(mut self, staff: usize, fingers: &[u8]) -> Score {
        let mut it = fingers.iter().copied();
        if let Some(st) = self.staves.get_mut(staff) {
            for e in &mut st.events {
                let v: Vec<u8> = e.notes.iter().map(|_| it.next().unwrap_or(0)).collect();
                e.fingers = if v.iter().all(|&f| f == 0) { vec![] } else { v };
            }
        }
        self
    }

    /// Flats or sharps, from the key signature or else the accidentals written; None = no say.
    pub fn prefers_flats(&self) -> Option<bool> {
        if self.key != 0 {
            return Some(self.key < 0);
        }
        crate::music::flats_of(self.staves.iter().flat_map(|s| &s.events).flat_map(|e| &e.notes))
    }

    /// Two pitched staves that both have notes: the hands can be practised separately.
    pub fn two_handed(&self) -> bool {
        self.staves.len() == 2 && self.staves.iter().all(|s| s.clef != Clef::Rhythm && s.events.iter().any(|e| !e.is_rest()))
    }

    pub fn has_fingers(&self) -> bool {
        self.staves.iter().any(|s| s.events.iter().any(|e| !e.fingers.is_empty()))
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
    fn fingers_parse_on_notes_and_chords() {
        let e = parse_events(Clef::Treble, "E4^3q F#4^2et C4^1+E4^3+G4^5h. rq D4q C4^1+E4q").unwrap();
        assert_eq!(e[0].fingers, vec![3]);
        assert_eq!((e[1].finger(0), e[1].notes[0].midi()), (2, 66));
        assert_eq!(e[2].fingers, vec![1, 3, 5]);
        assert_eq!(e[2].beats, 3.0);
        assert!(e[3].fingers.is_empty() && e[4].fingers.is_empty());
        assert_eq!(e[5].fingers, vec![1, 0]);
        for bad in ["E4^0q", "E4^6q", "E4^q", "E4q^1", "^3q"] {
            assert!(parse_events(Clef::Treble, bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn unfingered_strings_parse_as_before() {
        let dsl = "E4q E4q F4q G4q | C4+E4+G4h rq r e | Bb3q. F##4et C5h..";
        let a = parse_events(Clef::Treble, dsl).unwrap();
        assert!(a.iter().all(|e| e.fingers.is_empty()));
        let f = parse_events(Clef::Treble, "E4^1q E4q").unwrap();
        let p = parse_events(Clef::Treble, "E4q E4q").unwrap();
        assert_eq!((&f[0].notes, f[0].beats), (&p[0].notes, p[0].beats));
        let s = Score::new(Clef::Treble, "C4q E4+G4q rq D4q").with_fingers(0, &[1, 3, 5, 2]);
        let ev = &s.staves[0].events;
        assert_eq!((ev[0].finger(0), ev[1].fingers.clone(), ev[3].finger(0)), (1, vec![3, 5], 2));
    }

    #[test]
    fn hands_split_by_staff() {
        let s = Score::new(Clef::Treble, "E4^3q F4q G4h | rw").staff(Clef::Bass, "C3^5h rh | G3^1h C3h");
        assert!(s.two_handed());
        let both = split_hands(&s, HandChoice::Both);
        assert_eq!(both.len(), s.onsets().len());
        for (b, o) in both.iter().zip(s.onsets()) {
            assert_eq!(b.midis(), o.midis());
            assert!(b.app.is_empty());
        }
        let r = split_hands(&s, HandChoice::Right);
        let l = split_hands(&s, HandChoice::Left);
        assert_eq!(r[0].midis(), vec![64]);
        assert_eq!(r[0].app[0].midi, 48);
        assert_eq!((l[0].midis(), l[0].yours[0].finger, l[0].app[0].finger), (vec![48], 5, 3));
        // beats 1 and 2 are the right hand only
        assert!(l[1].yours.is_empty() && l[2].yours.is_empty());
        // the last bar is the left hand only
        assert!(r[3].yours.is_empty() && r[4].yours.is_empty());
        for (a, b) in r.iter().zip(&l) {
            assert_eq!(a.midis(), b.app.iter().map(|n| n.midi).collect::<Vec<_>>());
        }
        // one staff: nothing to split
        let one = Score::new(Clef::Treble, "C4q D4q");
        assert!(!one.two_handed());
        assert!(split_hands(&one, HandChoice::Left).iter().all(|o| o.app.is_empty() && !o.yours.is_empty()));
        // the same key in both hands is the learner's
        let u = Score::new(Clef::Treble, "C4q").staff(Clef::Bass, "C4q");
        assert!(split_hands(&u, HandChoice::Left)[0].app.is_empty());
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
