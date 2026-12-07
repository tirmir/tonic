//! Units 9-11: minor keys, more rhythm, deeper harmony.

use crate::curriculum::*;
use crate::score::{Clef, Score};
use crate::songs;

pub fn units() -> Vec<Unit> {
    vec![u9(), u10(), u11()]
}

fn u9() -> Unit {
    unit(
        9,
        "MINOR KEYS",
        "Explore the darker side of music: relative minors and the three minor scales.",
        vec![
            lesson("Relative minor", 8, vec![
                info("Sharing a key signature", &[
                    "Every major key has a **relative minor** that uses exactly the same notes and key signature. Find it by counting down three half steps from the major tonic, or by starting on the **6th note** of the major scale.",
                    "C major's relative is **A minor**. G major's is **E minor**. F major's is **D minor**.",
                ]).score(tre("A4q B4q C5q D5q E5q F5q G5q A5q")).clip("A4 B4 C5 D5 E5 F5 G5 A5", 100.0),
                quiz("What is the relative minor of C major?", &["A minor", "E minor", "D minor"], 0, "Down three half steps from C: A."),
                quiz("What is the relative minor of G major?", &["B minor", "E minor", "D minor"], 1, "The 6th note of G major (G A B C D E) is E."),
                quiz("D minor is the relative minor of which major key?", &["B♭ major", "F major", "G major"], 1, "Up three half steps from D: F."),
                quiz("These two scales share a key signature with one sharp. Which minor key does it belong to?", &["E minor", "A minor", "D minor"], 0, "One sharp (F♯) is G major, whose relative minor is E minor.").score(tre("rw").key(1)),
                play("A natural minor scale", "Play A B C D E F G A, only white keys.", "A4 B4 C5 D5 E5 F5 G5 A5"),
            ]),
            lesson("Three minor scales", 10, vec![
                info("Natural, harmonic, melodic", &[
                    "The **natural minor** scale is the major pattern started on the 6th note: A B C D E F G A. It sounds soft and a little sad.",
                    "The **harmonic minor** raises the 7th note by a half step (G♯ in A minor), creating a stronger pull to the top note. The **melodic minor** raises the 6th and 7th going up (F♯ and G♯) and plays them natural coming down.",
                ]).score(Score::new(Clef::Treble, "A4q B4q C5q D5q | E5q F5q G#5q A5q")).tip("Harmonic minor has a big gap between the 6th and 7th notes (F to G♯: an augmented 2nd), which gives it an exotic flavour."),
                quiz("Which note is raised in A harmonic minor?", &["F", "G", "B"], 1, "The 7th note, G, becomes G♯."),
                quiz("Going up, melodic minor raises which notes?", &["Only the 7th", "The 6th and 7th", "The 3rd and 5th"], 1, "Up: raise 6th and 7th. Down: they return to natural."),
                play_score("A harmonic minor", "Play the scale with its raised 7th.", Score::new(Clef::Treble, "A4q B4q C5q D5q | E5q F5q G#5q A5q")),
                play_score("A melodic minor (up)", "Both F♯ and G♯ appear going up.", Score::new(Clef::Treble, "A4q B4q C5q D5q | E5q F#5q G#5q A5q")),
                play("A melodic minor (down)", "Coming down, it's just natural minor.", "A5 G5 F5 E5 D5 C5 B4 A4"),
                quiz("Which scale has an augmented 2nd between the 6th and 7th notes?", &["Natural minor", "Harmonic minor", "Melodic minor"], 1, "Harmonic minor: F to G♯."),
            ]),
            lesson("Greensleeves", 10, vec![
                info("An old English tune", &[
                    "This famous melody is in **A minor** and in **3/4**. It starts with a **pickup**: a note (or notes) before the first full measure. Here the pickup is one beat, so the last measure is short by exactly that amount.",
                    "Look for G♯ in measure 6: the raised 7th of A harmonic minor. The left hand plays slow dotted half notes underneath.",
                ]).score(songs::greensleeves()),
                quiz("What is a pickup?", &["Notes before the first full measure", "A loud ending", "A type of rest"], 0, "A short lead-in: the beat before the first full bar."),
                quiz("Why is the G in measure 6 sharpened?", &["It's the raised 7th of the minor scale", "It's a mistake", "To make it louder"], 0, "The raised 7th is the harmonic minor sound, pulling up to A."),
                play_score("Right hand first", "Melody only, pickup plus four measures.", Score::new(Clef::Treble, "A4q | C5h D5q | E5q. F5e E5q | D5h B4q | G4q. A4e B4q").time(3, 4).pickup(1.0)),
                play_score("Hands together", "Add the left-hand bass notes. Press them with the melody notes where they line up.", songs::greensleeves()),
            ]),
        ],
    )
}

fn u10() -> Unit {
    unit(
        10,
        "RHYTHM PLUS",
        "Faster notes, dotted rhythms, 6/8 time, and the Italian words in your music.",
        vec![
            lesson("Eighth notes", 8, vec![
                info("Two to a beat", &[
                    "An **eighth note** lasts half a beat, so two fit into one quarter-note beat. It looks like a quarter note with a **flag** on its stem. Count them as \"1 &, 2 &, 3 &, 4 &\".",
                    "Eight eighth notes fill a measure of 4/4.",
                ]).score(Score::new(Clef::Rhythm, "q e e q e e | e e e e q q").time(4, 4)),
                quiz("How many eighth notes equal one quarter note?", &["2", "3", "4"], 0, "Two eighths, half a beat each."),
                quiz("How many eighth notes fit in a 4/4 measure?", &["4", "6", "8"], 2, "Eight eighths, two per beat."),
                rhythm("Count 1 & 2 &", "Tap each note. The eighths fall on the beat and on the 'and'.", "q e e q e e | e e e e q q | q e e h | w", (4, 4), 72.0),
                rhythm("More eighths", "A busier pattern. Keep the pulse steady.", "e e e e e e e e | q q h | e e q e e q | w", (4, 4), 72.0),
            ]),
            lesson("Dotted quarters and ties", 9, vec![
                info("Long then short", &[
                    "A **dotted quarter note** lasts 1½ beats: a quarter plus an eighth. It's usually followed by an eighth note to complete the beat, giving a lilting long-short rhythm: count \"1 (&) 2... \".",
                    "A **tie** is a curved line joining two notes of the same pitch: play the first and hold through the second without playing again. A quarter tied to a quarter lasts two beats.",
                ]).clip("C4*1.5 D4*0.5 E4*1.5 F4*0.5 G4*3", 90.0),
                quiz("How many beats does a dotted quarter note last?", &["1", "1½", "2"], 1, "A quarter (1) plus half of it (½): 1½ beats."),
                quiz("A tie joins two notes of...", &["The same pitch", "Different pitches", "Different instruments"], 0, "Ties only join notes of the same pitch."),
                rhythm("Long-short", "Hold the dotted quarter, then tap the quick eighth.", "q. e q q | q. e h | q q q. e | w", (4, 4), 76.0),
                rhythm("Dotted rhythms in 3/4", "Three beats per bar with a dotted lilt.", "q. e q | q. e q | h.", (3, 4), 80.0),
            ]),
            lesson("Compound time: 6/8", 9, vec![
                info("Two big beats of three", &[
                    "In **6/8** each measure has six eighth notes, grouped in two sets of three. You feel **two main beats**, each a dotted quarter long: ONE two three FOUR five six. This rocking feel is called **compound time**.",
                    "Compare with 3/4, which also has six eighths per bar but groups them in three pairs: ONE and TWO and THREE and.",
                ]).score(Score::new(Clef::Rhythm, "q e q e | q. q.").time(6, 8)),
                quiz("In 6/8, how many main beats do you feel per measure?", &["2", "3", "6"], 0, "Two big beats, each divided into three eighth notes."),
                quiz("Which of these is a compound time signature?", &["3/4", "4/4", "6/8"], 2, "6/8: each beat divides into three."),
                rhythm("Rock in 6/8", "The metronome clicks twice per bar. Tap the notes in between.", "q e q e | q. q. | e e e e e e | q. e e e", (6, 8), 108.0),
                rhythm("Two big beats", "Aim for a gentle, swaying pulse.", "q. q. | q e q e | q. e e e | q. q.", (6, 8), 108.0),
            ]),
            lesson("Tempo and articulation", 9, vec![
                info("Italian tempo words", &[
                    "Composers use Italian words to describe speed. **Largo**: very slow and broad. **Adagio**: slow, at ease. **Andante**: walking pace. **Moderato**: moderate. **Allegro**: fast and lively. **Presto**: very fast.",
                ]).tip("Rough guide: Largo about 50 BPM, Adagio 70, Andante 90, Moderato 110, Allegro 140, Presto 180."),
                quiz("Which tempo word means fast and lively?", &["Adagio", "Allegro", "Largo"], 1, "Allegro: lively and quick."),
                quiz("Which is the slowest?", &["Largo", "Andante", "Presto"], 0, "Largo: very slow and broad."),
                info("Articulation", &[
                    "Articulation shows how to connect notes. **Staccato** (a dot above or below the note) means short and detached. **Legato** means smooth and connected, and a **slur** (a curve over several notes) tells you to play them smoothly as one gesture. An **accent** (>) emphasises a note. A **fermata** (a curve with a dot) says hold the note longer than written.",
                ]),
                quiz("Staccato means...", &["Short and detached", "Smooth and connected", "Gradually louder"], 0, "Staccato: short and separated."),
                quiz("A slur over several notes tells you to play them...", &["Detached", "Smoothly connected", "Silently"], 1, "A slur means legato: smooth and connected."),
                any_key("Try both", "Play any five keys short and detached (staccato), then any five smooth and connected (legato).", 10),
            ]),
            lesson("Repeats and navigation", 8, vec![
                info("Roadmap signs", &[
                    "**Repeat signs** (a double bar with dots) send you back to play a section again. **First and second endings** are boxes with 1. and 2.: play the first ending, repeat, then skip it and play the second.",
                    "**D.C.** (da capo) means go back to the very beginning. **Fine** marks the end. So **D.C. al Fine** means go back to the start and play until the word Fine.",
                ]),
                quiz("D.C. al Fine means...", &["Go back to the start and stop at Fine", "Play louder to the end", "Skip to the next page"], 0, "Return to the beginning, then play to the word Fine."),
                quiz("In a repeat with first and second endings, on the repeat you...", &["Play the first ending again", "Skip the first ending and play the second", "Stop"], 1, "Second time through you skip to the second ending."),
                quiz("What does Fine mean?", &["The end", "Soft", "Slow"], 0, "Fine (FEE-nay) means the end."),
                play("Follow the map", "Form A B A: play A (C D E), then B (G F), then back to A (C D E), exactly as D.C. al Fine would say.", "C4 D4 E4 G4 F4 C4 D4 E4"),
            ]),
        ],
    )
}

fn u11() -> Unit {
    unit(
        11,
        "DEEPER HARMONY",
        "Name the scale degrees, hear cadences, and play arpeggios in a final piece.",
        vec![
            lesson("Scale degree names", 8, vec![
                info("Every note has a job", &[
                    "Each note of the scale has a name showing its role. 1 **tonic** (home), 2 **supertonic**, 3 **mediant**, 4 **subdominant**, 5 **dominant**, 6 **submediant**, 7 **leading note** (it leads up to the tonic).",
                    "In C major: tonic C, supertonic D, mediant E, subdominant F, dominant G, submediant A, leading note B.",
                ]).keys("C4 D4 E4 F4 G4 A4 B4 C5"),
                quiz("Which scale degree is the dominant?", &["4th", "5th", "7th"], 1, "The 5th degree is the dominant."),
                quiz("What is the 7th degree called?", &["Leading note", "Mediant", "Subdominant"], 0, "The leading note: it leads up to the tonic."),
                quiz("In G major, what is the tonic?", &["D", "G", "C"], 1, "The tonic is the first note, the name of the key: G."),
                quiz("In C major, which note is the subdominant?", &["F", "G", "A"], 0, "The 4th degree: F."),
                play("Tonic, dominant, tonic", "Play C, G, C (1, 5, 1).", "C4 G4 C5"),
                play("Leading note to tonic", "Play B then C, hear how the leading note leans toward home.", "B4 C5"),
            ]),
            lesson("Cadences", 10, vec![
                info("Musical punctuation", &[
                    "A **cadence** is a pair of chords that ends a phrase, like punctuation. **Perfect cadence** (V–I): a full stop. **Plagal cadence** (IV–I): the 'amen' ending. **Imperfect cadence** (ends on V): a comma, it feels unfinished. **Interrupted cadence** (V–VI): a surprise, the expected I is replaced by vi.",
                ]),
                quiz("Listen. Which cadence is this?", &["Perfect (V–I)", "Plagal (IV–I)", "Imperfect (ends on V)", "Interrupted (V–VI)"], 0, "V to I: a strong full stop.").clip("G3+B3+D4*2 C4+E4+G4*3", 70.0).autoplay(),
                quiz("Listen. Which cadence is this?", &["Perfect (V–I)", "Plagal (IV–I)", "Imperfect (ends on V)", "Interrupted (V–VI)"], 1, "IV to I: the gentle 'amen'.").clip("F3+A3+C4*2 C4+E4+G4*3", 70.0).autoplay(),
                quiz("Listen. Which cadence is this?", &["Perfect (V–I)", "Plagal (IV–I)", "Imperfect (ends on V)", "Interrupted (V–VI)"], 2, "It ends on V: unfinished, a comma.").clip("C4+E4+G4*2 G3+B3+D4*3", 70.0).autoplay(),
                quiz("Listen. Which cadence is this?", &["Perfect (V–I)", "Plagal (IV–I)", "Imperfect (ends on V)", "Interrupted (V–VI)"], 3, "V then vi: the expected home chord is swapped for a surprise.").clip("G3+B3+D4*2 A3+C4+E4*3", 70.0).autoplay(),
                play("Perfect cadence in C", "Play V (G B D) then I (C E G).", "G3+B3+D4 C4+E4+G4"),
                play("Plagal cadence in C", "Play IV (F A C) then I (C E G).", "F3+A3+C4 C4+E4+G4"),
            ]),
            lesson("Arpeggios and Alberti bass", 9, vec![
                info("Broken chords", &[
                    "An **arpeggio** is a chord played one note at a time, usually rising or falling. A very common left-hand pattern is the **Alberti bass**: lowest, highest, middle, highest. In C: **C – G – E – G**, repeated.",
                    "It keeps the harmony moving smoothly beneath a melody.",
                ]).score(Score::new(Clef::Bass, "C3e G3e E3e G3e C3e G3e E3e G3e").time(4, 4)).clip("C3*0.5 G3*0.5 E3*0.5 G3*0.5 C3*0.5 G3*0.5 E3*0.5 G3*0.5", 100.0),
                quiz("What is the order of an Alberti bass?", &["Low, high, middle, high", "Low, middle, high, middle", "High, low, high, low"], 0, "Lowest, highest, middle, highest: C G E G."),
                quiz("An arpeggio is...", &["A chord played note by note", "A loud ending", "A rest"], 0, "A broken chord."),
                play("Arpeggio up and down", "Play C E G C then back down.", "C4 E4 G4 C5 G4 E4 C4"),
                play("Alberti bass, left hand", "Play C G E G, twice.", "C3 G3 E3 G3 C3 G3 E3 G3"),
            ]),
            lesson("Amazing Grace", 12, vec![
                info("Your final piece", &[
                    "A beloved hymn tune in **C major** and **3/4**, with a one-beat **pickup**. The right hand sings the melody; the left hand adds long bass notes (**C, F, G**) built from the chords you know: I, IV and V.",
                    "Take your time with each hand, then put them together.",
                ]).score(songs::amazing_grace()),
                quiz("How many beats is the pickup in this piece?", &["One", "Two", "Three"], 0, "A single quarter-note beat before the first full measure."),
                play_score("Right hand: first phrase", "The pickup plus four measures.", Score::new(Clef::Treble, "G4q | C5h E5e C5e | E5h D5q | C5h A4q | G4h G4q").time(3, 4).pickup(1.0)),
                quiz("Which hand plays the bass notes C, F and G?", &["Left", "Right"], 0, "The left hand lives in the bass clef."),
                play_score("Hands together", "The complete hymn, from pickup to final chord.", songs::amazing_grace()),
                info("Well done!", &[
                    "You've gone from finding middle C to reading two clefs, building scales, naming chords and playing a full piece with both hands. Keep practising in PRACTICE and add new pieces from the SONGBOOK.",
                ]),
            ]),
        ],
    )
}
