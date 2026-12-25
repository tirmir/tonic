//! Mock theory papers in the style of the ABRSM Grade 1-5 exams.
//!
//! A paper is generated from a seed (same seed, same paper), is worth 75 marks and is marked
//! automatically: multiple choice, "play the answer on the keyboard" and "tap the rhythm".
//! Pass is 50, merit 65, distinction 70. These are mock bands, not official marks.
//!
//! Pure logic, no UI. Answers are worked out with the helpers in music.rs; `verify` re-derives
//! each question's answer independently and is used by the tests.

use crate::music::*;
use crate::score::{Clef, Event, Score, Staff};
use fastrand::Rng;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const TOTAL_MARKS: u32 = 75;
pub const PASS: u32 = 50;
pub const MERIT: u32 = 65;
pub const DISTINCTION: u32 = 70;
/// Minutes allowed in the timed full paper (the real exam is about two hours).
pub const FULL_MINUTES: u32 = 120;
pub const MINI_MINUTES: u32 = 15;

// ------------------------------------------------------------------ model

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord, Hash)]
pub enum Section {
    Rhythm,
    Pitch,
    Keys,
    Intervals,
    Chords,
    Terms,
    Transposition,
    Context,
}

impl Section {
    pub fn label(self) -> &'static str {
        match self {
            Section::Rhythm => "RHYTHM & METRE",
            Section::Pitch => "PITCH & CLEFS",
            Section::Keys => "KEYS & SCALES",
            Section::Intervals => "INTERVALS",
            Section::Chords => "CHORDS & CADENCES",
            Section::Terms => "TERMS & SIGNS",
            Section::Transposition => "TRANSPOSITION",
            Section::Context => "MUSIC IN CONTEXT",
        }
    }
    pub fn short(self) -> &'static str {
        match self {
            Section::Rhythm => "RHYTHM",
            Section::Pitch => "PITCH",
            Section::Keys => "KEYS",
            Section::Intervals => "INTERVALS",
            Section::Chords => "CHORDS",
            Section::Terms => "TERMS",
            Section::Transposition => "TRANSPOSE",
            Section::Context => "CONTEXT",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum PlayMode {
    /// The notes in this order.
    Seq,
    /// The same pitch classes in any order; `bass_pc` = required lowest note (inversions).
    Set { bass_pc: Option<u8> },
}

#[derive(Clone, Debug)]
pub enum QKind {
    Choice { options: Vec<String>, answer: usize },
    /// Play on the keyboard. `answer` is the text shown in the marked paper.
    Play { targets: Vec<u8>, mode: PlayMode, answer: String },
    /// Tap this rhythm after a count-in.
    Tap { score: Score, bpm: f32 },
}

/// What an independent check can recompute (used by tests and `verify`).
#[derive(Clone, Debug)]
pub enum Fact {
    None,
    NoteName { clef: Clef, note: SpelledNote },
    TimeSig,
    KeySig { fifths: i8, minor: bool },
    Interval { lo: SpelledNote, hi: SpelledNote, quality: bool },
    Value { beats: f32 },
    CompleteBar { missing: f32 },
    Term { term: &'static str, reverse: bool },
    Triad { notes: Vec<SpelledNote>, want: TriadAsk },
    Equiv { num: f32, den: f32 },
    Scale { root: SpelledNote, def: usize, descending: bool },
    Transpose { semis: i32 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TriadAsk {
    Key,
    Inversion,
}

#[derive(Clone, Debug)]
pub struct Question {
    pub section: Section,
    /// Grade at which the topic is first examined.
    pub grade: u8,
    pub marks: u32,
    pub prompt: String,
    pub score: Option<Score>,
    pub hide_time: bool,
    pub kind: QKind,
    pub explain: String,
    /// Lesson to revise (course lesson id, e.g. "7.1").
    pub revise: &'static str,
    /// Spaced-review tag (see drills::tag_of) when the question maps to one.
    pub tag: Option<String>,
    /// Most sharps or flats in any key used.
    pub acc_max: u8,
    pub fact: Fact,
}

impl Question {
    pub fn is_play(&self) -> bool {
        matches!(self.kind, QKind::Play { .. })
    }
    pub fn is_tap(&self) -> bool {
        matches!(self.kind, QKind::Tap { .. })
    }
    /// The correct answer as text (for the marked paper).
    pub fn answer_text(&self) -> String {
        match &self.kind {
            QKind::Choice { options, answer } => options[*answer].clone(),
            QKind::Play { answer, .. } => answer.clone(),
            QKind::Tap { bpm, .. } => format!("Tap the rhythm shown, at {} beats a minute.", *bpm as i32),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Paper {
    pub grade: u8,
    pub seed: u64,
    pub mini: bool,
    pub questions: Vec<Question>,
}

impl Paper {
    pub fn total_marks(&self) -> u32 {
        self.questions.iter().map(|q| q.marks).sum()
    }
    /// Sections in paper order.
    pub fn sections(&self) -> Vec<Section> {
        let mut v: Vec<Section> = Vec::new();
        for q in &self.questions {
            if !v.contains(&q.section) {
                v.push(q.section);
            }
        }
        v
    }
    pub fn minutes(&self) -> u32 {
        if self.mini {
            MINI_MINUTES
        } else {
            FULL_MINUTES
        }
    }
    pub fn title(&self) -> String {
        format!("GRADE {} {}", self.grade, if self.mini { "MINI PAPER" } else { "MOCK PAPER" })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    Choice(usize),
    /// Notes played, in order.
    Play(Vec<u8>),
    /// Tap times in seconds from the first beat of the rhythm.
    Tap(Vec<f64>),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Band {
    Distinction,
    Merit,
    Pass,
    Below,
}

impl Band {
    pub fn label(self) -> &'static str {
        match self {
            Band::Distinction => "DISTINCTION",
            Band::Merit => "MERIT",
            Band::Pass => "PASS",
            Band::Below => "BELOW PASS",
        }
    }
}

pub fn band(total: u32) -> Band {
    if total >= DISTINCTION {
        Band::Distinction
    } else if total >= MERIT {
        Band::Merit
    } else if total >= PASS {
        Band::Pass
    } else {
        Band::Below
    }
}

#[derive(Clone, Debug)]
pub struct Outcome {
    pub total: u32,
    pub max: u32,
    pub per_section: Vec<(Section, u32, u32)>,
    /// Marks per question.
    pub marks: Vec<u32>,
    pub band: Band,
}

// ------------------------------------------------------------------ marking

/// Largest pitch-class-set / sequence comparison for "play" questions: the last `n` notes played.
pub fn play_correct(targets: &[u8], mode: &PlayMode, played: &[u8]) -> bool {
    let n = targets.len();
    if n == 0 || played.len() < n {
        return false;
    }
    let tail = &played[played.len() - n..];
    match mode {
        PlayMode::Seq => tail == targets,
        PlayMode::Set { bass_pc } => {
            let mut a: Vec<u8> = tail.iter().map(|m| m % 12).collect();
            let mut b: Vec<u8> = targets.iter().map(|m| m % 12).collect();
            a.sort();
            a.dedup();
            b.sort();
            b.dedup();
            if a != b {
                return false;
            }
            match bass_pc {
                Some(pc) => tail.iter().min().map(|m| m % 12) == Some(*pc),
                None => true,
            }
        }
    }
}

/// Click unit in quarter-note beats (compound time clicks on the dotted quarter).
pub fn click_unit(s: &Score) -> f32 {
    match s.time {
        Some((n, d)) if d == 8 && n % 3 == 0 => 1.5,
        Some((_, 8)) => 0.5,
        Some((_, 2)) => 2.0,
        _ => 1.0,
    }
}

pub fn clicks_per_bar(s: &Score) -> u32 {
    match s.time {
        Some((n, d)) => ((n as f32 * 4.0 / d as f32) / click_unit(s)).round().max(1.0) as u32,
        None => 4,
    }
}

/// (percent of notes tapped in time, extra taps)
pub fn tap_result(score: &Score, bpm: f32, taps: &[f64]) -> (u32, usize) {
    let spb = 60.0 / bpm as f64;
    let tol = (0.150f64).max(0.2 * spb);
    let exp: Vec<f64> = score.onsets().iter().map(|o| o.start as f64 * spb).collect();
    let mut t: Vec<f64> = taps.iter().cloned().filter(|&x| x > -tol).collect();
    t.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mut used = vec![false; t.len()];
    let mut hits = 0;
    for e in &exp {
        let mut best: Option<(usize, f64)> = None;
        for (j, x) in t.iter().enumerate() {
            if used[j] {
                continue;
            }
            let d = (x - e).abs();
            if d <= tol && best.map(|b| d < b.1).unwrap_or(true) {
                best = Some((j, d));
            }
        }
        if let Some((j, _)) = best {
            used[j] = true;
            hits += 1;
        }
    }
    let extra = used.iter().filter(|u| !**u).count();
    let pct = if exp.is_empty() { 100 } else { (hits as f32 * 100.0 / exp.len() as f32).round() as u32 };
    (pct, extra)
}

pub fn mark(q: &Question, a: Option<&Answer>) -> u32 {
    match (&q.kind, a) {
        (QKind::Choice { answer, .. }, Some(Answer::Choice(i))) => {
            if i == answer {
                q.marks
            } else {
                0
            }
        }
        (QKind::Play { targets, mode, .. }, Some(Answer::Play(p))) => {
            if play_correct(targets, mode, p) {
                q.marks
            } else {
                0
            }
        }
        (QKind::Tap { score, bpm }, Some(Answer::Tap(t))) => {
            let (pct, extra) = tap_result(score, *bpm, t);
            if pct >= 80 && extra <= 2 {
                q.marks
            } else if pct >= 60 {
                q.marks / 2
            } else {
                0
            }
        }
        _ => 0,
    }
}

pub fn grade_paper(paper: &Paper, answers: &[Option<Answer>]) -> Outcome {
    let mut per: Vec<(Section, u32, u32)> = paper.sections().into_iter().map(|s| (s, 0, 0)).collect();
    let mut marks = Vec::new();
    let mut total = 0;
    for (i, q) in paper.questions.iter().enumerate() {
        let m = mark(q, answers.get(i).and_then(|a| a.as_ref()));
        marks.push(m);
        total += m;
        if let Some(e) = per.iter_mut().find(|e| e.0 == q.section) {
            e.1 += m;
            e.2 += q.marks;
        }
    }
    Outcome { total, max: paper.total_marks(), per_section: per, marks, band: band(total) }
}

// ------------------------------------------------------------------ records

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct ExamLog {
    pub grade: u8,
    pub mini: bool,
    pub score: u32,
    pub day: i64,
    pub secs: u32,
}

impl Default for ExamLog {
    fn default() -> Self {
        ExamLog { grade: 1, mini: false, score: 0, day: 0, secs: 0 }
    }
}

/// Saved in progress.json.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct ExamRecords {
    /// Best mark per paper type: "g3" (full) or "g3m" (mini).
    pub best: BTreeMap<String, u32>,
    pub attempts: BTreeMap<String, u32>,
    /// The latest results, oldest first (capped).
    pub history: Vec<ExamLog>,
}

fn rec_key(grade: u8, mini: bool) -> String {
    format!("g{}{}", grade, if mini { "m" } else { "" })
}

impl ExamRecords {
    pub fn record(&mut self, grade: u8, mini: bool, score: u32, day: i64, secs: u32) {
        let k = rec_key(grade, mini);
        let e = self.best.entry(k.clone()).or_insert(0);
        if score > *e {
            *e = score;
        }
        *self.attempts.entry(k).or_insert(0) += 1;
        self.history.push(ExamLog { grade, mini, score, day, secs });
        if self.history.len() > 40 {
            self.history.remove(0);
        }
    }
    pub fn best_for(&self, grade: u8, mini: bool) -> Option<u32> {
        self.best.get(&rec_key(grade, mini)).copied()
    }
    pub fn attempts_for(&self, grade: u8, mini: bool) -> u32 {
        self.attempts.get(&rec_key(grade, mini)).copied().unwrap_or(0)
    }
}

// ------------------------------------------------------------------ helpers

/// Largest key signature (sharps or flats) allowed at each grade.
pub fn acc_limit(grade: u8) -> u8 {
    [2, 3, 4, 5, 6][(grade.clamp(1, 5) - 1) as usize]
}

/// Grade at which a key (as fifths) first appears.
pub fn key_grade(f: i8) -> u8 {
    match f {
        0 | 1 | 2 | -1 => 1,
        -2 | -3 | 3 => 2,
        4 | -4 => 3,
        5 | -5 => 4,
        _ => 5,
    }
}

/// Major keys (as fifths) examined at a grade.
pub fn major_pool(grade: u8) -> Vec<i8> {
    match grade {
        1 => vec![0, 1, 2, -1],
        2 => (-3..=3).collect(),
        3 => (-4..=4).collect(),
        4 => (-5..=5).collect(),
        _ => (-6..=6).collect(),
    }
}

/// Minor keys (as the fifths of the key signature) examined at a grade; none at grade 1.
pub fn minor_pool(grade: u8) -> Vec<i8> {
    match grade {
        0 | 1 => vec![],
        2 => vec![0, 1, -1],
        3 => (-4..=4).collect(),
        4 => (-5..=5).collect(),
        _ => (-6..=6).collect(),
    }
}

pub fn major_tonic(f: i8) -> SpelledNote {
    tonic_for_fifths(f)
}

pub fn minor_tonic(f: i8) -> SpelledNote {
    let mut t = tonic_for_fifths(f).spell_above(9, 5);
    t.octave -= 1;
    while t.midi() < 60 {
        t.octave += 1;
    }
    t
}

pub fn key_name(f: i8, minor: bool) -> String {
    if minor {
        format!("{} minor", minor_key_name(f))
    } else {
        format!("{} major", major_key_name(f))
    }
}

fn pick<T: Clone>(rng: &mut Rng, v: &[T]) -> T {
    v[rng.usize(..v.len())].clone()
}

/// Correct answer plus distractors (deduplicated), shuffled; at most four options.
fn options(rng: &mut Rng, correct: &str, wrong: Vec<String>) -> (Vec<String>, usize) {
    let mut w: Vec<String> = Vec::new();
    for x in wrong {
        if x != correct && !w.contains(&x) {
            w.push(x);
        }
    }
    rng.shuffle(&mut w);
    w.truncate(3);
    let mut opts = vec![correct.to_string()];
    opts.extend(w);
    rng.shuffle(&mut opts);
    let ans = opts.iter().position(|o| o == correct).unwrap();
    (opts, ans)
}

fn qb(section: Section, grade: u8, prompt: &str, revise: &'static str) -> Question {
    Question {
        section,
        grade,
        marks: 1,
        prompt: prompt.to_string(),
        score: None,
        hide_time: false,
        kind: QKind::Choice { options: vec![], answer: 0 },
        explain: String::new(),
        revise,
        tag: None,
        acc_max: 0,
        fact: Fact::None,
    }
}

#[allow(clippy::too_many_arguments)]
fn choice(rng: &mut Rng, mut q: Question, correct: &str, wrong: Vec<String>, explain: &str) -> Option<Question> {
    let (opts, ans) = options(rng, correct, wrong);
    if opts.len() < 3 {
        return None;
    }
    q.kind = QKind::Choice { options: opts, answer: ans };
    q.explain = explain.to_string();
    Some(q)
}

fn white(dia: i32, acc: i8) -> SpelledNote {
    SpelledNote::new(dia.rem_euclid(7) as u8, acc, dia.div_euclid(7) as i8)
}

fn midis(notes: &[SpelledNote]) -> Vec<u8> {
    notes.iter().map(|n| n.midi() as u8).collect()
}

fn names(notes: &[SpelledNote]) -> String {
    notes.iter().map(|n| n.pc_name()).collect::<Vec<_>>().join(" ")
}

fn names_oct(notes: &[SpelledNote]) -> String {
    notes.iter().map(|n| n.name()).collect::<Vec<_>>().join(" ")
}

fn midi_names(m: &[u8]) -> String {
    m.iter().map(|&x| midi_name(x as i32, false)).collect::<Vec<_>>().join(" ")
}

/// Name of the n-th degree note above `tonic` in a scale (degree 0 = tonic, up to 13).
fn degree_note(tonic: SpelledNote, def: &ScaleDef, d: usize) -> SpelledNote {
    let (s, st) = def.degrees[d % 7];
    let oct = (d / 7) as i32;
    tonic.spell_above(s + 12 * oct, st + 7 * oct)
}

fn triad_on(tonic: SpelledNote, def: &ScaleDef, d: usize) -> Vec<SpelledNote> {
    vec![degree_note(tonic, def, d), degree_note(tonic, def, d + 2), degree_note(tonic, def, d + 4)]
}

/// "D minor", "B diminished" ... from three notes in root position.
pub fn triad_name(n: &[SpelledNote]) -> String {
    let third = n[1].midi() - n[0].midi();
    let fifth = n[2].midi() - n[0].midi();
    let q = match (third, fifth) {
        (4, 7) => "major",
        (3, 7) => "minor",
        (3, 6) => "diminished",
        (4, 8) => "augmented",
        _ => "?",
    };
    format!("{} {}", n[0].pc_name(), q)
}

/// Keep a triad near the tonic (so it sits on the staff): drop it an octave if it starts well above.
fn close_voicing(mut t: Vec<SpelledNote>, tonic: SpelledNote) -> Vec<SpelledNote> {
    if t[0].midi() >= tonic.midi() + 5 {
        for n in t.iter_mut() {
            n.octave -= 1;
        }
    }
    t
}

pub fn number_label(steps: i32) -> String {
    match steps {
        0 => "Unison".into(),
        1 => "2nd".into(),
        2 => "3rd".into(),
        3 => "4th".into(),
        4 => "5th".into(),
        5 => "6th".into(),
        6 => "7th".into(),
        7 => "Octave".into(),
        n => format!("{}th", n + 1),
    }
}

/// "Major 3rd", "Perfect 5th", "Augmented 4th", "Minor 10th" ... from letter steps and semitones.
pub fn interval_label(steps: i32, semis: i32) -> String {
    let simple = steps % 7;
    let oct = steps / 7;
    let base = [0, 2, 4, 5, 7, 9, 11][simple as usize] + 12 * oct;
    let diff = semis - base;
    let perfect = matches!(simple, 0 | 3 | 4);
    let q = if steps == 7 && semis == 12 {
        return "Perfect octave".into();
    } else if perfect {
        match diff {
            0 => "Perfect",
            1 => "Augmented",
            -1 => "Diminished",
            _ => "?",
        }
    } else {
        match diff {
            0 => "Major",
            -1 => "Minor",
            1 => "Augmented",
            -2 => "Diminished",
            _ => "?",
        }
    };
    format!("{} {}", q, number_label(steps))
}

fn value_name(beats: f32) -> &'static str {
    let b = (beats * 1000.0).round() as i32;
    match b {
        4000 => "Whole note (semibreve)",
        3000 => "Dotted half note (dotted minim)",
        2000 => "Half note (minim)",
        1500 => "Dotted quarter note (dotted crotchet)",
        1000 => "Quarter note (crotchet)",
        750 => "Dotted eighth note (dotted quaver)",
        500 => "Eighth note (quaver)",
        250 => "Sixteenth note (semiquaver)",
        _ => "?",
    }
}

fn rest_name(beats: f32) -> &'static str {
    let b = (beats * 1000.0).round() as i32;
    match b {
        4000 => "Whole rest (semibreve rest)",
        2000 => "Half rest (minim rest)",
        1000 => "Quarter rest (crotchet rest)",
        500 => "Eighth rest (quaver rest)",
        250 => "Sixteenth rest (semiquaver rest)",
        _ => "?",
    }
}

fn dur_token(b: f32) -> &'static str {
    match (b * 1000.0).round() as i32 {
        4000 => "w",
        3000 => "h.",
        2000 => "h",
        1500 => "q.",
        1000 => "q",
        750 => "e.",
        500 => "e",
        250 => "s",
        _ => "q",
    }
}

fn frac(n: u8, d: u8) -> String {
    format!("{}/{}", n, d)
}

fn bar_len_of(n: u8, d: u8) -> f32 {
    n as f32 * 4.0 / d as f32
}

// ------------------------------------------------------------------ rhythm generators

/// Time signatures examined at a grade.
fn time_pool(grade: u8) -> Vec<(u8, u8)> {
    match grade {
        1 | 2 => vec![(2, 4), (3, 4), (4, 4)],
        3 => vec![(2, 4), (3, 4), (4, 4), (6, 8), (9, 8), (12, 8)],
        4 => vec![(2, 4), (3, 4), (4, 4), (6, 8), (9, 8), (12, 8), (3, 2)],
        _ => vec![(2, 4), (3, 4), (4, 4), (6, 8), (9, 8), (12, 8), (3, 2), (5, 4), (5, 8), (7, 8)],
    }
}

/// One bar of tokens (rhythm DSL) that adds up exactly to the bar length.
fn fill_bar(rng: &mut Rng, n: u8, d: u8, grade: u8, rests: bool) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if d == 8 {
        // groups of three eighths (a pair at the end of 5/8 and 7/8)
        let groups: Vec<u8> = match n {
            5 => if rng.bool() { vec![3, 2] } else { vec![2, 3] },
            7 => vec![3, 2, 2],
            _ => vec![3; (n / 3) as usize],
        };
        for g in groups {
            let opts: Vec<&str> = if g == 3 { vec!["q.", "e e e", "q e", "e q"] } else { vec!["q", "e e"] };
            out.push(pick(rng, &opts).to_string());
        }
        return out;
    }
    let mut rem = bar_len_of(n, d);
    while rem > 0.01 {
        let mut c: Vec<(&str, f32, u32)> = Vec::new();
        if d == 2 {
            c.push(("h", 2.0, 4));
            c.push(("q q", 2.0, 3));
            if rem >= 4.0 {
                c.push(("w", 4.0, 1));
            }
        } else {
            c.push(("q", 1.0, 5));
            if rem >= 2.0 {
                c.push(("h", 2.0, 3));
                if grade >= 2 {
                    c.push(("q. e", 2.0, 2));
                }
            }
            c.push(("e e", 1.0, 3));
            if rem >= 3.0 {
                c.push(("h.", 3.0, 1));
            }
            if rem >= 4.0 {
                c.push(("w", 4.0, 1));
            }
            if rests && rem >= 1.0 {
                c.push(("rq", 1.0, 1));
            }
        }
        let c: Vec<&(&str, f32, u32)> = c.iter().filter(|x| x.1 <= rem + 0.001).collect();
        let total: u32 = c.iter().map(|x| x.2).sum();
        let mut r = rng.u32(..total);
        let mut chosen = c[0];
        for x in &c {
            if r < x.2 {
                chosen = x;
                break;
            }
            r -= x.2;
        }
        out.push(chosen.0.to_string());
        rem -= chosen.1;
    }
    out
}

fn rhythm_score(rng: &mut Rng, n: u8, d: u8, bars: usize, grade: u8, rests: bool) -> Score {
    let mut toks: Vec<String> = Vec::new();
    for i in 0..bars {
        if i > 0 {
            toks.push("|".into());
        }
        toks.extend(fill_bar(rng, n, d, grade, rests));
    }
    Score::new(Clef::Rhythm, &toks.join(" ")).time(n, d)
}

fn gen_timesig(rng: &mut Rng, grade: u8) -> Option<Question> {
    let pool = time_pool(grade);
    let (n, d) = pick(rng, &pool);
    let len = bar_len_of(n, d);
    let sc = rhythm_score(rng, n, d, 3, grade, false);
    let wrong: Vec<String> = pool.iter().filter(|&&(a, b)| (bar_len_of(a, b) - len).abs() > 0.01).map(|&(a, b)| frac(a, b)).collect();
    let g = match (n, d) {
        (2 | 3 | 4, 4) => 1,
        (6 | 9 | 12, 8) => 3,
        (3, 2) => 4,
        _ => 5,
    };
    let mut q = qb(Section::Rhythm, g, "Which time signature is missing from this rhythm?", match (n, d) { (6 | 9 | 12, 8) => "13.5", (5, _) | (7, _) | (3, 2) => "13.7", _ => "2.3" });
    q.score = Some(sc);
    q.hide_time = true;
    q.fact = Fact::TimeSig;
    let why = format!("Every bar adds up to {} quarter-note beats: that is {}.", len, frac(n, d));
    choice(rng, q, &frac(n, d), wrong, &why)
}

fn gen_complete_bar(rng: &mut Rng, grade: u8) -> Option<Question> {
    let pool: Vec<(u8, u8)> = time_pool(grade).into_iter().filter(|&(n, d)| (d == 4 && n <= 4) || (d == 8 && n == 6)).collect();
    let (n, d) = pick(rng, &pool);
    let len = bar_len_of(n, d);
    // the missing value
    let vals: Vec<f32> = [4.0f32, 3.0, 2.0, 1.5, 1.0, 0.5].iter().copied().filter(|&v| v < len && (grade >= 2 || v != 1.5 && v != 0.5 || d == 8)).collect();
    let v = pick(rng, &vals);
    let mut toks: Vec<String> = Vec::new();
    toks.extend(fill_bar(rng, n, d, grade, false));
    toks.push("|".into());
    // second bar: partial, the missing value left out
    let mut part = len - v;
    while part > 0.01 {
        let cands: Vec<f32> = [3.0f32, 2.0, 1.5, 1.0, 0.5].iter().copied().filter(|&x| x <= part + 0.001 && (x != 1.5 || d == 8 || grade >= 2)).collect();
        let x = pick(rng, &cands);
        toks.push(dur_token(x).to_string());
        part -= x;
    }
    let sc = Score::new(Clef::Rhythm, &toks.join(" ")).time(n, d);
    let all = [4.0f32, 3.0, 2.0, 1.5, 1.0, 0.5];
    let wrong: Vec<String> = all.iter().filter(|&&x| (x - v).abs() > 0.01).map(|&x| value_name(x).to_string()).collect();
    let mut q = qb(Section::Rhythm, 1, "Which single note completes the last bar?", "2.3");
    q.score = Some(sc);
    q.fact = Fact::CompleteBar { missing: v };
    let why = format!("The bar needs {} beats and has {} so far: a {} fills the gap.", len, len - v, value_name(v).to_lowercase());
    choice(rng, q, value_name(v), wrong, &why)
}

fn gen_value_name(rng: &mut Rng, grade: u8) -> Option<Question> {
    let rest = rng.bool();
    if rest {
        let mut vals = vec![4.0f32, 2.0, 1.0, 0.5];
        if grade >= 2 {
            vals.push(0.25);
        }
        let v = pick(rng, &vals);
        let mut q = qb(Section::Rhythm, 1, "Name this rest.", "2.5");
        q.score = Some(Score::new(Clef::Treble, &format!("r{}", dur_token(v))).no_time());
        q.fact = Fact::Value { beats: -v };
        let wrong: Vec<String> = vals.iter().filter(|&&x| x != v).map(|&x| rest_name(x).to_string()).collect();
        choice(rng, q, rest_name(v), wrong, &format!("That is a {}.", rest_name(v).to_lowercase()))
    } else {
        let mut vals = vec![4.0f32, 2.0, 1.0, 0.5];
        if grade >= 2 {
            vals.extend([3.0, 1.5, 0.25]);
        }
        let v = pick(rng, &vals);
        let note = pick(rng, &["E4", "G4", "B4", "D5", "C5", "F4"]);
        let mut q = qb(Section::Rhythm, if v == 3.0 || v == 1.5 { 2 } else { 1 }, "Name this note value.", if v == 3.0 { "2.4" } else { "2.2" });
        q.score = Some(Score::new(Clef::Treble, &format!("{}{}", note, dur_token(v))).no_time());
        q.fact = Fact::Value { beats: v };
        let wrong: Vec<String> = vals.iter().filter(|&&x| x != v).map(|&x| value_name(x).to_string()).collect();
        choice(rng, q, value_name(v), wrong, &format!("That is a {}.", value_name(v).to_lowercase()))
    }
}

fn gen_equiv(rng: &mut Rng, grade: u8) -> Option<Question> {
    // (written value, beats, counted in, beats, min grade, revise)
    let mut pool: Vec<(&str, f32, &str, f32, u8, &'static str)> = vec![
        ("a half note (minim)", 2.0, "quarter notes (crotchets)", 1.0, 1, "2.2"),
        ("a whole note (semibreve)", 4.0, "quarter notes (crotchets)", 1.0, 1, "2.2"),
        ("a dotted half note (dotted minim)", 3.0, "quarter notes (crotchets)", 1.0, 1, "2.4"),
        ("a quarter note (crotchet)", 1.0, "eighth notes (quavers)", 0.5, 1, "10.1"),
        ("a dotted quarter note (dotted crotchet)", 1.5, "eighth notes (quavers)", 0.5, 2, "10.2"),
        ("a half note (minim)", 2.0, "eighth notes (quavers)", 0.5, 2, "10.1"),
    ];
    if grade >= 3 {
        pool.push(("a dotted eighth note (dotted quaver)", 0.75, "sixteenth notes (semiquavers)", 0.25, 3, "13.2"));
        pool.push(("a quarter note (crotchet)", 1.0, "sixteenth notes (semiquavers)", 0.25, 3, "13.1"));
        pool.push(("a dotted half note (dotted minim)", 3.0, "eighth notes (quavers)", 0.5, 3, "10.2"));
    }
    if grade >= 4 {
        pool.push(("a double-dotted half note", 3.5, "eighth notes (quavers)", 0.5, 4, "13.7"));
        pool.push(("a double-dotted quarter note", 1.75, "sixteenth notes (semiquavers)", 0.25, 4, "13.7"));
        pool.push(("a breve", 8.0, "half notes (minims)", 2.0, 4, "13.7"));
    }
    let pool: Vec<_> = pool.into_iter().filter(|x| x.4 <= grade).collect();
    let (w, wb, c, cb, g, rev) = pick(rng, &pool);
    let n = (wb / cb).round() as i32;
    let mut q = qb(Section::Rhythm, g, &format!("How many {} equal {}?", c, w), rev);
    q.fact = Fact::Equiv { num: wb, den: cb };
    let wrong: Vec<String> = [n - 2, n - 1, n + 1, n + 2, n * 2, n + 3].iter().filter(|&&x| x > 0).map(|x| x.to_string()).collect();
    choice(rng, q, &n.to_string(), wrong, &format!("{} lasts {} beats and one of these notes lasts {}: {} of them.", w, wb, cb, n))
}

fn gen_triplet(rng: &mut Rng, _grade: u8) -> Option<Question> {
    let variants = [
        ("How many triplet eighth notes (quavers) fit in one quarter-note (crotchet) beat?", "3", vec!["2", "4", "6"], "Three in the time of two eighths: three to a beat."),
        ("A triplet puts three notes into the time normally taken by how many of the same notes?", "2", vec!["3", "4", "1"], "Three in the space of two."),
        ("Three quarter-note (crotchet) triplets last the same as which notes?", "A half note", vec!["A whole note", "Three quarter notes", "A dotted half note"], "Three quarter triplets fill the time of two quarters: one half note."),
    ];
    let (p, c, w, e) = variants[rng.usize(..variants.len())].clone();
    let q = qb(Section::Rhythm, 2, p, "13.3");
    choice(rng, q, c, w.iter().map(|s| s.to_string()).collect(), e)
}

fn gen_beats(rng: &mut Rng, grade: u8) -> Option<Question> {
    if grade >= 5 && rng.bool() {
        let irregular = ["5/4", "7/4", "5/8", "7/8"];
        let regular = ["2/4", "3/4", "4/4", "6/8", "9/8", "12/8"];
        let c = pick(rng, &irregular);
        let q = qb(Section::Rhythm, 5, "Which of these is an irregular (asymmetrical) time signature?", "13.7");
        return choice(rng, q, c, regular.iter().map(|s| s.to_string()).collect(), "5 and 7 beats cannot be split into equal groups of 2, 3 or 4: they are irregular.");
    }
    if rng.bool() {
        let c = pick(rng, &["6/8", "9/8", "12/8"]);
        let q = qb(Section::Rhythm, 3, "Which of these is a compound time signature?", "10.3");
        return choice(rng, q, c, ["2/4", "3/4", "4/4", "2/2"].iter().map(|s| s.to_string()).collect(), "Compound time has beats that divide into three: the top number is 6, 9 or 12.");
    }
    let (sig, beats) = pick(rng, &[("6/8", 2), ("9/8", 3), ("12/8", 4)]);
    let q = qb(Section::Rhythm, 3, &format!("How many beats are there in a bar of {}? (count the beat as a dotted quarter note)", sig), "13.5");
    let wrong: Vec<String> = [2, 3, 4, 6, 9, 12].iter().filter(|&&x| x != beats).map(|x| x.to_string()).collect();
    choice(rng, q, &beats.to_string(), wrong, &format!("{}: divide the top number by three to get {} beats.", sig, beats))
}

fn gen_tap(rng: &mut Rng, grade: u8) -> Option<Question> {
    let pool: Vec<(u8, u8)> = match grade {
        1 => vec![(4, 4), (3, 4), (2, 4)],
        2 => vec![(4, 4), (3, 4), (2, 4)],
        _ => vec![(4, 4), (3, 4), (6, 8), (2, 4)],
    };
    let (n, d) = pick(rng, &pool);
    let bars = if n * 4 / d >= 4 { 2 } else { 3 };
    let sc = rhythm_score(rng, n, d, bars, grade, grade >= 2);
    let bpm = if d == 8 { 66.0 } else { 72.0 };
    let mut q = qb(Section::Rhythm, if d == 8 { 3 } else { 1 }, "Tap this rhythm after the count-in. Tap every note, keep a steady beat.", if d == 8 { "10.3" } else { "2.2" });
    q.kind = QKind::Tap { score: sc.clone(), bpm };
    q.score = Some(sc);
    q.explain = "Each note should be tapped on its beat; rests stay silent.".into();
    Some(q)
}

// ------------------------------------------------------------------ pitch generators

fn clef_name(c: Clef) -> &'static str {
    match c {
        Clef::Treble => "treble clef",
        Clef::Bass => "bass clef",
        Clef::Alto => "alto clef",
        Clef::Tenor => "tenor clef",
        Clef::Rhythm => "rhythm",
    }
}

fn clef_revise(c: Clef) -> &'static str {
    match c {
        Clef::Treble => "3.1",
        Clef::Bass => "3.2",
        _ => "12.3",
    }
}

fn clef_grade(c: Clef) -> u8 {
    match c {
        Clef::Alto => 3,
        Clef::Tenor => 5,
        _ => 1,
    }
}

fn clefs_for(grade: u8) -> Vec<Clef> {
    let mut v = vec![Clef::Treble, Clef::Bass];
    if grade >= 3 {
        v.push(Clef::Alto);
        v.push(Clef::Treble);
        v.push(Clef::Bass);
    }
    if grade >= 5 {
        v.push(Clef::Tenor);
    }
    v
}

fn note_options(rng: &mut Rng, n: SpelledNote) -> (String, Vec<String>) {
    let correct = n.pc_name();
    let mut wrong: Vec<String> = Vec::new();
    for d in [-1i32, 1, -2, 2] {
        let l = (n.letter as i32 + d).rem_euclid(7) as u8;
        wrong.push(SpelledNote::new(l, n.acc, n.octave).pc_name());
    }
    if n.acc != 0 {
        wrong.push(SpelledNote::new(n.letter, 0, n.octave).pc_name());
        wrong.push(SpelledNote::new(n.letter, -n.acc, n.octave).pc_name());
    } else {
        wrong.push(SpelledNote::new(n.letter, 1, n.octave).pc_name());
    }
    rng.shuffle(&mut wrong);
    (correct, wrong)
}

/// Name the note on the staff. `ledger` forces notes outside the five lines.
fn gen_note_name(rng: &mut Rng, grade: u8, ledger: bool, force: Option<Clef>) -> Option<Question> {
    let clef = force.unwrap_or_else(|| pick(rng, &clefs_for(grade)));
    let bottom = crate::staff_view::clef_bottom_dia(clef);
    let treble_bass = matches!(clef, Clef::Treble | Clef::Bass);
    let (lo, hi) = match (grade, treble_bass) {
        (1, _) => (-1, 9),
        (2, _) => (-4, 12),
        (_, true) => (-6, 14),
        (_, false) => (-3, 11),
    };
    let cands: Vec<i32> = (lo..=hi).filter(|&p| (p <= -2 || p >= 10) == ledger).collect();
    if cands.is_empty() {
        return None;
    }
    let pos = pick(rng, &cands);
    let acc = if rng.u8(..10) < 3 { if rng.bool() { 1 } else { -1 } } else { 0 };
    let note = white(bottom + pos, acc);
    let (c, wrong) = note_options(rng, note);
    let ledger_n = if pos < 0 { (-pos) / 2 } else if pos > 8 { (pos - 8) / 2 } else { 0 };
    let g = clef_grade(clef).max(if ledger_n > 0 { 2 } else { 1 });
    let rev = if ledger_n > 0 { "12.1" } else { clef_revise(clef) };
    let mut q = qb(Section::Pitch, g, &format!("Name this note. It is written in the {}.", clef_name(clef)), rev);
    q.score = Some(Score::from_notes(clef, &[note], 4.0));
    q.fact = Fact::NoteName { clef, note };
    if matches!(clef, Clef::Treble | Clef::Bass) && acc == 0 && ledger_n == 0 {
        q.tag = Some(format!("note:{}:{}", if clef == Clef::Bass { "bass" } else { "treble" }, note.name()));
    }
    let why = format!("In the {} this is {}.", clef_name(clef), note.pc_name());
    choice(rng, q, &c, wrong, &why)
}

fn gen_clef_name(rng: &mut Rng, grade: u8) -> Option<Question> {
    let clefs: Vec<Clef> = clefs_for(grade);
    let c = pick(rng, &clefs);
    let anchor = match c {
        Clef::Treble => "G4w",
        Clef::Bass => "F3w",
        Clef::Alto => "C4w",
        _ => "C4w",
    };
    let mut q = qb(Section::Pitch, clef_grade(c), "What is the name of this clef?", clef_revise(c));
    q.score = Some(Score::new(c, anchor).no_time());
    let mut wrong: Vec<String> = vec!["Treble clef".into(), "Bass clef".into()];
    if grade >= 3 {
        wrong.push("Alto clef".into());
    }
    if grade >= 5 {
        wrong.push("Tenor clef".into());
    }
    let mut cap = clef_name(c).to_string();
    cap = format!("{}{}", cap[..1].to_uppercase(), &cap[1..]);
    choice(rng, q, &cap, wrong, "Look at where the clef sign sits: it marks a particular note on the staff.")
}

fn gen_semitone(rng: &mut Rng, _grade: u8) -> Option<Question> {
    // naturals only so that the answer is unique
    let cases: [(&str, &str, &str, &str); 14] = [
        ("semitone above", "E", "F", "E to F is a half step."),
        ("semitone above", "B", "C", "B to C is a half step."),
        ("semitone below", "F", "E", "F to E is a half step."),
        ("semitone below", "C", "B", "C to B is a half step."),
        ("tone above", "C", "D", "C to D is two half steps: a tone."),
        ("tone above", "D", "E", "D to E is a tone."),
        ("tone above", "F", "G", "F to G is a tone."),
        ("tone above", "G", "A", "G to A is a tone."),
        ("tone above", "A", "B", "A to B is a tone."),
        ("tone below", "D", "C", "D to C is a tone."),
        ("tone below", "G", "F", "G to F is a tone."),
        ("tone below", "A", "G", "A to G is a tone."),
        ("tone below", "E", "D", "E to D is a tone."),
        ("tone below", "B", "A", "B to A is a tone."),
    ];
    let (rel, from, to, why) = cases[rng.usize(..cases.len())];
    let q = qb(Section::Pitch, 1, &format!("Which note is a {} {}?", rel, from), "5.1");
    let wrong: Vec<String> = ["C", "D", "E", "F", "G", "A", "B", "F♯", "B♭", "C♯"].iter().filter(|&&x| x != to).map(|x| x.to_string()).collect();
    choice(rng, q, to, wrong, why)
}

fn gen_accidental(rng: &mut Rng, _grade: u8) -> Option<Question> {
    let v = [
        ("What does a sharp sign (♯) do to a note?", "Raises it by a semitone", vec!["Lowers it by a semitone", "Raises it by a tone", "Cancels an earlier accidental"], "A sharp raises the pitch by one half step."),
        ("What does a flat sign (♭) do to a note?", "Lowers it by a semitone", vec!["Raises it by a semitone", "Lowers it by a tone", "Cancels an earlier accidental"], "A flat lowers the pitch by one half step."),
        ("Which sign cancels a sharp or a flat?", "Natural (♮)", vec!["Double sharp (𝄪)", "Flat (♭)", "Sharp (♯)"], "The natural sign restores the plain note."),
    ];
    let (p, c, w, e) = v[rng.usize(..v.len())].clone();
    let q = qb(Section::Pitch, 1, p, "5.2");
    choice(rng, q, c, w.iter().map(|s| s.to_string()).collect(), e)
}

fn gen_enharmonic(rng: &mut Rng, _grade: u8) -> Option<Question> {
    let n = pick(rng, &[white(0, 1), white(1, 1), white(3, 1), white(4, 1), white(5, 1), white(1, -1), white(2, -1), white(4, -1), white(5, -1), white(6, -1)]);
    let n = SpelledNote::new(n.letter, n.acc, 4);
    let flat = n.acc < 0;
    let e = SpelledNote::from_midi(n.midi(), !flat);
    let mut wrong: Vec<String> = vec![SpelledNote::from_midi(n.midi() + 1, !flat).pc_name(), SpelledNote::from_midi(n.midi() - 1, !flat).pc_name(), SpelledNote::from_midi(n.midi() + 2, !flat).pc_name()];
    wrong.push(SpelledNote::new(n.letter, 0, 4).pc_name());
    let mut q = qb(Section::Pitch, 4, &format!("Which note is the enharmonic equivalent of {}? (it sounds the same)", n.pc_name()), "5.3");
    q.score = Some(Score::from_notes(Clef::Treble, &[n], 4.0));
    q.tag = None;
    choice(rng, q, &e.pc_name(), wrong, &format!("{} and {} are the same key on the piano.", n.pc_name(), e.pc_name()))
}

fn gen_double_acc(rng: &mut Rng, _grade: u8) -> Option<Question> {
    let sharp = rng.bool();
    let letter = if sharp { pick(rng, &[0u8, 1, 3, 4, 5]) } else { pick(rng, &[1u8, 2, 4, 5, 6]) };
    let n = SpelledNote::new(letter, if sharp { 2 } else { -2 }, 4);
    let e = SpelledNote::from_midi(n.midi(), !sharp);
    let wrong: Vec<String> = [-2i32, -1, 1, 2].iter().map(|d| SpelledNote::from_midi(n.midi() + d, !sharp).pc_name()).collect();
    let mut q = qb(Section::Pitch, 4, "This note has a double accidental. Which note sounds the same?", "12.2");
    q.score = Some(Score::from_notes(Clef::Treble, &[n], 4.0));
    choice(rng, q, &e.pc_name(), wrong, &format!("{} lowers or raises by two half steps: it sounds like {}.", n.pc_name(), e.pc_name()))
}

// ------------------------------------------------------------------ key generators

fn gen_keysig_name(rng: &mut Rng, grade: u8) -> Option<Question> {
    let minor = grade >= 2 && rng.u8(..3) == 0;
    let pool = if minor { minor_pool(grade) } else { major_pool(grade) };
    let f = pick(rng, &pool);
    let clef = pick(rng, &[Clef::Treble, Clef::Bass]);
    let correct = key_name(f, minor);
    let wrong: Vec<String> = pool.iter().filter(|&&x| x != f).map(|&x| key_name(x, minor)).chain(std::iter::once(key_name(f, !minor))).collect();
    let mut near: Vec<String> = [-2i8, -1, 1, 2].iter().filter(|&&d| pool.contains(&(f + d))).map(|&d| key_name(f + d, minor)).collect();
    near.push(key_name(f, !minor));
    near.extend(wrong);
    let mut q = qb(Section::Keys, if minor { 2 } else { 1 }, &format!("Which {} key has this key signature?", if minor { "minor" } else { "major" }), if minor { "14.4" } else { "6.5" });
    q.score = Some(Score::new(clef, "rw").key(f).no_time());
    q.acc_max = f.unsigned_abs();
    q.fact = Fact::KeySig { fifths: f, minor };
    if !minor {
        q.tag = Some(format!("keysig:{}", f));
    }
    // options: the correct key, two near neighbours, and the relative key of the other mode
    let near: Vec<String> = near.into_iter().take(8).collect();
    choice(rng, q, &correct, near, &format!("{} sharps/flats: {}.", f.unsigned_abs(), correct))
}

fn gen_sig_count(rng: &mut Rng, grade: u8) -> Option<Question> {
    let f = pick(rng, &major_pool(grade));
    let n = f.unsigned_abs();
    let kind = if f > 0 { "sharps" } else { "flats" };
    let mut q = qb(Section::Keys, 1, &format!("How many {} are there in the key signature of {} major?", if f == 0 { "sharps or flats" } else { kind }, major_key_name(f)), "6.5");
    q.acc_max = n;
    let ans = if n == 0 { "None".to_string() } else { n.to_string() };
    let mut wrong: Vec<String> = Vec::new();
    for d in [-2i32, -1, 1, 2] {
        let x = n as i32 + d;
        if x >= 1 {
            wrong.push(x.to_string());
        }
    }
    if n != 0 {
        wrong.push("None".into());
    }
    choice(rng, q, &ans, wrong, &format!("{} major has {} {}.", major_key_name(f), if n == 0 { "no".to_string() } else { n.to_string() }, if n == 0 { "sharps or flats" } else { kind }))
}

fn gen_sig_order(rng: &mut Rng, grade: u8) -> Option<Question> {
    let lim = acc_limit(grade) as i8;
    let sharp = rng.bool();
    let n = rng.i8(1..=(lim - 1).max(1));
    let f = if sharp { n } else { -n };
    let (from, to) = (f - f.signum(), f);
    let letter = if sharp { SHARP_ORDER[(n - 1) as usize] } else { FLAT_ORDER[(n - 1) as usize] };
    let acc = if sharp { 1 } else { -1 };
    let new = SpelledNote::new(letter, acc, 4).pc_name();
    let mut q = qb(Section::Keys, 2, &format!("Which {} is added to the key signature when you move from {} major to {} major?", if sharp { "sharp" } else { "flat" }, major_key_name(from), major_key_name(to)), "6.6");
    q.acc_max = n.unsigned_abs();
    let order = if sharp { SHARP_ORDER } else { FLAT_ORDER };
    let wrong: Vec<String> = order.iter().filter(|&&l| l != letter).map(|&l| SpelledNote::new(l, acc, 4).pc_name()).collect();
    choice(rng, q, &new, wrong, &format!("Sharps are added in the order F C G D A E B; flats in the order B E A D G C F. {} major adds {}.", major_key_name(to), new))
}

fn scale_play_question(rng: &mut Rng, grade: u8, minor: Option<usize>, desc: bool) -> Option<Question> {
    let (root, def, label, g, rev, f): (SpelledNote, usize, String, u8, &'static str, i8) = match minor {
        None => {
            let f = pick(rng, &major_pool(grade));
            (major_tonic(f), 0, format!("{} major", major_key_name(f)), key_grade(f), "6.1", f)
        }
        Some(def) => {
            let f = pick(rng, &minor_pool(grade));
            let kind = SCALES[def].name.to_lowercase().replace("natural minor", "natural").replace(" minor", "");
            (minor_tonic(f), def, format!("{} minor ({})", minor_key_name(f), kind), if def == 3 { 3 } else { 2 }.max(key_grade(f)), "9.2", f)
        }
    };
    let sc = spell_scale(root, &SCALES[def]);
    let mut spelled = sc.clone();
    if desc {
        // melodic minor comes down as the natural minor
        let mut down = if def == 3 { spell_scale(root, &SCALES[1]) } else { sc.clone() };
        down.reverse();
        spelled.extend(down.into_iter().skip(1));
    }
    let targets = midis(&spelled);
    if targets.iter().any(|&m| m > 84 || m < 48) {
        return None;
    }
    let ask = if desc { "ascending and descending" } else { "ascending, one octave" };
    let mut q = qb(Section::Keys, g, &format!("Play the scale of {}, {}.", label, ask), rev);
    let ans = names_oct(&spelled);
    q.kind = QKind::Play { targets, mode: PlayMode::Seq, answer: ans };
    q.explain = format!("{} is {}.", label, names(&sc));
    q.acc_max = f.unsigned_abs();
    q.fact = Fact::Scale { root, def, descending: desc };
    if minor.is_none() {
        q.tag = Some(format!("scale:{}", root.pc_name()));
    }
    Some(q)
}

fn gen_play_major(rng: &mut Rng, grade: u8) -> Option<Question> {
    scale_play_question(rng, grade, None, false)
}

fn gen_play_minor(rng: &mut Rng, grade: u8) -> Option<Question> {
    let def = if grade >= 3 && rng.bool() { 3 } else { 2 };
    let desc = grade >= 4 && def == 3 && rng.bool();
    scale_play_question(rng, grade, Some(def), desc)
}

fn gen_play_chromatic(rng: &mut Rng, _grade: u8) -> Option<Question> {
    let root = pick(rng, &[white(28, 0), white(29, 0), white(31, 0), white(32, 0), white(33, 0), white(29, 1)]);
    let root = SpelledNote::new(root.letter, root.acc, 4);
    let targets: Vec<u8> = (0..=12).map(|i| (root.midi() + i) as u8).collect();
    let mut q = qb(Section::Keys, 4, &format!("Play the chromatic scale from {} up to the next {}, one octave.", root.pc_name(), root.pc_name()), "5.3");
    let ans = midi_names(&targets);
    q.kind = QKind::Play { targets, mode: PlayMode::Seq, answer: ans };
    q.explain = "A chromatic scale moves by semitones, so it uses every key, white and black.".into();
    Some(q)
}

fn gen_semitone_positions(rng: &mut Rng, _grade: u8) -> Option<Question> {
    // where the semitones fall in a major scale, derived from music::SCALES
    let d = SCALES[0].degrees;
    let mut pos: Vec<String> = Vec::new();
    for i in 0..7 {
        let next = if i == 6 { 12 } else { d[i + 1].0 };
        if next - d[i].0 == 1 {
            pos.push(format!("{}–{}", i + 1, i + 2));
        }
    }
    let correct = pos.join(" and ");
    let wrong = ["2–3 and 6–7", "1–2 and 4–5", "4–5 and 7–8", "1–2 and 5–6"].iter().map(|s| s.to_string()).collect();
    let q = qb(Section::Keys, 1, "Between which degrees of a major scale do the two semitones come?", "6.1");
    choice(rng, q, &correct, wrong, "Major scale: tone, tone, semitone, tone, tone, tone, semitone.")
}

fn gen_relative(rng: &mut Rng, grade: u8) -> Option<Question> {
    let minor_pool = minor_pool(grade);
    let f = pick(rng, &minor_pool);
    if rng.bool() {
        let q = qb(Section::Keys, 2, &format!("What is the relative minor of {} major?", major_key_name(f)), "9.1");
        let wrong: Vec<String> = minor_pool.iter().filter(|&&x| x != f).map(|&x| key_name(x, true)).collect();
        let mut q = q;
        q.acc_max = f.unsigned_abs();
        choice(rng, q, &key_name(f, true), wrong, "The relative minor starts on the 6th note of the major scale and shares its key signature.")
    } else {
        let mut q = qb(Section::Keys, 2, &format!("What is the relative major of {} minor?", minor_key_name(f)), "9.1");
        q.acc_max = f.unsigned_abs();
        let wrong: Vec<String> = minor_pool.iter().filter(|&&x| x != f).map(|&x| key_name(x, false)).collect();
        choice(rng, q, &key_name(f, false), wrong, "The relative major starts a minor third above the minor tonic and shares its key signature.")
    }
}

fn gen_raised_note(rng: &mut Rng, grade: u8) -> Option<Question> {
    let f = pick(rng, &minor_pool(grade));
    let tonic = minor_tonic(f);
    let nat = spell_scale(tonic, &SCALES[1]);
    let harm = spell_scale(tonic, &SCALES[2]);
    let mel = spell_scale(tonic, &SCALES[3]);
    let mut q;
    let (correct, wrong): (String, Vec<String>);
    if grade >= 3 && rng.bool() {
        q = qb(Section::Keys, 3, &format!("In {} melodic minor, going up, which notes are raised compared with the natural minor?", key_name(f, true)), "9.2");
        correct = format!("{} and {}", mel[5].pc_name(), mel[6].pc_name());
        wrong = vec![format!("{} only", mel[6].pc_name()), format!("{} and {}", nat[2].pc_name(), nat[6].pc_name()), format!("{} and {}", nat[4].pc_name(), nat[5].pc_name()), format!("{} only", mel[5].pc_name())];
    } else {
        q = qb(Section::Keys, 2, &format!("In {} harmonic minor, which note is raised compared with the natural minor?", key_name(f, true)), "9.2");
        correct = harm[6].pc_name();
        wrong = vec![nat[6].pc_name(), nat[5].pc_name(), harm[2].pc_name(), nat[2].pc_name(), nat[4].pc_name()];
    }
    q.acc_max = f.unsigned_abs();
    choice(rng, q, &correct, wrong, "Harmonic minor raises the 7th note; melodic minor (ascending) raises the 6th and 7th.")
}

const DEGREE_NAMES: [&str; 7] = ["tonic", "supertonic", "mediant", "subdominant", "dominant", "submediant", "leading note"];

fn degree_grade(d: usize) -> u8 {
    match d {
        0 | 3 | 4 => 3,
        _ => 4,
    }
}

fn gen_degree(rng: &mut Rng, grade: u8) -> Option<Question> {
    let f = pick(rng, &major_pool(grade));
    let tonic = major_tonic(f);
    let ds: Vec<usize> = (0..7).filter(|&d| degree_grade(d) <= grade && d != 0).collect();
    let d = pick(rng, &ds);
    let note = degree_note(tonic, &SCALES[0], d);
    let mut q = qb(Section::Keys, degree_grade(d), &format!("In the key of {} major, which note is the {}?", major_key_name(f), DEGREE_NAMES[d]), if d == 3 || d == 4 { "11.1" } else { "11.1" });
    q.acc_max = f.unsigned_abs();
    let wrong: Vec<String> = (0..7).filter(|&x| x != d).map(|x| degree_note(tonic, &SCALES[0], x).pc_name()).collect();
    choice(rng, q, &note.pc_name(), wrong, &format!("The {} is the {} note of the scale: {}.", DEGREE_NAMES[d], ["1st", "2nd", "3rd", "4th", "5th", "6th", "7th"][d], note.pc_name()))
}

// ------------------------------------------------------------------ interval generators

/// Letter steps and semitones for each interval type at a grade (simple intervals).
fn interval_types(grade: u8) -> Vec<(i32, i32)> {
    let mut v = vec![(1, 1), (1, 2), (2, 3), (2, 4), (3, 5), (4, 7), (5, 8), (5, 9), (6, 10), (6, 11), (7, 12)];
    if grade >= 4 {
        v.extend([(1, 3), (3, 6), (4, 6), (4, 8), (6, 9), (5, 10), (3, 4)]);
    }
    v
}

fn gen_interval_number(rng: &mut Rng, grade: u8) -> Option<Question> {
    // lower note = tonic of a major key, upper = a note of its scale
    let f = pick(rng, &major_pool(grade.min(2)));
    let lo = major_tonic(f);
    let steps = if grade == 1 { rng.i32(1..=4) } else { pick(rng, &[1, 2, 3, 4, 5, 6, 7]) };
    let hi = degree_note(lo, &SCALES[0], steps as usize);
    let correct = number_label(steps);
    let mut q = qb(Section::Intervals, 1, &format!("What is the interval, by number, from {} up to {}?", lo.pc_name(), hi.pc_name()), "7.1");
    q.score = Some(Score::from_notes(Clef::Treble, &[lo, hi], 2.0).key(0));
    q.acc_max = f.unsigned_abs();
    q.fact = Fact::Interval { lo, hi, quality: false };
    q.tag = INTERVAL_TAGS.iter().find(|x| x.0 == correct).map(|x| format!("interval:{}", x.0));
    let top = if grade == 1 { 4 } else { 7 };
    let wrong: Vec<String> = (1..=top).filter(|&s| s != steps).map(number_label).collect();
    choice(rng, q, &correct, wrong, &format!("Count the letters from {} to {}, counting both: a {}.", lo.pc_name(), hi.pc_name(), correct))
}

const INTERVAL_TAGS: [(&str, i32); 6] = [("2nd", 2), ("3rd", 4), ("4th", 5), ("5th", 7), ("6th", 9), ("Octave", 12)];

fn valid_pair(lo: SpelledNote, hi: SpelledNote) -> bool {
    lo.acc.abs() <= 1 && hi.acc.abs() <= 1
}

fn gen_interval_quality(rng: &mut Rng, grade: u8) -> Option<Question> {
    let types = interval_types(grade);
    let fpool = major_pool(grade);
    for _ in 0..40 {
        let (steps, semis) = pick(rng, &types);
        let lo = if rng.bool() { major_tonic(pick(rng, &fpool)) } else { white(rng.i32(28..=33), 0) };
        let lo = SpelledNote::new(lo.letter, lo.acc, 4);
        let hi = lo.spell_above(semis, steps);
        if !valid_pair(lo, hi) {
            continue;
        }
        let correct = interval_label(steps, semis);
        let aug = correct.starts_with("Aug") || correct.starts_with("Dim");
        let mut q = qb(Section::Intervals, if aug { 4 } else { 3 }, "Name this interval, giving its quality and number.", if aug { "16.2" } else { "7.3" });
        q.score = Some(Score::from_notes(Clef::Treble, &[lo, hi], 2.0));
        q.fact = Fact::Interval { lo, hi, quality: true };
        let mut wrong: Vec<String> = Vec::new();
        for (s2, m2) in [(steps, semis + 1), (steps, semis - 1), (steps + 1, semis), (steps - 1, semis), (steps, semis - 2)] {
            if s2 >= 1 {
                let l = interval_label(s2, m2);
                if !l.contains('?') && (aug || !(l.starts_with("Aug") || l.starts_with("Dim"))) {
                    wrong.push(l);
                }
            }
        }
        // the standard simple intervals as fallback distractors
        for (s2, m2) in interval_types(3) {
            wrong.push(interval_label(s2, m2));
        }
        let all = wrong;
        return choice(rng, q, &correct, all, &format!("{} to {}: {} letters apart and {} semitones: {}.", lo.pc_name(), hi.pc_name(), steps + 1, semis, correct));
    }
    None
}

fn gen_interval_compound(rng: &mut Rng, grade: u8) -> Option<Question> {
    let _ = grade;
    for _ in 0..40 {
        let (steps, semis) = pick(rng, &[(1, 1), (1, 2), (2, 3), (2, 4), (3, 5), (4, 7)]);
        let lo = white(rng.i32(28..=33), 0);
        let lo = SpelledNote::new(lo.letter, lo.acc, 3 + rng.i8(0..=1));
        let hi = lo.spell_above(semis + 12, steps + 7);
        if !valid_pair(lo, hi) {
            continue;
        }
        let correct = interval_label(steps + 7, semis + 12);
        let mut q = qb(Section::Intervals, 5, "Name this compound interval (it is wider than an octave).", "16.3");
        q.score = Some(Score::from_notes(Clef::Treble, &[lo, hi], 2.0));
        q.fact = Fact::Interval { lo, hi, quality: true };
        let wrong: Vec<String> = [(steps + 7, semis + 13), (steps + 7, semis + 11), (steps, semis), (steps + 8, semis + 12), (steps + 6, semis + 12)].iter().map(|&(s, m)| interval_label(s, m)).filter(|l| !l.contains('?')).collect();
        return choice(rng, q, &correct, wrong, &format!("A {} plus an octave is a {}.", interval_label(steps, semis).to_lowercase(), correct.to_lowercase()));
    }
    None
}

fn gen_interval_inversion(rng: &mut Rng, _grade: u8) -> Option<Question> {
    let (steps, semis) = pick(rng, &[(1, 1), (1, 2), (2, 3), (2, 4), (3, 5), (4, 7), (5, 8), (5, 9), (6, 10), (6, 11)]);
    let inv = (7 - steps, 12 - semis);
    let from = interval_label(steps, semis);
    let to = interval_label(inv.0, inv.1);
    let q = qb(Section::Intervals, 5, &format!("What is the inversion of a {}?", from.to_lowercase()), "16.2");
    let wrong: Vec<String> = [(steps, semis), (inv.0, inv.1 + 1), (inv.0 + 1, inv.1), (inv.0, inv.1 - 1)].iter().map(|&(s, m)| interval_label(s, m)).filter(|l| !l.contains('?')).collect();
    choice(rng, q, &to, wrong, "Inverting an interval turns it upside down: the numbers add up to 9, major becomes minor, perfect stays perfect.")
}

fn gen_play_interval(rng: &mut Rng, grade: u8) -> Option<Question> {
    if grade <= 2 {
        let f = pick(rng, &major_pool(grade));
        let lo = major_tonic(f);
        let steps = if grade == 1 { pick(rng, &[1, 2, 3, 4]) } else { pick(rng, &[1, 2, 3, 4, 5, 6, 7]) };
        let hi = degree_note(lo, &SCALES[0], steps as usize);
        let mut q = qb(Section::Intervals, 1, &format!("Play the note a {} above {} (the tonic of {} major).", number_label(steps), lo.pc_name(), major_key_name(f)), "7.1");
        q.score = Some(Score::from_notes(Clef::Treble, &[lo], 4.0));
        let ans = hi.name();
        q.kind = QKind::Play { targets: vec![hi.midi() as u8], mode: PlayMode::Seq, answer: ans };
        q.acc_max = f.unsigned_abs();
        q.explain = format!("The {} note of {} major is {}.", number_label(steps), major_key_name(f), hi.pc_name());
        return Some(q);
    }
    let types = interval_types(grade);
    for _ in 0..40 {
        let (steps, semis) = pick(rng, &types);
        let lo = white(rng.i32(28..=33), 0);
        let lo = SpelledNote::new(lo.letter, lo.acc, 4);
        let hi = lo.spell_above(semis, steps);
        if !valid_pair(lo, hi) || hi.midi() > 84 {
            continue;
        }
        let label = interval_label(steps, semis);
        let mut q = qb(Section::Intervals, if label.starts_with("Aug") || label.starts_with("Dim") { 4 } else { 3 }, &format!("Play {} {} above {}.", if label.starts_with('A') { "an" } else { "a" }, label.to_lowercase(), lo.pc_name()), "16.1");
        q.score = Some(Score::from_notes(Clef::Treble, &[lo], 4.0));
        let ans = hi.name();
        q.kind = QKind::Play { targets: vec![hi.midi() as u8], mode: PlayMode::Seq, answer: ans };
        q.explain = format!("A {} above {} is {}.", label.to_lowercase(), lo.pc_name(), hi.pc_name());
        return Some(q);
    }
    None
}

// ------------------------------------------------------------------ chord generators

fn gen_tonic_triad_key(rng: &mut Rng, grade: u8) -> Option<Question> {
    let pool = major_pool(grade);
    let f = pick(rng, &pool);
    let tonic = major_tonic(f);
    let tr = triad_on(tonic, &SCALES[0], 0);
    let mut q = qb(Section::Chords, 1, "This chord is the tonic triad of which major key?", "8.4");
    q.score = Some(Score::from_chords(Clef::Treble, &[tr.clone()], 4.0));
    q.acc_max = f.unsigned_abs();
    q.fact = Fact::Triad { notes: tr, want: TriadAsk::Key };
    let wrong: Vec<String> = pool.iter().filter(|&&x| x != f).map(|&x| format!("{} major", major_key_name(x))).collect();
    let near: Vec<String> = [-1i8, 1, 2, -2].iter().filter(|&&d| pool.contains(&(f + d))).map(|&d| format!("{} major", major_key_name(f + d))).chain(wrong).collect();
    choice(rng, q, &format!("{} major", major_key_name(f)), near, "The tonic triad is built on the first note of the scale: root, third and fifth.")
}

fn gen_play_tonic(rng: &mut Rng, grade: u8) -> Option<Question> {
    let minor = grade >= 2 && rng.u8(..3) == 0;
    let f = pick(rng, &if minor { minor_pool(grade) } else { major_pool(grade) });
    let tonic = if minor { minor_tonic(f) } else { major_tonic(f) };
    let def = if minor { &CHORDS[1] } else { &CHORDS[0] };
    let tr = spell_chord(tonic, def);
    let mut q = qb(Section::Chords, if minor { 2 } else { 1 }, &format!("Play the tonic triad of {}. Press the three notes together.", key_name(f, minor)), "8.4");
    let t = midis(&tr);
    q.kind = QKind::Play { targets: t.clone(), mode: PlayMode::Set { bass_pc: None }, answer: names_oct(&tr) };
    q.acc_max = f.unsigned_abs();
    q.explain = format!("{} tonic triad: {}.", key_name(f, minor), names(&tr));
    Some(q)
}

fn gen_triad_member(rng: &mut Rng, grade: u8) -> Option<Question> {
    let f = pick(rng, &major_pool(grade));
    let tonic = major_tonic(f);
    let tr = triad_on(tonic, &SCALES[0], 0);
    let which = rng.usize(1..3);
    let word = ["root", "third", "fifth"][which];
    let q = qb(Section::Chords, 2, &format!("Which note is the {} of the tonic triad of {} major?", word, major_key_name(f)), "8.1");
    let mut q = q;
    q.acc_max = f.unsigned_abs();
    let scale = spell_scale(tonic, &SCALES[0]);
    let wrong: Vec<String> = scale.iter().filter(|n| n.pc_name() != tr[which].pc_name()).map(|n| n.pc_name()).collect();
    choice(rng, q, &tr[which].pc_name(), wrong, &format!("{} tonic triad is {}.", major_key_name(f), names(&tr)))
}

fn gen_triad_degree(rng: &mut Rng, grade: u8) -> Option<Question> {
    let f = pick(rng, &major_pool(grade));
    let tonic = major_tonic(f);
    let ds: Vec<usize> = if grade >= 5 { vec![1, 3, 4, 5] } else if grade >= 4 { vec![3, 4] } else { vec![3, 4] };
    let d = pick(rng, &ds);
    let names_deg = ["tonic (I)", "supertonic (II)", "mediant (III)", "subdominant (IV)", "dominant (V)", "submediant (VI)"];
    let tr = triad_on(tonic, &SCALES[0], d);
    let q = qb(Section::Chords, if d == 3 || d == 4 { 3 } else { 5 }, &format!("Which triad is the {} of {} major?", names_deg[d], major_key_name(f)), if grade >= 5 && d != 3 && d != 4 { "17.1" } else { "8.4" });
    let mut q = q;
    q.acc_max = f.unsigned_abs();
    let wrong: Vec<String> = (0..7).filter(|&x| x != d).map(|x| triad_name(&triad_on(tonic, &SCALES[0], x))).collect();
    choice(rng, q, &triad_name(&tr), wrong, &format!("Build a triad on the {} note of {} major: {}.", ["1st", "2nd", "3rd", "4th", "5th", "6th", "7th"][d], major_key_name(f), triad_name(&tr)))
}

fn gen_cadence(rng: &mut Rng, grade: u8) -> Option<Question> {
    let f = pick(rng, &major_pool(grade));
    let tonic = major_tonic(f);
    let kinds: Vec<(&str, usize, usize)> = if grade >= 5 {
        vec![("Perfect", 4, 0), ("Plagal", 3, 0), ("Imperfect", 0, 4), ("Imperfect", 3, 4), ("Interrupted", 4, 5)]
    } else {
        vec![("Perfect", 4, 0), ("Plagal", 3, 0), ("Imperfect", 0, 4), ("Imperfect", 3, 4)]
    };
    let (name, a, b) = pick(rng, &kinds);
    let ca = close_voicing(triad_on(tonic, &SCALES[0], a), tonic);
    let cb = close_voicing(triad_on(tonic, &SCALES[0], b), tonic);
    let mut q = qb(Section::Chords, 4, &format!("These two chords end a phrase in {} major. Name the cadence.", major_key_name(f)), "11.2");
    q.score = Some(Score::from_chords(Clef::Treble, &[ca, cb], 4.0).key(f));
    q.acc_max = f.unsigned_abs();
    let mut wrong: Vec<String> = vec!["Perfect".into(), "Plagal".into(), "Imperfect".into()];
    if grade >= 5 {
        wrong.push("Interrupted".into());
    }
    let ex = match name {
        "Perfect" => "V then I is a perfect cadence.",
        "Plagal" => "IV then I is a plagal cadence.",
        "Imperfect" => "A phrase ending on V is an imperfect cadence.",
        _ => "V then VI is an interrupted cadence.",
    };
    choice(rng, q, name, wrong.into_iter().map(|s| s.to_string()).collect(), ex)
}

fn gen_inversion(rng: &mut Rng, grade: u8) -> Option<Question> {
    let f = pick(rng, &major_pool(grade.min(4)));
    let tonic = major_tonic(f);
    let d = pick(rng, &[0usize, 3, 4]);
    let base = close_voicing(triad_on(tonic, &SCALES[0], d), tonic);
    let inv = rng.usize(0..3);
    let mut t = base.clone();
    for _ in 0..inv {
        let mut lowest = t.remove(0);
        lowest.octave += 1;
        t.push(lowest);
    }
    let names_inv = ["Root position", "First inversion", "Second inversion"];
    let mut q = qb(Section::Chords, 5, "In which position is this triad?", "17.7");
    q.score = Some(Score::from_chords(Clef::Treble, &[t.clone()], 4.0).key(f));
    q.acc_max = f.unsigned_abs();
    q.fact = Fact::Triad { notes: t, want: TriadAsk::Inversion };
    choice(rng, q, names_inv[inv], names_inv.iter().map(|s| s.to_string()).collect(), "Look at the lowest note: root = root position, third = first inversion, fifth = second inversion.")
}

fn gen_play_inversion(rng: &mut Rng, grade: u8) -> Option<Question> {
    let f = pick(rng, &major_pool(grade.min(3)));
    let tonic = major_tonic(f);
    let d = pick(rng, &[0usize, 3, 4]);
    let base = close_voicing(triad_on(tonic, &SCALES[0], d), tonic);
    let inv = rng.usize(1..3);
    let bass = base[inv];
    let mut q = qb(Section::Chords, 5, &format!("Play the {} triad in {} inversion. Press the three notes together.", triad_name(&base), if inv == 1 { "first" } else { "second" }), "17.7");
    let mut inverted = base.clone();
    for _ in 0..inv {
        let mut lowest = inverted.remove(0);
        lowest.octave += 1;
        inverted.push(lowest);
    }
    let t = midis(&inverted);
    if t.iter().any(|&m| m > 84 || m < 48) {
        return None;
    }
    q.kind = QKind::Play { targets: t.clone(), mode: PlayMode::Set { bass_pc: Some((bass.midi().rem_euclid(12)) as u8) }, answer: format!("{} with {} in the bass", names_oct(&inverted), bass.pc_name()) };
    q.acc_max = f.unsigned_abs();
    q.explain = format!("{} in the bass makes it the {} inversion.", bass.pc_name(), if inv == 1 { "first" } else { "second" });
    Some(q)
}

// ------------------------------------------------------------------ terms and signs

struct Term {
    term: &'static str,
    meaning: &'static str,
    grade: u8,
    family: &'static str,
    revise: &'static str,
}

const fn t(term: &'static str, meaning: &'static str, grade: u8, family: &'static str, revise: &'static str) -> Term {
    Term { term, meaning, grade, family, revise }
}

static TERMS: &[Term] = &[
    t("Allegro", "fast, lively", 1, "fast", "10.4"),
    t("Andante", "at a walking pace", 1, "walk", "10.4"),
    t("Moderato", "at a moderate speed", 1, "mod", "10.4"),
    t("Adagio", "slowly, at ease", 1, "slow", "10.4"),
    t("forte (f)", "loud", 1, "loud", "4.6"),
    t("piano (p)", "soft", 1, "soft", "4.6"),
    t("mezzo forte (mf)", "moderately loud", 1, "loud", "4.6"),
    t("crescendo (cresc.)", "gradually getting louder", 1, "cresc", "4.6"),
    t("diminuendo (dim.)", "gradually getting softer", 1, "dim", "4.6"),
    t("legato", "smooth and connected", 1, "smooth", "10.4"),
    t("staccato", "short and detached", 1, "short", "10.4"),
    t("D.C. al Fine", "go back to the beginning and play to the word Fine", 1, "repeat", "10.5"),
    t("Fine", "the end", 1, "end", "10.5"),
    t("ritardando (rit.)", "gradually slowing down", 1, "rit", "10.4"),
    t("a tempo", "return to the original speed", 1, "atempo", "10.4"),
    t("a pause sign (fermata)", "hold the note longer than its written length", 1, "pause", "10.4"),
    t("a slur", "play the notes smoothly, joined together", 1, "smooth", "10.4"),
    t("a tie", "join two notes of the same pitch into one longer note", 1, "tie", "2.4"),
    t("an accent (>)", "emphasise the note", 1, "emph", "10.4"),
    t("Presto", "very fast", 2, "fast", "10.4"),
    t("Vivace", "lively and quick", 2, "lively", "10.4"),
    t("Allegretto", "fairly fast, a little slower than allegro", 2, "fast", "10.4"),
    t("Largo", "very slow and broad", 2, "slow", "10.4"),
    t("cantabile", "in a singing style", 2, "sing", "18.5"),
    t("dolce", "sweetly", 2, "sweet", "18.5"),
    t("mezzo piano (mp)", "moderately soft", 2, "soft", "4.6"),
    t("pianissimo (pp)", "very soft", 2, "soft", "4.6"),
    t("fortissimo (ff)", "very loud", 2, "loud", "4.6"),
    t("poco", "a little", 2, "little", "18.5"),
    t("molto", "very, much", 2, "much", "18.5"),
    t("tenuto", "held for its full length", 2, "sust", "10.4"),
    t("D.S. (dal segno)", "go back to the sign (𝄋) and repeat from there", 2, "dsrepeat", "10.5"),
    t("coda", "a closing section at the end of a piece", 2, "coda", "10.5"),
    t("accelerando (accel.)", "gradually getting faster", 2, "accel", "10.4"),
    t("più", "more", 3, "more", "18.5"),
    t("meno", "less", 3, "less", "18.5"),
    t("con moto", "with movement", 3, "moto", "18.5"),
    t("maestoso", "majestic, stately", 3, "majestic", "18.5"),
    t("giocoso", "playful, humorous", 3, "playful", "18.5"),
    t("espressivo", "expressively", 3, "expr", "18.5"),
    t("con brio", "with spirit, vigour", 3, "spirit", "18.5"),
    t("sostenuto", "sustained", 3, "sust", "18.5"),
    t("poco a poco", "little by little", 3, "gradual", "18.5"),
    t("morendo", "dying away", 3, "dim", "18.5"),
    t("marcato", "marked, with emphasis", 3, "emph", "18.5"),
    t("tranquillo", "calm, peaceful", 3, "calm", "18.5"),
    t("sempre", "always, throughout", 3, "always", "18.5"),
    t("subito", "suddenly", 3, "sudden", "18.5"),
    t("grave", "very slow and solemn", 3, "slow", "18.5"),
    t("leggiero", "light, nimble", 3, "light", "18.5"),
    t("senza", "without", 3, "without", "18.5"),
    t("agitato", "agitated, restless", 4, "agit", "18.5"),
    t("animato", "animated, lively", 4, "lively", "18.5"),
    t("scherzando", "playfully, jokingly", 4, "playful", "18.5"),
    t("rubato", "with some freedom in the tempo", 4, "free", "18.5"),
    t("sotto voce", "in a quiet, subdued tone", 4, "soft", "18.5"),
    t("pesante", "heavily", 4, "bold", "18.5"),
    t("risoluto", "bold, resolute", 4, "bold", "18.5"),
    t("allargando", "broadening, getting slower and fuller", 4, "rit", "18.5"),
    t("stringendo", "pressing on, gradually faster", 4, "accel", "18.5"),
    t("dolente", "sorrowful", 4, "sad", "18.5"),
    t("con fuoco", "with fire", 4, "spirit", "18.5"),
    t("pizzicato (pizz.)", "plucked (strings)", 4, "pluck", "18.6"),
    t("arco", "with the bow (strings)", 4, "bow", "18.6"),
    t("con sordino", "with the mute", 4, "mute", "18.6"),
    t("a trill (tr)", "rapid alternation between the written note and the note above", 4, "orn-trill", "18.3"),
    t("a turn", "the note above, the main note, the note below, then the main note", 4, "orn-turn", "18.3"),
    t("an acciaccatura", "a very short 'crushed' grace note before the main note", 4, "orn-acc", "18.3"),
    t("an appoggiatura", "a leaning grace note that takes part of the main note's value", 4, "orn-app", "18.3"),
    t("langsam", "slow (German)", 5, "slow", "18.5"),
    t("schnell", "fast (German)", 5, "fast", "18.5"),
    t("lebhaft", "lively (German)", 5, "lively", "18.5"),
    t("ruhig", "calm (German)", 5, "calm", "18.5"),
    t("mit Ausdruck", "with expression (German)", 5, "expr", "18.5"),
    t("bewegt", "with movement, agitated (German)", 5, "moto", "18.5"),
    t("kräftig", "strong, vigorous (German)", 5, "bold", "18.5"),
    t("zart", "tender, delicate (German)", 5, "sweet", "18.5"),
    t("una corda", "soft pedal down (one string)", 5, "ped-una", "18.5"),
    t("tre corde", "release the soft pedal (all three strings)", 5, "ped-tre", "18.5"),
    t("tutti", "all together", 5, "tutti", "18.6"),
    t("divisi (div.)", "divided: players split into separate parts", 5, "divisi", "18.6"),
    t("rinforzando (rf)", "reinforced: a sudden emphasis", 5, "emph", "18.5"),
    t("attacca", "go straight on to the next section without a pause", 5, "attacca", "18.5"),
    t("ossia", "an alternative passage, usually easier", 5, "ossia", "18.5"),
    t("8va", "play an octave higher than written", 5, "8va", "12.1"),
];

fn gen_term(rng: &mut Rng, grade: u8) -> Option<Question> {
    let avail: Vec<usize> = (0..TERMS.len()).filter(|&i| TERMS[i].grade <= grade).collect();
    // lean towards the newest grade
    let newest: Vec<usize> = avail.iter().copied().filter(|&i| TERMS[i].grade + 1 >= grade).collect();
    let i0 = if rng.u8(..10) < 6 && !newest.is_empty() { pick(rng, &newest) } else { pick(rng, &avail) };
    let t0 = &TERMS[i0];
    let reverse = rng.bool();
    let mut others: Vec<usize> = avail.iter().copied().filter(|&i| TERMS[i].family != t0.family && TERMS[i].meaning != t0.meaning).collect();
    rng.shuffle(&mut others);
    // distractors from different families, so that none of them is a near-synonym
    let mut wrong: Vec<&Term> = Vec::new();
    for i in others {
        if wrong.iter().all(|w| w.family != TERMS[i].family) {
            wrong.push(&TERMS[i]);
        }
        if wrong.len() == 3 {
            break;
        }
    }
    let cap = |s: &str| format!("{}{}", s[..1].to_uppercase(), &s[1..]);
    let mut q;
    let (correct, wrong_s): (String, Vec<String>);
    if reverse {
        q = qb(Section::Terms, t0.grade, &format!("Which term or sign means \"{}\"?", t0.meaning), t0.revise);
        correct = cap(t0.term);
        wrong_s = wrong.iter().map(|w| cap(w.term)).collect();
    } else {
        let shown = if t0.term.starts_with("a ") || t0.term.starts_with("an ") { t0.term.to_string() } else { format!("'{}'", t0.term) };
        q = qb(Section::Terms, t0.grade, &format!("What does {} mean?", shown), t0.revise);
        correct = cap(t0.meaning);
        wrong_s = wrong.iter().map(|w| cap(w.meaning)).collect();
    }
    q.fact = Fact::Term { term: t0.term, reverse };
    choice(rng, q, &correct, wrong_s, &format!("{} means {}.", cap(t0.term), t0.meaning))
}

// ------------------------------------------------------------------ transposition

fn gen_octave_down(rng: &mut Rng, grade: u8) -> Option<Question> {
    let bass = rng.bool();
    let (clef_from, clef_to) = if bass { (Clef::Treble, Clef::Bass) } else { (Clef::Bass, Clef::Treble) };
    let _ = clef_to;
    let from_bottom = crate::staff_view::clef_bottom_dia(clef_from);
    let pos = rng.i32(0..=9);
    let n = white(from_bottom + pos, 0);
    // octave transposition: down an octave when moving treble -> bass, up when bass -> treble
    let target = SpelledNote::new(n.letter, 0, if bass { n.octave - 1 } else { n.octave + 1 });
    let mut q = qb(
        Section::Transposition,
        3,
        &format!("This note is in the {}. Transpose it {} one octave. Which note do you get?", clef_name(clef_from), if bass { "down" } else { "up" }),
        "14.5",
    );
    q.score = Some(Score::from_notes(clef_from, &[n], 4.0));
    let cands: Vec<String> = vec![
        SpelledNote::new(n.letter, 0, if bass { n.octave + 1 } else { n.octave - 1 }).name(),
        n.name(),
        SpelledNote::new((n.letter + 1) % 7, 0, target.octave).name(),
        SpelledNote::new((n.letter + 6) % 7, 0, target.octave).name(),
        SpelledNote::new(n.letter, 0, target.octave + if bass { -1 } else { 1 }).name(),
    ];
    let _ = grade;
    choice(rng, q, &target.name(), cands, &format!("{} moves to {} an octave {}.", n.name(), target.name(), if bass { "lower" } else { "higher" }))
}

fn gen_play_octave(rng: &mut Rng, _grade: u8) -> Option<Question> {
    let n = white(28 + rng.i32(0..=4), 0);
    let down = rng.bool();
    let melody: Vec<SpelledNote> = {
        let s = white(n.octave as i32 * 7 + n.letter as i32, 0);
        vec![s, white(s.diatonic() + 1, 0), white(s.diatonic() + 3, 0)]
    };
    let target: Vec<u8> = melody.iter().map(|m| (m.midi() + if down { -12 } else { 12 }) as u8).collect();
    if target.iter().any(|&m| m < 48 || m > 84) {
        return None;
    }
    let mut q = qb(Section::Transposition, 3, &format!("Play this three-note melody {} one octave.", if down { "down" } else { "up" }), "14.5");
    q.score = Some(Score::from_notes(Clef::Treble, &melody, 1.0).no_time());
    q.kind = QKind::Play { targets: target.clone(), mode: PlayMode::Seq, answer: midi_names(&target) };
    q.explain = format!("Each note moves {} twelve semitones.", if down { "down" } else { "up" });
    q.fact = Fact::Transpose { semis: if down { -12 } else { 12 } };
    Some(q)
}

fn gen_same_pitch_alto(rng: &mut Rng, _grade: u8) -> Option<Question> {
    let clef = if rng.bool() { Clef::Alto } else { Clef::Treble };
    let to = if clef == Clef::Alto { Clef::Treble } else { Clef::Alto };
    let _ = to;
    let bottom = crate::staff_view::clef_bottom_dia(Clef::Alto);
    let pos = rng.i32(-1..=9);
    let n = white(bottom + pos, 0);
    let mut q = qb(Section::Transposition, 4, "This note is written in the alto clef. Which is the same pitch, written in the treble clef?", "12.3");
    q.score = Some(Score::from_notes(Clef::Alto, &[n], 4.0));
    let cands = vec![
        SpelledNote::new(n.letter, 0, n.octave + 1).name(),
        SpelledNote::new(n.letter, 0, n.octave - 1).name(),
        SpelledNote::new((n.letter + 1) % 7, 0, n.octave).name(),
        SpelledNote::new((n.letter + 6) % 7, 0, n.octave).name(),
    ];
    let _ = clef;
    choice(rng, q, &n.name(), cands, "The same pitch has the same name in any clef: read the alto clef from middle C and name it with its octave.")
}

fn gen_transpose_melody(rng: &mut Rng, _grade: u8) -> Option<Question> {
    let tr = [("up a major 2nd", 2), ("up a minor 3rd", 3), ("up a perfect 5th", 7), ("down a major 2nd", -2), ("down a minor 3rd", -3), ("down a perfect 5th", -7)];
    for _ in 0..30 {
        let (txt, semis) = tr[rng.usize(..tr.len())];
        let start = 28 + rng.i32(0..=5);
        let shape = pick(rng, &[[0, 1, 2, 4], [0, 2, 1, 0], [0, 1, 3, 2], [4, 2, 3, 0]]);
        let notes: Vec<SpelledNote> = shape.iter().map(|&s| white(start + s, 0)).collect();
        let targets: Vec<u8> = notes.iter().map(|n| (n.midi() + semis) as u8).collect();
        if targets.iter().any(|&m| m < 48 || m > 84) {
            continue;
        }
        let mut q = qb(Section::Transposition, 5, &format!("Transpose this melody {}. Play the transposed melody.", txt), "14.5");
        q.score = Some(Score::from_notes(Clef::Treble, &notes, 1.0).no_time());
        q.kind = QKind::Play { targets: targets.clone(), mode: PlayMode::Seq, answer: midi_names(&targets) };
        q.explain = format!("Move every note {} by the same number of semitones ({}).", txt, semis.abs());
        q.fact = Fact::Transpose { semis };
        return Some(q);
    }
    None
}

fn gen_instrument(rng: &mut Rng, _grade: u8) -> Option<Question> {
    let insts = [("clarinet in B♭", -2, "a major 2nd lower"), ("trumpet in B♭", -2, "a major 2nd lower"), ("horn in F", -7, "a perfect 5th lower"), ("clarinet in A", -3, "a minor 3rd lower"), ("alto saxophone in E♭", -9, "a major 6th lower")];
    let (name, semis, how) = insts[rng.usize(..insts.len())];
    let written = white(28 + rng.i32(0..=4), 0);
    let sounds = SpelledNote::from_midi(written.midi() + semis, true);
    let mut q = qb(Section::Transposition, 5, &format!("A {} sounds {} than written. Which note sounds when {} is written?", name, how, written.pc_name()), "14.5");
    q.score = Some(Score::from_notes(Clef::Treble, &[written], 4.0));
    let mut wrong: Vec<String> = Vec::new();
    for (_, s2, _) in insts.iter() {
        if *s2 != semis {
            wrong.push(SpelledNote::from_midi(written.midi() + s2, true).pc_name());
        }
    }
    wrong.push(written.pc_name());
    choice(rng, q, &sounds.pc_name(), wrong, &format!("Count down {} from {}: {}.", how.replace(" lower", ""), written.pc_name(), sounds.pc_name()))
}

fn gen_transposed_key(rng: &mut Rng, _grade: u8) -> Option<Question> {
    let pool = major_pool(5);
    for _ in 0..40 {
        let f = pick(rng, &pool);
        let (txt, semis, steps) = pick(rng, &[("up a major 2nd", 2, 1), ("up a minor 3rd", 3, 2), ("up a perfect 5th", 7, 4)]);
        let new_t = major_tonic(f).spell_above(semis, steps);
        if new_t.acc.abs() > 1 {
            continue;
        }
        let Some(nf) = (-7..=7i8).find(|&k| {
            let t = tonic_for_fifths(k);
            t.letter == new_t.letter && t.acc == new_t.acc
        }) else {
            continue;
        };
        if nf.abs() > 6 {
            continue;
        }
        let mut q = qb(Section::Transposition, 5, &format!("A melody in {} major is transposed {}. In which key is it now?", major_key_name(f), txt), "14.5");
        q.acc_max = f.unsigned_abs().max(nf.unsigned_abs());
        let wrong: Vec<String> = pool.iter().filter(|&&k| k != nf).map(|&k| format!("{} major", major_key_name(k))).collect();
        let near: Vec<String> = [-1i8, 1, 2, -2].iter().filter(|&&d| pool.contains(&(nf + d))).map(|&d| format!("{} major", major_key_name(nf + d))).chain(wrong).collect();
        return choice(rng, q, &format!("{} major", major_key_name(nf)), near, &format!("Move the tonic {}: {} becomes {}.", txt, major_key_name(f), major_key_name(nf)));
    }
    None
}

// ------------------------------------------------------------------ music in context

#[derive(Clone)]
pub struct Excerpt {
    pub score: Score,
    pub fifths: i8,
    pub minor: bool,
    pub time: (u8, u8),
    pub tonic: SpelledNote,
    /// Notes of each bar.
    pub bars: Vec<Vec<(SpelledNote, f32)>>,
}

fn excerpt(rng: &mut Rng, grade: u8) -> Excerpt {
    let minor = grade >= 2 && rng.u8(..4) == 0;
    let f = pick(rng, &if minor { minor_pool(grade) } else { major_pool(grade) });
    let tonic = if minor { minor_tonic(f) } else { major_tonic(f) };
    let def = if minor { &SCALES[2] } else { &SCALES[0] };
    let times = match grade {
        1 | 2 => vec![(2u8, 4u8), (3, 4), (4, 4)],
        _ => vec![(2, 4), (3, 4), (4, 4), (6, 8)],
    };
    let (n, d) = pick(rng, &times);
    let len = bar_len_of(n, d);
    let nbars = 4;
    // rhythm per bar
    let mut bars: Vec<Vec<f32>> = Vec::new();
    for b in 0..nbars {
        if b == nbars - 1 {
            // end on one long note
            bars.push(vec![len]);
            continue;
        }
        let toks = fill_bar(rng, n, d, grade.min(2), false);
        let mut v: Vec<f32> = Vec::new();
        for t in toks {
            for x in t.split(' ') {
                v.push(match x {
                    "w" => 4.0,
                    "h." => 3.0,
                    "h" => 2.0,
                    "q." => 1.5,
                    "q" => 1.0,
                    "e" => 0.5,
                    _ => 1.0,
                });
            }
        }
        bars.push(v);
    }
    // melody: a gentle random walk on scale degrees, ending on the tonic
    let total: usize = bars.iter().map(|b| b.len()).sum();
    let mut deg: i32 = pick(rng, &[0, 2, 4]);
    let mut degs: Vec<i32> = Vec::new();
    for i in 0..total {
        if i == total - 1 {
            degs.push(0);
            break;
        }
        degs.push(deg);
        let mv = pick(rng, &[-2, -1, -1, 1, 1, 2, 0]);
        deg = (deg + mv).clamp(0, 8);
        if i == 0 && deg == degs[0] {
            deg = (deg + 1).min(8);
        }
    }
    if total >= 2 && degs[0] == degs[1] {
        degs[1] = (degs[0] + 1).min(8);
    }
    let mut events: Vec<Event> = Vec::new();
    let mut out_bars: Vec<Vec<(SpelledNote, f32)>> = Vec::new();
    let mut k = 0;
    for b in &bars {
        let mut ob = Vec::new();
        for &beats in b {
            let note = degree_note(tonic, def, degs[k] as usize);
            events.push(Event { notes: vec![note], beats, fingers: vec![] });
            ob.push((note, beats));
            k += 1;
        }
        out_bars.push(ob);
    }
    let score = Score { staves: vec![Staff { clef: Clef::Treble, events }], time: Some((n, d)), key: f, pickup: 0.0 };
    Excerpt { score, fifths: f, minor, time: (n, d), tonic, bars: out_bars }
}

fn ctx_beats(rng: &mut Rng, ex: &Excerpt) -> Option<Question> {
    let (n, d) = ex.time;
    let beats = if d == 8 { n / 3 } else { n };
    let mut q = qb(Section::Context, if d == 8 { 3 } else { 1 }, &format!("How many beats are there in each bar of this melody? (time signature {})", frac(n, d)), "2.3");
    q.score = Some(ex.score.clone());
    q.acc_max = ex.fifths.unsigned_abs();
    let wrong: Vec<String> = [1, 2, 3, 4, 6].iter().filter(|&&x| x != beats).map(|x| x.to_string()).collect();
    choice(rng, q, &beats.to_string(), wrong, if d == 8 { "In compound time the beat is a dotted quarter note: divide the top number by 3." } else { "The top number tells you how many beats are in each bar." })
}

fn ctx_key(rng: &mut Rng, ex: &Excerpt) -> Option<Question> {
    let mut q = qb(Section::Context, if ex.minor { 2 } else { 1 }, "In which key is this melody? (look at the key signature and the last note)", "14.4");
    q.score = Some(ex.score.clone());
    q.acc_max = ex.fifths.unsigned_abs();
    let correct = key_name(ex.fifths, ex.minor);
    let mut wrong = vec![key_name(ex.fifths, !ex.minor)];
    for d in [-1i8, 1, 2] {
        wrong.push(key_name(ex.fifths + d, ex.minor));
    }
    choice(rng, q, &correct, wrong, "The key signature gives two possible keys (major and its relative minor). The final note, the tonic, decides which.")
}

fn ctx_note_at(rng: &mut Rng, ex: &Excerpt) -> Option<Question> {
    let bar = rng.usize(1..4);
    let (n, _) = ex.bars[bar][0];
    let mut q = qb(Section::Context, 1, &format!("Name the first note of bar {}.", bar + 1), "3.1");
    q.score = Some(ex.score.clone());
    q.acc_max = ex.fifths.unsigned_abs();
    let (c, wrong) = note_options(rng, n);
    choice(rng, q, &c, wrong, "Remember the key signature affects every note of that name.")
}

fn ctx_interval(rng: &mut Rng, ex: &Excerpt, quality: bool) -> Option<Question> {
    let a = ex.bars[0][0].0;
    let b = if ex.bars[0].len() > 1 { ex.bars[0][1].0 } else { ex.bars[1][0].0 };
    let (lo, hi) = if b.diatonic() >= a.diatonic() { (a, b) } else { (b, a) };
    let steps = hi.diatonic() - lo.diatonic();
    let semis = hi.midi() - lo.midi();
    if steps == 0 || steps > 7 {
        return None;
    }
    let (correct, wrong): (String, Vec<String>) = if quality {
        let c = interval_label(steps, semis);
        if c.contains('?') || c.starts_with("Aug") || c.starts_with("Dim") {
            return None;
        }
        (c, interval_types(3).iter().map(|&(s, m)| interval_label(s, m)).collect())
    } else {
        (number_label(steps), (1..=7).map(number_label).collect())
    };
    let mut q = qb(Section::Context, if quality { 3 } else { 1 }, "What is the interval (ignoring direction) between the first two notes of the melody?", "7.1");
    q.score = Some(ex.score.clone());
    q.acc_max = ex.fifths.unsigned_abs();
    let mut q = q;
    if quality {
        q.prompt = "Name the interval (quality and number, ignoring direction) between the first two notes of the melody.".into();
    }
    q.fact = Fact::Interval { lo, hi, quality };
    choice(rng, q, &correct, wrong, "Count the letters between the two notes, then check the semitones for the quality.")
}

fn ctx_last_value(rng: &mut Rng, ex: &Excerpt) -> Option<Question> {
    let beats = ex.bars.last()?.last()?.1;
    let name = value_name(beats);
    let mut q = qb(Section::Context, 1, "What is the value of the last note?", "2.2");
    q.score = Some(ex.score.clone());
    q.acc_max = ex.fifths.unsigned_abs();
    q.fact = Fact::Value { beats };
    let wrong: Vec<String> = [4.0f32, 3.0, 2.0, 1.5, 1.0, 0.5].iter().filter(|&&x| (x - beats).abs() > 0.01).map(|&x| value_name(x).to_string()).collect();
    choice(rng, q, name, wrong, "It fills the whole last bar.")
}

fn ctx_degree(rng: &mut Rng, ex: &Excerpt, grade: u8) -> Option<Question> {
    let note = ex.bars[1][0].0;
    let def = if ex.minor { &SCALES[2] } else { &SCALES[0] };
    let d = (0..7).find(|&i| degree_note(ex.tonic, def, i).pc_name() == note.pc_name())?;
    if degree_grade(d) > grade && d != 0 {
        return None;
    }
    let mut q = qb(Section::Context, if d == 0 { 3 } else { degree_grade(d) }, "What is the technical name of the scale degree on which bar 2 begins?", "11.1");
    q.score = Some(ex.score.clone());
    q.acc_max = ex.fifths.unsigned_abs();
    let wrong: Vec<String> = DEGREE_NAMES.iter().enumerate().filter(|(i, _)| *i != d && degree_grade(*i) <= grade).map(|(_, n)| n.to_string()).collect();
    let cap = |s: &str| format!("{}{}", s[..1].to_uppercase(), &s[1..]);
    choice(rng, q, &cap(DEGREE_NAMES[d]), wrong.iter().map(|s| cap(s)).collect(), "Count up the scale from the tonic.")
}

fn ctx_highest(rng: &mut Rng, ex: &Excerpt) -> Option<Question> {
    let max = ex.bars.iter().flatten().map(|(n, _)| n.midi()).max()?;
    let which: Vec<usize> = ex.bars.iter().enumerate().filter(|(_, b)| b.iter().any(|(n, _)| n.midi() == max)).map(|(i, _)| i).collect();
    if which.len() != 1 {
        return None;
    }
    let mut q = qb(Section::Context, 1, "In which bar is the highest note of the melody?", "3.1");
    q.score = Some(ex.score.clone());
    q.acc_max = ex.fifths.unsigned_abs();
    let wrong: Vec<String> = (0..4).filter(|&i| i != which[0]).map(|i| format!("Bar {}", i + 1)).collect();
    choice(rng, q, &format!("Bar {}", which[0] + 1), wrong, "Look for the note highest on the staff.")
}

// ------------------------------------------------------------------ paper assembly

/// A generator of one question.
type Gen = fn(&mut Rng, u8) -> Option<Question>;

fn rhythm_gens(grade: u8) -> Vec<Gen> {
    let mut v: Vec<Gen> = vec![gen_timesig, gen_complete_bar, gen_value_name, gen_tap];
    if grade >= 2 {
        v.push(gen_equiv);
        v.push(gen_triplet);
    }
    if grade >= 3 {
        v.push(gen_beats);
        v.push(gen_timesig);
    }
    v
}

fn pitch_gens(grade: u8) -> Vec<Gen> {
    fn nn(r: &mut Rng, g: u8) -> Option<Question> {
        gen_note_name(r, g, false, None)
    }
    fn ledger(r: &mut Rng, g: u8) -> Option<Question> {
        gen_note_name(r, g, true, None)
    }
    fn alto(r: &mut Rng, g: u8) -> Option<Question> {
        gen_note_name(r, g, false, Some(Clef::Alto))
    }
    fn tenor(r: &mut Rng, g: u8) -> Option<Question> {
        gen_note_name(r, g, false, Some(Clef::Tenor))
    }
    let mut v: Vec<Gen> = vec![nn, nn, gen_semitone, gen_clef_name, gen_accidental];
    if grade >= 2 {
        v.push(ledger);
    }
    if grade >= 3 {
        v.push(alto);
        v.push(ledger);
    }
    if grade >= 4 {
        v.push(gen_enharmonic);
        v.push(gen_double_acc);
    }
    if grade >= 5 {
        v.push(tenor);
    }
    v
}

fn keys_gens(grade: u8) -> Vec<Gen> {
    let mut v: Vec<Gen> = vec![gen_keysig_name, gen_play_major, gen_sig_count, gen_semitone_positions];
    if grade >= 2 {
        v.push(gen_relative);
        v.push(gen_play_minor);
        v.push(gen_raised_note);
        v.push(gen_sig_order);
        v.push(gen_keysig_name);
    }
    if grade >= 3 {
        v.push(gen_degree);
        v.push(gen_play_minor);
    }
    if grade >= 4 {
        v.push(gen_play_chromatic);
    }
    v
}

fn interval_gens(grade: u8) -> Vec<Gen> {
    let mut v: Vec<Gen> = vec![gen_interval_number, gen_play_interval, gen_interval_number];
    if grade >= 3 {
        v.push(gen_interval_quality);
        v.push(gen_interval_quality);
    }
    if grade >= 5 {
        v.push(gen_interval_compound);
        v.push(gen_interval_inversion);
    }
    v
}

fn chord_gens(grade: u8) -> Vec<Gen> {
    let mut v: Vec<Gen> = vec![gen_tonic_triad_key, gen_play_tonic, gen_triad_member];
    if grade >= 3 {
        v.push(gen_triad_degree);
    }
    if grade >= 4 {
        v.push(gen_cadence);
        v.push(gen_cadence);
    }
    if grade >= 5 {
        v.push(gen_inversion);
        v.push(gen_play_inversion);
        v.push(gen_triad_degree);
    }
    v
}

fn transposition_gens(grade: u8) -> Vec<Gen> {
    let mut v: Vec<Gen> = vec![gen_octave_down, gen_play_octave];
    if grade >= 4 {
        v.push(gen_same_pitch_alto);
    }
    if grade >= 5 {
        v = vec![gen_transpose_melody, gen_instrument, gen_transposed_key, gen_transpose_melody, gen_octave_down];
    }
    v
}

/// Mark budget per section (always 75 in all).
pub fn budgets(grade: u8) -> Vec<(Section, u32)> {
    use Section::*;
    match grade {
        1 => vec![(Rhythm, 15), (Pitch, 12), (Keys, 15), (Intervals, 10), (Chords, 8), (Terms, 10), (Context, 5)],
        2 => vec![(Rhythm, 13), (Pitch, 11), (Keys, 15), (Intervals, 10), (Chords, 9), (Terms, 9), (Context, 8)],
        3 => vec![(Rhythm, 12), (Pitch, 10), (Keys, 14), (Intervals, 9), (Chords, 9), (Terms, 7), (Transposition, 4), (Context, 10)],
        4 => vec![(Rhythm, 11), (Pitch, 10), (Keys, 12), (Intervals, 9), (Chords, 10), (Terms, 7), (Transposition, 5), (Context, 11)],
        _ => vec![(Rhythm, 9), (Pitch, 9), (Keys, 11), (Intervals, 9), (Chords, 11), (Terms, 7), (Transposition, 8), (Context, 11)],
    }
}

fn weight(q: &Question) -> f32 {
    match q.kind {
        QKind::Choice { .. } => {
            if q.section == Section::Context {
                1.5
            } else {
                1.0
            }
        }
        QKind::Play { .. } => 2.0,
        QKind::Tap { .. } => 3.0,
    }
}

/// Spread `budget` marks over the questions in proportion to their weight, at least one each.
fn assign_marks(qs: &mut [Question], budget: u32) {
    for q in qs.iter_mut() {
        q.marks = 1;
    }
    let mut left = budget as i64 - qs.len() as i64;
    while left > 0 {
        let i = (0..qs.len())
            .max_by(|&a, &b| {
                let ra = weight(&qs[a]) / qs[a].marks as f32;
                let rb = weight(&qs[b]) / qs[b].marks as f32;
                ra.partial_cmp(&rb).unwrap().then(b.cmp(&a))
            })
            .unwrap();
        qs[i].marks += 1;
        left -= 1;
    }
}

fn dedupe_key(q: &Question) -> String {
    format!("{}|{:?}", q.prompt, q.score.as_ref().map(|s| s.staves.iter().map(|st| st.events.iter().map(|e| (e.notes.clone(), (e.beats * 100.0) as i32)).collect::<Vec<_>>()).collect::<Vec<_>>()))
}

fn section_questions(rng: &mut Rng, grade: u8, gens: Vec<Gen>, n: usize) -> Vec<Question> {
    let mut out: Vec<Question> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let mut tries = 0;
    let mut order: Vec<usize> = (0..gens.len()).collect();
    rng.shuffle(&mut order);
    let mut oi = 0;
    while out.len() < n && tries < 400 {
        tries += 1;
        if oi >= order.len() {
            rng.shuffle(&mut order);
            oi = 0;
        }
        let g = gens[order[oi]];
        oi += 1;
        if let Some(q) = g(rng, grade) {
            if q.grade > grade || q.acc_max > acc_limit(grade) {
                continue;
            }
            let k = dedupe_key(&q);
            if seen.contains(&k) {
                continue;
            }
            seen.push(k);
            out.push(q);
        }
    }
    out
}

fn context_questions(rng: &mut Rng, grade: u8, n: usize) -> Vec<Question> {
    let ex = excerpt(rng, grade);
    let mut makers: Vec<Box<dyn Fn(&mut Rng) -> Option<Question>>> = Vec::new();
    {
        let e = ex.clone();
        makers.push(Box::new(move |r| ctx_beats(r, &e)));
        let e = ex.clone();
        makers.push(Box::new(move |r| ctx_key(r, &e)));
        let e = ex.clone();
        makers.push(Box::new(move |r| ctx_note_at(r, &e)));
        let e = ex.clone();
        makers.push(Box::new(move |r| ctx_interval(r, &e, grade >= 3)));
        let e = ex.clone();
        makers.push(Box::new(move |r| ctx_last_value(r, &e)));
        let e = ex.clone();
        makers.push(Box::new(move |r| ctx_highest(r, &e)));
        if grade >= 3 {
            let e = ex.clone();
            makers.push(Box::new(move |r| ctx_degree(r, &e, grade)));
        }
    }
    let mut out: Vec<Question> = Vec::new();
    // always start with the beat and key questions, then a shuffled choice of the others
    let mut idx: Vec<usize> = (2..makers.len()).collect();
    rng.shuffle(&mut idx);
    let mut order: Vec<usize> = vec![0, 1];
    order.extend(idx);
    for i in order {
        if out.len() >= n {
            break;
        }
        if let Some(q) = makers[i](rng) {
            if q.grade <= grade && q.acc_max <= acc_limit(grade) {
                out.push(q);
            }
        }
    }
    out
}

pub fn generate(grade: u8, seed: u64, mini: bool) -> Paper {
    let grade = grade.clamp(1, 5);
    let mut rng = Rng::with_seed(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ ((grade as u64) << 40) ^ ((mini as u64) << 48) ^ 0x5151);
    let mut questions: Vec<Question> = Vec::new();
    for (sec, budget) in budgets(grade) {
        let n = if mini { ((budget as f32 / 6.0).round() as usize).max(1) } else { ((budget as f32 / 2.4).round() as usize).max(1) };
        let mut qs = match sec {
            Section::Rhythm => section_questions(&mut rng, grade, rhythm_gens(grade), n),
            Section::Pitch => section_questions(&mut rng, grade, pitch_gens(grade), n),
            Section::Keys => section_questions(&mut rng, grade, keys_gens(grade), n),
            Section::Intervals => section_questions(&mut rng, grade, interval_gens(grade), n),
            Section::Chords => section_questions(&mut rng, grade, chord_gens(grade), n),
            Section::Terms => section_questions(&mut rng, grade, vec![gen_term], n),
            Section::Transposition => section_questions(&mut rng, grade, transposition_gens(grade), n),
            Section::Context => context_questions(&mut rng, grade, n),
        };
        assign_marks(&mut qs, budget);
        questions.extend(qs);
    }
    Paper { grade, seed, mini, questions }
}

// ------------------------------------------------------------------ independent checks

/// Re-derive a question's answer from music.rs and report any disagreement.
pub fn verify(q: &Question) -> Result<(), String> {
    let opt = |q: &Question| -> Result<String, String> {
        match &q.kind {
            QKind::Choice { options, answer } => options.get(*answer).cloned().ok_or_else(|| "answer index out of range".to_string()),
            _ => Err("not a choice question".into()),
        }
    };
    let expect = |got: String, want: String| if got == want { Ok(()) } else { Err(format!("{:?}: answer {:?}, expected {:?}", q.prompt, got, want)) };
    match &q.fact {
        Fact::None => Ok(()),
        Fact::NoteName { clef, note } => {
            let sc = q.score.as_ref().ok_or("no score")?;
            if sc.staves[0].clef != *clef || sc.staves[0].events[0].notes[0] != *note {
                return Err("score does not show the note".into());
            }
            // the drawn position: steps above the clef's bottom line
            let pos = note.diatonic() - crate::staff_view::clef_bottom_dia(*clef);
            let again = SpelledNote::new((crate::staff_view::clef_bottom_dia(*clef) + pos).rem_euclid(7) as u8, note.acc, (crate::staff_view::clef_bottom_dia(*clef) + pos).div_euclid(7) as i8);
            expect(opt(q)?, again.pc_name())
        }
        Fact::TimeSig => {
            let sc = q.score.as_ref().ok_or("no score")?;
            let (n, d) = sc.time.ok_or("no time")?;
            let bl = bar_len_of(n, d);
            let mut t = 0.0f32;
            for e in &sc.staves[0].events {
                let bar_end = ((t / bl + 0.001).floor() + 1.0) * bl;
                if t + e.beats > bar_end + 0.001 {
                    return Err("a note crosses a bar-line".into());
                }
                t += e.beats;
            }
            if ((t / bl) - (t / bl).round()).abs() > 0.001 {
                return Err("last bar incomplete".into());
            }
            expect(opt(q)?, frac(n, d))
        }
        Fact::KeySig { fifths, minor } => {
            if q.score.as_ref().map(|s| s.key) != Some(*fifths) {
                return Err("score key differs".into());
            }
            // the minor tonic really is a minor third below the major tonic
            let mt = minor_tonic(*fifths);
            let maj = major_tonic(*fifths);
            if (maj.midi() - mt.midi()).rem_euclid(12) != 3 {
                return Err("relative minor is not a minor third below".into());
            }
            expect(opt(q)?, key_name(*fifths, *minor))
        }
        Fact::Interval { lo, hi, quality } => {
            let steps = hi.diatonic() - lo.diatonic();
            let semis = hi.midi() - lo.midi();
            let want = if *quality {
                let l = interval_label(steps, semis);
                // cross-check simple perfect/major/minor intervals against music::INTERVALS
                if steps <= 7 {
                    if let Some(def) = INTERVALS.iter().find(|d| d.semis == semis && d.steps == steps) {
                        let named = def.name.replace("Unison", "Perfect unison").replace("Octave", "Perfect octave");
                        if named != "Tritone" && named != l {
                            return Err(format!("interval label {l} vs table {named}"));
                        }
                    }
                }
                l
            } else {
                number_label(steps)
            };
            expect(opt(q)?, want)
        }
        Fact::Value { beats } => {
            let sc = q.score.as_ref();
            if let Some(sc) = sc {
                let e = sc.staves[0].events.last().unwrap();
                if (e.beats - beats.abs()).abs() > 0.001 || (e.is_rest() != (*beats < 0.0)) {
                    return Err("score does not show the value".into());
                }
            }
            let want = if *beats < 0.0 { rest_name(-beats) } else { value_name(*beats) };
            expect(opt(q)?, want.to_string())
        }
        Fact::CompleteBar { missing } => {
            let sc = q.score.as_ref().ok_or("no score")?;
            let (n, d) = sc.time.ok_or("no time")?;
            let bl = bar_len_of(n, d);
            let total = sc.total_beats() + missing;
            if ((total / bl) - (total / bl).round()).abs() > 0.001 {
                return Err("missing value does not complete the bar".into());
            }
            expect(opt(q)?, value_name(*missing).to_string())
        }
        Fact::Term { term, reverse } => {
            let t = TERMS.iter().find(|x| x.term == *term).ok_or("unknown term")?;
            let cap = |s: &str| format!("{}{}", s[..1].to_uppercase(), &s[1..]);
            expect(opt(q)?, if *reverse { cap(t.term) } else { cap(t.meaning) })
        }
        Fact::Triad { notes, want } => {
            let ms = midis(notes);
            let det = detect(&ms).ok_or("detect failed")?.to_uppercase();
            match want {
                TriadAsk::Key => {
                    if !det.contains("MAJOR") {
                        return Err(format!("not a major triad: {det}"));
                    }
                    expect(opt(q)?, format!("{} major", notes[0].pc_name()))
                }
                TriadAsk::Inversion => {
                    let lowest = notes.iter().min_by_key(|n| n.midi()).unwrap();
                    let pcs: Vec<i32> = notes.iter().map(|n| n.midi().rem_euclid(12)).collect();
                    // root = the note that has a major/minor third and a fifth above it among the others
                    let root = pcs.iter().copied().find(|&r| pcs.iter().any(|&p| (p - r).rem_euclid(12) == 7) && pcs.iter().any(|&p| matches!((p - r).rem_euclid(12), 3 | 4))).ok_or("no root")?;
                    let third_ok = pcs.iter().copied().find(|&p| matches!((p - root).rem_euclid(12), 3 | 4)).unwrap();
                    let b = lowest.midi().rem_euclid(12);
                    let inv = if b == root { "Root position" } else if b == third_ok { "First inversion" } else { "Second inversion" };
                    expect(opt(q)?, inv.to_string())
                }
            }
        }
        Fact::Equiv { num, den } => expect(opt(q)?, ((num / den).round() as i32).to_string()),
        Fact::Scale { root, def, descending: _ } => match &q.kind {
            QKind::Play { targets, .. } => {
                let sc = spell_scale(*root, &SCALES[*def]);
                let up = midis(&sc);
                if targets.len() < up.len() || targets[..up.len()] != up[..] {
                    return Err("scale targets differ".into());
                }
                // major/minor scale shape checks via semitone steps
                let steps: Vec<i32> = up.windows(2).map(|w| w[1] as i32 - w[0] as i32).collect();
                let want: &[i32] = match def {
                    0 => &[2, 2, 1, 2, 2, 2, 1],
                    1 => &[2, 1, 2, 2, 1, 2, 2],
                    2 => &[2, 1, 2, 2, 1, 3, 1],
                    _ => &[2, 1, 2, 2, 2, 2, 1],
                };
                if steps != want {
                    return Err(format!("scale pattern {steps:?}"));
                }
                Ok(())
            }
            _ => Err("not a play question".into()),
        },
        Fact::Transpose { semis } => match (&q.kind, q.score.as_ref()) {
            (QKind::Play { targets, .. }, Some(sc)) => {
                let src: Vec<u8> = sc.staves[0].events.iter().map(|e| e.notes[0].midi() as u8).collect();
                let want: Vec<u8> = src.iter().map(|&m| (m as i32 + semis) as u8).collect();
                if *targets == want {
                    Ok(())
                } else {
                    Err("transposed targets differ".into())
                }
            }
            _ => Err("not a play question".into()),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_papers() -> Vec<Paper> {
        let mut v = Vec::new();
        for g in 1..=5u8 {
            for seed in 1..=40u64 {
                v.push(generate(g, seed, false));
                v.push(generate(g, seed, true));
            }
        }
        v
    }

    /// Alto/tenor (and treble/bass) "name this note": the drawn height, the stored note and the
    /// correct option must all agree, using independent anchors (alto middle line = C4, tenor 4th line = C4).
    #[test]
    fn note_name_position_matches_answer_in_every_clef() {
        use crate::staff_view::{c_clef_line, note_y};
        let (ls, top) = (10.0f32, 100.0f32);
        let mut seen = std::collections::HashSet::<(u8, i32)>::new();
        let mut rng = Rng::with_seed(99);
        for g in 1..=5u8 {
            for ledger in [false, true] {
                for clef in [Clef::Treble, Clef::Bass, Clef::Alto, Clef::Tenor] {
                    for _ in 0..300 {
                        let Some(q) = gen_note_name(&mut rng, g, ledger, Some(clef)) else { continue };
                        let Fact::NoteName { clef: c, note } = q.fact else { panic!() };
                        assert_eq!(c, clef);
                        let sc = q.score.as_ref().unwrap();
                        assert_eq!(sc.staves[0].clef, clef);
                        let drawn = sc.staves[0].events[0].notes[0];
                        assert_eq!(drawn, note);
                        // anchor: height of middle C / a known line, then count half-spaces from the drawn y
                        let (anchor_y, anchor_dia) = match clef {
                            Clef::Alto | Clef::Tenor => (top + c_clef_line(clef).unwrap() * ls, 28),
                            Clef::Treble => (top + 4.0 * ls, 30), // E4 bottom line
                            _ => (top + 4.0 * ls, 18),            // G2 bottom line
                        };
                        let y = note_y(clef, top, ls, drawn.diatonic());
                        let dia = anchor_dia + ((anchor_y - y) / (ls / 2.0)).round() as i32;
                        assert_eq!(dia, drawn.diatonic(), "{clef:?} {note:?}");
                        let QKind::Choice { options, answer } = &q.kind else { panic!() };
                        assert_eq!(options[*answer], note.pc_name(), "{clef:?}");
                        assert_eq!(white(dia, note.acc).pc_name(), options[*answer]);
                        seen.insert((clef as u8, dia));
                    }
                }
            }
        }
        // the anchors themselves
        let a = |n: &str| SpelledNote::parse(n).unwrap().diatonic();
        assert_eq!(note_y(Clef::Alto, top, ls, a("C4")), top + 2.0 * ls, "alto middle line");
        assert_eq!(note_y(Clef::Alto, top, ls, a("G4")), top, "alto top line");
        assert_eq!(note_y(Clef::Alto, top, ls, a("A4")), top - 0.5 * ls, "alto space above");
        assert_eq!(note_y(Clef::Tenor, top, ls, a("C4")), top + ls, "tenor 4th line");
        assert!(seen.iter().filter(|(c, _)| *c == Clef::Alto as u8).count() > 10);
        assert!(seen.iter().filter(|(c, _)| *c == Clef::Tenor as u8).count() > 10);
    }

    #[test]
    fn every_paper_totals_75_marks() {
        for p in all_papers() {
            assert_eq!(p.total_marks(), 75, "grade {} seed {} mini {}", p.grade, p.seed, p.mini);
            assert!(p.questions.iter().all(|q| q.marks >= 1));
            let (_, _, per_budget) = (0, 0, budgets(p.grade).iter().map(|b| b.1).sum::<u32>());
            assert_eq!(per_budget, 75);
        }
    }

    #[test]
    fn papers_have_sensible_sizes_and_sections() {
        for g in 1..=5u8 {
            let full = generate(g, 7, false);
            let mini = generate(g, 7, true);
            assert!(full.questions.len() >= 25, "grade {} full has {}", g, full.questions.len());
            assert!(mini.questions.len() >= 8 && mini.questions.len() <= 20, "grade {} mini has {}", g, mini.questions.len());
            assert!(full.sections().len() >= 7);
            assert_eq!(full.sections().contains(&Section::Transposition), g >= 3);
        }
    }

    #[test]
    fn every_choice_answer_is_an_option_and_is_correct() {
        let mut checked = 0;
        for p in all_papers() {
            for q in &p.questions {
                if let QKind::Choice { options, answer } = &q.kind {
                    assert!(*answer < options.len(), "{:?}", q.prompt);
                    assert!(options.len() >= 3 && options.len() <= 4, "{:?} has {} options", q.prompt, options.len());
                    let mut o = options.clone();
                    o.sort();
                    o.dedup();
                    assert_eq!(o.len(), options.len(), "duplicate options in {:?}: {:?}", q.prompt, options);
                    if let Err(e) = verify(q) {
                        panic!("grade {} seed {}: {}", p.grade, p.seed, e);
                    }
                    checked += 1;
                } else if let Err(e) = verify(q) {
                    panic!("grade {} seed {}: {}", p.grade, p.seed, e);
                }
            }
        }
        assert!(checked > 5000);
    }

    #[test]
    fn play_questions_are_playable_and_marked() {
        for p in all_papers() {
            for q in &p.questions {
                if let QKind::Play { targets, mode, .. } = &q.kind {
                    assert!(!targets.is_empty());
                    assert!(targets.iter().all(|&m| (48..=84).contains(&m)), "{:?} {:?}", q.prompt, targets);
                    // the right answer scores full marks, a wrong one none
                    assert_eq!(mark(q, Some(&Answer::Play(targets.clone()))), q.marks);
                    let mut wrong = targets.clone();
                    wrong[0] = wrong[0].saturating_add(1);
                    assert_eq!(mark(q, Some(&Answer::Play(wrong))), 0, "{:?} {:?}", q.prompt, mode);
                }
            }
        }
    }

    #[test]
    fn seeds_are_reproducible_and_different() {
        let sig = |p: &Paper| -> String { p.questions.iter().map(|q| format!("{}|{}|{:?}", q.prompt, q.marks, q.kind)).collect::<Vec<_>>().join("\n") };
        for g in 1..=5u8 {
            let a = generate(g, 1234, false);
            let b = generate(g, 1234, false);
            assert_eq!(sig(&a), sig(&b));
            assert_ne!(sig(&a), sig(&generate(g, 1235, false)));
            assert_ne!(sig(&a), sig(&generate(g, 1234, true)));
        }
    }

    #[test]
    fn papers_only_use_topics_up_to_their_grade() {
        for p in all_papers() {
            for q in &p.questions {
                assert!(q.grade <= p.grade, "grade {} paper has a grade {} question: {:?}", p.grade, q.grade, q.prompt);
                assert!(q.acc_max <= acc_limit(p.grade), "grade {} paper uses {} accidentals: {:?}", p.grade, q.acc_max, q.prompt);
                if let Some(sc) = &q.score {
                    for st in &sc.staves {
                        match st.clef {
                            Clef::Alto => assert!(p.grade >= 3, "alto clef in grade {}", p.grade),
                            Clef::Tenor => assert!(p.grade >= 5, "tenor clef in grade {}", p.grade),
                            _ => {}
                        }
                    }
                    assert!(sc.key.unsigned_abs() <= acc_limit(p.grade), "key signature too big for grade {}", p.grade);
                    if let Some((n, d)) = sc.time {
                        assert!(time_pool(p.grade).contains(&(n, d)), "time signature {}/{} in grade {}", n, d, p.grade);
                    }
                }
                if let QKind::Tap { score, .. } = &q.kind {
                    let (n, d) = score.time.unwrap();
                    assert!(time_pool(p.grade).contains(&(n, d)));
                }
            }
        }
        // topic coverage grows: grade 5 papers do use alto/tenor clefs and grade 1 papers never do
        let mut seen_tenor = false;
        let mut seen_alto3 = false;
        for seed in 1..60 {
            for q in generate(5, seed, false).questions {
                seen_tenor |= q.score.as_ref().map(|s| s.staves[0].clef == Clef::Tenor).unwrap_or(false);
            }
            for q in generate(3, seed, false).questions {
                seen_alto3 |= q.score.as_ref().map(|s| s.staves[0].clef == Clef::Alto).unwrap_or(false);
            }
        }
        assert!(seen_tenor && seen_alto3);
    }

    #[test]
    fn question_revision_links_point_at_real_lessons() {
        let units = crate::curriculum::all_units();
        for p in all_papers() {
            for q in &p.questions {
                assert!(crate::curriculum::find_lesson(&units, q.revise).is_some(), "no lesson {} for {:?}", q.revise, q.prompt);
            }
        }
        for t in TERMS {
            assert!(crate::curriculum::find_lesson(&units, t.revise).is_some(), "no lesson {}", t.revise);
        }
    }

    #[test]
    fn bands_and_marking() {
        assert_eq!(band(75), Band::Distinction);
        assert_eq!(band(70), Band::Distinction);
        assert_eq!(band(69), Band::Merit);
        assert_eq!(band(65), Band::Merit);
        assert_eq!(band(64), Band::Pass);
        assert_eq!(band(50), Band::Pass);
        assert_eq!(band(49), Band::Below);
        let p = generate(2, 99, false);
        // a perfect paper: right choice, right notes, perfect taps
        let ans: Vec<Option<Answer>> = p
            .questions
            .iter()
            .map(|q| match &q.kind {
                QKind::Choice { answer, .. } => Some(Answer::Choice(*answer)),
                QKind::Play { targets, .. } => Some(Answer::Play(targets.clone())),
                QKind::Tap { score, bpm } => Some(Answer::Tap(score.onsets().iter().map(|o| o.start as f64 * 60.0 / *bpm as f64).collect())),
            })
            .collect();
        let o = grade_paper(&p, &ans);
        assert_eq!(o.total, 75);
        assert_eq!(o.band, Band::Distinction);
        assert_eq!(o.per_section.iter().map(|s| s.2).sum::<u32>(), 75);
        let none: Vec<Option<Answer>> = vec![None; p.questions.len()];
        assert_eq!(grade_paper(&p, &none).total, 0);
    }

    #[test]
    fn chord_and_tap_marking_rules() {
        // chord: any order and octave, bass note required for inversions
        assert!(play_correct(&[60, 64, 67], &PlayMode::Set { bass_pc: None }, &[67, 72, 64]));
        assert!(!play_correct(&[60, 64, 67], &PlayMode::Set { bass_pc: None }, &[60, 64, 66]));
        assert!(play_correct(&[60, 64, 67], &PlayMode::Set { bass_pc: Some(4) }, &[64, 67, 72]));
        assert!(!play_correct(&[60, 64, 67], &PlayMode::Set { bass_pc: Some(4) }, &[60, 64, 67]));
        // earlier wrong notes do not matter, only the last n
        assert!(play_correct(&[60, 62], &PlayMode::Seq, &[50, 61, 60, 62]));
        // rhythm
        let sc = Score::new(Clef::Rhythm, "q q h").time(4, 4);
        let ok = vec![0.0, 0.8, 1.6];
        assert_eq!(tap_result(&sc, 75.0, &ok), (100, 0));
        assert!(tap_result(&sc, 75.0, &[0.0, 0.8]).0 < 100);
    }

    #[test]
    fn interval_labels_match_the_table() {
        assert_eq!(interval_label(2, 4), "Major 3rd");
        assert_eq!(interval_label(2, 3), "Minor 3rd");
        assert_eq!(interval_label(4, 7), "Perfect 5th");
        assert_eq!(interval_label(3, 6), "Augmented 4th");
        assert_eq!(interval_label(4, 6), "Diminished 5th");
        assert_eq!(interval_label(6, 9), "Diminished 7th");
        assert_eq!(interval_label(9, 16), "Major 10th");
        assert_eq!(interval_label(7, 12), "Perfect octave");
        assert_eq!(interval_label(8, 14), "Major 9th");
        assert_eq!(interval_label(8, 13), "Minor 9th");
    }

    #[test]
    fn key_pools_respect_the_grade() {
        for g in 1..=5u8 {
            let lim = acc_limit(g) as i8;
            assert!(major_pool(g).iter().all(|f| f.abs() <= lim));
            assert!(minor_pool(g).iter().all(|f| f.abs() <= lim));
        }
        assert_eq!(major_pool(1).iter().map(|&f| major_key_name(f)).collect::<Vec<_>>(), vec!["C", "G", "D", "F"]);
        assert_eq!(minor_key_name(0), "A");
        assert_eq!(minor_tonic(-3).pc_name(), "C");
    }

    #[test]
    fn records_roundtrip_and_old_files_load() {
        let mut r = ExamRecords::default();
        r.record(3, false, 58, 20000, 3000);
        r.record(3, false, 51, 20001, 3000);
        r.record(3, true, 66, 20002, 800);
        assert_eq!(r.best_for(3, false), Some(58));
        assert_eq!(r.best_for(3, true), Some(66));
        assert_eq!(r.attempts_for(3, false), 2);
        assert_eq!(r.best_for(1, false), None);
        let s = serde_json::to_string(&r).unwrap();
        let q: ExamRecords = serde_json::from_str(&s).unwrap();
        assert_eq!(q, r);
        let p: crate::progress::Progress = serde_json::from_str(r#"{"completed":["1.1"]}"#).unwrap();
        assert!(p.exams.best.is_empty());
    }
}
