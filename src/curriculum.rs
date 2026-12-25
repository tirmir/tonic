//! Course data model, builders for terse lesson authoring, and assembly.

use crate::music::{flats_in_text, parse_midis};
use crate::score::{Clef, Score};

#[derive(Clone, Debug)]
pub struct ClipEv {
    pub notes: Vec<u8>,
    pub beats: f32,
    pub vel: f32,
}

#[derive(Clone, Debug)]
pub struct Clip {
    pub events: Vec<ClipEv>,
    pub bpm: f32,
}

impl Clip {
    /// Spec: space separated `NOTE[+NOTE...][*beats][@velocity]`, `r` = silence.
    pub fn parse(spec: &str, bpm: f32) -> Clip {
        let mut events = Vec::new();
        for tok in spec.split_whitespace() {
            let (rest, vel) = match tok.split_once('@') {
                Some((a, v)) => (a, v.parse().unwrap_or(0.7)),
                None => (tok, 0.7),
            };
            let (names, beats) = match rest.split_once('*') {
                Some((a, b)) => (a, b.parse().unwrap_or(1.0)),
                None => (rest, 1.0),
            };
            let notes = if names == "r" { vec![] } else { parse_midis(&names.replace('+', " ")) };
            events.push(ClipEv { notes, beats, vel });
        }
        Clip { events, bpm }
    }
}

#[derive(Clone, Debug)]
pub struct InfoStep {
    /// Flats or sharps asked for by the notes as written in the lesson (their spelling is lost
    /// in MIDI numbers).
    pub flats: Option<bool>,
    pub title: String,
    pub body: Vec<String>,
    pub keys: Vec<u8>,
    pub score: Option<Score>,
    pub clip: Option<Clip>,
    pub tip: Option<String>,
    pub labels: bool,
}

#[derive(Clone, Debug)]
pub struct QuizStep {
    /// Flats or sharps asked for by the notes as written in the lesson (their spelling is lost
    /// in MIDI numbers).
    pub flats: Option<bool>,
    pub prompt: String,
    pub options: Vec<String>,
    pub answer: usize,
    pub explain: String,
    pub score: Option<Score>,
    pub keys: Vec<u8>,
    pub clip: Option<Clip>,
    pub autoplay: bool,
}

#[derive(Clone, Debug)]
pub struct PlayStep {
    /// Flats or sharps asked for by the notes as written in the lesson (their spelling is lost
    /// in MIDI numbers).
    pub flats: Option<bool>,
    pub title: String,
    pub instruction: String,
    pub targets: Vec<Vec<u8>>,
    /// Fingering per target for steps without a score (a score carries its own).
    pub fingers: Vec<Vec<(u8, u8)>>,
    pub any_octave: bool,
    pub hints: bool,
    pub score: Option<Score>,
    pub any_key: bool,
    pub labels: bool,
    pub tempo: bool,
    pub bpm: f32,
    /// Marked dynamic (p, mf, f ...) for velocity feedback from MIDI input.
    pub dynamic: Option<crate::perf::Dynamic>,
}

#[derive(Clone, Debug)]
pub struct RhythmStep {
    pub title: String,
    pub instruction: String,
    pub score: Score,
    pub bpm: f32,
}

#[derive(Clone, Debug)]
pub enum Step {
    Info(InfoStep),
    Quiz(QuizStep),
    Play(PlayStep),
    Rhythm(RhythmStep),
}

impl Step {
    pub fn is_interactive(&self) -> bool {
        !matches!(self, Step::Info(_))
    }
    /// Which way to spell the black keys on this step: its score, then the notes it was written
    /// with, then the note names in its wording. Sharps when none of them says.
    pub fn prefers_flats(&self) -> bool {
        let (score, written, text) = match self {
            Step::Info(s) => (s.score.as_ref(), s.flats, format!("{} {}", s.title, s.body.join(" "))),
            Step::Quiz(s) => (s.score.as_ref(), s.flats, format!("{} {}", s.prompt, s.options.join(" "))),
            Step::Play(s) => (s.score.as_ref(), s.flats, format!("{} {}", s.title, s.instruction)),
            Step::Rhythm(_) => return false,
        };
        score.and_then(|s| s.prefers_flats()).or(written).or_else(|| flats_in_text(&text)).unwrap_or(false)
    }

    pub fn keys(mut self, k: &str) -> Step {
        let v = parse_midis(k);
        match &mut self {
            Step::Info(s) => (s.keys, s.flats) = (v, flats_in_text(k)),
            Step::Quiz(s) => (s.keys, s.flats) = (v, flats_in_text(k)),
            _ => {}
        }
        self
    }
    pub fn score(mut self, sc: Score) -> Step {
        match &mut self {
            Step::Info(s) => s.score = Some(sc),
            Step::Quiz(s) => s.score = Some(sc),
            Step::Play(s) => {
                s.score = Some(sc);
            }
            _ => {}
        }
        self
    }
    pub fn tip(mut self, t: &str) -> Step {
        if let Step::Info(s) = &mut self {
            s.tip = Some(t.to_string());
        }
        self
    }
    pub fn clip(mut self, spec: &str, bpm: f32) -> Step {
        let c = Some(Clip::parse(spec, bpm));
        match &mut self {
            Step::Info(s) => s.clip = c,
            Step::Quiz(s) => s.clip = c,
            _ => {}
        }
        self
    }
    pub fn autoplay(mut self) -> Step {
        if let Step::Quiz(s) = &mut self {
            s.autoplay = true;
        }
        self
    }
    pub fn hints(mut self, on: bool) -> Step {
        if let Step::Play(s) = &mut self {
            s.hints = on;
        }
        self
    }
    pub fn any_octave(mut self) -> Step {
        if let Step::Play(s) = &mut self {
            s.any_octave = true;
        }
        self
    }
    /// Mark the dynamic this step should be played at ("p", "mf", "f" ...).
    pub fn dynamic(mut self, mark: &str) -> Step {
        if let Step::Play(s) = &mut self {
            s.dynamic = crate::perf::Dynamic::parse(mark);
        }
        self
    }
    pub fn labels(mut self) -> Step {
        match &mut self {
            Step::Play(s) => s.labels = true,
            Step::Info(s) => s.labels = true,
            _ => {}
        }
        self
    }
    pub fn bpm(mut self, b: f32) -> Step {
        match &mut self {
            Step::Play(s) => s.bpm = b,
            Step::Rhythm(s) => s.bpm = b,
            _ => {}
        }
        self
    }
}

pub fn info(title: &str, body: &[&str]) -> Step {
    Step::Info(InfoStep {
        flats: None,
        title: title.into(),
        body: body.iter().map(|s| s.to_string()).collect(),
        keys: vec![],
        score: None,
        clip: None,
        tip: None,
        labels: false,
    })
}

pub fn quiz(prompt: &str, options: &[&str], answer: usize, explain: &str) -> Step {
    Step::Quiz(QuizStep {
        flats: None,
        prompt: prompt.into(),
        options: options.iter().map(|s| s.to_string()).collect(),
        answer,
        explain: explain.into(),
        score: None,
        keys: vec![],
        clip: None,
        autoplay: false,
    })
}

/// Targets: space separated; `C4+E4+G4` is a chord. A note may carry a finger, `C4^1`.
pub fn targets(s: &str) -> Vec<Vec<u8>> {
    s.split_whitespace().map(|t| t.split('+').flat_map(|n| parse_midis(n.split('^').next().unwrap_or(""))).collect()).collect()
}

/// The fingers written in a `targets` string: (midi, finger 1-5) per target.
pub fn target_fingers(s: &str) -> Vec<Vec<(u8, u8)>> {
    s.split_whitespace()
        .map(|t| {
            t.split('+')
                .filter_map(|n| {
                    let (n, f) = n.split_once('^')?;
                    let f = f.parse().ok().filter(|f| (1..=5).contains(f))?;
                    Some((*parse_midis(n).first()?, f))
                })
                .collect()
        })
        .collect()
}

pub fn play(title: &str, instruction: &str, tg: &str) -> Step {
    Step::Play(PlayStep {
        flats: flats_in_text(tg),
        title: title.into(),
        instruction: instruction.into(),
        targets: targets(tg),
        fingers: target_fingers(tg),
        any_octave: false,
        hints: true,
        score: None,
        any_key: false,
        labels: false,
        tempo: false,
        bpm: 80.0,
        dynamic: None,
    })
}

/// Targets come from the onsets of the score.
pub fn play_score(title: &str, instruction: &str, score: Score) -> Step {
    let tg: Vec<Vec<u8>> = score.onsets().iter().map(|o| o.midis()).collect();
    Step::Play(PlayStep {
        flats: None,
        title: title.into(),
        instruction: instruction.into(),
        targets: tg,
        fingers: vec![],
        any_octave: false,
        hints: true,
        score: Some(score),
        any_key: false,
        labels: false,
        tempo: false,
        bpm: 80.0,
        dynamic: None,
    })
}

/// A play step that accepts any key `n` times.
pub fn any_key(title: &str, instruction: &str, n: usize) -> Step {
    Step::Play(PlayStep {
        flats: None,
        title: title.into(),
        instruction: instruction.into(),
        targets: vec![vec![]; n],
        fingers: vec![],
        any_octave: false,
        hints: false,
        score: None,
        any_key: true,
        labels: false,
        tempo: false,
        bpm: 80.0,
        dynamic: None,
    })
}

pub fn rhythm(title: &str, instruction: &str, dsl: &str, time: (u8, u8), bpm: f32) -> Step {
    Step::Rhythm(RhythmStep {
        title: title.into(),
        instruction: instruction.into(),
        score: Score::new(Clef::Rhythm, dsl).time(time.0, time.1),
        bpm,
    })
}

/// Treble staff, no time signature (for examples).
pub fn tre(dsl: &str) -> Score {
    Score::new(Clef::Treble, dsl).no_time()
}
pub fn bas(dsl: &str) -> Score {
    Score::new(Clef::Bass, dsl).no_time()
}
pub fn grand(rh: &str, lh: &str) -> Score {
    Score::new(Clef::Treble, rh).no_time().staff(Clef::Bass, lh)
}

#[derive(Clone, Debug)]
pub struct Lesson {
    pub id: String,
    pub title: String,
    pub minutes: u32,
    pub steps: Vec<Step>,
}

#[derive(Clone, Debug)]
pub struct Unit {
    pub number: u32,
    pub title: String,
    pub blurb: String,
    pub lessons: Vec<Lesson>,
}

pub struct LessonDef {
    pub title: &'static str,
    pub minutes: u32,
    pub steps: Vec<Step>,
}

pub fn lesson(title: &'static str, minutes: u32, steps: Vec<Step>) -> LessonDef {
    LessonDef { title, minutes, steps }
}

pub fn unit(number: u32, title: &str, blurb: &str, defs: Vec<LessonDef>) -> Unit {
    let lessons = defs
        .into_iter()
        .enumerate()
        .map(|(i, d)| Lesson { id: format!("{}.{}", number, i + 1), title: d.title.into(), minutes: d.minutes, steps: d.steps })
        .collect();
    Unit { number, title: title.into(), blurb: blurb.into(), lessons }
}

pub fn all_units() -> Vec<Unit> {
    let mut v = crate::lessons_a::units();
    v.extend(crate::lessons_b::units());
    v.extend(crate::lessons_c::units());
    v.extend(crate::lessons_d::units());
    v.extend(crate::lessons_e::units());
    v.extend(crate::lessons_f::units());
    v
}

pub fn total_lessons(units: &[Unit]) -> usize {
    units.iter().map(|u| u.lessons.len()).sum()
}

/// Find the lesson after `id` in course order.
pub fn next_lesson<'a>(units: &'a [Unit], id: &str) -> Option<&'a Lesson> {
    let all: Vec<&Lesson> = units.iter().flat_map(|u| u.lessons.iter()).collect();
    let i = all.iter().position(|l| l.id == id)?;
    all.get(i + 1).copied()
}

pub fn find_lesson<'a>(units: &'a [Unit], id: &str) -> Option<(&'a Unit, &'a Lesson)> {
    for u in units {
        for l in &u.lessons {
            if l.id == id {
                return Some((u, l));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::songs::check_score;

    fn step_scores(s: &Step) -> Vec<&Score> {
        match s {
            Step::Info(i) => i.score.iter().collect(),
            Step::Quiz(q) => q.score.iter().collect(),
            Step::Play(p) => p.score.iter().collect(),
            Step::Rhythm(r) => vec![&r.score],
        }
    }

    #[test]
    fn every_lesson_is_well_formed() {
        let units = all_units();
        assert_eq!(units.len(), 19);
        for u in &units {
            for l in &u.lessons {
                assert!(l.steps.len() >= 4 && l.steps.len() <= 12, "{} {} has {} steps", l.id, l.title, l.steps.len());
                assert!(l.steps.iter().any(|s| s.is_interactive()), "{} has no interactive step", l.id);
                for s in &l.steps {
                    for sc in step_scores(s) {
                        check_score(sc).unwrap_or_else(|e| panic!("lesson {} {}: {}", l.id, l.title, e));
                    }
                    match s {
                        Step::Quiz(q) => {
                            assert!(q.options.len() >= 2 && q.options.len() <= 4, "{}: quiz option count", l.id);
                            assert!(q.answer < q.options.len(), "{}: bad answer", l.id);
                            if let Some(c) = &q.clip {
                                assert!(c.events.iter().any(|e| !e.notes.is_empty()), "{}: empty clip", l.id);
                            }
                        }
                        Step::Play(p) => {
                            assert!(!p.targets.is_empty(), "{}: no targets", l.id);
                            assert!(p.any_key || p.targets.iter().all(|t| !t.is_empty()), "{}: empty target", l.id);
                        }
                        Step::Info(i) => {
                            if let Some(c) = &i.clip {
                                assert!(c.events.iter().any(|e| !e.notes.is_empty()), "{}: empty clip", l.id);
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        assert!(total_lessons(&units) >= 95);
    }

    #[test]
    fn clip_and_targets_parse() {
        let c = Clip::parse("C4+E4*2@0.5 r*1 G4", 90.0);
        assert_eq!(c.events.len(), 3);
        assert_eq!(c.events[0].notes, vec![60, 64]);
        assert_eq!(c.events[0].beats, 2.0);
        assert!(c.events[1].notes.is_empty());
        assert_eq!(targets("C4 E4+G4").len(), 2);
    }
}

#[cfg(test)]
mod spelling_tests {
    use super::*;

    #[test]
    fn a_step_spells_its_black_keys_from_what_it_is_about() {
        assert!(play("C minor", "Lower the middle note.", "C4+E4+G4 C4+Eb4+G4").prefers_flats());
        assert!(play_score("F major", "Up.", tre("F4q A4q").key(-1)).prefers_flats());
        assert!(play_score("B flat major", "Up.", tre("Bb4q D5q").key(-2)).prefers_flats());
        assert!(!play_score("D major", "Up.", tre("F#4q").key(2)).prefers_flats());
        assert!(!info("Black keys", &["Groups of two and three."]).prefers_flats());
    }
}
