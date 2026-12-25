//! The "Bill Hilton course" section: links to Bill Hilton's free YouTube beginner course, with
//! Tonic's own companion practice for it.
//!
//! Only the video titles are known here. The lessons below are Tonic's own material on the topic
//! each title names; they do not reproduce anything taught in the videos.

use crate::app::{Act, App};
use crate::curriculum::*;
use crate::music::{spell_chord, spell_scale, chord_index, scale_index, SpelledNote, CHORDS, SCALES};
use crate::runner::{RunKind, Runner};
use crate::score::{Clef, Score};
use crate::screens::{page, page_head};
use crate::songs;
use crate::theme::{self, caption, caption_col, pal, DotState, Pill, PillKind};
use eframe::egui::{self, Pos2, Sense, Ui, Vec2};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const PLAYLIST: &str = "PLpOuhygfD7QnP46wUgQudOySX_z2UOhXs";
pub const CHANNEL_URL: &str = "https://www.youtube.com/@BillHilton";
pub const DISCLAIMER: &str = "Tonic is not affiliated with or endorsed by Bill Hilton. The practice exercises here are Tonic's own.";
/// Every lesson id in this section starts with this, so it can never clash with a course id.
pub const PREFIX: &str = "bh.";
const JAZZ: &str = "bh.jazz";

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct HiltonProgress {
    /// Video ids ticked as watched.
    pub watched: BTreeSet<String>,
    /// Companion lesson ids finished. Kept apart from the course's `completed`.
    pub done: BTreeSet<String>,
}

pub struct Video {
    pub id: &'static str,
    /// "01" .. "21", "A", or "" for the extras.
    pub num: &'static str,
    pub topic: &'static str,
    pub lesson: Option<&'static str>,
}

const fn v(id: &'static str, num: &'static str, topic: &'static str, lesson: Option<&'static str>) -> Video {
    Video { id, num, topic, lesson }
}

/// All videos of the playlist, in order.
pub const VIDEOS: [Video; 29] = [
    v("QBH6IpRkVDs", "01", "The Piano Keyboard", Some("bh.1")),
    v("3BULT0-joT0", "02", "Starting to Read Music", Some("bh.2")),
    v("NUVQIwO1SEI", "03", "Reading a Melody", Some("bh.3")),
    v("f9JI_5y0K68", "04", "The Left Hand and the Scale of C Major", Some("bh.4")),
    v("1JVtPB8VJXE", "05", "Learning a Piece", Some("bh.5")),
    v("DQ4-5GwGUBY", "A", "Supplementary Lesson A", Some("bh.a")),
    v("yeP2qRcHuUM", "06", "A New Piece, a New Scale, and Rests", Some("bh.6")),
    v("3UetN01yPTs", "07", "Quavers (Eighth Notes) and Accidentals", Some("bh.7")),
    v("7x20caWKKkQ", "08", "A New Piece, Phrase Marks and Ritenuto", Some("bh.8")),
    v("aU3VEy-4qwM", "09", "The Concept of Musical Key", Some("bh.9")),
    v("ZCdfa9GyyuM", "10", "More Scales, and Playing Staccato", Some("bh.10")),
    v("56bHpksltnA", "11", "Three Pieces to Learn", Some("bh.11")),
    v("lAQL9_Q3rr8", "12", "Rhythm Reading and New Scales", Some("bh.12")),
    v("hKmZNzcTOl0", "13", "2/4 Time and Semiquavers (16th Notes)", Some("bh.13")),
    v("XrecEfB2aCk", "14", "Compound Time", Some("bh.14")),
    v("cBYZZzVYw_M", "15", "Minuet in G", Some("bh.15")),
    v("-D9HVd0ZaPk", "16", "Broken Chord Exercises", Some("bh.16")),
    v("U2WLBHb8vYI", "17", "Learning a Blues Piece", Some("bh.17")),
    v("4ss1cIIM-JY", "18", "How to Play Fur Elise", Some("bh.18")),
    v("5spgARK9bgA", "19", "New Scales and Scale Theory", Some("bh.19")),
    v("F5QyIK0SxJ4", "20", "A New Piece, Prelude in F", Some("bh.20")),
    v("zGNZ-lmxo4c", "21", "What to Do Next", Some("bh.21")),
    v("bJ1kJfs7bGc", "", "8 Piano Lessons Every Adult Beginner Needs", None),
    v("rJwY4JEG9_Y", "", "10 Problems of Self-Taught Pianists (With Solutions)", None),
    v("CrNNfGoz1Hc", "", "The Piano Learning Strategy Adult Students MUST Know", None),
    v("fRqxI7WStvw", "", "Piano Beginners' Top 5 Questions, Answered", None),
    v("SNRcWLDalnk", "", "Three Easy Jazzy Pieces, Part 1/3", Some(JAZZ)),
    v("H0w-TWWFqOE", "", "Three Easy Jazzy Pieces, Part 2/3", Some(JAZZ)),
    v("_6V4pLp0S4A", "", "Three Easy Jazzy Pieces, Part 3/3", Some(JAZZ)),
];

pub fn watch_url(id: &str) -> String {
    format!("https://www.youtube.com/watch?v={id}&list={PLAYLIST}")
}

impl Video {
    pub fn is_extra(&self) -> bool {
        self.num.is_empty()
    }

    /// A numbered lesson is done when watched and practised; an extra when watched.
    pub fn done(&self, p: &HiltonProgress) -> bool {
        p.watched.contains(self.id) && (self.is_extra() || self.lesson.map(|l| p.done.contains(l)).unwrap_or(true))
    }
}

/// The first video (numbered lessons first, then extras) that is not done yet.
pub fn next_up(p: &HiltonProgress) -> Option<&'static Video> {
    VIDEOS.iter().find(|v| !v.done(p))
}

// ------------------------------------------------------------------ theory helpers

fn note(name: &str) -> SpelledNote {
    SpelledNote::parse(name).expect("bad note name")
}

fn join(notes: &[SpelledNote]) -> String {
    notes.iter().map(|n| n.name()).collect::<Vec<_>>().join(" ")
}

fn scale_notes(root: &str, kind: &str) -> Vec<SpelledNote> {
    spell_scale(note(root), &SCALES[scale_index(kind)])
}

fn scale(root: &str, kind: &str) -> String {
    join(&scale_notes(root, kind))
}

fn chord_notes(root: &str) -> Vec<SpelledNote> {
    spell_chord(note(root), &CHORDS[chord_index("Major")])
}

fn chord_pcs(root: &str) -> String {
    chord_notes(root).iter().map(|n| n.pc_name()).collect::<Vec<_>>().join(" ")
}

/// Root, third, fifth, octave, fifth, third, root.
fn broken(root: &str) -> Vec<SpelledNote> {
    let mut c = chord_notes(root);
    c.push(note(root).spell_above(12, 7));
    vec![c[0], c[1], c[2], c[3], c[2], c[1], c[0]]
}

/// The sharps or flats of a major scale, e.g. "F♯ C♯".
fn accidentals(root: &str) -> String {
    let s = scale_notes(root, "Major");
    let mut a: Vec<String> = s[..7].iter().filter(|n| n.acc != 0).map(|n| n.pc_name()).collect();
    if a.is_empty() {
        a.push("none".into());
    }
    a.join(" ")
}

/// Bars `from..to` (zero based, not counting a pickup) of a score with a time signature.
fn bars(s: &Score, from: usize, to: usize) -> Score {
    let start = if from == 0 { 0.0 } else { s.pickup + from as f32 * s.bar_len() };
    let end = s.pickup + to as f32 * s.bar_len();
    let mut out = s.clone();
    for st in &mut out.staves {
        let mut t = 0.0;
        st.events.retain(|e| {
            let keep = t >= start - 0.001 && t < end - 0.001;
            t += e.beats;
            keep
        });
    }
    if from > 0 {
        out.pickup = 0.0;
    }
    out
}

/// A quiz with the right answer placed at `pos` among the wrong ones.
fn ask(prompt: &str, right: &str, wrong: &[&str], pos: usize, explain: &str) -> Step {
    let mut o: Vec<&str> = wrong.to_vec();
    let pos = pos.min(o.len());
    o.insert(pos, right);
    quiz(prompt, &o, pos, explain)
}

fn treble(dsl: &str) -> Score {
    Score::new(Clef::Treble, dsl)
}

fn two_hands(rh: &str, lh: &str) -> Score {
    Score::new(Clef::Treble, rh).staff(Clef::Bass, lh)
}

// ------------------------------------------------------------------ original material

const TUNE_STEPS: &str = "C4q E4q D4q F4q | E4h G4h | F4q D4q E4q D4q | C4w";
const G_TUNE: &str = "G4q A4q B4q rq | C5q A4q B4q rq | D5q C5q B4q A4q | G4h. rq";
const PHRASE_TUNE: &str = "E4q F4q G4h | A4q G4q E4h | F4q E4q D4q E4q | D4w | E4q F4q G4h | A4q B4q C5h | G4q E4q D4q D4q | C4w";
const BLUES_RH: &str = "G4q E4q C4h | rq E4q G4h | G4q E4q C4q E4q | Bb4h G4h | A4q F4q C4h | rq F4q A4h | G4q E4q C4h | rq C4q E4q G4q | B4q G4q D4h | A4q F4q C4h | G4q Eb4q E4q G4q | C5w";
const BLUES_LH: &str = "C3w | C3w | C3w | C3w | F3w | F3w | C3w | C3w | G3w | F3w | C3w | C3w";
const STUDY_RH: &str = "F4e A4e C5e A4e F4e A4e C5q | D4e F4e Bb4e F4e D4e F4e Bb4q | E4e G4e C5e G4e E4e G4e C5q | F4e A4e C5e A4e F4h | A4e C5e F5e C5e A4e C5e F5q | Bb4e D5e F5e D5e Bb4e D5e F5q | G4e C5e E5e C5e Bb4e G4e E4q | F4e A4e C5e A4e F4h";
const STUDY_LH: &str = "F3w | Bb2w | C3w | F3w | F3w | Bb2w | C3w | F2w";
const SWING_TUNE: &str = "C4et ret E4et G4et ret A4et G4q E4q | F4et ret A4et C5et ret A4et G4h | E4et ret G4et A4et ret G4et E4q C4q | D4et ret E4et D4q C4h";

// Für Elise (Beethoven, public domain). The original is in 3/8 with semiquavers; it is written
// here in 3/4 with quavers (every value doubled) so the notes are easier to read.

/// Pickup and first four bars, ending on the held C.
fn elise_start() -> Score {
    two_hands(
        "E5e D#5e | E5e D#5e E5e B4e D5e C5e | A4q re C4e E4e A4e | B4q re E4e G#4e B4e | C5h.",
        "rq | rh. | A2e E3e A3e re rq | E2e E3e G#3e re rq | A2e E3e A3e re rq",
    )
    .time(3, 4)
    .pickup(1.0)
}

/// Eight bars: the opening and its repeat, closing on a held A.
fn elise_full() -> Score {
    two_hands(
        "E5e D#5e | E5e D#5e E5e B4e D5e C5e | A4q re C4e E4e A4e | B4q re E4e G#4e B4e | C5q re E4e E5e D#5e | E5e D#5e E5e B4e D5e C5e | A4q re C4e E4e A4e | B4q re E4e C5e B4e | A4h.",
        "rq | rh. | A2e E3e A3e re rq | E2e E3e G#3e re rq | A2e E3e A3e re rq | rh. | A2e E3e A3e re rq | E2e E3e G#3e re rq | A2e E3e A3e re rq",
    )
    .time(3, 4)
    .pickup(1.0)
}

// ------------------------------------------------------------------ companion lessons

fn steps_for(id: &str) -> Option<Vec<Step>> {
    Some(match id {
        "bh.1" => vec![
            info("Finding your way around", &[
                "The white keys use seven letters, **A to G**, then start again. The black keys sit in groups of **two** and **three**, and that pattern is your map.",
                "**C** is the white key just left of any group of two black keys. **F** is just left of any group of three.",
            ]).keys("C3 C4 C5"),
            ask("Which white key sits just left of a group of two black keys?", "C", &["F", "B", "E"], 1, "Every group of two black keys has C on its left."),
            ask("Which white key sits just left of a group of three black keys?", "F", &["C", "G", "A"], 2, "Every group of three black keys has F on its left."),
            play("Three Cs", "Play every marked C, from low to high.", "C3 C4 C5"),
            play("Three Fs", "Now the Fs: just left of the groups of three.", "F3 F4 F5"),
            ask("How many different letter names do the white keys use?", "7", &["5", "8", "12"], 0, "A B C D E F G, then A again."),
            play("Up the white keys", "Start on middle C and name each key as you play it.", &scale("C4", "Major")).labels(),
        ],
        "bh.2" => vec![
            info("The stave and the treble clef", &[
                "Music is written on five lines, the **stave**. The higher a note sits, the higher it sounds. The **treble clef** is mostly used by the right hand.",
                "From the bottom, the treble lines are **E G B D F**. **Middle C** sits just below, on its own short line.",
            ]).score(tre("C4q D4q E4q F4q G4q")),
            ask("Which note is this?", "Middle C", &["E", "A", "G"], 2, "One short ledger line below the treble stave is middle C.").score(tre("C4w")),
            ask("Which note sits on the bottom line of the treble stave?", "E", &["C", "F", "G"], 1, "The lines from the bottom are E G B D F."),
            ask("Which note is this?", "G", &["E", "B", "F"], 0, "The second line from the bottom is G.").score(tre("G4w")),
            play_score("Read three notes", "Read from left to right and play C, D and E.", treble("C4q D4q E4q C4q | E4q D4q C4h")),
            rhythm("Long and short", "Crotchet = 1 beat, minim = 2, semibreve = 4. Tap each note as it starts.", "q q q q | h h | q q h | w", (4, 4), 76.0),
        ],
        "bh.3" => vec![
            info("Steps and skips", &[
                "Reading a melody is easier if you read the **distance** between notes. A **step** moves to the next letter: line to space. A **skip** jumps over one: line to line, or space to space.",
            ]).score(tre("C4q D4q C4q E4q")),
            ask("C to D is a...", "Step", &["Skip", "Repeat"], 0, "D is the very next letter after C.").score(tre("C4h D4h")),
            ask("E to G is a...", "Skip", &["Step", "Repeat"], 1, "E to G jumps over F.").score(tre("E4h G4h")),
            rhythm("Rhythm first", "Tap the rhythm of the tune you are about to play.", "q q q q | h h | q q q q | w", (4, 4), 76.0),
            play_score("First two bars", "A short Tonic tune. Watch for skips and steps.", bars(&treble(TUNE_STEPS), 0, 2)),
            play_score("The whole tune", "Look one note ahead as you play.", treble(TUNE_STEPS)).hints(false),
        ],
        "bh.4" => vec![
            info("Left hand, bass clef", &[
                "The left hand usually reads the **bass clef**. Its lines from the bottom are **G B D F A**. The C below middle C sits in the second space.",
                "For one octave of **C major** going up, the left hand uses fingers **5 4 3 2 1 3 2 1** (1 is the thumb), and the right hand **1 2 3 1 2 3 4 5**.",
            ]).score(bas("C3q D3q E3q F3q G3q A3q B3q C4q")),
            ask("Which note is this in the bass clef?", "C", &["E", "A", "F"], 3, "The second space of the bass stave is C.").score(bas("C3w")),
            ask("Which pattern of whole (W) and half (H) steps makes a major scale?", "W W H W W W H", &["W H W W H W W", "H W W W H W W"], 1, "Whole, whole, half, whole, whole, whole, half."),
            play("Left hand up", "Fingers 5 4 3 2 1, then 3 2 1 after the thumb.", &scale("C3", "Major")),
            play("Left hand down", "Come back down the same way.", &join(&scale_notes("C3", "Major").into_iter().rev().collect::<Vec<_>>())),
            play("Right hand up", "Thumb tucks under after the third note.", &scale("C4", "Major")),
        ],
        "bh.5" => vec![
            info("A way to learn any piece", &[
                "Look through it first. Learn it in **small pieces**, each hand **on its own**, **slowly**. Join the hands only when both feel easy.",
                "The piece here is the French folk tune **Au clair de la lune**, with a simple bass added by Tonic.",
            ]),
            ask("You keep stumbling at one spot. What helps most?", "Practise just that bar slowly", &["Start again from the top each time", "Play it faster"], 1, "Fix the small piece, then put it back in context."),
            play_score("Right hand", "The first four bars of the melody.", bars(&songs::au_clair(), 0, 4)),
            play_score("Left hand", "Just the bass notes.", Score::new(Clef::Bass, "C3w | C3h G2h | C3h G2h | C3w")),
            play_score("Hands together", "Slow is fine. Press both keys where the notes line up.", two_hands("C4q C4q C4q D4q | E4h D4h | C4q E4q D4q D4q | C4w", "C3w | C3h G2h | C3h G2h | C3w")),
        ],
        "bh.a" => vec![
            info("Tonic's review of lessons 1 to 5", &[
                "This video's title names no topic, so this is simply **Tonic's own mixed review** of the first five lessons: keys, reading, the left hand and putting a tune together.",
            ]),
            ask("The white key just left of three black keys is...", "F", &["C", "D", "B"], 2, "F is left of the group of three."),
            ask("Which note is this?", "E", &["G", "F", "D"], 1, "The bottom line of the treble stave is E.").score(tre("E4w")),
            ask("Which note is this in the bass clef?", "G", &["E", "B", "C"], 0, "The bottom line of the bass stave is G.").score(bas("G2w")),
            play("C major, left hand", "One octave up.", &scale("C3", "Major")),
            rhythm("Mixed values", "Crotchets, minims and a semibreve.", "q q h | h q q | q q q q | w", (4, 4), 80.0),
            play_score("A familiar tune", "The opening of Mary Had a Little Lamb.", bars(&songs::mary(), 0, 4)),
        ],
        "bh.6" => vec![
            info("Rests and G major", &[
                "A **rest** is measured silence, and you count it like a note. A **semibreve rest** hangs under a line; a **minim rest** sits on top of one.",
                "The new scale Tonic practises here is **G major**, which has one sharp: **F♯**.",
            ]).score(treble("G4q rq B4q rq | D5h rh")),
            ask("How many beats does a minim (half) rest last?", "2", &["1", "4"], 1, "Rests have the same lengths as the notes they match."),
            ask("Which sharps or flats does G major have?", &accidentals("G4"), &["B♭", "F♯ C♯", "none"], 0, "G major has one sharp."),
            rhythm("Count the silences", "Tap the notes only. Keep counting through the rests.", "q rq q rq | q q h | rq q rq q | h rh", (4, 4), 76.0),
            play("G major", "One octave. Remember F♯, near the top.", &scale("G4", "Major")),
            play_score("A tune with rests", "A short Tonic tune. Lift your hand at each rest.", treble(G_TUNE).key(1)),
        ],
        "bh.7" => vec![
            info("Quavers and accidentals", &[
                "A **quaver** (eighth note) lasts half a beat. Count two to a beat: **1 and 2 and**.",
                "A **sharp ♯** raises a note by a half step, a **flat ♭** lowers it, and a **natural ♮** cancels either. Written in front of a note, it lasts until the end of the bar.",
            ]).score(treble("C4e D4e E4e F4e G4q F#4q | G4e F4e E4e D4e C4h")),
            ask("How many quavers last as long as one crotchet?", "2", &["3", "4"], 0, "Two halves make one beat."),
            ask("Which key is F♯?", "The black key just right of F", &["The black key just left of F", "The white key right of F"], 1, "Sharp means one half step higher."),
            ask("F♯ is the same key as...", "G♭", &["E♭", "F♭", "A♭"], 2, "One key, two names, depending on the music."),
            rhythm("One and two and", "Quavers fall on the beat and on the 'and'.", "e e q e e q | e e e e h | q e e q e e | w", (4, 4), 72.0),
            play_score("Half steps", "Every key in turn, black ones included.", treble("C4e C#4e D4e D#4e E4q E4q | F4e F#4e G4e G#4e A4q A4q")),
            play_score("Quavers with an accidental", "Play the F♯, then listen for the F natural that follows.", treble("C4e D4e E4e F4e G4q F#4q | G4e F4e E4e D4e C4h")),
        ],
        "bh.8" => vec![
            info("Phrases and holding back", &[
                "A **phrase mark** is a long curve over a group of notes that belong together, like a sentence. Play it smoothly and let your wrist lift gently at the end.",
                "**Ritenuto** (riten.) means held back: take it slower. Its cousin **ritardando** slows down gradually.",
            ]).clip("E4 F4 G4*2 A4 G4 E4*2 F4*1.1 E4*1.25 D4*1.45 E4*1.7 D4*4", 100.0),
            ask("What does a phrase mark show?", "Notes that belong together as one musical sentence", &["Play each note short", "Play louder"], 1, "Shape the whole group, then breathe."),
            ask("Ritenuto asks you to...", "Hold back the speed", &["Speed up", "Play very softly"], 0, "Ritenuto: held back."),
            play_score("First phrase", "Join the notes smoothly, then lift. A short Tonic tune.", bars(&treble(PHRASE_TUNE), 0, 4)),
            play_score("Answering phrase", "Slow down over the last two bars.", bars(&treble(PHRASE_TUNE), 4, 8)),
            play_score("Both phrases", "A breath in the middle, a ritenuto at the end.", treble(PHRASE_TUNE)).hints(false),
        ],
        "bh.9" => vec![
            info("What a key is", &[
                "A piece in a **key** is built from one scale, and its first note, the **tonic**, feels like home. The **key signature** at the start of each line says which notes are always sharp or flat.",
                "Move a tune to another key and it keeps its shape but starts higher or lower.",
            ]),
            ask("In C major, which note feels like home?", "C", &["G", "F", "B"], 0, "The tonic gives the key its name."),
            ask("This signature has one sharp. Which major key is it?", "G major", &["F major", "D major"], 1, "One sharp, F♯, is G major.").score(tre("rw").key(1)),
            ask("This signature has one flat. Which major key is it?", "F major", &["G major", "B♭ major"], 2, "One flat, B♭, is F major.").score(tre("rw").key(-1)),
            play("Home in C", "Degrees 1 3 5 3 1.", "C4 E4 G4 E4 C4"),
            play("The same shape in G", "Same tune, new home.", "G4 B4 D5 B4 G4"),
            play("And in F", "Once more, from F.", "F4 A4 C5 A4 F4"),
        ],
        "bh.10" => vec![
            info("Scales and staccato", &[
                "**Staccato**, a dot above or below a note, means short and detached. Let the key spring back straight away.",
                "Right hand fingering: **G major** is 1 2 3 1 2 3 4 5. **F major** is 1 2 3 4 1 2 3 4, and it has a B♭.",
            ]).clip("C4*0.3 r*0.7 E4*0.3 r*0.7 G4*0.3 r*0.7 C5*0.3 r*0.7", 100.0),
            ask("A dot above or below a note means...", "Short and detached", &["Make it half as long again", "Smooth and joined"], 0, "A dot beside a note lengthens it; above or below it, staccato."),
            ask("Which sharps or flats does F major have?", &accidentals("F4"), &["F♯", "B♭ E♭"], 1, "F major has one flat."),
            play("G major, staccato", "Short, light notes.", &scale("G4", "Major")),
            play("F major, smooth", "Join the notes. Thumb tucks under after B♭.", &scale("F4", "Major")),
            play("F major, staccato", "The same scale, detached.", &scale("F4", "Major")),
        ],
        "bh.11" => vec![
            info("Three public-domain tunes", &[
                "Tonic's three for this lesson: **Lightly Row**, **Twinkle, Twinkle** and **Ode to Joy**. All three are also in the Songbook.",
                "Learn one well before you start the next.",
            ]),
            play_score("Lightly Row", "Steps and skips around middle C.", songs::lightly_row()),
            play_score("Twinkle, Twinkle", "The first eight bars. Note the leap up to G.", bars(&songs::twinkle(), 0, 8)),
            ask("Who wrote the Ode to Joy melody?", "Beethoven", &["Mozart", "Petzold"], 1, "It comes from the finale of his Ninth Symphony."),
            play_score("Ode to Joy, right hand", "The first four bars.", bars(&songs::ode_rh(), 0, 4)),
            play_score("Ode to Joy, together", "Add one held bass note per bar.", bars(&songs::ode_both(), 0, 4)),
        ],
        "bh.12" => vec![
            info("Read rhythm before notes", &[
                "Find the beat, count aloud, then tap the rhythm before you touch the notes. A **dot** after a note adds half its value again.",
                "The new scales here are **D major** (F♯ C♯) and **A major** (F♯ C♯ G♯).",
            ]),
            ask("How many beats is a dotted minim?", "3", &["2", "4"], 1, "2 beats plus half of 2."),
            rhythm("Dotted rhythm", "Hold the dotted crotchet, then tap the quick quaver.", "q. e q q | h q q | q. e h | w", (4, 4), 72.0),
            rhythm("Rests and quavers", "Count through the gaps.", "e e rq e e q | q rq e e e e | h. rq", (4, 4), 72.0),
            ask("Which sharps does D major have?", &accidentals("D4"), &["F♯", "F♯ C♯ G♯"], 2, "Two sharps."),
            play("D major", "One octave, with F♯ and C♯.", &scale("D4", "Major")),
            play("A major", "One octave, with three sharps.", &scale("A3", "Major")),
        ],
        "bh.13" => vec![
            info("2/4 and semiquavers", &[
                "**2/4** has two crotchet beats in a bar: ONE two, like a march.",
                "A **semiquaver** (16th note) lasts a quarter of a beat. Count four to a beat: **1 e and a**.",
            ]).score(Score::new(Clef::Rhythm, "q q | e e q | s s s s q | h").time(2, 4)),
            ask("How many semiquavers fill one crotchet beat?", "4", &["2", "8"], 0, "Four quarters of a beat."),
            ask("In 2/4, how many crotchet beats are in a bar?", "2", &["4", "8"], 1, "The top number counts the beats."),
            rhythm("Four to a beat", "Keep the semiquavers even.", "q e e | s s s s q | e e s s s s | h", (2, 4), 60.0),
            rhythm("Long short short", "A quaver then two semiquavers.", "e s s e s s | s s e q | e s s q | h", (2, 4), 60.0),
            play_score("A little march", "A short Tonic tune. Start slowly.", treble("C4q E4q | G4e E4e C4q | D4s E4s F4s D4s E4q | C4h").time(2, 4)),
        ],
        "bh.14" => vec![
            info("Beats that divide in three", &[
                "In **simple time** each beat splits in two. In **compound time** each beat splits in **three**. **6/8** has two dotted-crotchet beats: ONE two three FOUR five six.",
            ]).score(Score::new(Clef::Rhythm, "e e e e e e | q e q e | q. q.").time(6, 8)),
            ask("How many main beats are in a bar of 6/8?", "2", &["3", "6"], 0, "Two groups of three quavers."),
            ask("Which of these is compound time?", "9/8", &["2/4", "3/4"], 1, "9/8 is three beats, each split in three."),
            rhythm("Swaying", "Feel two big beats in each bar.", "q e q e | q. q. | e e e q e | q. q.", (6, 8), 90.0),
            rhythm("Busier", "All the quavers even.", "e e e e e e | q e q. | q e e e e | q. q.", (6, 8), 90.0),
            play_score("A rocking tune", "A short Tonic tune in 6/8.", treble("C4q E4e G4q E4e | F4q A4e G4q. | E4q G4e F4q D4e | C4q. C4q.").time(6, 8)),
        ],
        "bh.15" => vec![
            info("Minuet in G", &[
                "A dance in **3/4** by **Christian Petzold**, long thought to be by J. S. Bach. It is in the public domain.",
                "Here is a simplified opening: the first **eight bars of the melody only**, without the left hand or ornaments.",
            ]).score(songs::minuet()),
            ask("Which note is sharp all through this key?", "F", &["C", "G"], 1, "The key signature of G major has F♯."),
            ask("How many crotchet beats are in each bar?", "3", &["2", "4"], 0, "3/4: a dance in three."),
            play_score("Bars 1 and 2", "A leap down from D, then walk up.", bars(&songs::minuet(), 0, 2)),
            play_score("Bars 1 to 4", "The first half.", bars(&songs::minuet(), 0, 4)),
            play_score("Bars 5 to 8", "The second half, mostly stepping down.", bars(&songs::minuet(), 4, 8)),
            play_score("All eight bars", "Keep a gentle dancing pulse.", songs::minuet()).hints(false),
        ],
        "bh.16" => {
            let mut all = Vec::new();
            for r in ["C4", "F4", "G4", "C4"] {
                let b = broken(r);
                all.push(format!("{}e {}e {}e {}e {}e {}e {}q", b[0].name(), b[1].name(), b[2].name(), b[3].name(), b[4].name(), b[5].name(), b[6].name()));
            }
            vec![
                info("One note at a time", &[
                    "A **broken chord** plays the notes of a chord one after another instead of together. Set your hand over the whole shape before you start.",
                    "These are Tonic's exercises on the three main chords of C major: **C, F and G**.",
                ]).keys("C4 E4 G4 C5"),
                ask("Which notes make a G major chord?", &chord_pcs("G4"), &[&chord_pcs("F4"), &chord_pcs("C4")], 1, "Root, third and fifth above G."),
                play("Broken C", "Up to the next C and back.", &join(&broken("C4"))),
                play("Broken F", "The same shape from F.", &join(&broken("F4"))),
                play("Broken G", "The same shape from G.", &join(&broken("G4"))),
                play("Left hand pattern", "Low, high, middle, high: C G E G, twice.", "C3 G3 E3 G3 C3 G3 E3 G3"),
                play_score("In rhythm", "C, F, G and home to C, in quavers.", treble(&all.join(" | "))),
            ]
        }
        "bh.17" => vec![
            info("The 12-bar blues", &[
                "A blues often repeats a **12-bar** pattern of three chords. In C: **C C C C | F F C C | G F C C**.",
                "The piece here is a short blues written by Tonic, with one bass note to a bar.",
            ]),
            ask("In the pattern above, which chord starts bar 5?", "F", &["C", "G"], 2, "Bars 5 and 6 move to F, the fourth note of C major."),
            play("The C blues scale", "The flat notes give the bluesy colour.", &scale("C4", "Blues")),
            play_score("The bass line", "Left hand, one note per bar. Count four.", Score::new(Clef::Bass, BLUES_LH)),
            play_score("The first four bars", "Right hand only.", bars(&treble(BLUES_RH), 0, 4)),
            play_score("Right hand, all twelve", "Follow the chord changes.", treble(BLUES_RH)),
            play_score("Hands together", "Take it slowly, one bar at a time.", two_hands(BLUES_RH, BLUES_LH)),
        ],
        "bh.18" => vec![
            info("Für Elise, the opening", &[
                "Beethoven's **Für Elise** is in **A minor** and in three time. It is in the public domain.",
                "**Simplified here:** only the opening theme, up to eight bars, with no pedal, endings or later sections, and the last A simply held. Beethoven wrote it in 3/8 with semiquavers; Tonic writes it in **3/4 with quavers**, which sounds the same and is easier to read.",
            ]).score(elise_start()),
            ask("The piece begins E, D♯, E. How far is D♯ below E?", "A half step", &["A whole step", "A third"], 0, "D♯ is the very next key below E."),
            play_score("The famous figure", "E D♯ E D♯ E B D C, landing on A. Right hand.", treble("E5e D#5e | E5e D#5e E5e B4e D5e C5e | A4h.").time(3, 4).pickup(1.0)),
            play_score("Left hand arpeggios", "A E A for A minor, then E E G♯, then A E A.", Score::new(Clef::Bass, "A2e E3e A3e re rq | E2e E3e G#3e re rq | A2e E3e A3e re rq").time(3, 4)),
            play_score("Right hand, four bars", "The hand reaches down for C E A, then E G♯ B.", Score { staves: vec![elise_start().staves[0].clone()], ..elise_start() }),
            play_score("Hands together, four bars", "Left hand starts each figure; the right hand answers.", elise_start()),
            play_score("Eight bars", "The theme twice, closing on A.", elise_full()).hints(false),
        ],
        "bh.19" => vec![
            info("How scales are built", &[
                "A **major scale** follows **W W H W W W H** from any starting note. A **natural minor** scale follows **W H W W H W W**. Each letter name is used once, which decides whether a black key is a sharp or a flat.",
            ]),
            ask("How many sharps does E major have?", "4", &["2", "3"], 1, &format!("{}.", accidentals("E4"))),
            ask("Which sharps or flats does B♭ major have?", &accidentals("Bb3"), &["B♭", "A♯ D♯"], 0, "Two flats."),
            ask("Which minor scale uses the same notes as C major?", "A minor", &["E minor", "D minor"], 2, "A natural minor is C major's relative minor."),
            play("B♭ major", "Starts and ends on a black key.", &scale("Bb3", "Major")),
            play("E major", "Four sharps.", &scale("E4", "Major")),
            play("A harmonic minor", "The raised 7th, G♯.", &scale("A3", "Harmonic minor")),
        ],
        "bh.20" => vec![
            info("Tonic study in F", &[
                "This is **Tonic's own short study in F major**, made of broken chords. It is **not** the piece in the video and is not a version of it.",
                "F major has one flat, **B♭**.",
            ]).score(two_hands(STUDY_RH, STUDY_LH).key(-1)),
            ask("Which note is flat in F major?", "B", &["E", "F"], 1, "The key signature of F major is B♭."),
            play("F major scale", "Fingers 1 2 3 4, 1 2 3 4.", &scale("F4", "Major")),
            play_score("Bars 1 to 4", "One chord shape to each bar.", bars(&treble(STUDY_RH).key(-1), 0, 4)),
            play_score("Bars 5 to 8", "Higher up, then home.", bars(&treble(STUDY_RH).key(-1), 4, 8)),
            play_score("Left hand", "One long bass note to each bar.", Score::new(Clef::Bass, STUDY_LH).key(-1)),
            play_score("Hands together", "Let the notes flow evenly.", two_hands(STUDY_RH, STUDY_LH).key(-1)),
        ],
        "bh.21" => vec![
            info("Keeping going", &[
                "Tonic's suggestions: a little practice **most days**, a mix of scales, reading and pieces, and one piece slightly beyond you.",
                "In Tonic, carry on with the **Course**, try **Sight-reading** and **Review** under Practice, and pick tunes from the **Songbook**.",
            ]),
            ask("Which usually builds skill faster?", "Short sessions most days", &["One long session a week"], 1, "Spacing practice out helps it stick."),
            rhythm("Still got it?", "Quavers, a dot and a rest.", "q. e e e q | rq q e e q | w", (4, 4), 76.0),
            play("A scale to keep warm", "G major, one octave.", &scale("G4", "Major")),
            play_score("Read something new", "A tune to read at sight.", treble("G4q E4q F4q D4q | E4e F4e G4q C5h | A4q F4q G4q B3q | C4w")).hints(false),
            any_key("Make something up", "Play any eight notes you like on the white keys, and finish on C.", 8),
        ],
        JAZZ => vec![
            info("Swing feel", &[
                "In swing, a pair of quavers is played **long then short**, close to the first and third notes of a triplet. This exercise is Tonic's own.",
                "Listen to the difference: straight first, then swung.",
            ]).clip("C4*0.5 D4*0.5 E4*0.5 F4*0.5 G4*2 r*1 C4*0.667 D4*0.333 E4*0.667 F4*0.333 G4*2", 108.0),
            ask("A swung pair sounds...", "Long then short", &["Short then long", "Perfectly even"], 2, "About two thirds of a beat, then one third."),
            rhythm("Tap the swing", "Each beat is a triplet with the middle note silent.", "et ret et et ret et et ret et et ret et | et ret et et ret et h", (4, 4), 72.0),
            play("Blues notes", "The C blues scale.", &scale("C4", "Blues")),
            play_score("A swinging line", "A short Tonic tune. Lean on the long notes.", treble(SWING_TUNE)),
        ],
        _ => return None,
    })
}

/// The companion lesson (or the swing exercise) with this id.
pub fn lesson_for(id: &str) -> Option<Lesson> {
    let steps = steps_for(id)?;
    let v = VIDEOS.iter().find(|v| v.lesson == Some(id))?;
    let title = match id {
        JAZZ => "Swing feel".to_string(),
        "bh.a" => "Tonic's review: lessons 1 to 5".to_string(),
        "bh.20" => "Tonic study in F".to_string(),
        _ => v.topic.to_string(),
    };
    let minutes = (steps.len() as u32 + 2).max(6);
    Some(Lesson { id: id.to_string(), title, minutes, steps })
}

fn lesson_ids() -> Vec<&'static str> {
    let mut ids: Vec<&'static str> = VIDEOS.iter().filter_map(|v| v.lesson).collect();
    ids.dedup();
    ids
}

/// All companion lessons as one unit, for spaced review only. Never part of the course.
pub fn review_unit() -> Unit {
    Unit { number: 0, title: "BILL HILTON COURSE".into(), blurb: String::new(), lessons: lesson_ids().into_iter().filter_map(lesson_for).collect() }
}

pub fn runner(id: &str) -> Option<Runner> {
    let lesson = lesson_for(id)?;
    let v = VIDEOS.iter().find(|v| v.lesson == Some(id))?;
    let which = match v.num {
        "" => "JAZZY PIECES".to_string(),
        "A" => "SUPPLEMENTARY A".to_string(),
        n => format!("LESSON {n}"),
    };
    Some(Runner::new(RunKind::Lesson, format!("BILL HILTON COURSE  ·  {which}  ·  TONIC PRACTICE"), 0, lesson))
}

/// The next numbered companion lesson after `id`, for the "next lesson" button.
pub fn next_lesson_id(id: &str) -> Option<&'static str> {
    let ids: Vec<&'static str> = VIDEOS.iter().filter(|v| !v.is_extra()).filter_map(|v| v.lesson).collect();
    let i = ids.iter().position(|x| *x == id)?;
    ids.get(i + 1).copied()
}

/// Demo state for snapshots.
pub fn seed_snapshot(p: &mut HiltonProgress) {
    for v in &VIDEOS[..3] {
        p.watched.insert(v.id.to_string());
    }
    for id in ["bh.1", "bh.2"] {
        p.done.insert(id.to_string());
    }
}

// ------------------------------------------------------------------ screen

/// The switch between Tonic's course and this one, at the top of the Course screen.
pub fn course_tabs(ui: &mut Ui, hilton: &mut bool) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        if Pill::new("TONIC COURSE").selected(!*hilton).show(ui).clicked() {
            *hilton = false;
        }
        if Pill::new("BILL HILTON COURSE").selected(*hilton).show(ui).clicked() {
            *hilton = true;
        }
    });
    ui.add_space(14.0);
}

#[derive(Default)]
struct Clicks {
    watch: Option<&'static str>,
    toggle: Option<&'static str>,
    practise: Option<&'static str>,
}

/// WATCH, PRACTISE, WATCHED. `columns` keeps a gap where there is no exercise, so rows line up.
fn buttons(ui: &mut Ui, v: &'static Video, p: &HiltonProgress, c: &mut Clicks, primary: bool, columns: bool) {
    ui.spacing_mut().item_spacing.x = 6.0;
    let kind = if primary { PillKind::Accent } else { PillKind::Outline };
    if Pill::new("WATCH ON YOUTUBE").small().kind(kind).show(ui).on_hover_text("Opens in your browser").clicked() {
        c.watch = Some(v.id);
    }
    match v.lesson {
        Some(l) => {
            if Pill::new("PRACTISE").small().width(84.0).show(ui).clicked() {
                c.practise = Some(l);
            }
        }
        None if columns => {
            ui.allocate_exact_size(Vec2::new(84.0, 1.0), Sense::hover());
        }
        None => {}
    }
    let seen = p.watched.contains(v.id);
    if Pill::new(if seen { "✓ WATCHED" } else { "WATCHED?" }).small().width(92.0).selected(seen).show(ui).clicked() {
        c.toggle = Some(v.id);
    }
}

fn status_line(v: &Video, p: &HiltonProgress) -> String {
    let mut s = Vec::new();
    if v.num == "A" {
        s.push("PRACTICE IS TONIC'S REVIEW OF 1-5");
    } else if v.lesson == Some(JAZZ) {
        s.push("SHARED SWING EXERCISE");
    } else if v.num == "20" {
        s.push("PRACTICE IS TONIC'S OWN STUDY");
    }
    s.push(if p.watched.contains(v.id) { "WATCHED" } else { "NOT WATCHED" });
    if let Some(l) = v.lesson {
        s.push(if p.done.contains(l) { "PRACTISED" } else { "NOT PRACTISED" });
    }
    s.join("  ·  ")
}

fn video_list(ui: &mut Ui, extras: bool, p: &HiltonProgress, next: Option<&str>, c: &mut Clicks) {
    let pl = pal();
    theme::card(ui, |ui| {
        for (i, v) in VIDEOS.iter().filter(|v| v.is_extra() == extras).enumerate() {
            if i > 0 {
                theme::hairline(ui);
            }
            ui.add_space(6.0);
            ui.push_id(v.id, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::new(54.0, 40.0), Sense::hover());
                    let st = if v.done(p) { DotState::Done } else if next == Some(v.id) { DotState::Next } else { DotState::Todo };
                    theme::status_dot(ui.painter(), Pos2::new(r.left() + 6.0, r.center().y), st, 5.0);
                    if !v.num.is_empty() {
                        theme::dot_text(ui.painter(), Pos2::new(r.left() + 20.0, r.center().y - theme::dot_height(2.5) / 2.0), v.num, 2.5, if next == Some(v.id) { pl.accent } else { pl.text }, None);
                    }
                    ui.vertical(|ui| {
                        ui.set_width((ui.available_width() - 360.0).max(200.0));
                        ui.label(theme::title(v.topic, 15.0));
                        ui.label(caption(&status_line(v, p)));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        buttons(ui, v, p, c, false, true);
                    });
                });
            });
            ui.add_space(6.0);
        }
    });
}

impl App {
    pub fn screen_hilton(&mut self, ui: &mut Ui) {
        let p = pal();
        let prog = self.progress.hilton.clone();
        let next = next_up(&prog);
        let done = VIDEOS.iter().filter(|v| v.done(&prog)).count();
        let watched = VIDEOS.iter().filter(|v| prog.watched.contains(v.id)).count();
        let lessons = VIDEOS.iter().filter(|v| !v.is_extra()).count();
        let practised = VIDEOS.iter().filter(|v| !v.is_extra() && v.lesson.map(|l| prog.done.contains(l)).unwrap_or(false)).count();
        let mut tab = true;
        let mut c = Clicks::default();
        page(ui, |ui| {
            course_tabs(ui, &mut tab);
            page_head(ui, "HOW TO PLAY PIANO FOR BEGINNERS  ·  29 VIDEOS", "BILL HILTON COURSE");
            theme::card(ui, |ui| {
                ui.label(theme::body("The videos are by Bill Hilton, free on YouTube."));
                ui.hyperlink_to("Bill Hilton's channel  ↗", CHANNEL_URL);
                ui.add_space(4.0);
                ui.label(theme::muted(DISCLAIMER).size(13.0));
            });
            ui.add_space(8.0);
            theme::card(ui, |ui| {
                ui.horizontal(|ui| {
                    let text = format!("{}/{}", done, VIDEOS.len());
                    let cell = 5.0;
                    let (r, _) = ui.allocate_exact_size(Vec2::new(theme::dot_width(&text, cell) + 18.0, theme::dot_height(cell)), Sense::hover());
                    theme::dot_text(ui.painter(), r.min, &text, cell, p.accent, None);
                    ui.vertical(|ui| {
                        ui.label(caption("DONE"));
                        ui.label(caption(&format!("{watched} WATCHED  ·  {practised}/{lessons} LESSONS PRACTISED")));
                    });
                });
                ui.add_space(10.0);
                let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 10.0), Sense::hover());
                let step = r.width() / VIDEOS.len() as f32;
                for (i, v) in VIDEOS.iter().enumerate() {
                    let at = Pos2::new(r.left() + step * (i as f32 + 0.5), r.center().y);
                    if v.done(&prog) {
                        ui.painter().circle_filled(at, 4.5, p.accent);
                    } else {
                        ui.painter().circle_stroke(at, 4.0, egui::Stroke::new(1.0, p.line));
                    }
                }
            });
            ui.add_space(8.0);
            theme::card(ui, |ui| match next {
                Some(v) => {
                    ui.label(caption_col("NEXT UP", p.accent));
                    ui.add_space(4.0);
                    let head = match v.num {
                        "" => "EXTRA".to_string(),
                        "A" => "SUPPLEMENTARY A".to_string(),
                        n => format!("LESSON {n}"),
                    };
                    ui.label(caption(&format!("{head}  ·  {}", status_line(v, &prog))));
                    ui.label(theme::title(v.topic, 24.0));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| buttons(ui, v, &prog, &mut c, true, false));
                }
                None => {
                    ui.label(caption("ALL DONE"));
                    ui.label(theme::title("You've worked through all 29.", 22.0));
                }
            });
            ui.add_space(18.0);
            ui.label(caption("LESSONS 1 TO 21, WITH SUPPLEMENTARY A"));
            ui.add_space(6.0);
            video_list(ui, false, &prog, next.map(|v| v.id), &mut c);
            ui.add_space(18.0);
            ui.label(caption("EXTRAS"));
            ui.add_space(6.0);
            video_list(ui, true, &prog, next.map(|v| v.id), &mut c);
        });
        self.hilton_tab = tab;
        if let Some(id) = c.watch {
            ui.ctx().open_url(egui::OpenUrl::new_tab(watch_url(id)));
        }
        if let Some(id) = c.toggle {
            let w = &mut self.progress.hilton.watched;
            if !w.remove(id) {
                w.insert(id.to_string());
            }
            self.progress.save();
        }
        if let Some(id) = c.practise {
            self.pending = Some(Act::Lesson(id.to_string()));
        }
    }
}

// ------------------------------------------------------------------ tests

#[cfg(test)]
mod tests {
    use super::*;
    use crate::progress::Progress;
    use crate::songs::check_score;

    #[test]
    fn twenty_nine_videos_with_unique_ids() {
        assert_eq!(VIDEOS.len(), 29);
        let ids: BTreeSet<&str> = VIDEOS.iter().map(|v| v.id).collect();
        assert_eq!(ids.len(), 29);
        assert!(ids.iter().all(|i| i.len() == 11 && i.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')));
        assert_eq!(VIDEOS.iter().filter(|v| v.is_extra()).count(), 7);
        assert_eq!(VIDEOS[5].num, "A");
        assert_eq!(watch_url("QBH6IpRkVDs"), "https://www.youtube.com/watch?v=QBH6IpRkVDs&list=PLpOuhygfD7QnP46wUgQudOySX_z2UOhXs");
    }

    #[test]
    fn companion_lessons_are_well_formed() {
        let companions: Vec<&str> = VIDEOS.iter().filter(|v| !v.is_extra()).filter_map(|v| v.lesson).collect();
        assert_eq!(companions.len(), 22);
        let unit = review_unit();
        assert_eq!(unit.lessons.len(), 23); // plus the swing exercise
        let ids: BTreeSet<&str> = unit.lessons.iter().map(|l| l.id.as_str()).collect();
        assert_eq!(ids.len(), 23);
        assert!(ids.iter().all(|i| i.starts_with(PREFIX)));
        for l in &unit.lessons {
            assert!((4..=8).contains(&l.steps.len()), "{} has {} steps", l.id, l.steps.len());
            assert!(l.steps.iter().filter(|s| s.is_interactive()).count() * 2 > l.steps.len(), "{} is mostly reading", l.id);
            for s in &l.steps {
                let score = match s {
                    Step::Info(i) => i.score.as_ref(),
                    Step::Quiz(q) => {
                        assert!((2..=4).contains(&q.options.len()) && q.answer < q.options.len(), "{}: {}", l.id, q.prompt);
                        let distinct: BTreeSet<&String> = q.options.iter().collect();
                        assert_eq!(distinct.len(), q.options.len(), "{}: repeated option in {}", l.id, q.prompt);
                        q.score.as_ref()
                    }
                    Step::Play(p) => {
                        assert!(!p.targets.is_empty() && (p.any_key || p.targets.iter().all(|t| !t.is_empty())), "{}: {}", l.id, p.title);
                        p.score.as_ref()
                    }
                    Step::Rhythm(r) => Some(&r.score),
                };
                if let Some(sc) = score {
                    check_score(sc).unwrap_or_else(|e| panic!("{} {e}", l.id));
                }
            }
        }
    }

    #[test]
    fn fur_elise_opening_notes() {
        let first: Vec<u8> = elise_full().staves[0].events.iter().take(9).map(|e| e.notes[0].midi() as u8).collect();
        assert_eq!(first, crate::music::parse_midis("E5 D#5 E5 D#5 E5 B4 D5 C5 A4"));
        assert_eq!(elise_full().total_beats(), 1.0 + 8.0 * 3.0);
        assert_eq!(elise_start().total_beats(), 1.0 + 4.0 * 3.0);
    }

    #[test]
    fn finishing_leaves_the_course_alone() {
        let units = all_units();
        assert_eq!(total_lessons(&units), 95);
        assert!(units.iter().flat_map(|u| &u.lessons).all(|l| !l.id.starts_with(PREFIX)));
        let mut p = Progress::default();
        p.dry = true;
        p.complete("bh.1");
        assert!(p.completed.is_empty());
        assert!(p.hilton.done.contains("bh.1"));
        assert!(p.review.lessons.contains_key("bh.1"));
        // old files load, new fields round-trip
        let old: Progress = serde_json::from_str(r#"{"completed":["1.1"]}"#).unwrap();
        assert!(old.hilton.watched.is_empty() && old.hilton.done.is_empty());
        p.hilton.watched.insert(VIDEOS[0].id.into());
        let q: Progress = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert!(VIDEOS[0].done(&q.hilton));
        assert_eq!(next_up(&q.hilton).map(|v| v.num), Some("02"));
    }

    #[test]
    fn companion_questions_come_back_in_review() {
        let units = all_units();
        let mut p = Progress::default();
        p.dry = true;
        p.complete("bh.1");
        let later = crate::progress::today_num() + 10;
        assert_eq!(crate::review_session::due_count(&p, &units, later), 1);
        let (l, tags) = crate::review_session::build(&p, &units, later);
        assert_eq!(tags, vec![Some("lesson:bh.1".to_string())]);
        assert_eq!(l.steps.len(), 1);
    }

    #[test]
    fn next_lesson_order() {
        assert_eq!(next_lesson_id("bh.5"), Some("bh.a"));
        assert_eq!(next_lesson_id("bh.a"), Some("bh.6"));
        assert_eq!(next_lesson_id("bh.21"), None);
        assert_eq!(next_lesson_id(JAZZ), None);
    }
}
