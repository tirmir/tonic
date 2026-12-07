//! Units 12-14: reading further, more rhythm, all the keys.
//!
//! Spellings are computed from `music.rs` wherever practical so that every
//! quiz answer and played target follows the theory engine.

use crate::curriculum::*;
use crate::music::*;
use crate::score::{Clef, Score};

pub fn units() -> Vec<Unit> {
    vec![u12(), u13(), u14()]
}

// ------------------------------------------------------------------ helpers
// (shared with lessons_e and lessons_f)

pub fn sn(s: &str) -> SpelledNote {
    SpelledNote::parse(s).unwrap_or_else(|| panic!("bad note {s:?}"))
}

/// ASCII spelling parseable by the DSL and `targets()`: `F#4`, `Bb3`, `Fx4`.
pub fn asc(n: &SpelledNote) -> String {
    let mut s = String::new();
    s.push(LETTERS[n.letter as usize]);
    match n.acc {
        1 => s.push('#'),
        2 => s.push('x'),
        -1 => s.push('b'),
        -2 => s.push_str("bb"),
        _ => {}
    }
    s.push_str(&n.octave.to_string());
    s
}

pub fn scale_of(root: &str, name: &str) -> Vec<SpelledNote> {
    spell_scale(sn(root), &SCALES[scale_index(name)])
}

pub fn chord_of(root: &str, name: &str) -> Vec<SpelledNote> {
    spell_chord(sn(root), &CHORDS[chord_index(name)])
}

/// Pitch-class names, space separated: `A B C♯ D`.
pub fn names(v: &[SpelledNote]) -> String {
    v.iter().map(|n| n.pc_name()).collect::<Vec<_>>().join(" ")
}

/// Targets string: `A4 B4 C#5`.
pub fn tg(v: &[SpelledNote]) -> String {
    v.iter().map(asc).collect::<Vec<_>>().join(" ")
}

/// One chord as a single target: `C4+E4+G4`.
pub fn blk(v: &[SpelledNote]) -> String {
    v.iter().map(asc).collect::<Vec<_>>().join("+")
}

/// Targets for a list of chords.
pub fn blks(v: &[Vec<SpelledNote>]) -> String {
    v.iter().map(|c| blk(c)).collect::<Vec<_>>().join(" ")
}

/// Score DSL for single notes of one duration: `C4q D4q`.
pub fn run(v: &[SpelledNote], dur: &str) -> String {
    v.iter().map(|n| format!("{}{}", asc(n), dur)).collect::<Vec<_>>().join(" ")
}

/// Score DSL for chords: `C4+E4+G4q`.
pub fn cdsl(v: &[Vec<SpelledNote>], dur: &str) -> String {
    v.iter().map(|c| format!("{}{}", blk(c), dur)).collect::<Vec<_>>().join(" ")
}

/// Clip spec for single notes.
pub fn clip_notes(v: &[SpelledNote], beats: f32) -> String {
    v.iter().map(|n| format!("{}*{}", asc(n), beats)).collect::<Vec<_>>().join(" ")
}

/// Clip spec for chords.
pub fn clip_chords(v: &[Vec<SpelledNote>], beats: f32) -> String {
    v.iter().map(|c| format!("{}*{}", blk(c), beats)).collect::<Vec<_>>().join(" ")
}

/// Raise `v` by an interval, keeping spelling correct.
pub fn transpose(v: &[SpelledNote], semis: i32, steps: i32) -> Vec<SpelledNote> {
    v.iter().map(|n| n.spell_above(semis, steps)).collect()
}

fn ord(n: i32) -> String {
    match n {
        1 => "unison".into(),
        2 => "2nd".into(),
        3 => "3rd".into(),
        _ => format!("{}th", n),
    }
}

/// Name an interval such as "Major 3rd" or "Augmented 4th" (also compound: "Major 10th").
pub fn iv_between(a: &SpelledNote, b: &SpelledNote) -> String {
    let steps = b.diatonic() - a.diatonic();
    let semis = b.midi() - a.midi();
    let (st, sm) = if steps >= 8 { (steps - 7, semis - 12) } else { (steps, semis) };
    let major = [0, 2, 4, 5, 7, 9, 11, 12][st as usize];
    let perfect = matches!(st, 0 | 3 | 4 | 7);
    let d = sm - major;
    let q = if perfect {
        match d {
            0 => "Perfect",
            1 => "Augmented",
            -1 => "Diminished",
            x if x > 1 => "Doubly augmented",
            _ => "Doubly diminished",
        }
    } else {
        match d {
            0 => "Major",
            -1 => "Minor",
            1 => "Augmented",
            -2 => "Diminished",
            x if x > 1 => "Doubly augmented",
            _ => "Doubly diminished",
        }
    };
    let num = if steps >= 8 {
        ord(steps + 1)
    } else if st == 7 {
        "octave".to_string()
    } else {
        ord(st + 1)
    };
    format!("{} {}", q, num)
}

pub fn sharps_of(k: i8) -> String {
    (0..k.max(0) as usize).map(|i| format!("{}♯", LETTERS[SHARP_ORDER[i] as usize])).collect::<Vec<_>>().join(" ")
}

pub fn flats_of(k: i8) -> String {
    (0..(-k).max(0) as usize).map(|i| format!("{}♭", LETTERS[FLAT_ORDER[i] as usize])).collect::<Vec<_>>().join(" ")
}

/// Scale as a Play step with a key signature on the staff.
pub fn scale_step(title: &str, instr: &str, root: &str, name: &str, key: i8) -> Step {
    let sc = scale_of(root, name);
    play_score(title, instr, tre(&run(&sc, "q")).key(key))
}

/// A chord (or interval) played together, shown on a staff with a key signature.
pub fn chord_step(title: &str, instr: &str, notes: &[SpelledNote], key: i8) -> Step {
    play_score(title, instr, tre(&format!("{}w", blk(notes))).key(key))
}

/// Correct answer placed at a position that depends on the prompt, so answers vary.
pub fn qc<S: AsRef<str>>(prompt: &str, correct: &str, wrong: &[S], explain: &str) -> Step {
    let pos = (prompt.len() + correct.len()) % (wrong.len() + 1);
    let mut opts: Vec<&str> = wrong.iter().map(|w| w.as_ref()).collect();
    opts.insert(pos, correct);
    quiz(prompt, &opts, pos, explain)
}

/// Extended scale (`n` notes going up) from a root, for stacking thirds.
pub fn scale_ext(root: &str, name: &str, n: usize) -> Vec<SpelledNote> {
    let def = &SCALES[scale_index(name)];
    let r = sn(root);
    (0..n)
        .map(|i| {
            let (oct, k) = (i / def.degrees.len(), i % def.degrees.len());
            let (s, st) = def.degrees[k];
            r.spell_above(s + 12 * oct as i32, st + 7 * oct as i32)
        })
        .collect()
}

/// Triad built on scale degree `deg` (0 = tonic) with the quality name.
pub fn triad_on(root: &str, scale: &str, deg: usize) -> (Vec<SpelledNote>, &'static str) {
    let e = scale_ext(root, scale, 15);
    let t = vec![e[deg], e[deg + 2], e[deg + 4]];
    let (a, b) = (t[1].midi() - t[0].midi(), t[2].midi() - t[1].midi());
    let q = match (a, b) {
        (4, 3) => "major",
        (3, 4) => "minor",
        (3, 3) => "diminished",
        _ => "augmented",
    };
    (t, q)
}

/// Chord name such as "Am", "F", "Bdim".
pub fn triad_name(t: &[SpelledNote], q: &str) -> String {
    let suf = match q {
        "minor" => "m",
        "diminished" => "dim",
        "augmented" => "aug",
        _ => "",
    };
    format!("{}{}", t[0].pc_name(), suf)
}

/// Spoken name such as "A minor" or "F major".
pub fn triad_words(t: &[SpelledNote], q: &str) -> String {
    format!("{} {}", t[0].pc_name(), q)
}

/// Pick the inversion/octave of each chord that moves least from the previous one.
pub fn voice(chords: &[Vec<SpelledNote>]) -> Vec<Vec<SpelledNote>> {
    let mean = |v: &[SpelledNote]| v.iter().map(|n| n.midi() as f32).sum::<f32>() / v.len() as f32;
    let mut out: Vec<Vec<SpelledNote>> = Vec::new();
    for (i, c) in chords.iter().enumerate() {
        if i == 0 {
            out.push(c.clone());
            continue;
        }
        let pm = mean(&out[i - 1]);
        let mut cur = c.clone();
        let mut best: Option<(f32, Vec<SpelledNote>)> = None;
        for _ in 0..c.len() {
            for sh in -2i8..=2 {
                let cand: Vec<SpelledNote> = cur.iter().map(|n| SpelledNote { octave: n.octave + sh, ..*n }).collect();
                let d = (mean(&cand) - pm).abs();
                if best.as_ref().map(|b| d < b.0).unwrap_or(true) {
                    best = Some((d, cand));
                }
            }
            let mut n0 = cur.remove(0);
            n0.octave += 1;
            cur.push(n0);
        }
        let mut chosen = best.unwrap().1;
        chosen.sort_by_key(|n| n.midi());
        out.push(chosen);
    }
    out
}

/// Move the lowest note up an octave `n` times.
pub fn invert(v: &[SpelledNote], n: usize) -> Vec<SpelledNote> {
    let mut c = v.to_vec();
    for _ in 0..n {
        let mut n0 = c.remove(0);
        n0.octave += 1;
        c.push(n0);
    }
    c
}

// ------------------------------------------------------------------ unit 12

fn u12() -> Unit {
    unit(
        12,
        "READING FURTHER",
        "Stretch the staff above and below, handle double accidentals, and meet the C clefs.",
        vec![
            lesson("Ledger lines and octave signs", 8, vec![
                info("Notes beyond the staff", &[
                    "When a note is too high or too low for the five lines, it gets its own short **ledger lines**. They continue the line-space-line pattern outwards, so you read them exactly as you read the staff itself.",
                    "Above the treble staff the first ledger line is **A**, then the next one is **C**, then **E**. Below the bass staff the first ledger line is **E**, then **C**, then **A**. Count out from the last real line or space.",
                ]).score(grand("A5q C6q E6q", "E2q C2q A1q")).labels(),
                qc("Which note sits on the second ledger line above the treble staff?", "C", &["A", "E"], "From the top line F: G is the space, A the first ledger line, B the next space, C the second ledger line.")
                    .score(tre("C6w")),
                qc("Name this note below the bass staff.", "E", &["D", "F"], "The bottom line is G, the space under it is F, and the first ledger line is E.")
                    .score(bas("E2w")),
                info("The octave sign: 8va", &[
                    "Too many ledger lines are hard to read. The sign **8va** (ottava, 'at the octave') with a dashed bracket over some notes means: play these an **octave higher** than written. **8vb** under the notes means an octave **lower**.",
                    "The notes under the bracket are written an octave away from where you actually play them: that keeps the page tidy.",
                ]).tip("15ma works the same way, but two octaves."),
                qc("Notes sit under a bracket marked 8va. How do they sound?", "An octave higher than written", &["An octave lower than written", "Exactly as written"], "8va tells you to shift up an octave."),
                qc("Which sign would you use to write a very low bass passage without many ledger lines below the staff?", "8vb below the notes", &["8va above the notes", "A tie"], "8vb lowers the pitch by an octave, so the notes can be written higher on the staff."),
                play_score("Read the ledger lines", "Play the notes: the A and C above the treble staff, then the E below the bass staff.", Score::new(Clef::Treble, "A5q C6q rq").no_time().staff(Clef::Bass, "rq rq E2q")).hints(false),
                play("An 8va phrase", "The notes below are written as C E G C, but the bracket says 8va. Play them one octave higher than they look.", "C6 E6 G6 C6")
                    .score(tre("C5q E5q G5q C5q")).hints(false),
            ]),
            lesson("Accidentals in the bar; double sharps and flats", 8, vec![
                info("How long an accidental lasts", &[
                    "A sharp, flat or natural lasts **until the end of the measure**, and only for that exact pitch in that octave. If F♯ appears at the start of a bar, a later F on the same line or space in that bar is also sharp, even with no sign beside it.",
                    "The bar line cancels it. A **natural** sign cancels it earlier. A note tied over the bar line keeps its accidental until the tied note ends.",
                ]).score(Score::new(Clef::Treble, "F#4q A4q F#4q C5q | F4q A4q C5q F5q").time(4, 4)),
                qc("Look at bar 1 above. How is the second F played?", "As F♯: the sharp still applies", &["As F natural", "One octave up"], "An accidental holds for the rest of the bar for that pitch.")
                    .score(Score::new(Clef::Treble, "F#4q A4q F#4q C5q | F4q A4q C5q F5q").time(4, 4)),
                qc("In bar 2, the F4 has no accidental. How does it sound?", "F natural: the bar line cancelled the sharp", &["F♯ carried over", "F♭"], "A new measure starts fresh with the key signature (here, none).")
                    .score(Score::new(Clef::Treble, "F#4q A4q F#4q C5q | F4q A4q C5q F5q").time(4, 4)),
                info("Double sharps and double flats", &[
                    "A **double sharp** raises a note by **two** half steps (one whole step). A **double flat** lowers it by two. They turn up in keys with many accidentals, or when a chord needs a particular spelling.",
                    "F double-sharp sounds like the white key G. B double-flat sounds like the white key A. The spelling is different, but the key you press is the same.",
                ]).score(tre("Fx4h Bbb4h")),
                qc("F double-sharp sounds the same as which note?", "G", &["F♯", "E"], "Two half steps above F is G.").keys("F4 G4"),
                qc("B double-flat sounds the same as which note?", "A", &["B♭", "C"], "Two half steps below B is A."),
                play_score("Play F double-sharp", "The note is written F with two sharps. Which key is it? Press it.", tre("Fx4w")).hints(false),
                play_score("Play B double-flat", "B with two flats: find the key two half steps below B.", tre("Bbb3w")).hints(false),
            ]),
            lesson("The C clefs: alto and tenor", 8, vec![
                info("A clef that points at middle C", &[
                    "The **alto clef** and **tenor clef** are called **C clefs**. The centre of the sign marks the line where **middle C** lives. In alto clef that is the **middle line**; in tenor clef it is the **fourth line** up.",
                    "Once you know where middle C is, count lines and spaces from it. The viola reads alto clef; the cello and trombone move between bass and tenor clef for high passages. Pianists rarely meet them, but scores do.",
                ]).score(Score::new(Clef::Alto, "C4w").no_time()).keys("C4"),
                info("Counting from middle C", &[
                    "**Alto clef, lines from the bottom:** F, A, C, E, G. The spaces from the bottom: G, B, D, F.",
                    "**Tenor clef, lines from the bottom:** D, F, A, C, E. The spaces from the bottom: E, G, B, D.",
                    "Same idea in each: C on its special line, then every other letter in order.",
                ]).score(Score::new(Clef::Tenor, "D3q F3q A3q C4q E4q").no_time()).tip("Above: the tenor clef with its five lines D F A C E. The fourth note is middle C."),
                qc("In alto clef, which line is middle C on?", "The middle line", &["The fourth line", "The bottom line"], "The alto clef centres on the third (middle) line."),
                qc("In tenor clef, which line is middle C on?", "The fourth line from the bottom", &["The middle line", "The top line"], "The tenor clef centres on the fourth line from the bottom."),
                qc("In alto clef, the line just above middle C's line is which note?", "E", &["D", "G"], "Alto lines go F A C E G: the line above C is E."),
                qc("In tenor clef, the top line is which note?", "E", &["C", "G"], "Tenor lines go D F A C E: the top line is E."),
                play_score("Alto clef: the middle line", "Play the note on the middle line of the alto clef.", Score::new(Clef::Alto, "C4w").no_time()),
                play_score("Alto clef: the top line", "Play the note on the top line of the alto clef (lines are F A C E G).", Score::new(Clef::Alto, "G4w").no_time()).hints(false),
                play_score("Tenor clef: the fourth line", "Play the note on the fourth line of the tenor clef: that is middle C's line.", Score::new(Clef::Tenor, "C4w").no_time()).hints(false),
                qc("Which instrument normally reads alto clef?", "Viola", &["Flute", "Trumpet"], "The viola's music is written in alto clef."),
            ]),
        ],
    )
}

// ------------------------------------------------------------------ unit 13

fn u13() -> Unit {
    unit(
        13,
        "MORE RHYTHM",
        "Sixteenth notes, dotted rhythms, triplets, swing, and metres beyond 4/4.",
        vec![
            lesson("Sixteenth notes and rests", 9, vec![
                info("Four to a beat", &[
                    "A **sixteenth note** has **two flags** (or two beams). Four of them fit in one quarter-note beat, so they move twice as fast as eighths. Count them \"1 e & a, 2 e & a\".",
                    "A **sixteenth rest** looks like an eighth rest with two flags. It is a quarter of a beat of silence.",
                ]).score(Score::new(Clef::Rhythm, "s s s s e e h").time(4, 4)),
                qc("How many sixteenth notes fit into one quarter note?", "4", &["2", "8"], "Each sixteenth is a quarter of a beat."),
                rhythm("Four per beat", "Tap every sixteenth note. Count '1 e & a' out loud and keep the speed even.", "s s s s s s s s q q | q s s s s q q", (4, 4), 60.0),
                rhythm("Eighths and sixteenths", "Mix the two speeds: an eighth then two sixteenths, over and over.", "e s s e s s e e q | e s s q q q | q q q q", (4, 4), 60.0),
                qc("Which note lasts the same as two sixteenth notes?", "An eighth note", &["A quarter note", "A half note"], "Two sixteenths make half a beat: one eighth."),
                rhythm("A sixteenth rest", "The first sixteenth is silent. Tap only the notes, and let the rest pass in your head.", "rs s e q q q | e rs s q h", (4, 4), 60.0),
                play_score("A sixteenth run", "Play the four quick notes, then the longer ones.", tre("C4s D4s E4s F4s G4q E4s D4s C4e")),
            ]),
            lesson("Dotted eighth and sixteenth", 8, vec![
                info("Long, then very short", &[
                    "A dot adds half of a note's value. Half of an eighth is a sixteenth, so a **dotted eighth** lasts **three sixteenths**. It is usually followed by one sixteenth to make a full beat: **long-short**, with a bounce.",
                    "It is the same idea as the dotted quarter and eighth you already know, just twice as fast.",
                ]).score(Score::new(Clef::Rhythm, "e. s e. s h").time(4, 4)).clip("C4*0.75 C4*0.25 C4*0.75 C4*0.25 C4*1 C4*2", 80.0),
                qc("How many sixteenths equal a dotted eighth?", "3", &["2", "4"], "An eighth is two sixteenths, plus half of that (one) makes three."),
                qc("Listen. Which rhythm is this?", "Long-short pairs (dotted eighth, sixteenth)", &["Four even sixteenths", "Two even eighths"], "You can hear the bounce: a longer note, then a very quick one.")
                    .clip("G4*0.75 G4*0.25 G4*0.75 G4*0.25 G4*0.75 G4*0.25 G4*1", 80.0).autoplay(),
                rhythm("Dotted pairs", "Tap on the beat, then on the very last sixteenth of the beat. Short taps, keep them tidy.", "e. s e. s h | q e. s q q | e. s e. s e. s e. s", (4, 4), 66.0),
                rhythm("Dotted rhythms in 3/4", "Three beats per bar, a lilt on beat two.", "q e. s q | e. s e. s q | h.", (3, 4), 66.0),
                play_score("A march figure", "Play the long-short notes crisply.", tre("C4e. D4s E4e. F4s G4q E4q C4q")),
            ]),
            lesson("Triplets", 8, vec![
                info("Three in the time of two", &[
                    "A **triplet** squeezes **three notes into the time of two**. Eighth-note triplets give you three evenly spaced notes in one beat (instead of two eighths), written under a small **3**. Count them \"trip-a-let, trip-a-let\".",
                    "Compare: two eighths feel like \"1 and\", triplets feel like \"1 trip-let\". The beat stays steady; only the splitting changes. A quarter-note triplet is three quarters spread across two beats.",
                ]).score(Score::new(Clef::Rhythm, "et et et et et et q q").no_time()),
                qc("A triplet puts three notes into the time normally taken by how many of the same notes?", "2", &["3", "4"], "Three in the space of two."),
                qc("Listen. How is each beat divided?", "Into three even notes (triplets)", &["Into two even notes", "Into four even notes"], "Three-per-beat has a rolling feel; two-per-beat sounds square.")
                    .clip("C4*0.3333 D4*0.3333 E4*0.3333 C4*0.3333 D4*0.3333 E4*0.3333 G4*1", 80.0).autoplay(),
                rhythm("Eighth-note triplets", "Tap each triplet note evenly: 'trip-a-let' on each beat.", "et et et q q q | et et et et et et h | q et et et h", (4, 4), 72.0),
                rhythm("Triplets and quarters", "Alternate a triplet beat with plain quarters.", "et et et q et et et q | q et et et q q | h q q", (4, 4), 72.0),
                play_score("Triplet arpeggio", "Roll up the chord C E G in triplets, then land on a quarter.", tre("C4et E4et G4et C5et G4et E4et C4q")),
            ]),
            lesson("Common time, cut time and pickups", 7, vec![
                info("Two signs and a short bar", &[
                    "**Common time** is another name for 4/4, written with a big **C**. **Cut time** (alla breve) is a C with a vertical line: it means **2/2**, two **half-note** beats per bar. The notes look the same as in 4/4, but you feel two beats instead of four.",
                    "A **pickup** (anacrusis) is a short first bar that holds only the last beat or beats of a bar. Play it, then the music flows into the first full bar. Often the final bar is short by the same amount.",
                ]).score(Score::new(Clef::Rhythm, "h h | q q h").time(2, 2)),
                qc("Which sign means cut time?", "A C with a line through it", &["A plain C", "A circle"], "The slashed C is 2/2. The plain C is 4/4."),
                qc("How many quarter notes fit in a bar of 2/2?", "4", &["2", "8"], "2/2 has two half notes per bar, which equals four quarters."),
                qc("A piece in 4/4 starts with a one-beat pickup. How many beats are in the last bar if the music finishes cleanly?", "3", &["1", "4"], "The pickup and the last bar together make one complete bar: 1 + 3 = 4."),
                rhythm("Tap in 2/2", "Feel two big beats per bar, one for each half note. The clicks sound on the half notes.", "h h | q q h | q q q q | w", (2, 2), 120.0),
                play_score("A pickup", "The first note is a one-beat pickup. Play it, then the first full bar.", Score::new(Clef::Treble, "G4q | C5h E5q | D5h C5q").time(3, 4).pickup(1.0)),
            ]),
            lesson("Compound time: 9/8 and 12/8", 9, vec![
                info("Beats of three", &[
                    "In **6/8** you feel two beats, each a dotted quarter divided into three eighths. The same rule extends: **9/8** has **three** beats, **12/8** has **four**, **3/8** has just **one** per bar. Take the top number and divide by three to find the beats.",
                    "The beat note is the **dotted quarter**. Look at how the eighths are grouped to see the beats.",
                ]).score(Score::new(Clef::Rhythm, "q. e e e q. | q. q. q. | q. q e q.").time(9, 8)),
                qc("How many beats do you feel in a bar of 12/8?", "4", &["12", "3"], "12 eighths in groups of three give four dotted-quarter beats."),
                qc("In 9/8, which note gets one beat?", "A dotted quarter", &["An eighth", "A quarter"], "A dotted quarter holds three eighths: one beat in compound time."),
                qc("6/8 and 3/4 both hold six eighths. What is the difference?", "6/8 groups them 3+3 (two beats); 3/4 groups them 2+2+2 (three beats)", &["There is no difference", "6/8 is always faster"], "The grouping creates the feel: two rocking beats versus three."),
                rhythm("Nine-eight", "Three beats per bar, each a dotted quarter. Tap the notes you see.", "q. q. q. | q. e e e q. | q. q e q. | q. q. q.", (9, 8), 104.0),
                rhythm("Twelve-eight", "Four beats per bar. Slow and rolling.", "q. q. q. q. | q. e e e q. q. | q. q. h. | h. q. q.", (12, 8), 104.0),
                rhythm("Three-eight", "One beat per bar. The click lands on every bar.", "q. | e e e | q. | q e", (3, 8), 104.0),
            ]),
            lesson("Syncopation and swing", 8, vec![
                info("Off the beat", &[
                    "**Syncopation** puts the emphasis where you don't expect it: on weak beats, on the 'and' of a beat, or by tying a weak note across a strong one. It is what makes music dance.",
                    "**Swing** is a jazz feel. Pairs of eighths are written evenly but played **long-short**, like the first and third notes of a triplet. An **accent** sign (>) marks the notes to push.",
                ]).clip("C4*0.5 C4*1 C4*1 C4*1 C4*0.5 C4*0.5 C4*1.5 C4*1 C4*1", 90.0),
                qc("Which part of the beat is the 'off-beat'?", "The 'and' between the beats", &["Beat 1", "Beat 3"], "Off-beats are the 'ands': the spaces between the numbers."),
                rhythm("On the ands", "Tap only on the 'ands': the rests fall on the beats. Keep counting 1 & 2 & 3 & 4 &.", "re e re e re e re e | re e q re e q", (4, 4), 72.0),
                rhythm("A syncopated bar", "A note on the 'and', held across the beat. Count carefully.", "e q q q e | e q. q q | q e q. q", (4, 4), 72.0),
                qc("In a swing feel, how are written eighth notes played?", "Long-short, like triplet pairs", &["Perfectly even", "Both very short"], "Swung eighths: the first is long, the second short."),
                rhythm("Swing it", "Tap long-short pairs: each pair equals one beat, as in a triplet with the middle note tied.", "qt et qt et qt et qt et | qt et qt et q q", (4, 4), 80.0),
                play_score("A swung phrase", "Play this pattern with a bounce: written even, felt long-short.", tre("G4e A4e G4e E4e C4q E4q G4e A4e G4e E4e C4h")),
            ]),
            lesson("Unusual metres and values", 8, vec![
                info("Five, seven and beyond", &[
                    "Some music uses **irregular** time signatures such as **5/4** and **7/8**. The bar is split into uneven groups: 5/4 as 3+2 or 2+3, 7/8 as 2+2+3 (or 3+2+2). The grouping decides where you feel the strong beats.",
                    "Longer and rarer values: a **breve** is two whole notes. A **double dot** adds half and then a quarter of the note: a double-dotted half lasts 3½ beats. A **quintuplet** fits five notes into the time of four; a sextuplet fits six.",
                ]).tip("Count 5/4 as ONE two three FOUR five; 7/8 as ONE two THREE four FIVE six seven."),
                qc("How many quarter-note beats is a double-dotted half note?", "3½", &["3", "4"], "2 + 1 + ½ = 3½."),
                qc("A breve is equal to how many whole notes?", "2", &["4", "1"], "Breve means 'short' in old notation, but it is the longest common value: two whole notes."),
                qc("Which grouping is normal for a 7/8 bar?", "2 + 2 + 3", &["4 + 4", "3 + 3 + 3"], "Seven eighths are shared as 2+2+3 (or 3+2+2, or 2+3+2)."),
                rhythm("Five-four as 3+2", "Three beats then two beats per bar. Tap what you see.", "q q q h | h. h | q q q q q", (5, 4), 100.0),
                rhythm("Seven-eight as 2+2+3", "The click is on every eighth. Group the taps 2, 2, 3.", "q q q. | e e e e e e e | q e e q.", (7, 8), 100.0),
                qc("A quintuplet fits five notes into the time of how many normal notes?", "4", &["3", "5"], "Five in the time of four."),
            ]),
            lesson("Beaming and rest rules", 7, vec![
                info("Show the beat", &[
                    "**Beams** join eighth and sixteenth notes into groups that show the beat. In 4/4 you can beam a half-bar together, but never hide beat 3 (the middle of the bar) inside one long beam of four beats. In 3/4, beam in groups that match each beat or the whole bar.",
                    "**Rests** also follow the beat: fill each beat with rests so the player can see it. A whole bar of silence is always a **whole rest**, in every simple time signature, even in 3/4.",
                ]).score(Score::new(Clef::Rhythm, "e e e e e e e e").time(4, 4)),
                qc("How should you write a bar of complete silence in 3/4?", "With a whole rest", &["With three quarter rests", "With a dotted half rest"], "A whole rest means 'this whole measure is silent' in any simple time."),
                qc("In 4/4, which grouping of eight eighth notes keeps the beats clear?", "Two groups of four (beats 1-2 and 3-4)", &["One group of eight", "Groups of three and five"], "Beam by half-bars so the middle of the bar stays visible."),
                qc("A quarter note on beat 1 is followed by silence on beat 2 and two eighths. What is the correct rest?", "A quarter rest", &["Two eighth rests tied", "A half rest"], "Fill the beat with the matching rest value: one quarter rest."),
                rhythm("An eighth rest on beat 2", "Tap the quarter, skip the first half of beat 2, then tap.", "q re e q q | re e re e q q", (4, 4), 72.0),
                rhythm("Rests that fill the beat", "The rests make the beat visible. Keep counting through them.", "q q re e re e | e e re e q q", (4, 4), 72.0),
            ]),
        ],
    )
}

// ------------------------------------------------------------------ unit 14

fn major_keys_triad(root: &str) -> Vec<SpelledNote> {
    chord_of(root, "Major")
}

fn u14() -> Unit {
    let a = scale_of("A4", "Major");
    let e = scale_of("E4", "Major");
    let b = scale_of("B4", "Major");
    let bb = scale_of("Bb4", "Major");
    let eb = scale_of("Eb4", "Major");
    let ab = scale_of("Ab4", "Major");
    let fs = scale_of("F#4", "Major");
    let gb = scale_of("Gb4", "Major");
    let d_h = scale_of("D4", "Harmonic minor");
    // a short tune in C, then moved to G and F
    let tune_c = vec![sn("C4"), sn("D4"), sn("E4"), sn("C4")];
    let tune_g = transpose(&tune_c, 7, 4);
    let tune_f = transpose(&tune_c, 5, 3);
    let dm = scale_of("D4", "Major");
    unit(
        14,
        "ALL THE KEYS",
        "Every major and minor key, from A and B♭ all the way to six accidentals.",
        vec![
            lesson("Sharp keys: A, E and B major", 9, vec![
                info("Adding sharps", &[
                    "Each new sharp key adds one sharp to the last, always in the order **F C G D A E B**. G has 1 sharp, D has 2, then **A major has 3**, **E major has 4** and **B major has 5**.",
                    &format!("A major uses {}. A major: {}. E major uses {}. E major: {}. B major ({}): {}.", sharps_of(3), names(&a), sharps_of(4), names(&e), sharps_of(5), names(&b)),
                ]).score(tre(&run(&a, "q")).key(3)).labels(),
                qc("Which sharps are in E major?", &sharps_of(4), &[sharps_of(3), sharps_of(5)], "E major has four sharps: the first four of F C G D A E B."),
                qc("Which major key has five sharps?", &major_key_name(5), &[major_key_name(4), major_key_name(6)], "Five sharps (F C G D A) belong to B major.")
                    .score(tre("rw").key(5)),
                scale_step("A major scale", "Three sharps: C♯, F♯ and G♯. Play the full scale up.", "A4", "Major", 3).labels(),
                scale_step("E major scale", "Four sharps. Notice the new D♯.", "E4", "Major", 4).labels(),
                scale_step("B major scale", "Five sharps, and the black keys fall nicely under the long fingers.", "B4", "Major", 5).labels(),
                chord_step("Tonic triad of A major", "Play A, C♯ and E together.", &major_keys_triad("A4"), 3),
                chord_step("Tonic triad of E major", "Play E, G♯ and B together.", &major_keys_triad("E4"), 4),
            ]),
            lesson("Flat keys: B♭, E♭ and A♭ major", 9, vec![
                info("Adding flats", &[
                    "The flats arrive in the order **B E A D G C F**, the reverse of the sharp order. Here is a shortcut: in any flat key, the **second-to-last flat** names the key. **B♭ major has 2 flats**, **E♭ major has 3**, **A♭ major has 4**.",
                    &format!("B♭ major: {}. E♭ major: {}. A♭ major: {}.", names(&bb), names(&eb), names(&ab)),
                ]).score(tre(&run(&eb, "q")).key(-3)).labels(),
                qc("Which flats are in A♭ major?", &flats_of(-4), &[flats_of(-3), flats_of(-2)], "A♭ major has four flats: B E A D, each lowered.").score(tre("rw").key(-4)),
                qc("Which key has four flats?", &major_key_name(-4), &[major_key_name(-3), major_key_name(-5)], "Four flats: B♭ E♭ A♭ D♭. The second-to-last flat, A♭, names the key.")
                    .score(tre("rw").key(-4)),
                scale_step("B♭ major scale", "Two flats: B♭ and E♭. Play the scale up.", "Bb4", "Major", -2).labels(),
                scale_step("E♭ major scale", "Three flats: B♭, E♭ and A♭.", "Eb4", "Major", -3).labels(),
                scale_step("A♭ major scale", "Four flats: add D♭.", "Ab4", "Major", -4).labels(),
                chord_step("Tonic triad of B♭ major", "Play B♭, D and F together.", &major_keys_triad("Bb4"), -2),
                chord_step("Tonic triad of E♭ major", "Play E♭, G and B♭ together.", &major_keys_triad("Eb4"), -3),
            ]),
            lesson("Six and seven accidentals", 8, vec![
                info("Two names for one key", &[
                    "**F♯ major** has **6 sharps**; **G♭ major** has **6 flats**. They sound identical, because F♯ and G♭ are the same black key. Keys like these are called **enharmonic keys**. The same goes for **C♯ major** (7 sharps) and **D♭ major** (5 flats), and **C♭ major** (7 flats) with **B major** (5 sharps).",
                    &format!("F♯ major: {}. G♭ major: {}. Notice E♯ in the first and C♭ in the second: they are the white keys F and B.", names(&fs), names(&gb)),
                ]).score(tre(&run(&fs, "q")).key(6)),
                qc("Which major key is the enharmonic partner of G♭ major?", "F♯ major", &["E♭ major", "A♭ major"], "G♭ and F♯ are the same pitch: their keys sound the same.").score(tre("rw").key(-6)),
                qc("D♭ major (5 flats) or C♯ major (7 sharps): which has fewer accidentals?", "D♭ major", &["C♯ major", "They are equal"], "Five flats are easier to read than seven sharps, so composers usually choose D♭."),
                qc("How many sharps does F♯ major have?", "6", &["5", "7"], "Six: F C G D A E, with E♯ as the 7th note.").score(tre("rw").key(6)),
                scale_step("F♯ major scale", "Six sharps. Four of the black keys fall under your longer fingers, which is why this key feels comfortable.", "F#4", "Major", 6).labels(),
                scale_step("G♭ major scale", "The same keys as F♯ major, with different spelling: six flats.", "Gb4", "Major", -6).labels(),
                qc("How many flats does C♭ major have?", "7", &["5", "6"], "All seven: B E A D G C F are flat. It sounds the same as B major.").score(tre("rw").key(-7)),
            ]),
            lesson("Minor keys and key signatures", 9, vec![
                info("Minor key signatures", &[
                    "A minor key shares the key signature of its **relative major**, three half steps above its tonic. So **A minor** has no sharps or flats, **E minor** has one sharp, **D minor** has one flat, **C minor** has three flats.",
                    "In **harmonic minor** the raised 7th is **not** in the key signature: it's written as an accidental beside the note each time. The **parallel minor** shares the tonic of a major key (C major and C minor) but has three more flats.",
                ]).score(tre(&run(&d_h, "q")).key(-1)).labels(),
                qc("What is the relative minor of E♭ major?", &format!("{} minor", minor_key_name(-3)), &["B♭ minor", "A♭ minor"], "E♭ major has 3 flats; count down three half steps from E♭ to find C.").score(tre("rw").key(-3)),
                qc("How many flats are in the key signature of D minor?", "1", &["0", "2"], "D minor shares F major's signature: one flat.").score(tre("rw").key(-1)),
                qc("G minor shares its key signature with which major key?", "B♭ major", &["F major", "D major"], "Three half steps above G is B♭: both have two flats."),
                qc("In harmonic minor, where does the raised 7th appear?", "As an accidental beside the note", &["In the key signature", "It is not raised"], "The signature stays as the natural minor; the raised 7th is added where needed."),
                scale_step("D harmonic minor", "One flat in the signature, and the raised 7th is C♯. Play it up.", "D4", "Harmonic minor", -1).labels(),
                scale_step("E harmonic minor", "One sharp in the signature, and the raised 7th is D♯.", "E4", "Harmonic minor", 1).labels(),
                scale_step("C natural minor", "Three flats: E♭, A♭, B♭. This is the relative minor of E♭ major.", "C4", "Natural minor", -3).labels(),
            ]),
            lesson("Transposing a melody", 9, vec![
                info("Same tune, new key", &[
                    "**Transposing** means moving music to a new key while keeping its shape. Every note moves by the **same interval**. Singers and instruments in different pitches need this all the time.",
                    &format!("Here is a four-note phrase in C major: {}. Raise every note by a perfect 5th and it becomes {} (G major). Raise it a perfect 4th and it becomes {} (F major).", names(&tune_c), names(&tune_g), names(&tune_f)),
                    "Method: set the new key signature first, then move each note. Accidentals move too, so a raised 7th stays the raised 7th of the new key.",
                ]).score(tre(&run(&tune_c, "q"))),
                qc("A tune in C major is moved up a perfect 5th. What is the new key?", "G major", &["F major", "D major"], "C up a 5th is G."),
                qc("A tune in G major is moved up a major 2nd. How many sharps does the new key signature have?", &format!("3 ({})", major_key_name(3)), &["2 (D major)", "4 (E major)"], "G up a 2nd is A, and A major has three sharps."),
                play_score("The phrase in C", "Play the phrase in C major first.", tre(&run(&tune_c, "q"))),
                play_score("Moved to G", "Every note moves up a perfect 5th: now in G major.", tre(&run(&tune_g, "q")).key(1)),
                play_score("Moved to F", "Move the original phrase up a perfect 4th: now in F major.", tre(&run(&tune_f, "q")).key(-1)),
                qc("A tune in G major has an F♯. It moves to D major. What happens to that note?", &format!("It becomes {}, the new leading note", dm[6].pc_name()), &["It stays F♯", "It becomes E♭"], "F♯ is the 7th degree of G major; the 7th degree of D major is C♯.").clip(&clip_notes(&scale_of("G4", "Major")[4..], 1.0), 100.0),
            ]),
        ],
    )
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::curriculum::{all_units, Step};
    use crate::songs::check_score;

    fn new_lessons() -> Vec<crate::curriculum::Lesson> {
        all_units().into_iter().filter(|u| u.number >= 12).flat_map(|u| u.lessons).collect()
    }

    fn quiz_answer(id: &str, prompt_part: &str) -> String {
        let l = new_lessons().into_iter().find(|l| l.id == id).unwrap_or_else(|| panic!("no lesson {id}"));
        for s in &l.steps {
            if let Step::Quiz(q) = s {
                if q.prompt.contains(prompt_part) {
                    return q.options[q.answer].clone();
                }
            }
        }
        panic!("no quiz {prompt_part:?} in {id}");
    }

    #[test]
    fn syllabus_shape() {
        let units = all_units();
        let nums: Vec<u32> = units.iter().map(|u| u.number).collect();
        assert_eq!(nums, (1..=19).collect::<Vec<u32>>());
        let counts: Vec<usize> = units.iter().filter(|u| u.number >= 12).map(|u| u.lessons.len()).collect();
        assert_eq!(counts, vec![3, 8, 5, 3, 3, 11, 6, 4]);
        assert_eq!(new_lessons().len(), 43);
        // ids unique across the whole course, titles unique among the new ones
        let mut ids: Vec<String> = units.iter().flat_map(|u| u.lessons.iter().map(|l| l.id.clone())).collect();
        ids.sort();
        let n = ids.len();
        ids.dedup();
        assert_eq!(ids.len(), n);
        let mut titles: Vec<String> = new_lessons().iter().map(|l| l.title.clone()).collect();
        titles.sort();
        let n = titles.len();
        titles.dedup();
        assert_eq!(titles.len(), n);
        // existing ids stay put
        assert!(units[0].lessons[0].id == "1.1" && units[10].lessons.last().unwrap().id.starts_with("11."));
    }

    #[test]
    fn new_lessons_are_interactive_and_valid() {
        for l in new_lessons() {
            assert!(l.steps.len() >= 5, "{} too short", l.id);
            let interactive = l.steps.iter().filter(|s| s.is_interactive()).count();
            assert!(interactive >= 3, "{} {} has only {} interactive steps", l.id, l.title, interactive);
            for s in &l.steps {
                match s {
                    Step::Info(i) => {
                        if let Some(sc) = &i.score {
                            check_score(sc).unwrap_or_else(|e| panic!("{}: {e}", l.id));
                        }
                    }
                    Step::Quiz(q) => {
                        if let Some(sc) = &q.score {
                            check_score(sc).unwrap_or_else(|e| panic!("{}: {e}", l.id));
                        }
                        assert!(q.options.len() >= 2 && q.options.len() <= 4, "{}: option count in {:?}", l.id, q.prompt);
                        assert!(q.answer < q.options.len());
                        let mut o = q.options.clone();
                        o.sort();
                        o.dedup();
                        assert_eq!(o.len(), q.options.len(), "{}: duplicate options in {:?}", l.id, q.prompt);
                        if q.autoplay {
                            assert!(q.clip.is_some(), "{}: autoplay without clip", l.id);
                        }
                        if let Some(c) = &q.clip {
                            assert!(c.events.iter().any(|e| !e.notes.is_empty()), "{}: silent clip", l.id);
                        }
                    }
                    Step::Play(p) => {
                        if let Some(sc) = &p.score {
                            check_score(sc).unwrap_or_else(|e| panic!("{}: {e}", l.id));
                        }
                        assert!(!p.targets.is_empty());
                        for t in &p.targets {
                            assert!(p.any_key || !t.is_empty(), "{}: empty target", l.id);
                            assert!(t.iter().all(|&m| (21..=108).contains(&m)), "{}: target off the piano", l.id);
                        }
                        if let (Some(sc), false) = (&p.score, p.any_key) {
                            // a score and targets that disagree must be a deliberate 8va-style step
                            let on: Vec<Vec<u8>> = sc.onsets().iter().map(|o| o.midis()).collect();
                            if on != p.targets {
                                assert_eq!(on.len(), p.targets.len(), "{}: score/target length", l.id);
                                assert_eq!(l.id, "12.1");
                            }
                        }
                    }
                    Step::Rhythm(r) => {
                        check_score(&r.score).unwrap_or_else(|e| panic!("{}: {e}", l.id));
                        assert!(r.score.staves[0].events.iter().any(|e| !e.is_rest()));
                    }
                }
            }
        }
    }

    #[test]
    fn spelling_helpers_follow_music_rs() {
        assert_eq!(names(&scale_of("Eb4", "Major")), "E♭ F G A♭ B♭ C D E♭");
        assert_eq!(names(&scale_of("F#4", "Major")), "F♯ G♯ A♯ B C♯ D♯ E♯ F♯");
        assert_eq!(names(&scale_of("Gb4", "Major")), "G♭ A♭ B♭ C♭ D♭ E♭ F G♭");
        assert_eq!(names(&scale_of("D4", "Harmonic minor")), "D E F G A B♭ C♯ D");
        assert_eq!(minor_key_name(3), "F♯");
        assert_eq!(key_sig_map(3)[3], 1);
        assert_eq!(sharps_of(4), "F♯ C♯ G♯ D♯");
        assert_eq!(flats_of(-4), "B♭ E♭ A♭ D♭");
        assert_eq!(major_key_name(-4), "A♭");
        assert_eq!(iv_between(&sn("C4"), &sn("F#4")), "Augmented 4th");
        assert_eq!(iv_between(&sn("C4"), &sn("Gb4")), "Diminished 5th");
        assert_eq!(iv_between(&sn("Ab4"), &sn("C5")), "Major 3rd");
        assert_eq!(iv_between(&sn("F4"), &sn("G#4")), "Augmented 2nd");
        assert_eq!(iv_between(&sn("B3"), &sn("Ab4")), "Diminished 7th");
        assert_eq!(iv_between(&sn("C4"), &sn("E5")), "Major 10th");
        assert_eq!(iv_between(&sn("E4"), &sn("F5")), "Minor 9th");
        assert_eq!(iv_between(&sn("E4"), &sn("C#5")), "Major 6th");
        assert_eq!(sn("Fx4").midi(), sn("G4").midi());
        assert_eq!(sn("Bbb3").midi(), sn("A3").midi());
        // asc() round-trips
        for s in ["F#4", "Bb3", "Fx4", "Bbb2", "C4"] {
            assert_eq!(asc(&sn(s)), s);
        }
    }

    #[test]
    fn triads_and_voice_leading() {
        let q: Vec<&str> = (0..7).map(|d| triad_on("C4", "Major", d).1).collect();
        assert_eq!(q, vec!["major", "minor", "minor", "major", "major", "minor", "diminished"]);
        let (t, qq) = triad_on("G4", "Major", 5);
        assert_eq!(triad_words(&t, qq), "E minor");
        let (t, qq) = triad_on("A4", "Natural minor", 6);
        assert_eq!(triad_name(&t, qq), "G");
        let v = voice(&[chord_of("C4", "Major"), chord_of("F4", "Major")]);
        assert_eq!(names(&v[1]), "C F A");
        let inv = invert(&chord_of("G3", "Dominant 7th"), 1);
        assert_eq!(names(&inv), "B D F G");
        assert_eq!(inv[0].octave, 3);
    }

    #[test]
    fn sample_quiz_answers_match_theory() {
        assert_eq!(quiz_answer("14.1", "Which sharps are in E major"), "F♯ C♯ G♯ D♯");
        assert_eq!(quiz_answer("14.1", "five sharps"), "B");
        assert_eq!(quiz_answer("14.2", "four flats"), "A♭");
        assert_eq!(quiz_answer("14.3", "enharmonic partner"), "F♯ major");
        assert_eq!(quiz_answer("14.4", "relative minor of E♭"), "C minor");
        assert_eq!(quiz_answer("14.4", "D minor"), "1");
        assert_eq!(quiz_answer("14.5", "F♯"), "It becomes C♯, the new leading note");
        assert_eq!(quiz_answer("16.1", "A♭ up to C"), "Major 3rd");
        assert_eq!(quiz_answer("16.1", "major 6th above E"), "C♯");
        assert_eq!(quiz_answer("16.2", "C up to F♯"), "Augmented 4th");
        assert_eq!(quiz_answer("16.2", "C up to G♭"), "Diminished 5th");
        assert_eq!(quiz_answer("17.1", "iii chord"), "minor");
        assert_eq!(quiz_answer("17.1", "chord vi in G"), "E minor");
        assert_eq!(quiz_answer("17.2", "V chord in A minor"), "E G♯ B");
        assert_eq!(quiz_answer("17.4", "Dm7"), "D F A C");
        assert_eq!(quiz_answer("17.8", "I vi IV V in C"), "C Am F G");
        assert_eq!(quiz_answer("17.8", "ii-V-I in G"), "Am D G");
        assert_eq!(quiz_answer("17.8", "I V vi IV in D"), "D A Bm G");
        assert_eq!(quiz_answer("15.1", "blue note"), "E♭");
        assert_eq!(quiz_answer("18.6", "B♭ clarinet"), "D");
        assert_eq!(quiz_answer("19.1", "key is this piece"), "G major");
        assert_eq!(quiz_answer("19.1", "highest note"), "D");
        assert_eq!(quiz_answer("19.2", "first two notes of bar 2"), "Minor 3rd");
    }

    #[test]
    fn played_targets_match_theory() {
        let l = |id: &str| new_lessons().into_iter().find(|l| l.id == id).unwrap();
        let plays = |id: &str| -> Vec<Vec<Vec<u8>>> {
            l(id).steps.iter().filter_map(|s| if let Step::Play(p) = s { Some(p.targets.clone()) } else { None }).collect()
        };
        let midis = |s: &str| -> Vec<u8> { s.split_whitespace().map(|n| sn(n).midi() as u8).collect() };
        // E-flat major scale in 14.2: E♭ F G A♭ B♭ C D E♭
        assert_eq!(plays("14.2")[1].iter().map(|t| t[0]).collect::<Vec<u8>>(), midis("Eb4 F4 G4 Ab4 Bb4 C5 D5 Eb5"));
        // F♯ major in 14.3 ends on F♯ and has E♯ (= F) as the 7th
        assert_eq!(plays("14.3")[0][6], vec![sn("E#5").midi() as u8]);
        // A blues in 15.1
        assert!(plays("15.1")[2].iter().any(|t| t[0] == sn("Eb5").midi() as u8));
        // B half-diminished: B D F A
        assert_eq!(plays("17.5")[1][0], midis("B3 D4 F4 A4"));
        // Cmaj7 in 17.3
        assert_eq!(plays("17.3")[2][0], midis("C4 E4 G4 B4"));
        // white-key modes
        assert_eq!(plays("15.2")[1].iter().map(|t| t[0]).collect::<Vec<u8>>(), midis("F4 G4 A4 B4 C5 D5 E5 F5"));
        assert_eq!(plays("15.3")[0].iter().map(|t| t[0]).collect::<Vec<u8>>(), midis("D4 E4 F4 G4 A4 B4 C5 D5"));
        // modes agree with the scale table
        for (l, nm) in [(1u8, "Dorian"), (2, "Phrygian"), (3, "Lydian"), (4, "Mixolydian"), (5, "Natural minor"), (0, "Major")] {
            let root = SpelledNote::new(l, 0, 4);
            let sc = spell_scale(root, &SCALES[scale_index(nm)]);
            assert_eq!(crate::lessons_e::white(l).iter().map(|n| n.midi()).collect::<Vec<_>>(), sc.iter().map(|n| n.midi()).collect::<Vec<_>>(), "{nm}");
        }
    }

    #[test]
    fn glossary_has_new_terms_without_duplicates() {
        let mut seen = std::collections::HashSet::new();
        for (t, d) in crate::glossary::TERMS {
            assert!(seen.insert(t.to_lowercase()), "duplicate glossary term {t}");
            assert!(!d.is_empty());
        }
        for t in ["Triplet", "Syncopation", "Pentatonic scale", "Dorian mode", "Chord symbol", "Figured bass", "Rondo", "Acciaccatura", "Una corda"] {
            assert!(seen.contains(&t.to_lowercase()), "missing {t}");
        }
    }
}
