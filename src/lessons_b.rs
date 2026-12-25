//! Units 5-8: accidentals, scales and keys, intervals, chords.

use crate::curriculum::*;
use crate::score::{Clef, Score};
use crate::songs;

pub fn units() -> Vec<Unit> {
    vec![u5(), u6(), u7(), u8c()]
}

fn u5() -> Unit {
    unit(
        5,
        "SHARPS, FLATS & HALF STEPS",
        "Meet the black keys properly, and learn the symbols that change a note.",
        vec![
            lesson("Half steps and whole steps", 7, vec![
                info("The smallest distance", &[
                    "A **half step** (or semitone) is the distance from one key to the very next key, black or white. A **whole step** (tone) is two half steps: you skip one key in between.",
                    "From C to the black key above it is a half step. From C to D is a whole step.",
                ]).keys("C4 C#4 D4"),
                play("Two half steps", "Start on C, play the next key up (a half step), then the next key (another half step).", "C4^1 C#4^3 D4^1"),
                info("No black key in between", &[
                    "Look closely: **E and F** have no black key between them, and neither do **B and C**. So these pairs are half steps even though both keys are white.",
                ]).keys("E4 F4 B4 C5"),
                play("Natural half steps", "Play E then F, then B then C.", "E4 F4 B4 C5").hints(false),
                quiz("Is the distance from E up to F a half step or a whole step?", &["Half step", "Whole step"], 0, "Half step: nothing lies between E and F."),
                quiz("Is the distance from C up to D a half step or a whole step?", &["Half step", "Whole step"], 1, "Whole step: C-sharp lies in between."),
            ]),
            lesson("Sharps, flats and naturals", 9, vec![
                info("Three symbols", &[
                    "A **sharp** (♯) raises a note by a half step: play the very next key to the right. A **flat** (♭) lowers it by a half step: play the next key to the left. A **natural** (♮) cancels a sharp or flat and brings you back to the plain white key.",
                    "The black key between F and G is both F♯ (the next key up from F) and G♭ (the next key down from G).",
                ]).keys("F4 F#4 G4"),
                quiz("F♯ is which key?", &["The black key just right of F", "The black key just left of F", "The white key G"], 0, "Sharp means up by a half step: the black key to the right of F."),
                play("Play a sharp", "Play F♯ (the black key just above F).", "F#4"),
                play("Play a flat", "Play B♭ (the black key just below B).", "Bb4"),
                info("How long does an accidental last?", &[
                    "An accidental stays in force for the **rest of the measure**, for that same line or space. The barline cancels it. If you see the same note after a sharp in the same bar, it is still sharp. A natural sign cancels it early.",
                ]).score(Score::new(Clef::Treble, "C4q F#4q F#4q G4q | F4q F4q G4h")),
                quiz("In bar 1, is the second note still F♯, even without a new sign?", &["Yes, still F♯", "No, it goes back to F natural"], 0, "Yes. The accidental lasts until the end of the measure.").score(Score::new(Clef::Treble, "F#4q F#4q G4q rq | F4q F4q F4q F4q")),
                play_score("Read the accidentals", "Play each note, watching for ♯ and ♮ signs.", Score::new(Clef::Treble, "F#4q F4q F#4q F4q | G4q G#4q A4q G4q")).hints(false),
            ]),
            lesson("Enharmonics and the chromatic scale", 8, vec![
                info("Two names, one key", &[
                    "The same key can have two names. Notes that sound the same but are spelled differently are called **enharmonic**. C♯ and D♭ are the same black key. So are D♯/E♭, F♯/G♭, G♯/A♭ and A♯/B♭.",
                    "Which name you use depends on the key of the music, which you'll see soon.",
                ]).keys("C#4 Db4"),
                quiz("Which note is the same key as G♯?", &["A♭", "G♭", "F♯"], 0, "G♯ and A♭ are the same black key."),
                play("Same key, two names", "Play C♯, then D♭. It is the same key twice.", "C#4 Db4"),
                info("The chromatic scale", &[
                    "Playing every key, black and white, one after another is the **chromatic scale**: all twelve half steps in an octave. Going up we usually write sharps, and going down, flats.",
                ]).score(tre("C4e C#4e D4e D#4e E4e F4e F#4e G4e G#4e A4e A#4e B4e C5e")),
                play_score("Chromatic up", "Play every key from C to the C above.", tre("C4q C#4q D4q D#4q E4q F4q F#4q G4q G#4q A4q A#4q B4q C5q")),
                play_score("Chromatic down", "Back down again, with flats.", tre("C5q B4q Bb4q A4q Ab4q G4q Gb4q F4q E4q Eb4q D4q Db4q C4q")),
                quiz("How many half steps make up an octave?", &["8", "10", "12"], 2, "Twelve: that's why there are twelve different keys before the pattern repeats."),
            ]),
        ],
    )
}

fn u6() -> Unit {
    unit(
        6,
        "MAJOR SCALES & KEYS",
        "Build the major scale, learn the proper fingering and meet key signatures.",
        vec![
            lesson("The major scale pattern", 8, vec![
                info("The sound of home", &[
                    "A **scale** is a set of notes in stepwise order. The **major scale** has eight notes (the last repeats the first an octave higher) and a bright, settled sound.",
                    "Every major scale follows the same pattern of steps: **whole, whole, half, whole, whole, whole, half** (W W H W W W H).",
                ]).keys("C4 D4 E4 F4 G4 A4 B4 C5").clip("C4 D4 E4 F4 G4 A4 B4 C5", 100.0),
                info("C major: all white keys", &[
                    "Starting on C and using only white keys gives exactly that pattern. The half steps fall between **E–F** and **B–C**, the places with no black key.",
                    "Split into two groups of four notes (tetrachords): C D E F and G A B C. Each follows W W H, with a whole step in between.",
                ]).score(Score::new(Clef::Treble, "C4^1q D4^2q E4^3q F4^1q | G4^2q A4^3q B4^4q C5^5q")),
                quiz("What is the step pattern of every major scale?", &["W W H W W W H", "W H W W H W W", "H W W H W W W"], 0, "Whole, whole, half, whole, whole, whole, half."),
                quiz("In C major, between which notes are the half steps?", &["E–F and B–C", "C–D and G–A", "D–E and F–G"], 0, "The two natural half steps: E–F and B–C."),
                play_score("C major scale", "Play the scale up, one octave.", Score::new(Clef::Treble, "C4^1q D4^2q E4^3q F4^1q | G4^2q A4^3q B4^4q C5^5q")),
            ]),
            lesson("Scale fingering", 9, vec![
                info("Thumb under, hand over", &[
                    "Five fingers can't reach eight notes, so we tuck the thumb under the hand at the right moment. Right hand, going up: **1 2 3, then thumb under to 1, 2 3 4 5**.",
                    "Left hand, going up: **5 4 3 2 1, then cross finger 3 over the thumb, 3 2 1**.",
                ]).tip("Keep your wrist level and quiet. The thumb should slide under before you need it."),
                quiz("In the right hand, which finger passes under going up the scale?", &["The thumb", "The pinky", "The ring finger"], 0, "The thumb tucks under finger 3 so the hand can keep moving."),
                quiz("In the left hand going up from C, after the thumb plays G, which finger crosses over?", &["3", "4", "5"], 0, "Finger 3 crosses over the thumb to reach A."),
                play("Right hand, up and down", "C major, two directions: 1 2 3 1 2 3 4 5, then back.", "C4^1 D4^2 E4^3 F4^1 G4^2 A4^3 B4^4 C5^5 B4^4 A4^3 G4^2 F4^1 E4^3 D4^2 C4^1"),
                play("Left hand, up and down", "5 4 3 2 1 3 2 1, then back down.", "C3^5 D3^4 E3^3 F3^2 G3^1 A3^3 B3^2 C4^1 B3^2 A3^3 G3^1 F3^2 E3^3 D3^4 C3^5"),
            ]),
            lesson("G major (one sharp)", 8, vec![
                info("Same pattern, new start", &[
                    "Start the pattern on G. Playing only white keys would put a half step in the wrong place: F to G is a whole step, but the major scale needs a **half step** between the 7th and 8th notes.",
                    "So the seventh note is raised to **F♯**. G major has one sharp.",
                ]).keys("G4 A4 B4 C5 D5 E5 F#5 G5").score(Score::new(Clef::Treble, "G4^1q A4^2q B4^3q C5^1q | D5^2q E5^3q F#5^4q G5^5q").key(1)),
                quiz("Which note is sharpened in G major?", &["C", "F", "B"], 1, "F becomes F♯, creating the half step to G at the top."),
                play_score("G major up", "Notice the key signature: it makes every F a sharp.", Score::new(Clef::Treble, "G4^1q A4^2q B4^3q C5^1q | D5^2q E5^3q F#5^4q G5^5q").key(1)),
                play_score("G major down", "Now back down. Same fingering mirrored.", Score::new(Clef::Treble, "G5^5q F#5^4q E5^3q D5^2q | C5^1q B4^3q A4^2q G4^1q").key(1)),
                quiz("Why do we need F♯ in G major?", &["To keep a half step between notes 7 and 8", "Because F is hard to play", "To make the scale louder"], 0, "The major pattern needs a half step from the 7th note to the octave."),
            ]),
            lesson("F major (one flat)", 8, vec![
                info("The first flat key", &[
                    "Build the pattern on F: F G A, then the fourth note must be a **half step** above A, which is **B♭**, not B. After that C D E F follow the pattern.",
                    "F major has one flat: B♭. The key signature puts a flat on the B line.",
                ]).keys("F4 G4 A4 Bb4 C5 D5 E5 F5").score(Score::new(Clef::Treble, "F4^1q G4^2q A4^3q Bb4^4q | C5^1q D5^2q E5^3q F5^4q").key(-1)),
                quiz("Which note is flattened in F major?", &["B", "E", "A"], 0, "B becomes B♭ so the pattern has a half step between A and the 4th note."),
                play_score("F major up", "Use fingering 1 2 3 4 then thumb under: 1 2 3 4.", Score::new(Clef::Treble, "F4^1q G4^2q A4^3q Bb4^4q | C5^1q D5^2q E5^3q F5^4q").key(-1)),
                play_score("F major down", "Back down again.", Score::new(Clef::Treble, "F5^4q E5^3q D5^2q C5^1q | Bb4^4q A4^3q G4^2q F4^1q").key(-1)),
            ]),
            lesson("Key signatures", 9, vec![
                info("Sharps and flats up front", &[
                    "Instead of writing ♯ or ♭ on every note, music places them at the start of each line: the **key signature**. It tells you which notes are always sharp or flat.",
                    "Sharps always appear in this order: **F C G D A E B**. Flats come in the reverse order: **B E A D G C F**.",
                ]).score(tre("rw").key(3)).tip("Sharps: Father Charles Goes Down And Ends Battle. Flats: Battle Ends And Down Goes Charles's Father."),
                info("Naming the key", &[
                    "**Sharp keys:** the last sharp is the 7th note of the scale, so go up a half step to find the key. Two sharps (F♯ C♯): last is C♯, so the key is **D**.",
                    "**Flat keys:** the second-to-last flat names the key. Two flats (B♭ E♭): the key is **B♭**. With one flat the key is **F**, and with none, **C**.",
                ]),
                quiz("Which major key has this key signature?", &["D major", "G major", "A major"], 0, "Two sharps (F♯, C♯). The last sharp is C♯, up a half step is D.").score(tre("rw").key(2)),
                quiz("Which major key has this key signature?", &["E♭ major", "B♭ major", "F major"], 1, "Two flats (B♭ E♭). The second-to-last flat is B♭.").score(tre("rw").key(-2)),
                quiz("Which major key has this key signature?", &["A major", "E major", "D major"], 0, "Three sharps (F♯ C♯ G♯). The last is G♯, up a half step is A.").score(tre("rw").key(3)),
                quiz("Which major key has this key signature?", &["A♭ major", "E♭ major", "B♭ major"], 1, "Three flats (B♭ E♭ A♭). The second-to-last flat is E♭.").score(tre("rw").key(-3)),
                quiz("In what order do sharps appear in a key signature?", &["F C G D A E B", "B E A D G C F", "C D E F G A B"], 0, "F C G D A E B."),
            ]),
            lesson("The circle of fifths", 8, vec![
                info("Keys in a circle", &[
                    "Arrange the keys in a circle with C at the top. Moving **clockwise**, each key is a fifth higher and adds one sharp: C, G (1♯), D (2♯), A (3♯), E (4♯), B (5♯), F♯ (6♯).",
                    "Moving **counter-clockwise**, each key is a fifth lower and adds one flat: F (1♭), B♭ (2♭), E♭ (3♭), A♭ (4♭), D♭ (5♭), G♭ (6♭).",
                ]).tip("Open TOOLKIT, then the Circle of Fifths tab, to click any key and see its signature, scale and chords."),
                quiz("Moving clockwise from C, which key comes next?", &["F", "G", "D"], 1, "G is a fifth above C and has one sharp."),
                quiz("How many sharps does A major have?", &["2", "3", "4"], 1, "C, G, D, A: A is the third step clockwise, so three sharps."),
                quiz("How many flats does B♭ major have?", &["1", "2", "3"], 1, "F has one flat, B♭ is next: two flats."),
                play("Up by fifths", "Play the keys moving up a fifth each time: C, G, D, A, E (any octave).", "C4 G4 D5 A4 E5").any_octave(),
                quiz("Which key is a fifth above D?", &["G", "A", "E"], 1, "D E F G A: A is five letters up from D."),
            ]),
            lesson("Minuet in G", 10, vec![
                info("A graceful dance", &[
                    "This minuet, by Christian Petzold, is in **G major** with one sharp, F♯, shown in the key signature. It's in **3/4** time: ONE two three, a dancing feel.",
                    "It uses **eighth notes**, which are twice as quick as quarter notes: two fit in one beat. We cover them fully in Unit 10, so for now just play them twice as fast as the quarters.",
                ]).score(songs::minuet()).tip("Practise slowly first, then speed up once the eighth notes feel even."),
                quiz("Why does every F in this piece get a sharp?", &["The key signature says so", "It is marked piano", "It is the last note"], 0, "The F♯ in the key signature applies to every F in the piece."),
                play_score("First four measures", "Read the notes, hints show the next one.", Score::new(Clef::Treble, "D5^5q G4^1e A4^2e B4^3e C5^4e | D5^5q G4^1q G4^1q | E5^4q C5^1e D5^2e E5^3e F#5^4e | G5^5q G4^1q G4^1q").time(3, 4).key(1)),
                play_score("Whole piece", "Eight measures. Take it at your own pace.", songs::minuet()),
                quiz("How many beats are in each measure of this piece?", &["2", "3", "4"], 1, "3/4: three quarter-note beats."),
            ]),
        ],
    )
}

fn u7() -> Unit {
    unit(
        7,
        "INTERVALS",
        "Measure the distance between notes, by name, by number and by ear.",
        vec![
            lesson("Interval numbers", 8, vec![
                info("Counting letters", &[
                    "An **interval** is the distance between two notes. To name it, count the letters, including both the first and the last. C up to E is C-D-E: a **3rd**. C up to G is C-D-E-F-G: a **5th**.",
                    "On the staff, notes on neighbouring lines or spaces make a 2nd; line to line or space to space gives an odd number (3rd, 5th, 7th); line to space gives an even one.",
                ]).score(tre("C4+D4h C4+E4h C4+F4h C4+G4h")),
                quiz("What interval is this?", &["3rd", "5th", "4th"], 0, "C D E: three letters, a 3rd.").score(tre("C4+E4w")),
                quiz("What interval is this?", &["4th", "5th", "6th"], 1, "C D E F G: five letters, a 5th.").score(tre("C4+G4w")),
                quiz("From G up to the next C: G, A, B, C. What interval?", &["3rd", "4th", "5th"], 1, "Four letters: a 4th."),
                play("Play 3rds", "Press both notes of each third together (or one after the other).", "C4+E4 D4+F4 E4+G4"),
                play("Play 5ths", "Now some 5ths: the outer notes of a triad.", "C4+G4 D4+A4 E4+B4"),
            ]),
            lesson("Hearing intervals", 9, vec![
                info("Melodic and harmonic", &[
                    "Notes played one after another form a **melodic** interval. Notes played together form a **harmonic** interval.",
                    "Songs help you remember sounds: Twinkle, Twinkle starts with a 5th; the first two notes of the Happy Birthday tune are a 2nd; \"Here Comes the Bride\" starts with a 4th.",
                ]).clip("C4 G4 C4+G4*2", 70.0),
                quiz("Listen. What is this melodic interval?", &["2nd", "5th", "Octave"], 1, "A wide, open leap: a perfect 5th, as in the start of Twinkle.").clip("C4 G4", 70.0).autoplay(),
                quiz("Listen. What is this melodic interval?", &["2nd", "5th", "Octave"], 0, "A tiny step: a 2nd.").clip("C4 D4", 70.0).autoplay(),
                quiz("Listen. What is this interval?", &["Octave", "4th", "3rd"], 0, "The same note, higher: an octave.").clip("C4 C5", 70.0).autoplay(),
                quiz("Listen. What is this harmonic interval?", &["3rd", "5th", "7th"], 0, "A sweet, close sound: a 3rd.").clip("C4+E4*2", 70.0).autoplay(),
                quiz("Listen. What is this melodic interval?", &["3rd", "4th", "6th"], 1, "A 4th, as in the start of 'Here comes the bride'.").clip("C4 F4", 70.0).autoplay(),
            ]),
            lesson("Interval quality", 9, vec![
                info("Major, minor, perfect", &[
                    "The number is only part of the name. The **quality** says exactly how big. 2nds, 3rds, 6ths and 7ths can be **major** or **minor** (minor is one half step smaller). 4ths, 5ths and octaves are **perfect**.",
                    "Count half steps: minor 2nd 1, major 2nd 2, minor 3rd 3, major 3rd 4, perfect 4th 5, tritone 6, perfect 5th 7, minor 6th 8, major 6th 9, minor 7th 10, major 7th 11, octave 12.",
                ]).tip("A major 3rd is the one in the happy, bright C major chord (C to E: four half steps)."),
                quiz("How many half steps are in a perfect 5th?", &["5", "7", "9"], 1, "Seven half steps: C up to G."),
                quiz("C up to E♭ is a...", &["Major 3rd", "Minor 3rd", "Perfect 4th"], 1, "Three half steps: a minor 3rd."),
                quiz("Listen. Is this 3rd major or minor?", &["Major 3rd", "Minor 3rd"], 1, "The darker sound: a minor 3rd.").clip("C4+Eb4*2", 70.0).autoplay(),
                info("The tritone", &[
                    "Six half steps, halfway through the octave: the **tritone**. It's tense and unstable, spelled as an augmented 4th or diminished 5th depending on the letters.",
                ]).keys("C4 F#4").clip("C4+F#4*2", 70.0),
                play("Minor 3rd above E", "Press E and G together.", "E4+G4"),
                play("Perfect 5th above F", "Press F and C together.", "F4+C5"),
                play("Major 3rd above G", "Press G and B together.", "G4+B4"),
            ]),
        ],
    )
}

fn u8c() -> Unit {
    unit(
        8,
        "CHORDS & HARMONY",
        "Stack notes into triads, learn the main chords and make a melody sound full.",
        vec![
            lesson("Triads", 7, vec![
                info("Three notes in thirds", &[
                    "A **chord** is three or more notes sounding together. The simplest is a **triad**: three notes stacked in 3rds. The bottom note is the **root** (it names the chord), then the **third** and the **fifth** above it.",
                    "Start on C, skip a note (D), play E, skip F, play G: that's a C triad.",
                ]).score(tre("C4+E4+G4w")).keys("C4 E4 G4"),
                quiz("How many notes does a triad have?", &["2", "3", "4"], 1, "Tri means three."),
                quiz("What is the root of the triad E–G–B?", &["E", "G", "B"], 0, "The root is the lowest note when stacked in thirds: E."),
                play("Build triads", "Play each triad: C, then G, then F.", "C4+E4+G4 G4+B4+D5 F4+A4+C5"),
                quiz("Which notes make a G triad?", &["G B D", "G A B", "G C E"], 0, "Stack thirds from G: G, B, D."),
            ]),
            lesson("Major and minor triads", 8, vec![
                info("Bright and sad", &[
                    "A **major triad** has a major 3rd with a minor 3rd on top (4 + 3 half steps). It sounds bright. A **minor triad** has a minor 3rd with a major 3rd on top (3 + 4 half steps). It sounds darker.",
                    "To turn a major triad into a minor one, lower the middle note by a half step: C E G becomes C E♭ G.",
                ]).clip("C4+E4+G4*2 C4+Eb4+G4*2", 70.0).score(tre("C4+E4+G4h C4+Eb4+G4h")),
                quiz("Listen. Major or minor?", &["Major", "Minor"], 0, "Bright and happy: major.").clip("C4+E4+G4*2", 70.0).autoplay(),
                quiz("Listen. Major or minor?", &["Major", "Minor"], 1, "Darker, more serious: minor.").clip("A3+C4+E4*2", 70.0).autoplay(),
                quiz("Listen. Major or minor?", &["Major", "Minor"], 1, "Minor.").clip("D4+F4+A4*2", 70.0).autoplay(),
                quiz("Lowering the middle note of a major triad by a half step makes it...", &["Minor", "Diminished", "Augmented"], 0, "Major with the third lowered is minor."),
                play("C major, C minor", "Play C major, then lower the middle note for C minor.", "C4+E4+G4 C4+Eb4+G4"),
                play("D minor and A minor", "Play both minor triads.", "D4+F4+A4 A3+C4+E4"),
            ]),
            lesson("Diminished and augmented triads", 8, vec![
                info("Tense and dreamy", &[
                    "Two less common triads complete the family. A **diminished** triad stacks two minor 3rds (3 + 3 half steps): small, tense, unresolved. An **augmented** triad stacks two major 3rds (4 + 4): wide, floating and unsettled.",
                    "Compared with a major triad: diminished lowers the 5th; augmented raises it.",
                ]).clip("C4+Eb4+Gb4*2 C4+E4+G#4*2", 70.0),
                quiz("Listen. Which triad is this?", &["Major", "Diminished", "Augmented"], 1, "Dark and tense: diminished (two minor thirds).").clip("C4+Eb4+Gb4*2", 70.0).autoplay(),
                quiz("Listen. Which triad is this?", &["Major", "Diminished", "Augmented"], 2, "Floating and unresolved: augmented (a raised fifth).").clip("C4+E4+G#4*2", 70.0).autoplay(),
                quiz("An augmented triad has a...", &["Raised 5th", "Lowered 3rd", "Lowered 5th"], 0, "Augmented raises the 5th by a half step."),
                play("C diminished", "Play C, E♭ and G♭ together.", "C4+Eb4+Gb4"),
                play("C augmented", "Play C, E and G♯ together.", "C4+E4+G#4"),
                quiz("B–D–F is a ... triad.", &["Major", "Minor", "Diminished"], 2, "B to D is a minor 3rd and D to F is a minor 3rd: diminished."),
            ]),
            lesson("Primary chords: I, IV and V", 9, vec![
                info("Three chords, many songs", &[
                    "Chords are numbered with Roman numerals by the scale degree of their root. In C major: **I = C E G**, **IV = F A C**, **V = G B D**. These **primary chords** harmonise a huge number of tunes.",
                    "I feels like home. IV moves away gently. V pulls strongly back to I.",
                ]).score(tre("C4+E4+G4h F4+A4+C5h G4+B4+D5h C4+E4+G4h")).clip("C4+E4+G4*2 F4+A4+C5*2 G4+B4+D5*2 C4+E4+G4*2", 70.0),
                quiz("In C major, which chord is V?", &["F A C", "G B D", "A C E"], 1, "The fifth note of the scale is G, so V is G B D."),
                quiz("What Roman numeral names the F chord in C major?", &["II", "IV", "V"], 1, "F is the fourth note of the scale: IV."),
                play("I IV V I", "Play the four chords with your right hand.", "C4+E4+G4 F4+A4+C5 G4+B4+D5 C4+E4+G4"),
                play("Left-hand roots", "Play the roots with the left hand: C, F, G, C.", "C3 F3 G3 C3"),
                quiz("Which three chords are the primary chords of a key?", &["I, IV, V", "I, II, III", "II, V, VII"], 0, "I, IV and V."),
            ]),
            lesson("Inversions and smooth voicing", 9, vec![
                info("Shuffling the notes", &[
                    "A triad can be turned upside down. **Root position** puts the root at the bottom (C E G). **First inversion** puts the 3rd at the bottom (E G C). **Second inversion** puts the 5th at the bottom (G C E).",
                    "Using inversions keeps your hand almost still when changing chords: I (C E G), IV in second inversion (C F A), V in first inversion (B D G).",
                ]).score(tre("C4+E4+G4h C4+F4+A4h | B3+D4+G4h C4+E4+G4h")),
                quiz("E–G–C is which inversion of C major?", &["Root position", "First inversion", "Second inversion"], 1, "The 3rd (E) is in the bass: first inversion."),
                quiz("Which note is in the bass in second inversion?", &["Root", "3rd", "5th"], 2, "Second inversion puts the fifth lowest."),
                play("A smooth I IV V I", "Watch how little your hand moves.", "C4+E4+G4 C4+F4+A4 B3+D4+G4 C4+E4+G4"),
                play("First inversions", "Play C, F and G chords in first inversion.", "E4+G4+C5 A4+C5+F5 B4+D5+G5"),
            ]),
            lesson("The dominant 7th", 8, vec![
                info("V gets a spice", &[
                    "Add the note a 7th above the root of the V chord and you get the **dominant 7th**. In C: G B D **F**. It is restless and wants to move on to I.",
                    "Hear how V7 leans toward home, then settles.",
                ]).score(tre("G4+B4+D5+F5h C4+E4+G4+C5h")).clip("G4+B4+D5+F5*2 C4+E4+G4+C5*2", 66.0),
                quiz("Which note is added to V to make V7 in C?", &["F", "A", "E"], 0, "G B D plus F, the 7th above G."),
                quiz("Listen. Does this sound finished or unfinished?", &["Finished", "Unfinished"], 1, "It leans forward and wants to resolve: V7 is unstable.").clip("G3+B3+D4+F4*3", 66.0).autoplay(),
                play("V7 to I", "Play G B D F together, then resolve to C E G C.", "G4+B4+D5+F5 C4+E4+G4+C5"),
                play("Hand shape", "Play the lower voicing: B D F G then C E G C.", "B3+D4+F4+G4 C4+E4+G4+C5"),
            ]),
            lesson("Accompanying a melody", 10, vec![
                info("Left hand makes harmony", &[
                    "Playing a melody with just one hand sounds thin. Add a left-hand part built from chord notes and the same tune sounds rich.",
                    "Here Ode to Joy has the left hand play a root and a fifth together: C+G for chord I, then G+D for chord V.",
                ]).score(Score::new(Clef::Treble, "E4q E4q F4q G4q | G4q F4q E4q D4q | C4q C4q D4q E4q | E4q. D4e D4h").staff(Clef::Bass, "C3+G3w | G2+D3w | C3+G3w | G2+D3w")),
                quiz("What does the left hand supply in this arrangement?", &["The melody", "The harmony", "The tempo marking"], 1, "The left hand plays chord notes under the tune: harmony."),
                play_score("Four bars with harmony", "Press both hands together where notes line up.", Score::new(Clef::Treble, "E4q E4q F4q G4q | G4q F4q E4q D4q | C4q C4q D4q E4q | E4q. D4e D4h").staff(Clef::Bass, "C3+G3w | G2+D3w | C3+G3w | G2+D3w")),
                play_score("Whole tune", "Ode to Joy with chords, all eight measures.", Score::new(Clef::Treble, songs::ODE_RH).staff(Clef::Bass, "C3+G3w | G2+D3w | C3+G3w | G2+D3w | C3+G3w | G2+D3w | C3+G3w | G2+D3h C3+G3h")),
            ]),
        ],
    )
}
