//! Units 18-19: form, expression, embellishment, and putting it all together.

use crate::curriculum::*;
use crate::lessons_d::*;
use crate::music::*;
use crate::score::{Clef, Score};

pub fn units() -> Vec<Unit> {
    vec![u18(), u19()]
}

const TUNE_A: &str = "C4q E4q G4q E4q | F4q D4q C4h";
const TUNE_B: &str = "G4q A4q B4q G4q | A4q F4q G4h";

/// Pieces for unit 19.
const READ_1: &str = "G4q A4q B4q D5q | C5h A4q F#4q | G4q A4q B4q D5q | A4q F#4q G4h";
const READ_2_RH: &str = "A4q C5q E5q C5q | F5q D5q A4q D5q | G#4q B4q E5q B4q | C5h A4h";
const READ_2_LH: &str = "A2+C3+E3w | D3+F3+A3w | E3+G#3+B3w | A2+C3+E3w";

fn u18() -> Unit {
    let turn = ["E4", "D4", "C#4", "D4"].map(sn);
    let mordent = ["E4", "F4", "E4"].map(sn);
    let trill = ["G4", "A4", "G4", "A4", "G4"].map(sn);
    let clar = sn("C4").spell_above(2, 1).pc_name();
    unit(
        18,
        "FORM, EXPRESSION & EMBELLISHMENT",
        "How tunes are built, how to decorate them, and the extra markings of piano music.",
        vec![
            lesson("Motives, phrases and form", 9, vec![
                info("Building blocks", &[
                    "A **motive** is the smallest musical idea, just a few notes you can recognise. A **phrase** is a musical sentence that ends on a cadence. Two matching phrases, a 'question' and an 'answer', make a **period**, usually eight bars.",
                    "Letters label larger shapes. **Binary** form is A B. **Ternary** form is A B A: the first section returns. **Rondo** form keeps coming home: A B A C A. In pop songs you meet **verse**, **chorus** and **bridge**.",
                ]).score(Score::new(Clef::Treble, &format!("{} | {} | {}", TUNE_A, TUNE_B, TUNE_A)).time(4, 4)),
                qc("A piece goes A B A. What is this form called?", "Ternary", &["Binary", "Rondo"], "Three parts, the first one returning: ternary."),
                qc("A standard period has how many phrases?", "Two (question and answer)", &["Eight", "Four"], "Two four-bar phrases make an eight-bar period."),
                qc("Which letter order describes a rondo?", "A B A C A", &["A B A B", "A A B B"], "The main theme returns between contrasting episodes."),
                play_score("Section A", "Play the first section of the tune.", Score::new(Clef::Treble, TUNE_A).time(4, 4)),
                play_score("Section B", "Now the contrasting middle section.", Score::new(Clef::Treble, TUNE_B).time(4, 4)),
                qc("In a pop song, which part returns each time with the same words?", "The chorus", &["The verse", "The bridge"], "Verses change words; the chorus repeats."),
            ]),
            lesson("Composing a melody", 10, vec![
                info("Simple guidelines", &[
                    "A good tune is easy to sing. **Start and finish on the tonic.** Use mostly **steps** with a few **leaps**. State a **motive**, then repeat or vary it. A second phrase can **answer** the first by ending on the tonic. Keep the range within about an octave. Pick the **rhythm first**, then fill in notes.",
                ]),
                rhythm("Write the rhythm first", "Tap a four-bar rhythm. Notes will come later.", "q q h | q q q q | e e e e h | w", (4, 4), 76.0),
                qc("Listen. Does this melody sound finished?", "Unfinished: it stops away from the tonic", &["Finished: it ends on the tonic"], "It stops on D, not on the home note C.")
                    .clip("E4 D4 C4 D4 E4 D4*2", 110.0).autoplay(),
                play_score("A model melody", "Look at the shape: steps, a leap, and a final C.", Score::new(Clef::Treble, "C4q D4q E4q C4q | E4q F4q G4h | G4q A4q G4q F4q | E4q D4q C4h").time(4, 4)),
                any_key("Finish the phrase", "The tune begins C D E G. Play any four more notes you like, aiming to end on C.", 4),
                qc("Which melody follows the usual guidelines?", "Mostly steps, a couple of leaps, ends on the tonic", &["Huge leaps every note, ends anywhere", "One note repeated twenty times"], "Singable shapes balance steps and leaps and finish at home."),
            ]),
            lesson("Ornaments", 9, vec![
                info("Decorating a note", &[
                    "Ornaments add sparkle. A **trill** (marked tr) is a quick alternation between the written note and the note above. A **turn** goes upper note, main note, lower note, main note. A **mordent** is one quick dip to a neighbour and back: main, **lower**, main (the **upper mordent** goes main, **upper**, main).",
                    "A **grace note** is a small note. An **acciaccatura** (crushed note) is a tiny, very **short** grace note that takes no time from the main note. An **appoggiatura** (leaning note) takes **half** or more of the main note's value, creating a little ache that resolves.",
                ]).tip("Ornaments can also be written out in ordinary notes: the sign is a shorthand."),
                qc("Which word names a quick alternation between a note and the note above?", "Trill", &["Turn", "Fermata"], "The trill (tr) shakes between two neighbouring notes."),
                qc("An acciaccatura is...", "Very short: crushed against the main note", &["Long: it takes half the main note", "Silent"], "Acciaccatura means crushed; appoggiatura means leaning."),
                play_score("A turn on D", "Upper note E, main note D, lower note C♯, back to D.", tre(&run(&turn, "s")).key(2)),
                play_score("An upper mordent on E", "E, the F above, then back to E.", tre(&run(&mordent, "s"))),
                play_score("A trill on G", "Alternate G and A quickly, ending on G.", tre(&run(&trill, "s"))),
                qc("What ornament is written out here?", "A turn", &["A trill", "A mordent"], "Upper note, main note, lower note, main note.")
                    .score(tre("E5s D5s C#5s D5s").key(2)),
            ]),
            lesson("Accompaniment patterns", 9, vec![
                info("Left-hand toolbox", &[
                    "A tune needs something underneath. **Block chords** play all the notes together on the beat. **Broken chords** play them one at a time (Alberti bass is one version). **Stride** alternates a low bass note with a chord higher up, an 'oom-pah' bounce. **Comping** places chords on off-beats. A **moving bass line** walks between chord roots.",
                    "Match the pattern to the style: slow and spacious for a ballad, bouncy for a march.",
                ]),
                qc("Which pattern alternates a low bass note with a chord above it?", "Stride", &["Block chords", "Alberti bass"], "Stride goes bass, chord, bass, chord: oom-pah."),
                rhythm("A comping rhythm", "Tap chord hits that fall off the beat: strum, strum, rest, strum.", "q e e q e e | q re e q e e", (4, 4), 80.0),
                play_score("Block chords", "C major, once on each beat of two.", bas("C3+E3+G3h C3+E3+G3h")),
                play_score("Broken chords", "The same notes one at a time, up and down.", bas("C3e E3e G3e E3e C3e E3e G3e E3e")),
                play_score("Stride", "Bass note, chord, bass note, chord. Left hand low, then hands together.", grand("rq C4+E4+G4q rq C4+E4+G4q", "C3q rq G2q rq")),
                qc("Which accompaniment suits a slow ballad?", "Spacious block or broken chords", &["Fast stride", "Staccato repeated notes"], "A slow ballad needs gentle, sustained harmony."),
            ]),
            lesson("More terms and signs", 10, vec![
                info("Louder and softer, faster and slower", &[
                    "**Dynamics**: pp (very soft), p, mp, mf, f, **ff** (very loud). **sfz** (sforzando) is a sudden strong accent. A **hairpin** < is a crescendo, > a diminuendo.",
                    "**Tempo changes**: **rit.** (ritardando) gradually slower, **accel.** gradually faster, **a tempo** back to the original speed, **rubato** flexible, stolen time. A **fermata** holds a note or rest longer.",
                ]),
                info("Mood words and piano marks", &[
                    "**Dolce** sweetly. **Cantabile** in a singing style. **Espressivo** with expression. **Maestoso** majestic. **Con brio** with spirit.",
                    "The right pedal (sustain, marked Ped.) lets notes ring on. **Una corda** (one string) means the left, soft pedal. A few German words appear: **langsam** slow, **schnell** fast, **sehr** very, **mit** with.",
                ]),
                qc("What does rit. ask for?", "Gradually slow down", &["Gradually speed up", "Play louder"], "Ritardando: slowing the tempo."),
                qc("Which of these is the loudest?", "ff", &["f", "mf", "p"], "Fortissimo: very loud."),
                qc("What does dolce mean?", "Sweetly", &["Loudly", "Quickly"], "Dolce is Italian for sweet."),
                qc("Una corda tells the pianist to use which pedal?", "The left (soft) pedal", &["The right (sustain) pedal", "No pedal"], "Una corda: the soft pedal."),
                play_score("Soft", "The same phrase, played softly (p).", tre("C4q E4q G4q E4q C4h")).dynamic("p"),
                play_score("Loud", "Now play it loudly (f).", tre("C4q E4q G4q E4q C4h")).dynamic("f"),
                qc("The German word 'langsam' means...", "Slow", &["Fast", "Loud"], "Langsam = slow; schnell = fast."),
                qc("Sforzando (sfz) means...", "A sudden strong accent", &["A gradual slowing", "A long pause"], "Sfz: forced, suddenly strong."),
            ]),
            lesson("Instruments, voices and the score", 8, vec![
                info("Families and ranges", &[
                    "Orchestral instruments belong to four families: **strings** (violin, viola, cello, double bass), **woodwind** (flute, oboe, clarinet, bassoon), **brass** (trumpet, horn, trombone, tuba) and **percussion**. The piano is the 'universal' instrument: a full piano has 88 keys, covering nearly the whole range of the orchestra.",
                    "Singing voices in four parts, high to low: **soprano, alto, tenor, bass** (SATB). Some instruments are **transposing**: a clarinet in B♭ sounds a major 2nd **lower** than written, so its written D sounds as C. In a full score, the parts for each family are stacked in one page.",
                ]),
                qc("Which family does the oboe belong to?", "Woodwind", &["Brass", "Strings"], "The oboe is a double-reed woodwind."),
                qc("What note should a B♭ clarinet play, as written, to sound a C?", &clar, &["B♭", "C"], "A B♭ clarinet sounds a major 2nd lower than written, so written D sounds C."),
                qc("Which is the highest standard voice type in SATB?", "Soprano", &["Tenor", "Bass"], "Soprano is the highest."),
                qc("Which is the highest-pitched bowed string instrument?", "Violin", &["Cello", "Double bass"], "The violin sits at the top of the string family."),
                qc("How many keys does a full-size piano have?", "88", &["76", "61"], "Eighty-eight: A0 to C8."),
                play("Concert pitch", "A clarinettist reads D and sounds C. Play the sounding note: C (any octave).", "C4").any_octave(),
            ]),
        ],
    )
}

fn u19() -> Unit {
    // 19.1
    let sc1 = Score::new(Clef::Treble, READ_1).key(1).time(4, 4);
    let hi = sc1.staves[0].events.iter().flat_map(|e| e.notes.iter()).max_by_key(|n| n.midi()).unwrap().pc_name();
    let lo = sc1.staves[0].events.iter().flat_map(|e| e.notes.iter()).min_by_key(|n| n.midi()).unwrap().pc_name();
    let key1 = format!("{} major", major_key_name(1));
    // 19.2
    let sc2 = Score::new(Clef::Treble, READ_2_RH).staff(Clef::Bass, READ_2_LH).time(4, 4);
    let end2 = Score::new(Clef::Treble, "G#4q B4q E5q B4q | C5h A4h").staff(Clef::Bass, "E3+G#3+B3w | A2+C3+E3w").time(4, 4);
    let bar2_top = iv_between(&sn("D5"), &sn("F5"));
    // 19.3
    let iv = |a: &str, b: &str| iv_between(&sn(a), &sn(b));
    // 19.4
    let d_maj = chord_of("D4", "Major");
    let a_min = chord_of("A3", "Minor");
    let b_dim = chord_of("B3", "Diminished");
    let g7 = chord_of("G3", "Dominant 7th");
    let ca = voice(&[chord_of("G3", "Major"), chord_of("C4", "Major")]);
    let pl = voice(&[chord_of("F3", "Major"), chord_of("C4", "Major")]);
    let pop: Vec<Vec<SpelledNote>> = voice(&[chord_of("C4", "Major"), chord_of("G3", "Major"), chord_of("A3", "Minor"), chord_of("F3", "Major")]);
    let blues = voice(&[chord_of("C4", "Dominant 7th"), chord_of("F4", "Dominant 7th"), chord_of("C4", "Dominant 7th"), chord_of("G3", "Dominant 7th")]);
    let c_main = chord_of("C4", "Major");
    let f_main = chord_of("F4", "Major");
    let g_main = chord_of("G4", "Major");
    let ear = voice(&[c_main, f_main, g_main, chord_of("C4", "Major")]);
    unit(
        19,
        "PUTTING IT ALL TOGETHER",
        "Use everything: read a score, hear the theory, play it back.",
        vec![
            lesson("Reading a short score", 10, vec![
                info("Scan before you play", &[
                    "Before playing a note, **scan**: the clef, the **key signature**, the **time signature**, the tempo and dynamics. Then look at the rhythm and finally the pitches. Name the key from the signature and the last note. Count the bars. Spot repeats and the highest and lowest notes.",
                    "Here is a short piece for you to investigate.",
                ]).score(sc1.clone()),
                qc("What key is this piece in?", &key1, &["D major", "E minor"], "One sharp (F♯) and it ends on G: G major.").score(sc1.clone()),
                qc("What does the 4/4 time signature tell you?", "Four quarter-note beats in each bar", &["Four bars in the piece", "Four sharps"], "The top number counts beats; the bottom number says what kind of note: a quarter.").score(sc1.clone()),
                qc("Which bar repeats an earlier bar exactly?", "Bar 3 repeats bar 1", &["Bar 4 repeats bar 2", "No bar repeats"], "Look at the melodic shape: bars 1 and 3 are the same.").score(sc1.clone()),
                qc("What is the highest note in the piece?", &hi, &["C", "A"], &format!("D is the top note; the lowest is {}.", lo)).score(sc1.clone()),
                play_score("The first two bars", "Play the opening, minding the F♯.", Score::new(Clef::Treble, "G4q A4q B4q D5q | C5h A4q F#4q").key(1).time(4, 4)),
                rhythm("The rhythm of the piece", "Tap the rhythm of the whole piece: quarters, then a half note and two quarters.", "q q q q | h q q | q q q q | q q h", (4, 4), 80.0),
            ]),
            lesson("Reading a score: grade 4-5 level", 12, vec![
                info("Reading harmony", &[
                    "A more advanced read adds **harmony**. Name each bar's chord with a roman numeral, find the **cadence** at the end of a phrase, look for **accidentals** that are leading notes (the raised 7th in minor), and compare **intervals** between notes.",
                    "In this piece in **A minor**, the left hand plays one chord per bar.",
                ]).score(sc2.clone()),
                qc("What key is this piece in?", "A minor", &["C major", "E minor"], "No key signature, bars begin and end on A minor: A minor.").score(sc2.clone()),
                qc("What cadence is in the last two bars?", "Perfect (V-i)", &["Plagal (iv-i)", "Imperfect (ends on V)"], "E major to A minor: V to i.").score(sc2.clone()),
                qc("Name the chord in bar 3 as a roman numeral.", "V", &["v", "iv"], "E G♯ B is E major: the dominant, V.").score(sc2.clone()),
                qc("Which accidental is the leading note?", "The G♯ in bar 3", &["The F in bar 2", "The C in bar 1"], "The raised 7th degree of A minor, a half step below A.").score(sc2.clone()),
                qc("What is the interval between the first two notes of bar 2?", &bar2_top, &["Major 3rd", "Perfect 4th"], "F5 down to D5: letters F E D make a 3rd, and D to F is three semitones.").score(sc2.clone()),
                play_score("The final cadence", "Play the last two bars: V then i.", end2),
            ]),
            lesson("Ear lab: rhythm and intervals", 9, vec![
                info("Tap first, name later", &[
                    "Ear training builds slowly. For intervals, use **anchor tunes**: pick a tune that starts with the interval you want and sing it in your head. A major 3rd sounds bright; a minor 3rd sounds darker. For rhythm, **tap along** before trying to name what you hear.",
                    "Press HEAR IT to hear a rhythm you'll tap later in this lesson.",
                ]).clip("C4*1 C4*0.5 C4*0.5 C4*1 C4*1 C4*2 C4*1 C4*1", 80.0),
                qc("Listen. Which interval is this?", "Perfect 5th", &["Major 2nd", "Major 3rd", "Octave"], &format!("{}: a wide, open sound.", iv("C4", "G4")))
                    .clip("C4*2 G4*2", 80.0).autoplay(),
                qc("Listen. Which interval is this?", "Major 3rd", &["Perfect 5th", "Major 2nd", "Octave"], &format!("{}: bright.", iv("C4", "E4")))
                    .clip("C4*2 E4*2", 80.0).autoplay(),
                qc("Listen. Which interval is this?", "Octave", &["Major 3rd", "Perfect 5th", "Major 2nd"], "The same note name, higher: the octave.")
                    .clip("C4*2 C5*2", 80.0).autoplay(),
                qc("Listen. Which interval is this?", "Major 2nd", &["Perfect 5th", "Octave", "Major 3rd"], &format!("{}: a whole step.", iv("C4", "D4")))
                    .clip("C4*2 D4*2", 80.0).autoplay(),
                qc("Listen. How many beats are in each bar?", "Three (a waltz)", &["Four"], "The strong beat comes every three: ONE two three.")
                    .clip("C3@0.95 E4@0.5 E4@0.5 C3@0.95 E4@0.5 E4@0.5 C3@0.95 E4@0.5 E4@0.5", 110.0).autoplay(),
                qc("Listen. How many beats are in each bar?", "Four", &["Three (a waltz)"], "The strong beat comes every four counts.")
                    .clip("C3@0.95 E4@0.5 G3@0.7 E4@0.5 C3@0.95 E4@0.5 G3@0.7 E4@0.5", 110.0).autoplay(),
                rhythm("Echo the rhythm", "Tap the rhythm you heard at the start of this lesson.", "q e e q q | h q q", (4, 4), 80.0),
                qc("Listen. Is each beat split in two, or in three?", "In three (triplets)", &["In two (straight eighths)"], "Rolling groups of three: triplets.")
                    .clip("C4*0.3333 D4*0.3333 E4*0.3333 C4*0.3333 D4*0.3333 E4*0.3333 C4*0.3333 D4*0.3333 E4*0.3333", 90.0).autoplay(),
                play("Play it back by ear", "Press LISTEN, then play back the four notes you hear. The hints are off.", "E4 G4 F4 D4").hints(false),
            ]),
            lesson("Ear lab: chords, cadences and progressions", 9, vec![
                info("Listening for harmony", &[
                    "Chord quality has a character. **Major** sounds bright, **minor** darker, **diminished** tense. A **dominant 7th** sounds like it wants to move. **Cadences** end phrases: a perfect cadence feels finished, a plagal one gentle, an imperfect one open.",
                    "Listen for the **bass note**: it tells you where the harmony is going. Learn the shapes of common loops, and you will recognise them in songs.",
                ]),
                qc("Listen. What kind of triad is this?", "Major", &["Minor", "Diminished"], &format!("{} is a major triad.", names(&d_maj)))
                    .clip(&clip_chords(&[d_maj.clone()], 4.0), 80.0).autoplay(),
                qc("Listen. What kind of triad is this?", "Minor", &["Major", "Diminished"], &format!("{} is a minor triad.", names(&a_min)))
                    .clip(&clip_chords(&[a_min.clone()], 4.0), 80.0).autoplay(),
                qc("Listen. What kind of triad is this?", "Diminished", &["Major", "Minor"], &format!("{} is diminished: tense.", names(&b_dim)))
                    .clip(&clip_chords(&[b_dim.clone()], 4.0), 80.0).autoplay(),
                qc("Listen. What kind of seventh chord is this?", "Dominant 7th", &["Major 7th", "Minor 7th"], &format!("{} is a dominant 7th: restless.", names(&g7)))
                    .clip(&clip_chords(&[g7.clone()], 4.0), 80.0).autoplay(),
                qc("Listen. Which cadence is this?", "Perfect (V-I)", &["Plagal (IV-I)", "Imperfect (ends on V)"], "V to I: a full stop.")
                    .clip(&clip_chords(&ca, 2.0), 70.0).autoplay(),
                qc("Listen. Which cadence is this?", "Plagal (IV-I)", &["Perfect (V-I)", "Imperfect (ends on V)"], "IV to I: the gentle 'amen'.")
                    .clip(&clip_chords(&pl, 2.0), 70.0).autoplay(),
                qc("Listen. Which progression is this?", "The pop loop I-V-vi-IV", &["The 12-bar blues (dominant 7ths)"], "Plain major and minor triads in a loop: the pop loop.")
                    .clip(&clip_chords(&pop, 2.0), 80.0).autoplay(),
                qc("Listen. Which progression is this?", "The 12-bar blues (dominant 7ths)", &["The pop loop I-V-vi-IV"], "Dominant 7ths on C, F, C and G: the start of the blues.")
                    .clip(&clip_chords(&blues, 2.0), 80.0).autoplay(),
                play("Play it back by ear", "Press LISTEN, then play back the four chords you hear: I, IV, V, I in C. The hints are off.", &blks(&ear)).hints(false),
            ]),
        ],
    )
}
