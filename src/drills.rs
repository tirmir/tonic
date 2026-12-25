//! Generated practice drills (10 questions each) that run in the lesson runner.

use crate::curriculum::*;
use crate::music::*;
use crate::score::{Clef, Score};

pub struct DrillDef {
    pub id: &'static str,
    pub title: &'static str,
    pub blurb: &'static str,
}

pub const DRILLS: &[DrillDef] = &[
    DrillDef { id: "treble", title: "Note reading: treble", blurb: "A note appears on the treble staff. Play it." },
    DrillDef { id: "bass", title: "Note reading: bass", blurb: "A note appears on the bass staff. Play it." },
    DrillDef { id: "keyfinder", title: "Key finder", blurb: "Given a letter name, find it on the keyboard. Any octave." },
    DrillDef { id: "interval", title: "Interval ear training", blurb: "Listen, then name the interval." },
    DrillDef { id: "chord", title: "Chord quality ear training", blurb: "Major, minor, diminished or augmented?" },
    DrillDef { id: "keysig", title: "Key signatures", blurb: "Name the major key from its signature." },
    DrillDef { id: "rhythm", title: "Rhythm tapping", blurb: "Tap short rhythms in 4/4 time." },
    DrillDef { id: "scales", title: "Scale builder", blurb: "Play the named major scale from memory." },
];

fn shuffle_options(correct: &str, wrong: Vec<String>) -> (Vec<String>, usize) {
    let mut opts: Vec<String> = vec![correct.to_string()];
    for w in wrong {
        if !opts.contains(&w) {
            opts.push(w);
        }
    }
    fastrand::shuffle(&mut opts);
    let ans = opts.iter().position(|o| o == correct).unwrap();
    (opts, ans)
}

fn white_note(dia: i32) -> SpelledNote {
    SpelledNote::new(dia.rem_euclid(7) as u8, 0, dia.div_euclid(7) as i8)
}

fn pick_distinct(lo: i32, hi: i32, n: usize) -> Vec<i32> {
    let mut out: Vec<i32> = Vec::new();
    while out.len() < n {
        let d = fastrand::i32(lo..=hi);
        if out.last() != Some(&d) {
            out.push(d);
        }
    }
    out
}

// ---- single-question builders (shared by the drills and the review session)

pub const INTERVALS: [(i32, &str); 6] = [(2, "2nd"), (4, "3rd"), (5, "4th"), (7, "5th"), (9, "6th"), (12, "Octave")];
pub const CHORD_KINDS: [(&str, [i32; 3]); 4] = [("Major", [0, 4, 7]), ("Minor", [0, 3, 7]), ("Diminished", [0, 3, 6]), ("Augmented", [0, 4, 8])];

/// Read one note on a staff. `dia` is the diatonic index (C4 = 28).
pub fn note_step(clef: Clef, dia: i32) -> Step {
    let n = white_note(dia);
    let sc = Score::from_notes(clef, &[n], 1.0);
    if clef == Clef::Bass {
        play_score("Play this note", "Read the note and play it with your left hand.", sc).hints(false)
    } else {
        play_score("Play this note", "Read the note and play it. No hints unless you need them.", sc).hints(false)
    }
}

pub fn letter_step(l: usize) -> Step {
    let name = LETTERS[l];
    let mut s = play(&format!("Find {}", name), &format!("Play any {} on the keyboard.", name), &format!("{}4", name)).hints(false).any_octave();
    if let Step::Play(p) = &mut s {
        p.title = format!("Find {}", name);
    }
    s
}

pub fn interval_step(semis: i32, name: &str, harmonic: bool) -> Step {
    let root = fastrand::i32(60..=67);
    let spec = if harmonic { format!("{}+{}*2", root, root + semis) } else { format!("{} {}", root, root + semis) };
    let mut w: Vec<String> = INTERVALS.iter().filter(|x| x.1 != name).map(|x| x.1.to_string()).collect();
    fastrand::shuffle(&mut w);
    w.truncate(2);
    let (opts, ans) = shuffle_options(name, w);
    let orefs: Vec<&str> = opts.iter().map(|s| s.as_str()).collect();
    let mut q = quiz(if harmonic { "Listen. What harmonic interval is this?" } else { "Listen. What melodic interval is this?" }, &orefs, ans, &format!("That was a {}.", name)).autoplay();
    if let Step::Quiz(qs) = &mut q {
        let events = spec
            .split(' ')
            .map(|tok| {
                let (names, beats) = match tok.split_once('*') {
                    Some((a, b)) => (a, b.parse().unwrap_or(1.0)),
                    None => (tok, 1.0),
                };
                ClipEv { notes: names.split('+').filter_map(|n| n.parse::<u8>().ok()).collect(), beats, vel: 0.7 }
            })
            .collect();
        qs.clip = Some(Clip { events, bpm: 70.0 });
    }
    q
}

pub fn chord_step(k: usize) -> Step {
    let root = fastrand::i32(55..=65);
    let opts: Vec<&str> = CHORD_KINDS.iter().map(|x| x.0).collect();
    let mut q = quiz("Listen. What kind of triad is this?", &opts, k, &format!("That was a {} triad.", CHORD_KINDS[k].0.to_lowercase())).autoplay();
    if let Step::Quiz(qs) = &mut q {
        let notes: Vec<u8> = CHORD_KINDS[k].1.iter().map(|s| (root + s) as u8).collect();
        qs.clip = Some(Clip { events: vec![ClipEv { notes, beats: 2.0, vel: 0.7 }], bpm: 70.0 });
    }
    q
}

pub fn keysig_step(k: i8) -> Step {
    let name = format!("{} major", major_key_name(k));
    let mut wrong: Vec<String> = Vec::new();
    for d in [-2i8, -1, 1, 2] {
        let o = k + d;
        if (-7..=7).contains(&o) {
            wrong.push(format!("{} major", major_key_name(o)));
        }
    }
    fastrand::shuffle(&mut wrong);
    wrong.truncate(2);
    let (opts, ans) = shuffle_options(&name, wrong);
    let orefs: Vec<&str> = opts.iter().map(|s| s.as_str()).collect();
    let n = k.unsigned_abs();
    let why = if k == 0 { "No sharps or flats: C major.".to_string() } else { format!("{} {}: that is {}.", n, if k > 0 { if n == 1 { "sharp" } else { "sharps" } } else if n == 1 { "flat" } else { "flats" }, name) };
    quiz("Which major key has this key signature?", &orefs, ans, &why).score(tre("rw").key(k))
}

pub fn scale_step(root: SpelledNote) -> Step {
    let sc = spell_scale(root, &SCALES[0]);
    let tg: Vec<Vec<u8>> = sc.iter().map(|n| vec![n.midi() as u8]).collect();
    let name = root.pc_name();
    Step::Play(PlayStep {
        flats: None,
        title: format!("{} major scale", name),
        instruction: format!("Play the {} major scale, one octave up. Think about which notes are sharp or flat.", name),
        targets: tg,
        fingers: vec![],
        any_octave: false,
        hints: false,
        score: None,
        any_key: false,
        labels: false,
        tempo: false,
        bpm: 80.0,
        dynamic: None,
    })
}

/// The review tag of a drill question (note name, interval, chord, key signature, scale, letter).
/// Used to schedule spaced review; `None` for steps that are not tracked (rhythm).
pub fn tag_of(step: &Step) -> Option<String> {
    match step {
        Step::Play(p) => {
            if let Some(sc) = &p.score {
                let st = sc.staves.first()?;
                if st.events.len() == 1 && sc.time.is_none() && st.events[0].notes.len() == 1 {
                    let clef = if st.clef == Clef::Bass { "bass" } else { "treble" };
                    return Some(format!("note:{}:{}", clef, st.events[0].notes[0].name()));
                }
                return None;
            }
            if let Some(l) = p.title.strip_prefix("Find ") {
                return Some(format!("letter:{}", l));
            }
            p.title.strip_suffix(" major scale").map(|n| format!("scale:{}", n))
        }
        Step::Quiz(q) => {
            let ans = q.options.get(q.answer)?;
            if q.prompt.contains("interval") {
                Some(format!("interval:{}", ans))
            } else if q.prompt.contains("triad") {
                Some(format!("chord:{}", ans))
            } else if q.prompt.contains("key signature") {
                q.score.as_ref().map(|s| format!("keysig:{}", s.key))
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Build a fresh question for a review tag; `None` if the tag is unknown.
pub fn step_for_tag(tag: &str) -> Option<Step> {
    let (kind, rest) = tag.split_once(':')?;
    match kind {
        "note" => {
            let (clef, name) = rest.split_once(':')?;
            let n = SpelledNote::parse(name)?;
            Some(note_step(if clef == "bass" { Clef::Bass } else { Clef::Treble }, n.diatonic()))
        }
        "letter" => LETTERS.iter().position(|c| c.to_string() == rest).map(letter_step),
        "interval" => INTERVALS.iter().find(|x| x.1 == rest).map(|x| interval_step(x.0, x.1, fastrand::bool())),
        "chord" => CHORD_KINDS.iter().position(|x| x.0 == rest).map(chord_step),
        "keysig" => rest.parse::<i8>().ok().map(keysig_step),
        "scale" => SpelledNote::parse(&format!("{}4", rest)).map(scale_step),
        _ => None,
    }
}

pub fn generate(id: &str) -> Lesson {
    let def = DRILLS.iter().find(|d| d.id == id).unwrap_or(&DRILLS[0]);
    let steps: Vec<Step> = match id {
        "treble" => pick_distinct(28, 40, 10).into_iter().map(|d| note_step(Clef::Treble, d)).collect(),
        "bass" => pick_distinct(16, 28, 10).into_iter().map(|d| note_step(Clef::Bass, d)).collect(),
        "keyfinder" => pick_distinct(0, 6, 10).into_iter().map(|l| letter_step(l as usize)).collect(),
        "interval" => (0..10)
            .map(|_| {
                let (semis, name) = INTERVALS[fastrand::usize(0..INTERVALS.len())];
                interval_step(semis, name, fastrand::bool())
            })
            .collect(),
        "chord" => (0..10).map(|_| chord_step(fastrand::usize(0..4))).collect(),
        "keysig" => pick_distinct(-5, 5, 10).into_iter().map(|k| keysig_step(k as i8)).collect(),
        "rhythm" => {
            let bars = ["q q q q", "h q q", "q q h", "h h", "q rq q q", "q e e q q", "q q e e q", "e e e e h", "q. e q q", "h q rq", "q q q rq", "w"];
            (0..10)
                .map(|_| {
                    let nb = fastrand::usize(1..=2);
                    let dsl = (0..nb).map(|_| bars[fastrand::usize(0..bars.len())]).collect::<Vec<_>>().join(" | ");
                    rhythm("Tap this rhythm", "Listen if you like, then START. Tap SPACE, a piano key or the pad.", &dsl, (4, 4), 80.0)
                })
                .collect()
        }
        _ => {
            // scales
            let roots = ["C4", "G4", "D4", "A4", "F4", "Bb4", "Eb4", "E4", "Ab4", "B4"];
            let mut rs: Vec<&str> = roots.to_vec();
            fastrand::shuffle(&mut rs);
            rs.into_iter().map(|r| scale_step(SpelledNote::parse(r).unwrap())).collect()
        }
    };
    Lesson { id: format!("drill:{}", id), title: def.title.to_string(), minutes: 4, steps }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_drill_has_ten_steps() {
        for d in DRILLS {
            let l = generate(d.id);
            assert_eq!(l.steps.len(), 10, "{}", d.id);
            for s in &l.steps {
                assert!(s.is_interactive());
                if let Step::Quiz(q) = s {
                    assert!(q.answer < q.options.len());
                    assert!(q.clip.is_some() || d.id == "keysig");
                }
            }
        }
    }

    #[test]
    fn tags_roundtrip_through_step_for_tag() {
        for id in ["treble", "bass", "keyfinder", "interval", "chord", "keysig", "scales"] {
            for s in generate(id).steps {
                let tag = tag_of(&s).unwrap_or_else(|| panic!("{} has no tag", id));
                let again = step_for_tag(&tag).unwrap_or_else(|| panic!("no step for {}", tag));
                assert_eq!(tag_of(&again).as_deref(), Some(tag.as_str()));
            }
        }
        assert!(tag_of(&generate("rhythm").steps[0]).is_none());
        assert!(step_for_tag("bogus:1").is_none());
    }
}
