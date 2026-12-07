//! Units 15-17: other scale colours, intervals II, chords and progressions II.

use crate::curriculum::*;
use crate::lessons_d::*;
use crate::music::*;
use crate::score::{Clef, Score};

pub fn units() -> Vec<Unit> {
    vec![u15(), u16(), u17()]
}

/// Eight white-key notes starting on letter `l` (0 = C ... 6 = B), octave 4 upwards.
pub fn white(l: u8) -> Vec<SpelledNote> {
    (0..8).map(|i| SpelledNote::new((l + i) % 7, 0, 4 + ((l + i) / 7) as i8)).collect()
}

fn scale_play(title: &str, instr: &str, notes: &[SpelledNote]) -> Step {
    play_score(title, instr, tre(&run(notes, "q")))
}

// ------------------------------------------------------------------ unit 15

fn u15() -> Unit {
    let cp = scale_of("C4", "Major pentatonic");
    let amp = scale_of("A4", "Minor pentatonic");
    let blues = scale_of("A4", "Blues");
    let fsp = scale_of("F#4", "Major pentatonic");
    let blue_note = blues[3].pc_name();
    let c_ion = white(0);
    let f_lyd = white(3);
    let g_mix = white(4);
    let d_dor = white(1);
    let e_phr = white(2);
    let a_aeo = white(5);
    let b_loc = white(6);
    unit(
        15,
        "OTHER SCALE COLOURS",
        "Pentatonic, blues and modal scales: the flavours of pop, rock, folk and jazz.",
        vec![
            lesson("Pentatonic and blues scales", 9, vec![
                info("Five notes", &[
                    "A **pentatonic** scale has just **five** notes per octave, so nothing clashes. The major pentatonic uses scale degrees **1 2 3 5 6** of the major scale: it skips the 4th and 7th, the two notes that make half steps.",
                    &format!("C major pentatonic: {}. Starting the same five notes on the 6th gives the **minor pentatonic**: A minor pentatonic is {}.", names(&cp[..5]), names(&amp[..5])),
                ]).score(tre(&run(&cp, "q"))).tip("Open the Toolkit's Explorer tab to hear pentatonic and blues scales from any note."),
                qc("How many different notes does a pentatonic scale have in one octave?", "5", &["7", "6"], "Penta means five."),
                scale_play("C major pentatonic", "Play the five notes and the top C.", &cp),
                qc("A minor pentatonic uses the same notes as which major pentatonic?", "C major pentatonic", &["G major pentatonic", "A major pentatonic"], "Relative keys again: A minor pentatonic starts on the 6th note of the C major pentatonic."),
                scale_play("A minor pentatonic", "Same notes as before, but home is A.", &amp),
                info("The blue note", &[
                    &format!("The **blues scale** is the minor pentatonic with one extra note: a flattened 5th, the **blue note**. A blues scale: {}.", names(&blues)),
                    "That extra note sits between the 4th and the 5th and gives blues its 'bent' sound. Slide through it on the way up or down.",
                ]).score(tre(&run(&blues, "q"))),
                scale_play("A blues scale", "Play it up. Listen to the blue note in the middle.", &blues),
                qc("Which note is the blue note in A blues?", &blue_note, &["C", "G"], "It is the flattened 5th: E♭, a half step below the E.").score(tre(&run(&blues, "q"))),
                scale_play("Pentatonic on the black keys", "F♯ major pentatonic lives entirely on the black keys. Play them up.", &fsp),
                any_key("Improvise", "Play any black keys you like, 12 notes. They all sound good together because they form one pentatonic scale.", 12),
            ]),
            lesson("Modes I: Ionian, Lydian, Mixolydian", 9, vec![
                info("White-key colours", &[
                    "Play only white keys from C to C: that is the major scale (also called **Ionian**). Now play white keys from **F to F** or **G to G**. Same notes, different home note: each gives a different mood. These are the **modes**.",
                    &format!("**Lydian** (F to F): {}. It is a major scale with a **raised 4th**, bright and dreamy. **Mixolydian** (G to G): {}. It is a major scale with a **lowered 7th**: relaxed and bluesy.", names(&f_lyd), names(&g_mix)),
                ]).score(tre(&run(&f_lyd, "q"))).keys(&tg(&f_lyd)),
                scale_play("Ionian: C to C", "White keys from C to C. You know this one.", &c_ion),
                scale_play("Lydian: F to F", "Watch the B: it is a plain B natural, not B♭. That raised 4th is the Lydian sound.", &f_lyd),
                scale_play("Mixolydian: G to G", "White keys from G to G. The F is natural: a lowered 7th compared with G major.", &g_mix),
                qc("Compared with a major scale, what is different in Mixolydian?", "The 7th is lowered", &["The 4th is raised", "The 3rd is lowered"], "Mixolydian: a major scale with a flattened 7th."),
                qc("Which mode is a major scale with a raised 4th?", "Lydian", &["Mixolydian", "Ionian"], "Lydian has the raised 4th."),
                qc("Listen to this scale starting on G. Which is it?", "G Mixolydian", &["G major"], "The F is natural, not F♯, so the 7th is lowered: Mixolydian.")
                    .clip(&clip_notes(&g_mix, 0.5), 140.0).autoplay(),
            ]),
            lesson("Modes II: Dorian, Phrygian, Aeolian, Locrian", 9, vec![
                info("Four more colours", &[
                    "Each mode is the white keys played from a different starting note. **Dorian** (D to D) is minor with a raised 6th: cool, jazzy. **Phrygian** (E to E) has a lowered 2nd: a dark, Spanish flavour. **Aeolian** (A to A) is simply the **natural minor** scale. **Locrian** (B to B) has a diminished 5th and feels unstable.",
                    "All of these share the key signature of their **parent major**: C major for every white-key mode. Only the home note changes.",
                ]).score(tre(&run(&d_dor, "q"))).keys(&tg(&d_dor)),
                scale_play("Dorian: D to D", "White keys from D. Compared with D natural minor, the 6th (B) is natural: that is the Dorian sound.", &d_dor),
                scale_play("Phrygian: E to E", "White keys from E. The F right after the E is a half step above: the Phrygian 'flat 2nd'.", &e_phr),
                scale_play("Aeolian: A to A", "White keys from A: your old friend the natural minor scale.", &a_aeo),
                scale_play("Locrian: B to B", "White keys from B. The F is a diminished 5th above B: very unsettled.", &b_loc),
                qc("How does Dorian differ from natural minor?", "Its 6th is raised", &["Its 2nd is lowered", "Its 7th is raised"], "Dorian = natural minor with a raised 6th."),
                qc("E Phrygian uses the notes of which major scale?", "C major", &["G major", "E major"], "Every white-key mode belongs to C major."),
                qc("Which mode is identical to the natural minor scale?", "Aeolian", &["Dorian", "Phrygian"], "Aeolian is natural minor."),
            ]),
        ],
    )
}

// ------------------------------------------------------------------ unit 16

fn u16() -> Unit {
    let m3 = sn("Db4").spell_above(4, 2);
    let m6 = sn("F4").spell_above(8, 5);
    let p4 = sn("Bb4").spell_above(5, 3);
    let sixth_above_e = sn("E4").spell_above(9, 5).pc_name();
    let aug2 = sn("F4").spell_above(3, 1);
    let dim7 = sn("B3").spell_above(9, 6);
    let t10 = sn("C4").spell_above(16, 9);
    let n9 = sn("E4").spell_above(13, 8);
    unit(
        16,
        "INTERVALS II",
        "Spell any interval above any note, including augmented, diminished and compound ones.",
        vec![
            lesson("Intervals above any note", 9, vec![
                info("Two steps to any interval", &[
                    "To build an interval above **any** note, do two things. First, count **letter names** for the number: a 3rd above D♭ lands on an **F** (D E F). Second, count **semitones** to get the quality: a major 3rd is four semitones, so D♭ up four semitones is F.",
                    "Shortcut: a **major or perfect** interval up from a note is a note of that note's major scale. Make a major interval one semitone smaller to get a **minor** one. You can check with the key signature of the lower note.",
                ]).score(tre(&format!("{}w", blk(&[sn("Db4"), m3])))).keys(&tg(&[sn("Db4"), m3])),
                qc("What interval is A♭ up to C?", &iv_between(&sn("Ab4"), &sn("C5")), &["Minor 3rd", "Perfect 4th"], "A♭ to C: three letters (A B C), and four semitones: a major 3rd."),
                qc("Which note is a major 6th above E?", &sixth_above_e, &["C", "D♯"], "Six letters from E: E F G A B C. Nine semitones up from E is C♯."),
                chord_step("Major 3rd above D♭", "Play D♭ and F together.", &[sn("Db4"), m3], -5),
                chord_step("Minor 6th above F", "Play F and D♭ together (the D♭ is above the F).", &[sn("F4"), m6], -1),
                chord_step("Perfect 4th above B♭", "Play B♭ and E♭ together.", &[sn("Bb4"), p4], -2),
                qc("How many semitones are in a major 7th?", &INTERVALS[11].semis.to_string(), &["10", "12"], "A major 7th is one semitone short of an octave: 11."),
            ]),
            lesson("Augmented and diminished intervals; inversion", 9, vec![
                info("Bigger and smaller", &[
                    "An **augmented** interval is one semitone **larger** than major or perfect. A **diminished** interval is one semitone **smaller** than minor or perfect. The tritone (six semitones) is both an **augmented 4th** and a **diminished 5th**, depending on how it is spelled.",
                    "**Inversion**: turn an interval upside down by moving the lower note up an octave. The two numbers always add up to **9**: a 2nd becomes a 7th, a 3rd a 6th, a 4th a 5th. Major becomes **minor** and the other way round; perfect stays **perfect**; augmented becomes **diminished**.",
                ]),
                qc("C up to F♯ is which interval?", &iv_between(&sn("C4"), &sn("F#4")), &["Diminished 5th", "Perfect 4th"], "Four letters (C D E F) means a 4th, but F♯ is a semitone bigger than a perfect 4th: augmented."),
                qc("C up to G♭ is which interval?", &iv_between(&sn("C4"), &sn("Gb4")), &["Augmented 4th", "Perfect 5th"], "Five letters (C D E F G) means a 5th, and G♭ is a semitone smaller than perfect: diminished."),
                qc("What is the inversion of a major 3rd?", "Minor 6th", &["Major 6th", "Minor 3rd"], "3 + 6 = 9, and major turns into minor."),
                qc("What is the inversion of a perfect 5th?", "Perfect 4th", &["Major 4th", "Diminished 4th"], "5 + 4 = 9, and perfect stays perfect."),
                chord_step("An augmented 2nd", "F up to G♯: the big gap in A harmonic minor. Play both together.", &[sn("F4"), aug2], 0),
                chord_step("A diminished 7th", "B up to A♭ (one semitone smaller than a minor 7th). Play both together.", &[sn("B3"), dim7], -4),
            ]),
            lesson("Compound and chromatic intervals", 8, vec![
                info("Beyond the octave", &[
                    "An interval larger than an octave is a **compound interval**: a 9th, 10th, 11th and so on. To name its simple form, subtract 7 from the number: a 9th is a compound 2nd, a 10th a compound 3rd, a 12th a compound 5th. The quality stays the same.",
                    "A **chromatic** interval uses notes outside the key. Intervals can be **harmonic** (played together) or **melodic** (one after the other).",
                ]),
                qc("A 10th is a compound version of which simple interval?", "3rd", &["2nd", "4th"], "10 - 7 = 3."),
                qc("C up to the D in the next octave is which interval?", &iv_between(&sn("C4"), &sn("D5")), &["Major 2nd", "Minor 9th"], "Nine letters, and the same number of semitones as a major 2nd plus an octave."),
                chord_step("A major 10th above C", "Play C and the E an octave and a third higher.", &[sn("C4"), t10], 0),
                chord_step("A minor 9th above E", "Play E and the F an octave higher.", &[sn("E4"), n9], 0),
                qc("What is the simple interval for a major 10th?", "Major 3rd", &["Major 2nd", "Perfect 5th"], "Subtract 7 and keep the quality: major 3rd."),
                qc("Two notes sounded together form which kind of interval?", "Harmonic", &["Melodic", "Chromatic"], "Harmonic = together, melodic = one after the other.")
                    .clip("C4+G4*3", 80.0).autoplay(),
            ]),
        ],
    )
}

// ------------------------------------------------------------------ unit 17

fn prog(root: &str, degs: &[usize]) -> Vec<Vec<SpelledNote>> {
    degs.iter().map(|&d| triad_on(root, "Major", d).0).collect()
}

fn prog_names(root: &str, degs: &[usize]) -> String {
    degs.iter()
        .map(|&d| {
            let (t, q) = triad_on(root, "Major", d);
            triad_name(&t, q)
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn u17() -> Unit {
    // 17.1
    let c_triads: Vec<(Vec<SpelledNote>, &str)> = (0..7).map(|d| triad_on("C4", "Major", d)).collect();
    let c_chords: Vec<Vec<SpelledNote>> = c_triads.iter().map(|t| t.0.clone()).collect();
    let (iii_c, iii_q) = triad_on("C4", "Major", 2);
    let (vi_g, vi_q) = triad_on("G4", "Major", 5);
    let ii_c = triad_on("C4", "Major", 1).0;
    let vi_c = triad_on("C4", "Major", 5).0;
    let vii_c = triad_on("C4", "Major", 6).0;
    // 17.2
    let am = vec![chord_of("A3", "Minor"), chord_of("D4", "Minor"), chord_of("E4", "Major"), chord_of("A3", "Minor")];
    let dmin = vec![chord_of("D4", "Minor"), chord_of("G4", "Minor"), chord_of("A4", "Major"), chord_of("D4", "Minor")];
    let am_v = chord_of("E4", "Major");
    // 17.3
    let g7 = chord_of("G3", "Dominant 7th");
    let dm = chord_of("D4", "Minor");
    let cmaj7 = chord_of("C4", "Major 7th");
    let c_e = invert(&chord_of("C4", "Major"), 1);
    let chart = voice(&[chord_of("C4", "Major"), chord_of("A3", "Minor"), chord_of("F3", "Major"), chord_of("G3", "Major")]);
    // 17.4
    let dm7 = chord_of("D4", "Minor 7th");
    let g7_4 = chord_of("G3", "Dominant 7th");
    let ii_v_i7 = voice(&[dm7.clone(), g7_4.clone(), cmaj7.clone()]);
    // 17.5
    let cdim7 = chord_of("C4", "Diminished 7th");
    let bhalf = chord_of("B3", "Half-diminished");
    let bm7 = chord_of("B3", "Minor 7th");
    let bdim7 = chord_of("B3", "Diminished 7th");
    // 17.6
    let csus4 = chord_of("C4", "Suspended 4th");
    let c_maj = chord_of("C4", "Major");
    let dsus2 = chord_of("D4", "Suspended 2nd");
    let c5 = vec![sn("C4"), sn("G4")];
    let mut cadd9 = chord_of("C4", "Major");
    cadd9.push(sn("C4").spell_above(14, 8));
    // 17.7
    let g7r = chord_of("G3", "Dominant 7th");
    let g7_first = invert(&g7r, 1);
    let g7_third = invert(&g7r, 3);
    let c_i = vec![sn("C4"), sn("E4"), sn("G4"), sn("C5")];
    let c_i_first = invert(&chord_of("C4", "Major"), 1);
    // 17.8
    let pop = voice(&prog("C4", &[0, 4, 5, 3]));
    let fifties = voice(&prog("C4", &[0, 5, 1, 4]));
    let ii_v_i_f = voice(&prog("F4", &[1, 4, 0]));
    // 17.9
    let melody = "E4q G4q E4q C4q | F4q A4q C5q A4q | G4q B4q D5q B4q | G4q E4q C4h";
    let lh = "C3+E3+G3w | F3+A3+C4w | G3+B3+D4w | C3+E3+G3w";
    let ii_v_i_c = voice(&[triad_on("C4", "Major", 1).0, triad_on("C4", "Major", 4).0, triad_on("C4", "Major", 0).0]);
    // 17.10
    let b7 = [chord_of("C4", "Dominant 7th"), chord_of("F4", "Dominant 7th"), chord_of("C4", "Dominant 7th"), chord_of("G4", "Dominant 7th")];
    let blues7 = voice(&b7);
    let blues_scale = scale_of("A4", "Blues");
    // 17.11
    let vl = voice(&[chord_of("C4", "Major"), chord_of("F4", "Major"), chord_of("G4", "Major"), chord_of("C4", "Major")]);
    unit(
        17,
        "CHORDS & PROGRESSIONS II",
        "Chord symbols, seventh chords, standard progressions and the 12-bar blues: the working pianist's vocabulary.",
        vec![
            lesson("Triads on every note of the scale", 10, vec![
                info("Seven chords from one scale", &[
                    "Stack thirds on **every** note of the major scale (using only notes of the scale) and you get seven triads. Their qualities always follow the same pattern: **major, minor, minor, major, major, minor, diminished**.",
                    "Roman numerals name them: capitals for major (I, IV, V), lower case for minor (ii, iii, vi) and a small circle for diminished (vii°). The numerals work in any key. The chord on the 2nd degree is the **supertonic** chord.",
                    &format!("In C major: {}.", c_triads.iter().map(|t| triad_name(&t.0, t.1)).collect::<Vec<_>>().join(", ")),
                ]).score(tre(&cdsl(&c_chords, "q"))),
                qc("What quality is the iii chord in C major?", iii_q, &["major", "diminished"], &format!("The chord on E is {}.", triad_words(&iii_c, iii_q))),
                qc("What is chord vi in G major?", &triad_words(&vi_g, vi_q), &["E major", "C major"], "The 6th note of G major is E, and the chord on it is minor."),
                chord_step("The ii chord in C", "Play D, F and A together.", &ii_c, 0),
                chord_step("The vi chord in C", "Play A, C and E together.", &vi_c, 0),
                chord_step("The vii° chord in C", "Play B, D and F together: two minor thirds stacked.", &vii_c, 0),
                qc("Which triad on the C major scale is diminished?", "vii° (B D F)", &["ii (D F A)", "IV (F A C)"], "Only the chord on the 7th degree has two minor thirds."),
                qc("Capital roman numerals such as IV and V mean...", "Major chords", &["Minor chords", "Diminished chords"], "Capitals = major; lower case = minor."),
            ]),
            lesson("Chords in minor keys", 9, vec![
                info("Chords from the minor scale", &[
                    "Natural minor gives these triads: **i, ii°, III, iv, v, VI, VII**. But there is a catch: the natural v chord is minor, which lacks a pull back to the tonic. So we use the **harmonic minor**'s raised 7th, making the **V chord major**.",
                    "The primary chords in a minor key are **i, iv and V**. In A minor: A minor, D minor and E major (E G♯ B).",
                ]).score(tre(&cdsl(&am[..3], "q"))),
                qc("What are the primary chords in A minor?", "A minor, D minor, E major", &["A major, D major, E major", "A minor, D minor, E minor"], "i, iv and V (with the raised G♯, making V major)."),
                qc("Which notes make up the V chord in A minor?", &names(&am_v), &["E G B", "E G♯ B♭"], "E major, using the raised 7th (G♯)."),
                play_score("i, iv, V, i in A minor", "Play A minor, D minor, E major, A minor.", tre(&cdsl(&am, "w"))),
                play_score("i, iv, V, i in D minor", "Gm and Dm use the B♭; the A major chord needs C♯.", tre(&cdsl(&dmin, "w")).key(-1)),
                qc("Why does the V chord in a minor key use the raised 7th?", "So the chord has a leading note that leads up to the tonic", &["To make it quieter", "So it sounds like a minor chord"], "The raised 7th (a half step below the tonic) gives a strong pull home."),
                qc("In a minor key, which chord is diminished?", "ii°", &["i", "iv"], "The chord on the 2nd degree is diminished in natural minor."),
            ]),
            lesson("Chord symbols and lead sheets", 10, vec![
                info("Reading the letters", &[
                    "A **lead sheet** shows the melody with **chord symbols** above it. The pianist chooses the voicing. The letter is the **root**. A plain letter is **major**; **m** is minor; **7** is a dominant 7th; **maj7** a major 7th; **dim** diminished; **aug** or **+** augmented; **sus** suspended.",
                    "A **slash chord** such as **F/A** means the chord F with A in the bass.",
                ]),
                qc("What does the symbol Am mean?", "A minor", &["A major", "A augmented"], "m means minor."),
                qc("In the chord F/A, which note is in the bass?", "A", &["F", "C"], "After the slash comes the bass note."),
                chord_step("G7", "Play G, B, D and F together.", &g7, 0),
                chord_step("Dm", "Play D, F and A together.", &dm, 0),
                chord_step("Cmaj7", "Play C, E, G and B together.", &cmaj7, 0),
                chord_step("C/E", "C major with E in the bass: play E, G and C.", &c_e, 0),
                play_score("A four-chord chart", "C, Am, F, G: play one chord per half-note.", tre(&cdsl(&chart, "h"))),
                qc("Which symbol means a diminished chord?", "dim", &["maj", "sus"], "dim (or a small circle) = diminished."),
            ]),
            lesson("Seventh chords I: major 7, minor 7, dominant 7", 9, vec![
                info("Adding a seventh", &[
                    "Add the note a third above the top of a triad and you have a **seventh chord**. A major triad plus a major 7th is **maj7** (dreamy). A major triad plus a **minor** 7th is a **dominant 7th** (restless, wants to move). A minor triad plus a minor 7th is **m7** (smooth, jazzy).",
                    "In C major, the sevenths on I, IV, V and ii are Cmaj7, Fmaj7, G7 and Dm7.",
                ]).score(tre(&cdsl(&[cmaj7.clone(), dm7.clone(), g7_4.clone()], "q"))).clip(&clip_chords(&[cmaj7.clone(), dm7.clone(), g7_4.clone()], 2.0), 80.0),
                qc("Which chord is G B D F?", "G7 (dominant 7th)", &["Gmaj7", "Gm7"], "A major triad with a minor 7th above is a dominant 7th."),
                qc("What are the notes of Dm7?", &names(&dm7), &["D F♯ A C♯", "D F A C♯"], "A D minor triad plus the minor 7th, C."),
                chord_step("Cmaj7", "Play C, E, G and B together.", &cmaj7, 0),
                chord_step("Dm7", "Play D, F, A and C together.", &dm7, 0),
                qc("Listen. What kind of seventh chord is this?", "Major 7th (dreamy)", &["Minor 7th (smooth)", "Dominant 7th (restless)"], "A major triad with a major 7th: the soft, floating maj7 sound.")
                    .clip(&clip_chords(&[cmaj7.clone()], 4.0), 80.0).autoplay(),
                qc("Listen. What kind of seventh chord is this?", "Dominant 7th (restless)", &["Major 7th (dreamy)", "Minor 7th (smooth)"], "Major triad plus minor 7th: tense, wanting to resolve.")
                    .clip(&clip_chords(&[g7_4.clone()], 4.0), 80.0).autoplay(),
                qc("Listen. What kind of seventh chord is this?", "Minor 7th (smooth)", &["Major 7th (dreamy)", "Dominant 7th (restless)"], "A minor triad with a minor 7th: mellow and jazzy.")
                    .clip(&clip_chords(&[dm7.clone()], 4.0), 80.0).autoplay(),
                play_score("ii-V-I with sevenths", "Dm7, G7, Cmaj7: the classic jazz progression, smoothly connected.", tre(&cdsl(&ii_v_i7, "h"))),
            ]),
            lesson("Seventh chords II: diminished and half-diminished", 8, vec![
                info("Two tense sevenths", &[
                    "A **diminished 7th** chord (dim7) stacks **minor thirds** only. Each note is **three semitones** from the next. Because it is perfectly symmetrical, any of its four notes can be the root, so one dim7 chord has several names. It makes a tense passing chord.",
                    "A **half-diminished** chord (m7♭5, written ø7) is a diminished triad with a **minor 7th**. It lives on the 7th degree of a major scale: B D F A in C major.",
                ]).score(tre(&cdsl(&[cdim7.clone(), bhalf.clone()], "w"))).tip("Hear every seventh chord in the Toolkit's Explorer."),
                qc("How many semitones are between neighbouring notes in a dim7 chord?", "3", &["4", "2"], "Stacked minor thirds: three semitones each."),
                chord_step("C dim7", "C, E♭, G♭ and the note that sounds like A (spelled B double-flat). Play all four together.", &cdim7, 0),
                chord_step("B half-diminished", "B, D, F and A together.", &bhalf, 0),
                qc("Which of these is the half-diminished chord on B?", &names(&bhalf), &[names(&bm7), names(&bdim7)], "Diminished triad B D F plus the minor 7th A."),
                qc("Can the dim7 chords on C and on E♭ be the same sounding chord?", "Yes: they contain the same four pitches", &["No: they differ by one note", "No: E♭ dim7 has five notes"], "A dim7 repeats every three semitones, so the chord on C has the same pitches as the one on E♭ (and G♭ and A)."),
            ]),
            lesson("Suspended, power and added-note chords", 8, vec![
                info("Chords with a twist", &[
                    "A **suspended** chord replaces the 3rd. **sus2** uses the 2nd, **sus4** the 4th. Both sound open and unsettled and usually **resolve** to the major triad. A **power chord** is just the **root and 5th**: no 3rd at all, so it is neither major nor minor. An **add9** colours a triad with the note a 9th above the root.",
                    &format!("Csus4: {}. Csus2 is C D G. C5 (power chord): C G. Cadd9: {}.", names(&csus4), names(&cadd9)),
                ]).score(tre(&cdsl(&[csus4.clone(), c_maj.clone()], "h"))),
                qc("What are the notes of Csus4?", &names(&csus4), &["C E G", "C D G"], "Sus4 swaps the 3rd for the 4th."),
                qc("Which chord has no third?", "A power chord (C5)", &["A minor chord", "A dominant 7th"], "Root and fifth only: neither major nor minor."),
                play_score("Csus4 resolving", "Play Csus4, then the plain C major it wants to become.", tre(&cdsl(&[csus4.clone(), c_maj.clone()], "h"))),
                chord_step("Dsus2", "Play D, E and A together.", &dsus2, 0),
                chord_step("C power chord", "Just C and G.", &c5, 0),
                chord_step("Cadd9", "C, E, G plus the D above them.", &cadd9, 0),
                qc("Listen. The tense first chord moves to which chord?", "C major", &["C minor", "C sus2"], "Sus4 resolves down to the major 3rd.")
                    .clip("C4+F4+G4*2 C4+E4+G4*2", 70.0).autoplay(),
            ]),
            lesson("V7 inversions and figured bass", 9, vec![
                info("Four positions, four numbers", &[
                    "A seventh chord has four notes, so it has **four positions**: root position (written **7**), first inversion (**6/5**), second inversion (**4/3**) and third inversion (**4/2**). **Figured bass** puts these numbers under the bass note: each number is an interval above that bass note.",
                    &format!("G7 in C major: root {}. First inversion {}, with the B at the bottom. Second inversion {}. Third inversion {}, with the F at the bottom.", names(&g7r), names(&g7_first), names(&invert(&g7r, 2)), names(&g7_third)),
                    "Pick the inversion that moves the least to the next chord. The chord on the leading note, B, is a handy bass note: it sits right beneath C.",
                ]).score(tre(&cdsl(&[g7r.clone(), g7_first.clone(), invert(&g7r, 2), g7_third.clone()], "q"))),
                qc("G B D F with the B at the bottom is which position?", "First inversion (6/5)", &["Root position (7)", "Third inversion (4/2)"], "The 3rd of the chord is in the bass: first inversion."),
                qc("Under a bass note you see the figures 6 and 4. What do they mean?", "A sixth and a fourth above the bass: a triad in second inversion", &["A sixth and a fourth below the bass", "Play six and four notes"], "Figures count intervals above the bass note."),
                play_score("V7 (first inversion) to I", "Play B D F G, then C E G C.", tre(&cdsl(&[g7_first.clone(), c_i.clone()], "h"))),
                play_score("V7 (third inversion) to I", "Play F G B D, then E G C. The F steps down to E, and B steps up to C.", tre(&cdsl(&[g7_third.clone(), c_i_first.clone()], "h"))),
                qc("In G7 resolving to C, where does the F usually go?", "Down a step to E", &["Up a step to G", "It stays on F"], "The 7th of a dominant chord falls by step."),
            ]),
            lesson("Common chord progressions", 10, vec![
                info("Recipes you will hear everywhere", &[
                    &format!("The basics: **I-IV-V-I** (C F G C). The **pop loop** **I-V-vi-IV**: {}. The **fifties** **I-vi-IV-V**: {}. The jazz **ii-V-I**. The **circle progression** vi-ii-V-I, each chord a fifth below the last.", prog_names("C4", &[0, 4, 5, 3]), prog_names("C4", &[0, 5, 3, 4])),
                    "Nashville numbers write a progression with plain digits (1 5 6 4). Because roman numerals and numbers don't name a key, you can play any progression in any key.",
                ]).score(tre(&cdsl(&pop, "q"))),
                qc("Which progression is I vi IV V in C?", &prog_names("C4", &[0, 5, 3, 4]), &[prog_names("C4", &[0, 4, 5, 3]), prog_names("C4", &[0, 3, 4, 0])], "I = C, vi = Am, IV = F, V = G."),
                qc("What is ii-V-I in G major?", &prog_names("G4", &[1, 4, 0]), &[prog_names("A4", &[1, 4, 0]), "Am C G".to_string()], "ii = Am, V = D, I = G."),
                qc("Spell I V vi IV in D major.", &prog_names("D4", &[0, 4, 5, 3]), &[prog_names("D4", &[0, 3, 5, 4]), "D A Em G".to_string()], "D, A, B minor, G."),
                play_score("The pop loop in C", "C, G, Am, F: one chord per bar.", tre(&cdsl(&pop, "w"))),
                play_score("I-vi-ii-V in C", "C, Am, Dm, G: an old favourite for turnarounds.", tre(&cdsl(&fifties, "w"))),
                play_score("ii-V-I in F", "Gm, C, F: the jazz cadence in a new key.", tre(&cdsl(&ii_v_i_f, "w")).key(-1)),
                qc("Listen. Which loop is this?", "The pop loop (I V vi IV)", &["The fifties (I vi IV V)"], "The second chord is G, a fifth above C: I-V first.")
                    .clip(&clip_chords(&pop, 2.0), 80.0).autoplay(),
            ]),
            lesson("Choosing chords for a melody", 10, vec![
                info("Match the strong notes", &[
                    "To harmonise a melody, look at the notes that land on **strong beats** or last the longest. Choose a chord that **contains** them. Use **I, IV and V** to end phrases. The **supertonic** (ii in a major key) works well just before V, giving the strong **ii-V-I** route home.",
                    "Cadence test: V-I is perfect, IV-I is plagal, ending on V is imperfect. Try the options and keep the one that sounds right.",
                ]).score(Score::new(Clef::Treble, melody).staff(Clef::Bass, lh)),
                qc("Melody notes D, G and B land on strong beats. Which chord fits?", "G major (G B D)", &["C major (C E G)", "F major (F A C)"], "All three notes belong to the G major triad."),
                qc("Melody notes E, G and C land on strong beats. Which chord fits?", "C major (C E G)", &["G major (G B D)", "F major (F A C)"], "E, G and C are exactly the notes of C major.")
                    .keys("E4 G4 C5"),
                qc("What kind of cadence is IV then I?", "Plagal", &["Perfect", "Imperfect"], "IV-I is the 'amen' cadence."),
                play_score("Melody with chords", "Four bars: C, F, G, C. Play the melody and the left-hand chords together.", Score::new(Clef::Treble, melody).staff(Clef::Bass, lh)),
                play_score("II-V-I in C", "Dm, G, C: the supertonic leads to the dominant.", tre(&cdsl(&ii_v_i_c, "w"))),
                qc("In a ii-V-I, which chord comes before V?", "The supertonic (ii)", &["The tonic (I)", "The subdominant (IV)"], "ii is the supertonic: it leads into V."),
            ]),
            lesson("The 12-bar blues", 10, vec![
                info("Twelve bars, three chords", &[
                    "The blues is built on **12 bars** and three dominant-7th chords. In C: **C7** for four bars, **F7** for two, **C7** for two, **G7** for one bar, **F7** for one, then **C7** for the last bar with a **turnaround** (often G7) at the end to start again.",
                    "A bluesy left hand uses a **shuffle** feel (long-short pairs). The right hand improvises with the **blues scale**.",
                    "Chart: | C7 | C7 | C7 | C7 | F7 | F7 | C7 | C7 | G7 | F7 | C7 | G7 |",
                ]),
                qc("Which chord is played in bar 5 of a 12-bar blues in C?", "F7 (the IV chord)", &["C7 (the I chord)", "G7 (the V chord)"], "Bars 5 and 6 move to the IV chord."),
                qc("Which chord is played in bar 9?", "G7 (the V chord)", &["C7 (the I chord)", "F7 (the IV chord)"], "The V chord arrives in bar 9."),
                play_score("C7, F7, C7, G7", "The four chords of the blues. Play them as connected as you can.", tre(&cdsl(&blues7, "w"))),
                rhythm("Shuffle feel", "Tap long-short pairs: the feel behind the blues.", "qt et qt et qt et qt et | qt et qt et q q", (4, 4), 84.0),
                play_score("A walking bass", "Left hand: C E G A, then back down.", bas("C3q E3q G3q A3q G3q E3q C3h")),
                any_key("Blues scale improvisation", "Play any 12 notes from the A blues scale (A C D E♭ E G) over an imaginary shuffle. There are no wrong notes here.", 12).keys(&tg(&blues_scale)),
            ]),
            lesson("Voice leading, passing and neighbour tones", 9, vec![
                info("Move as little as possible", &[
                    "**Voice leading** is how each note of a chord moves to the next one. The smooth way: keep **common tones** and move other notes by the smallest step. That makes chord changes sound natural.",
                    "In two-voice writing, avoid **parallel fifths and octaves**: two voices moving the same distance and keeping a perfect interval between them lose their independence.",
                    "Melodies move between chord tones with **passing tones** (stepping between two chord tones) and **neighbour tones** (stepping away and back to the same note).",
                ]).score(tre(&cdsl(&vl, "q"))),
                qc("Over a C chord, the melody plays C D E. What is the D?", "A passing tone", &["A neighbour tone", "A chord tone"], "D steps between the chord tones C and E.").score(tre("C4q D4q E4q")),
                qc("Over a C chord, the melody plays C D C. What is the D?", "A neighbour tone", &["A passing tone", "A chord tone"], "It steps away from C and back again.").score(tre("C4q D4q C4q")),
                play_score("C, F, G, C in close position", "Notice how few notes move: they glide to the nearest chord note.", tre(&cdsl(&vl, "h"))),
                play_score("A passing-tone run", "C to E by step: the D passes between the chord notes.", tre("C4q D4q E4q F4q G4h")),
                qc("Which pair of voices makes parallel fifths?", "C and G moving to D and A", &["C and E moving to D and F", "C and G holding still"], "Both voices move up a step, and the perfect 5th between them stays the same."),
            ]),
        ],
    )
}
