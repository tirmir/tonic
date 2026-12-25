//! Units 1-4: the keyboard, rhythm, reading notes, first pieces.

use crate::curriculum::*;
use crate::score::{Clef, Score};
use crate::songs;

pub fn units() -> Vec<Unit> {
    vec![u1(), u2(), u3(), u4()]
}

fn u1() -> Unit {
    unit(
        1,
        "MEET THE PIANO",
        "Get comfortable at the keyboard, learn your fingers and find your way around the keys.",
        vec![
            lesson("Sit well, play easy", 5, vec![
                info("Welcome to the piano", &[
                    "Sit near the front half of the bench, about an arm's length from the keys. Your forearms should float level with the keyboard and your feet rest flat on the floor.",
                    "Let your shoulders drop and your wrists stay relaxed. Playing should feel easy, not tense. If anything hurts, pause and shake out your arms.",
                ]).tip("A quick check: can you breathe deeply and comfortably? Then your posture is good."),
                info("Shape your hands", &[
                    "Imagine holding a small ball or an apple. Your fingers stay gently curved, and you play with the **fingertips**, not the flat of the finger.",
                    "Keep your thumbs relaxed along the side, ready to press down on the corner of the thumbnail.",
                ]),
                info("Number your fingers", &[
                    "Piano music names fingers by number, and it's the same on both hands: **1 = thumb, 2 = index, 3 = middle, 4 = ring, 5 = pinky**.",
                    "You'll see these numbers above or below notes in your music. Try saying them out loud while you wiggle each finger.",
                ]).keys("C4 D4 E4 F4 G4"),
                quiz("Which finger is number 1?", &["The thumb", "The index finger", "The pinky"], 0, "Right: 1 is always the thumb, on either hand."),
                quiz("On your right hand, which finger is number 5?", &["The middle finger", "The pinky", "The ring finger"], 1, "Correct. Fingers count outward from the thumb, so 5 is the pinky."),
                any_key("Five fingers, five keys", "Rest your right hand on any five white keys next to each other and press them one at a time with fingers 1, 2, 3, 4, 5. Keep your fingers curved.", 5),
            ]),
            lesson("High, low and black keys", 6, vec![
                info("Low on the left, high on the right", &[
                    "Keys to the left make low sounds, deep and rumbly. Keys to the right sound higher and brighter. Moving up the keyboard means moving to the right.",
                    "Try a few keys on each end to hear the difference.",
                ]),
                play("Low to high", "Play the lowest glowing key, then the highest.", "C3 C5"),
                info("Groups of two and three", &[
                    "The black keys come in alternating groups of **two** and **three**. These groups are your map: you'll use them to find every white key.",
                ]).keys("C#4 D#4 F#4 G#4 A#4"),
                quiz("How many black keys are in the first group (on the left)?", &["Two", "Three", "Four"], 0, "Yes, the pattern starts with a group of two, then three, and repeats."),
                play("Find the two", "Play the two black keys in the group of two, starting on the left.", "C#4 D#4").hints(false),
                play("Find the three", "Now play the three black keys in the group of three, left to right.", "F#4 G#4 A#4").hints(false),
            ]),
            lesson("The musical alphabet", 7, vec![
                info("Seven letters, round and round", &[
                    "Piano keys are named with just seven letters: **A B C D E F G**. After G, the alphabet starts over at A.",
                    "Moving right goes forward in the alphabet and gets higher. Moving left goes backward and gets lower.",
                ]),
                quiz("Which letter comes right after G?", &["H", "A", "B"], 1, "The musical alphabet loops: ...F, G, A, B, C..."),
                info("C lives just left of the two", &[
                    "Find any group of two black keys. The white key just to its left is **C**. Then D sits between the two black keys, and E is just to the right.",
                    "Around the group of three: **F** is just left of it, then G, A, and B.",
                ]).keys("C4 D4 E4 F4 G4 A4 B4"),
                play("Find every C", "Play each C you can see: the white key left of every group of two.", "C3 C4 C5").hints(false),
                play("Find every F", "Now the Fs: the white key just left of every group of three.", "F3 F4 F5").hints(false),
                play("Say your ABCs", "Play C D E F G A B in order, saying each letter out loud.", "C4 D4 E4 F4 G4 A4 B4"),
                quiz("The white key just to the right of a group of two black keys is...", &["D", "E", "F"], 1, "Right. C, D, then E on the far side of the pair."),
            ]),
            lesson("Middle C and octaves", 7, vec![
                info("Meet middle C", &[
                    "Middle C is the C nearest the middle of the keyboard. Its full name is **C4**, and it is the starting point for most beginner music.",
                    "On a full-size piano it is usually near the lock or brand name. Here it is marked on the keyboard below.",
                ]).keys("C4"),
                play("Find middle C", "Play middle C. Use your right thumb.", "C4"),
                info("Octaves", &[
                    "The distance from one C to the next C is called an **octave**. The name comes from eight: there are eight white-key letters from a C to the next C, counting both ends.",
                    "Notes an octave apart sound like the same note, one lower and one higher, so they share a name.",
                ]).keys("C3 C4 C5").clip("C3 C4 C5", 70.0),
                quiz("These two notes are an octave apart. Do they have the same letter name?", &["Yes, both are C", "No, they are different letters"], 0, "Yes. Octaves share a letter; the number tells you which octave.").clip("C4 C5", 70.0).autoplay(),
                play("D in three octaves", "Find a D low, a D in the middle and a D high. D sits between the two black keys.", "D3 D4 D5").hints(false),
                quiz("How many different letter names are there before they repeat?", &["Five", "Seven", "Eight"], 1, "Seven: A to G. The eighth key is the same letter again, an octave higher."),
            ]),
        ],
    )
}

fn u2() -> Unit {
    unit(
        2,
        "RHYTHM & BEAT",
        "Feel a steady pulse, then learn how long notes last and how music is counted.",
        vec![
            lesson("Feel the beat", 6, vec![
                info("The steady beat", &[
                    "Almost all music has a **beat**: a steady pulse, like a heartbeat or tapping your foot. Notes can be fast or slow on top of it, but the beat keeps going.",
                    "Press HEAR IT and tap your foot along.",
                ]).clip("C4 C4 C4 C4 C4 C4 C4 C4", 80.0),
                info("Tempo", &[
                    "**Tempo** is how fast the beat goes. It's measured in beats per minute, or BPM. At 60 BPM you get one beat each second; at 120 BPM, two.",
                ]).tip("Use the METRONOME in TOOLKIT any time you want to practise with a steady click."),
                quiz("At 60 BPM, how often does a beat happen?", &["Once a second", "Twice a second", "Once every two seconds"], 0, "Sixty beats in sixty seconds is one per second."),
                rhythm("Tap the beat", "Press START. After a one-bar count-in, tap SPACE, any piano key, or the pad on every beat.", "q q q q | q q q q", (4, 4), 70.0),
                rhythm("A little faster", "Same idea, a faster tempo. Stay steady.", "q q q q | q q q q | q q q q", (4, 4), 92.0),
            ]),
            lesson("Quarter, half and whole notes", 7, vec![
                info("How long does a note last?", &[
                    "The shape of a note tells you how many beats to hold it. A **quarter note** (filled head with a stem) lasts 1 beat. A **half note** (hollow head with a stem) lasts 2. A **whole note** (hollow, no stem) lasts 4.",
                ]).score(Score::new(Clef::Rhythm, "q q h w").no_time()).tip("Press HEAR IT to hear each length against the beat."),
                quiz("How many beats does a half note get?", &["1", "2", "4"], 1, "A half note lasts two beats, half of a whole note's four."),
                quiz("What is this note?", &["Quarter note", "Half note", "Whole note"], 2, "No stem and a hollow head: a whole note, four beats.").score(Score::new(Clef::Rhythm, "w").no_time()),
                rhythm("Quarters and halves", "Tap each note when it starts. Hold through the long ones.", "q q h | h q q | w", (4, 4), 80.0),
                rhythm("Mix them up", "Count 1 2 3 4 in your head and tap on the notes.", "h h | q q q q | q q h | w", (4, 4), 80.0),
                quiz("Which note lasts the longest?", &["Quarter", "Half", "Whole"], 2, "The whole note: four full beats."),
            ]),
            lesson("Measures and time signatures", 8, vec![
                info("Measures and barlines", &[
                    "Music is divided into equal chunks called **measures** (or bars) by vertical lines called **barlines**. Each measure holds the same number of beats, which makes music easier to count.",
                    "A double barline, thin then thick, marks the end of the piece.",
                ]).score(Score::new(Clef::Rhythm, "q q q q | q q h | w").time(4, 4)),
                info("Reading a time signature", &[
                    "The two numbers at the start are the **time signature**. The top number tells you how many beats are in each measure. The bottom number tells you which note gets one beat (4 means a quarter note).",
                    "**4/4** has four beats per measure, **3/4** has three (a waltz feel), **2/4** has two (a march).",
                ]),
                quiz("In 3/4 time, how many beats are in each measure?", &["2", "3", "4"], 1, "The top number is the beats per measure: three."),
                quiz("Read this time signature. How many quarter-note beats fit in each measure?", &["Two", "Three", "Four"], 1, "The top number 3 means three beats in each measure.").score(Score::new(Clef::Rhythm, "q q q | h q").time(3, 4)),
                rhythm("Waltz time (3/4)", "Feel the strong beat on 1: ONE two three, ONE two three.", "q q q | h q | q q q | h q", (3, 4), 84.0),
                rhythm("March time (2/4)", "Two beats per measure: LEFT right, LEFT right.", "q q | h | q q | h", (2, 4), 84.0),
            ]),
            lesson("Dotted half notes", 6, vec![
                info("The dot adds half", &[
                    "A **dot** after a note makes it half as long again. A half note lasts 2 beats, half of that is 1, so a **dotted half note** lasts **3 beats**.",
                    "It fills a whole measure in 3/4.",
                ]).score(Score::new(Clef::Rhythm, "h. | q q q | h q").time(3, 4)),
                quiz("How many beats does a dotted half note last?", &["2", "3", "4"], 1, "2 + half of 2 (which is 1) = 3 beats."),
                quiz("A dot adds how much to a note's length?", &["Another full beat", "Half of its value", "Double its value"], 1, "A dot always adds half of the note's original length."),
                rhythm("Dotted halves in 3/4", "Hold the long note for three counts.", "h. | q q q | h q | h.", (3, 4), 80.0),
                rhythm("Dotted halves in 4/4", "A dotted half plus a quarter makes four beats.", "h. q | q h. | h. q | w", (4, 4), 80.0),
            ]),
            lesson("Rests", 6, vec![
                info("Silence counts too", &[
                    "A **rest** is a silence you still count. Every note length has a matching rest. A **quarter rest** is a squiggle worth 1 beat. A **half rest** is a small block sitting on a line, worth 2. A **whole rest** hangs below a line, worth a whole measure (or 4 beats in 4/4).",
                ]).score(Score::new(Clef::Rhythm, "q rq h rh w rw").no_time()),
                quiz("A quarter rest means...", &["Play a note for a beat", "Stay silent for one beat", "Stay silent for two beats"], 1, "A rest is silence of the same length as its note: one beat for a quarter rest."),
                quiz("Which rest hangs below the line?", &["Half rest", "Whole rest", "Quarter rest"], 1, "Whole rest hangs down, like a hanging hat. Half rest sits on top of the line."),
                rhythm("Quarter rests", "Tap on the notes only. Count through the silences.", "q rq q rq | h rh | q q rh | w", (4, 4), 76.0),
                rhythm("Rests in 3/4", "Keep counting 1 2 3 even when you aren't playing.", "q rq q | rq q q | h rq | h.", (3, 4), 80.0),
            ]),
        ],
    )
}

fn u3() -> Unit {
    unit(
        3,
        "READING NOTES",
        "Learn the staff, the two clefs and how to read pitches on a page.",
        vec![
            lesson("The staff and treble clef", 8, vec![
                info("Lines and spaces", &[
                    "Music is written on a **staff**: five lines and four spaces, counted from the bottom up. Each line and each space is a different note. Higher on the staff means higher in pitch.",
                ]).score(tre("E4q F4q G4q A4q B4q")).labels(),
                info("The treble clef", &[
                    "The curly **treble clef** (or G clef) wraps around the second line, marking it as **G**. It's used for higher notes, usually the right hand.",
                    "The lines from the bottom are **E G B D F**. A saying: Every Good Boy Does Fine. The spaces spell **F A C E**: just like the word FACE.",
                ]).score(tre("E4q G4q B4q D5q F5q F4q A4q C5q E5q")).labels(),
                quiz("Name this note.", &["E", "G", "B"], 1, "It's on the line the clef curls around: G.").score(tre("G4w")),
                quiz("Name this note.", &["A", "C", "E"], 2, "It's in the top space: E (the F A C E spaces).").score(tre("E5w")),
                play_score("Read the lines", "Play each note you see. The hints are off, so read the staff.", tre("E4q G4q B4q D5q F5q")).hints(false),
                play_score("Read the spaces", "Now the spaces: F A C E.", tre("F4^1q A4^2q C5^3q E5^5q")).hints(false),
                quiz("The treble clef spaces, from the bottom, spell...", &["FACE", "ACEG", "EGBDF"], 0, "F A C E: easy to remember because it's a word."),
            ]),
            lesson("The bass clef", 8, vec![
                info("Lower notes, left hand", &[
                    "The **bass clef** (or F clef) is for low notes, usually the left hand. Its two dots hug the fourth line, which is **F**.",
                    "The lines from the bottom are **G B D F A** (Good Boys Do Fine Always). The spaces are **A C E G** (All Cows Eat Grass).",
                ]).score(bas("G2q B2q D3q F3q A3q A2q C3q E3q G3q")).labels(),
                quiz("Which clef is normally used for the left hand?", &["Treble clef", "Bass clef"], 1, "The bass clef covers the lower notes your left hand plays."),
                quiz("Name this note.", &["F", "A", "D"], 0, "It sits on the line between the clef's two dots: F.").score(bas("F3w")),
                quiz("Name this note.", &["C", "E", "G"], 0, "It's in the second space: C (A C E G).").score(bas("C3w")),
                play_score("Bass lines", "Play each note with your left hand.", bas("D3^5q F3^3q A3^1q")).hints(false),
                play_score("Bass spaces", "These sit in the spaces: C E G.", bas("C3^5q E3^3q G3^1q E3^3q C3^5q")).hints(false),
            ]),
            lesson("The grand staff and landmarks", 8, vec![
                info("Joining the staves", &[
                    "Piano music joins a treble staff above and a bass staff below with a brace. This is the **grand staff**.",
                    "Middle C sits between them on its own little **ledger line**. It's the same key whichever staff it's written on.",
                ]).score(grand("C4w", "C4w")).labels(),
                quiz("Where does middle C sit?", &["On the top line of the treble staff", "On a ledger line between the two staves", "On the bottom line of the bass staff"], 1, "Middle C hangs between the staves on a short ledger line."),
                info("Landmark notes", &[
                    "Memorise a few anchors and read everything else from them. **Treble G** (second line, the clef's curl), **bass F** (fourth line, between the dots), **C5** (third space of treble) and **C3** (second space of bass).",
                ]).score(grand("G4h C5h", "F3h C3h")).labels(),
                play_score("Treble landmarks", "Play G and C in the treble.", tre("G4^1q C5^4q G4^1q C5^4q")).hints(false),
                play_score("Bass landmarks", "Play F and C in the bass.", bas("F3^2q C3^5q F3^2q C3^5q")).hints(false),
                quiz("Name this note.", &["A", "B", "C"], 2, "It's in the third space of the treble staff: C5.").score(tre("C5w")),
                play_score("Both clefs", "Middle C, then the nearest C above in each staff.", Score::new(Clef::Treble, "C4^1q C5^5q").no_time()).hints(false),
            ]),
            lesson("Steps and skips", 8, vec![
                info("Moving along the staff", &[
                    "Notes move in three ways. A **step** goes to the next letter, from a line to the neighbouring space. A **skip** jumps over a letter, line to line or space to space. A **repeat** stays on the same note.",
                    "Recognising these shapes lets you read quickly without naming every note.",
                ]).score(tre("C4q D4q E4q C4q E4q G4q G4q G4q")),
                quiz("Is this a step or a skip?", &["Step", "Skip"], 0, "E to F are neighbouring letters, a step.").score(tre("E4h F4h")),
                quiz("Is this a step or a skip?", &["Step", "Skip"], 1, "E to G jumps over F: a skip.").score(tre("E4h G4h")),
                play_score("Steps", "Read the shape: it goes up and down by step.", tre("E4^3q F4^4q G4^5q F4^4q E4^3q D4^2q C4^1q")).hints(false),
                play_score("Steps and skips", "Look for the skips before you play.", tre("C4^1q E4^3q G4^5q E4^3q C4^1q D4^2q E4^3q")).hints(false),
                play_score("Repeats and steps", "Same note again, then onwards.", tre("G4^1q G4^1q A4^2q G4^1q C5^4q B4^3q")).hints(false),
                quiz("Line to line (or space to space) is called a...", &["Step", "Skip", "Repeat"], 1, "A skip: you jump over one letter."),
            ]),
        ],
    )
}

fn u4() -> Unit {
    unit(
        4,
        "FIRST PIECES",
        "Put your five fingers to work in C position and play your first tunes.",
        vec![
            lesson("Right hand in C position", 7, vec![
                info("Thumb on middle C", &[
                    "Place your right thumb (1) on middle C and rest one finger on each of the next white keys: **1 = C, 2 = D, 3 = E, 4 = F, 5 = G**. This hand shape is called **C position**.",
                    "Keep your hand still and move only the fingers.",
                ]).keys("C4 D4 E4 F4 G4"),
                play("Up the five", "Play C D E F G with fingers 1 2 3 4 5.", "C4^1 D4^2 E4^3 F4^4 G4^5"),
                play("Back down", "Now G F E D C, fingers 5 4 3 2 1.", "G4^5 F4^4 E4^3 D4^2 C4^1"),
                quiz("In C position, which finger plays E?", &["2", "3", "4"], 1, "Finger 3 plays E: C-1, D-2, E-3."),
                play_score("A first tune", "Read and play. Keep the beat steady.", Score::new(Clef::Treble, "C4^1q D4^2q E4^3q F4^4q | G4^5h F4^4h | E4^3q D4^2q C4^1h")),
            ]),
            lesson("Left hand in C position", 7, vec![
                info("Pinky on C", &[
                    "Your left hand mirrors the right. Put the **pinky (5) on the C below middle C** (C3) and rest the other fingers on the next keys: **5 = C, 4 = D, 3 = E, 2 = F, 1 = G**. The thumb is on G.",
                ]).keys("C3 D3 E3 F3 G3").score(bas("C3^5q D3^4q E3^3q F3^2q G3^1q")),
                play("Up from C", "Play C D E F G with fingers 5 4 3 2 1.", "C3^5 D3^4 E3^3 F3^2 G3^1"),
                quiz("In left-hand C position, which finger plays G?", &["Thumb (1)", "Index (2)", "Pinky (5)"], 0, "The thumb sits on G in this position."),
                quiz("In left-hand C position, which finger plays C?", &["Thumb (1)", "Middle (3)", "Pinky (5)"], 2, "The pinky (5) is on the lowest note, C."),
                play_score("A low melody", "Read the bass staff and play with your left hand.", Score::new(Clef::Bass, "G3^1q F3^2q E3^3q D3^4q | C3^5h C3^5h | E3^3q D3^4q C3^5h")),
            ]),
            lesson("Mary Had a Little Lamb", 8, vec![
                info("Your first song", &[
                    "This tune moves by **steps and repeats**, with a small skip up to G and back. In C position, it starts on E, the note under finger 3.",
                    "Play slowly and evenly. A steady beat beats a fast one.",
                ]).score(songs::mary()),
                quiz("Which finger plays the first note, E?", &["Finger 1", "Finger 3", "Finger 5"], 1, "In C position finger 3 plays E."),
                play_score("First phrase", "Four measures to start with.", Score::new(Clef::Treble, "E4^3q D4^2q C4^1q D4^2q | E4^3q E4^3q E4^3h | D4^2q D4^2q D4^2h | E4^3q G4^5q G4^5h")),
                play_score("The whole song", "Play all eight measures. Hints show the next note.", songs::mary()),
                quiz("How many beats long is the last note (a whole note)?", &["2", "3", "4"], 2, "A whole note is held for four beats."),
            ]),
            lesson("Ode to Joy (right hand)", 8, vec![
                info("A famous theme", &[
                    "Beethoven's melody moves mostly by step. Watch for the **dotted quarter followed by an eighth** in measures 4 and 8: a long-short pair that you hold, then quickly play.",
                    "Hold the dotted note for a beat and a half, then play the short note, then onward.",
                ]).score(songs::ode_rh()),
                rhythm("The rhythm first", "Tap the rhythm of the tune. Note the long-short in the last bar.", "q q q q | q q q q | q q q q | q. e h", (4, 4), 84.0),
                play_score("First four bars", "Play the first line.", Score::new(Clef::Treble, "E4^3q E4^3q F4^4q G4^5q | G4^5q F4^4q E4^3q D4^2q | C4^1q C4^1q D4^2q E4^3q | E4^3q. D4^2e D4^2h")),
                play_score("All of it", "Eight measures, right hand only.", songs::ode_rh()),
                quiz("How many beats is a dotted quarter note?", &["1", "1 and a half", "2"], 1, "A quarter note (1 beat) plus half of it (half a beat)."),
            ]),
            lesson("Hands together", 9, vec![
                info("Two staves at once", &[
                    "In the grand staff, notes lined up vertically sound together. Here the left hand holds **whole notes** (C, then G) while the right hand plays the melody.",
                    "Play the left-hand note first, then keep it down while the right hand plays.",
                ]).score(songs::ode_both()),
                quiz("In the first measure, which hand holds the whole note?", &["Left", "Right"], 0, "The left hand plays the long C; the right hand plays the quarter notes."),
                play_score("Measures 1 and 2", "Press both notes where they line up. Mouse users can click them one at a time.", Score::new(Clef::Treble, "E4^3q E4^3q F4^4q G4^5q | G4^5q F4^4q E4^3q D4^2q").staff(Clef::Bass, "C3^5w | G3^1w")),
                play_score("All eight measures", "Ode to Joy with both hands.", songs::ode_both()),
            ]),
            lesson("Dynamics: p, mf, f", 7, vec![
                info("How loud?", &[
                    "**Dynamics** tell you how loudly to play. **p** (piano) is soft, **mf** (mezzo forte) is medium loud, **f** (forte) is loud. **Crescendo** means getting gradually louder; **decrescendo** gradually softer.",
                    "Press HEAR IT to compare soft and loud.",
                ]).clip("C4@0.3 E4@0.3 G4@0.3 r C4@0.6 E4@0.6 G4@0.6 r C4@0.95 E4@0.95 G4@0.95", 90.0),
                quiz("Listen. How would you mark this?", &["p (soft)", "mf (medium)", "f (loud)"], 0, "Quiet and gentle: p.").clip("G4@0.25 G4@0.25 G4@0.25 G4@0.25", 100.0).autoplay(),
                quiz("Listen. How would you mark this?", &["p (soft)", "mf (medium)", "f (loud)"], 2, "Strong and full: f.").clip("C4@0.95 E4@0.95 G4@0.95 C5@0.95", 100.0).autoplay(),
                quiz("Listen. What is happening to the volume?", &["Crescendo (louder)", "Decrescendo (softer)", "Staying the same"], 0, "It builds from soft to loud: crescendo.").clip("C4@0.2 D4@0.32 E4@0.44 F4@0.58 G4@0.72 A4@0.86 B4@0.98", 110.0).autoplay(),
                quiz("Listen. What is happening to the volume?", &["Crescendo (louder)", "Decrescendo (softer)", "Staying the same"], 1, "It fades from loud to soft: decrescendo.").clip("B4@0.98 A4@0.84 G4@0.7 F4@0.56 E4@0.42 D4@0.3 C4@0.2", 110.0).autoplay(),
                quiz("What does mf mean?", &["Very soft", "Moderately loud", "Very loud"], 1, "Mezzo forte: moderately loud."),
            ]),
            lesson("Au Clair de la Lune", 8, vec![
                info("A French lullaby", &[
                    "The first line uses just three notes you already know: C, D and E. The song has the shape A, A, B, A: the first line returns at the end, so practise it well.",
                    "The middle phrase leaves C position: it begins on D and drops to the A and G below middle C, so shift your hand down and look ahead.",
                ]).score(songs::au_clair()).tip("Steady beat first. Add expression (soft and gentle) once the notes feel comfortable."),
                rhythm("Tap the rhythm", "Quarters and halves. Tap the first phrase.", "q q q q | h h | q q q q | w", (4, 4), 84.0),
                play_score("First line", "Four measures.", Score::new(Clef::Treble, "C4^1q C4^1q C4^1q D4^2q | E4^3h D4^2h | C4^1q E4^3q D4^2q D4^2q | C4^1w")),
                play_score("Whole piece", "The full melody. Play it softly (p): on a MIDI keyboard Tonic checks your touch.", songs::au_clair()).dynamic("p"),
                quiz("The first line is played twice, then a contrasting line, then the first returns. Which letters describe that form?", &["A A B A", "A B C D", "A A A A"], 0, "Right: A A B A. A contrasting phrase in the middle, then the opening comes home."),
            ]),
        ],
    )
}
