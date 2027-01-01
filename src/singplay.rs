//! SING & PLAY: the short road from nothing to playing chords under your own voice. The ten
//! stages, what has been done, and what to do next. Pure data and logic; the screens are in
//! `singplay_ui.rs`, and songs are played by the sing-along player in `sing.rs`.
//!
//! No lyrics here or anywhere else in the app: learners sing words of their own.

use crate::changes::{InTime, Voicing};
use crate::sing::Pattern;
use crate::singsongs::{parse_chord, SingSong, SONGS};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// A finish test passes with this share of changes clean (on time, no wrong note).
pub const PASS_PCT: u32 = 80;
/// For the pulsing right hand: this share of beats must have the chord struck.
pub const PULSE_PCT: u32 = 60;

/// A loop of chords played against a click.
#[derive(Clone, Copy, Debug)]
pub struct DrillDef {
    pub chords: &'static [&'static str],
    pub beats: u32,
    pub changes: usize,
    pub bpm: u32,
    /// Left hand plays the bass note as well.
    pub bass: bool,
    /// Right hand strikes the chord on every beat.
    pub pulse: bool,
}

/// A song in the sing-along player.
#[derive(Clone, Copy, Debug)]
pub struct SongDef {
    pub song: &'static str,
    pub section: Option<&'static str>,
    /// Percent of the song's speed: where it starts, and the least a finish test accepts.
    pub tempo: u32,
    pub bass: bool,
    pub pattern: Pattern,
}

#[derive(Clone, Copy, Debug)]
pub enum Kind {
    /// Press any C.
    Find,
    /// Chord cards: play each once.
    Cards(&'static [&'static str]),
    /// The left hand's bass notes: play each once.
    Bass(&'static [&'static str]),
    /// Hold a chord for four beats.
    Hold(&'static str),
    Drill(DrillDef),
    Song(SongDef),
    /// Find the lowest and highest comfortable note.
    Range,
    /// Move a song to suit the voice.
    Fit(&'static str),
    /// A few words, then GOT IT.
    Read,
    /// A pedal exercise from TECHNIQUE.
    Pedal(&'static str),
}

#[derive(Clone, Copy, Debug)]
pub struct Step {
    pub title: &'static str,
    pub how: &'static str,
    /// What the voice does here.
    pub voice: &'static str,
    pub minutes: u32,
    pub kind: Kind,
}

#[derive(Clone, Copy, Debug)]
pub struct Stage {
    pub title: &'static str,
    /// Completes "After this you can ...".
    pub goal: &'static str,
    /// Chords this stage adds.
    pub teaches: &'static [&'static str],
    /// The last step is the finish test.
    pub steps: &'static [Step],
}

const fn step(title: &'static str, minutes: u32, kind: Kind, how: &'static str, voice: &'static str) -> Step {
    Step { title, how, voice, minutes, kind }
}

const fn drill(chords: &'static [&'static str], changes: usize, bpm: u32, bass: bool, pulse: bool) -> Kind {
    Kind::Drill(DrillDef { chords, beats: 4, changes, bpm, bass, pulse })
}

const fn song(song: &'static str, section: Option<&'static str>, tempo: u32, pattern: Pattern) -> Kind {
    Kind::Song(SongDef { song, section, tempo, bass: true, pattern })
}

const LOOP: &[&str] = &["C", "Am", "F", "G"];

pub const STAGES: [Stage; 10] = [
    Stage {
        title: "One chord and your voice",
        goal: "find C by sight, hold a C chord and hum with it.",
        teaches: &["C"],
        steps: &[
            step("Find C", 2, Kind::Find, "Look at the black keys: they come in twos and threes. **C** is the white key just left of any group of two. Play one.", "Say \"C\" out loud as you press it."),
            step("Your first chord", 3, Kind::Cards(&["C"]), "A **chord** is a few notes played together. Put your right thumb on C, middle finger on E and little finger on G, and press all three.", "Hum along with the lowest note."),
            step("Hold it and hum", 3, Kind::Hold("C"), "Hold all three keys down for four slow beats. Do it twice.", "While the keys are down, hum the C. That note is the chord's **root**: the one it is named after."),
        ],
    },
    Stage {
        title: "Two chords",
        goal: "move between C and A minor in time, humming.",
        teaches: &["Am"],
        steps: &[
            step("Meet A minor", 3, Kind::Cards(&["C", "Am"]), "**Am** means A minor. From C, keep your thumb and middle finger where they are and move only your little finger up one white key, from G to A.", "Hum a long note on each. Notice that the two sound different."),
            step("Change with a click", 5, drill(&["C", "Am"], 8, 60, false, false), "Four clicks count you in. Then change chord every four beats, on the first beat.", "Count \"1 2 3 4\" aloud while you play."),
            step("Change and hum", 5, drill(&["C", "Am"], 8, 60, false, false), "The same again. Let your hand do what it learnt.", "Hum C over the C chord and A over the Am chord: the root each time."),
            step("Finish: C and Am", 4, drill(&["C", "Am"], 8, 60, false, false), "Eight changes. Eight in ten on time and clean passes.", "Hum if you can. Only the chords are judged."),
        ],
    },
    Stage {
        title: "Four chords, hundreds of songs",
        goal: "loop C, Am, F and G, the shapes under a great many songs.",
        teaches: &["F", "G"],
        steps: &[
            step("Meet F and G", 5, Kind::Cards(LOOP), "Your hand hardly moves. These are **nearby shapes**: the same notes of the chord, stacked in a different order so that they sit close to C. Any order counts, so use what is comfortable.", "Say each chord's name as you play it."),
            step("C with F, C with G", 5, drill(&["C", "F", "C", "G"], 8, 60, false, false), "Go out from C and come home again.", "Hum C all the way through. It is home."),
            step("The whole loop", 6, drill(LOOP, 12, 60, false, false), "C, Am, F, G and round again. Move only the fingers that have to.", "Hum the root of each chord: C, A, F, G."),
            step("Finish: the loop", 5, drill(LOOP, 16, 60, false, false), "Four times round. Eight changes in ten on time and clean passes.", "Hum or stay quiet. Only the chords are judged."),
        ],
    },
    Stage {
        title: "Two hands, the singer's way",
        goal: "play a bass note on the left and pulsing chords on the right.",
        teaches: &[],
        steps: &[
            step("The left hand's job", 3, Kind::Bass(LOOP), "Your left hand plays just one low note: the chord's name. For C it plays a C, for Am an A. Use your little finger, well below your right hand. (On the computer keys, press Z first to go lower.)", "Sing each note's name: \"C\", \"A\", \"F\", \"G\"."),
            step("Both hands, held", 6, drill(LOOP, 8, 60, true, false), "Press the bass note and the chord together and hold them for all four beats.", "Hum the same note your left hand plays."),
            step("Right hand pulses", 6, drill(LOOP, 8, 60, true, true), "Hold the bass note down. The right hand plays the chord again on every beat, lightly.", "Count aloud on every pulse."),
            step("Finish: two hands", 6, drill(LOOP, 12, 60, true, true), "Bass held, chord on every beat. Eight changes in ten clean, and the chord heard on most beats.", "Hum if you can."),
        ],
    },
    Stage {
        title: "Your voice on top",
        goal: "keep your hands going while your voice does something else.",
        teaches: &[],
        steps: &[
            step("Pass 1: count aloud", 4, drill(LOOP, 8, 60, true, false), "The same loop. From now on the hands are the easy part. If it falls apart, **make the hands simpler**, never the voice. After a mistake keep going and catch the next chord.", "Count \"1 2 3 4\" out loud."),
            step("Pass 2: hum one note", 4, drill(LOOP, 8, 60, true, false), "Keep one steady note going over all four chords. Over some it leans a little. That is fine.", "Hum a C, and breathe when you need to."),
            step("Pass 3: speak in rhythm", 4, drill(LOOP, 8, 60, true, false), "Pick a few lines you know by heart, from any song. Do not sing them yet.", "Speak your own words in time with the click."),
            step("Pass 4: sing", 4, drill(LOOP, 8, 60, true, false), "Now let the words have a tune. Any tune. Your own is best.", "Sing. Quietly is fine."),
            step("Finish: voice on top", 5, drill(LOOP, 16, 60, true, false), "Four times round while your voice is busy. Start by counting, end by singing. Eight changes in ten clean passes.", "Count, hum, speak, sing: one time round each. Your voice is never judged."),
        ],
    },
    Stage {
        title: "Your first song",
        goal: "accompany yourself through a whole song.",
        teaches: &[],
        steps: &[
            step("Listen and hum", 4, song("tumitna", None, 100, Pattern::Block), "This song uses only your four chords. Press **LISTEN** and watch the chords change. No playing yet.", "Hum along, any tune that feels right."),
            step("The intro", 5, song("tumitna", Some("INTRO"), 60, Pattern::Block), "Chords only, slowly, round and round until it feels easy. Press **STOP** when you are done.", "Hum over it."),
            step("The verse", 6, song("tumitna", Some("VERSE"), 60, Pattern::Block), "One bar has four quick chords, a beat each. Learn that bar slowly: it is the hardest in the song.", "Hum, then add your words."),
            step("The chorus", 5, song("tumitna", Some("CHORUS"), 60, Pattern::Block), "The same chords you have just played, in a shorter run.", "Sing it. If you lose the thread, hum."),
            step("Sing it through", 8, song("tumitna", None, 75, Pattern::Block), "The whole song. Start at three quarters of the speed, then try it at 100%. Do not stop for mistakes.", "Sing all of it."),
            step("Finish: your first song", 5, song("tumitna", None, 70, Pattern::Block), "Once through at 70% speed or faster. Eight chords in ten on time and clean passes.", "Sing if you can. Only the chords are judged."),
        ],
    },
    Stage {
        title: "Your key",
        goal: "move any song to where your voice is comfortable.",
        teaches: &[],
        steps: &[
            step("Why move a song?", 2, Kind::Read, "If a song feels too high or too low, you do not have to strain. Move the whole thing up or down: it is the same song, starting on a different note. That is called **transposing**. Tonic does it for you and remembers your choice.", "Think of a line you find hard to reach."),
            step("Find your range", 5, Kind::Range, "Find the lowest and the highest note you can sing **comfortably**. Not the most you can force: the ones you could sing all day.", "Sing or hum on \"ah\"."),
            step("Move a song to suit you", 5, Kind::Fit("tumitna"), "Sing a little of the song, then say whether it was too high or too low. When it feels right, press **KEEP THIS KEY**.", "Sing the highest line you know of it."),
            step("Finish: the verse in your key", 6, song("tumitna", Some("VERSE"), 60, Pattern::Block), "The verse in the key you kept. New keys can bring black keys: the keyboard lights show you where. Eight chords in ten clean, at 60% or faster.", "Sing it and see whether it sits better."),
        ],
    },
    Stage {
        title: "The G family",
        goal: "play songs built around G, with D and E minor.",
        teaches: &["D", "Em"],
        steps: &[
            step("Meet D and E minor", 4, Kind::Cards(&["G", "Em", "D", "Am"]), "**D** has one black key, F sharp. **Em** is all white. You already know G and Am.", "Hum each root."),
            step("New changes", 6, drill(&["G", "Em", "G", "D"], 12, 60, true, false), "G is home now. Go out to Em and D and come back.", "Hum G all the way through, then each root."),
            step("Resham, section by section", 7, song("resham", Some("VERSE"), 60, Pattern::Block), "Just G, Am and D. Loop the verse. The other sections are on the buttons below.", "Hum, then sing."),
            step("Resham, all of it", 5, song("resham", None, 70, Pattern::Block), "Intro, verse, outro. Keep going whatever happens.", "Sing it through."),
            step("Rail Garee", 8, song("railgaree", Some("CHORUS"), 60, Pattern::Block), "G, D, C and Em, mostly one chord to a bar. Try the chorus first, then the other sections.", "Sing it, or hum while you learn the shapes."),
            step("Finish: Rail Garee", 6, song("railgaree", None, 70, Pattern::Block), "The whole song at 70% or faster. Eight chords in ten clean passes.", "Sing if you can."),
        ],
    },
    Stage {
        title: "Make it groove",
        goal: "choose a rhythm that suits the song: pulse, bass then chord, or broken chords.",
        teaches: &[],
        steps: &[
            step("Pulse", 5, song("tumitna", Some("CHORUS"), 70, Pattern::Pulse), "The chord on every beat. It pushes a song along: good for anything with a steady walk.", "Sing, and let the beat carry you."),
            step("Bass, then chord", 5, song("resham", Some("VERSE"), 70, Pattern::BassThenChord), "Left hand on beat one, right hand after it. Bouncy: good for folk songs.", "Sing with a bit of a smile."),
            step("Broken chords", 5, song("tumitna", Some("VERSE"), 60, Pattern::Arpeggio), "Play the chord one note at a time. Gentle: good for slow, tender songs.", "Sing softly."),
            step("In three", 6, song("abhinajao", Some("VERSE"), 60, Pattern::BassThenChord), "This one counts **1 2 3**: bass on one, chord on two and three.", "Count in threes, then sing."),
            step("In six", 6, song("lagjagale", Some("VERSE"), 60, Pattern::Arpeggio), "This one sways: **1** 2 3 **4** 5 6, two big beats to a bar. Broken chords suit it.", "Sway, and hum the two big beats."),
            step("Finish: choose your groove", 7, song("abhinajao", Some("VERSE B"), 70, Pattern::BassThenChord), "Use whichever rhythm fits: pulse for drive, bass then chord for bounce, broken for tenderness. When unsure, hold the chord. Eight chords in ten clean passes, at 70% or faster.", "Sing over it."),
        ],
    },
    Stage {
        title: "Sound like a performance",
        goal: "start, carry and finish a song so that people want to listen.",
        teaches: &["Dm"],
        steps: &[
            step("D minor and new changes", 5, drill(&["Am", "Dm", "Am", "Em", "D", "C"], 12, 54, true, false), "**Dm** is your last new chord: D, F, A, all white. Then come the changes the goal song asks for, including Em and D.", "Hum each root."),
            step("Pedal", 5, Kind::Pedal("pedal:legato2"), "The pedal lets one chord flow into the next. Change it with **every new chord**: play, then lift and press again.", "Let your voice flow the same way."),
            step("Intro, ending, balance", 4, song("terarasta", Some("INTRO"), 70, Pattern::Block), "**Intro:** play one line of the song's chords before you sing. **Ending:** slow the last bar, play the home chord once and let it ring. Throughout, play softer than you sing.", "Hum the intro, then come in."),
            step("Section by section", 10, song("terarasta", Some("CHORUS"), 60, Pattern::Block), "Your goal song. Take one section at a time with the buttons below.", "Sing each section before you move on."),
            step("Finish: Tera Rasta", 8, song("terarasta", None, 70, Pattern::Block), "The whole song without stopping, at 70% or faster. Eight chords in ten clean passes.", "Sing it for someone, or as if you were."),
        ],
    },
];

// ------------------------------------------------------------------ progress

#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct SingPlayProgress {
    /// Step ids ("3.2") done.
    pub done: BTreeSet<String>,
    /// Stages (1-10) whose finish test was passed.
    pub passed: BTreeSet<u8>,
    /// Semitones each song is moved by.
    pub keys: BTreeMap<String, i8>,
    /// Comfortable singing range, MIDI numbers.
    pub low: Option<u8>,
    pub high: Option<u8>,
    /// Use the next step here as Today's plan.
    pub daily_plan: bool,
    /// Steps where the learner said "I lost it", and how many times running.
    pub lost: BTreeMap<String, u8>,
}

impl SingPlayProgress {
    pub fn shift(&self, song: &str) -> i8 {
        self.keys.get(song).copied().unwrap_or(0).clamp(-crate::transpose::RANGE, crate::transpose::RANGE)
    }

    pub fn set_shift(&mut self, song: &str, shift: i8) {
        if shift == 0 {
            self.keys.remove(song);
        } else {
            self.keys.insert(song.to_string(), shift);
        }
    }

    pub fn stage_done(&self, stage: usize) -> bool {
        self.passed.contains(&(stage as u8 + 1))
    }

    pub fn step_done(&self, at: At) -> bool {
        self.stage_done(at.0) || self.done.contains(&step_id(at))
    }

    /// Tick off a step. Passing the last step of a stage passes the stage.
    pub fn finish_step(&mut self, at: At) {
        self.done.insert(step_id(at));
        self.lost.remove(&step_id(at));
        if at.1 + 1 == STAGES[at.0].steps.len() {
            self.passed.insert(at.0 as u8 + 1);
            for i in 0..STAGES[at.0].steps.len() {
                self.done.insert(step_id((at.0, i)));
            }
        }
    }

    /// The next thing to do: in the first unfinished stage, the first step not ticked, and the
    /// finish test once the rest are done. Nothing is locked; this is only the highlight.
    pub fn next(&self) -> Option<At> {
        let s = (0..STAGES.len()).find(|&s| !self.stage_done(s))?;
        let n = STAGES[s].steps.len();
        let i = (0..n).find(|&i| !self.done.contains(&step_id((s, i)))).unwrap_or(n - 1);
        Some((s, i))
    }

    /// How much slower to start a step after "I lost it", in percent.
    pub fn ease(&self, at: At) -> u32 {
        10 * self.lost.get(&step_id(at)).copied().unwrap_or(0).min(2) as u32
    }

    /// Chords the passed stages have taught.
    pub fn learned(&self) -> Vec<&'static str> {
        STAGES.iter().enumerate().filter(|(i, _)| self.stage_done(*i)).flat_map(|(_, s)| s.teaches.iter().copied()).collect()
    }
}

/// (stage, step), both from 0.
pub type At = (usize, usize);

pub fn step_id(at: At) -> String {
    format!("{}.{}", at.0 + 1, at.1 + 1)
}

pub fn get(at: At) -> &'static Step {
    &STAGES[at.0].steps[at.1]
}

pub fn is_finish(at: At) -> bool {
    at.1 + 1 == STAGES[at.0].steps.len()
}

pub fn stage_minutes(stage: usize) -> u32 {
    STAGES[stage].steps.iter().map(|s| s.minutes).sum()
}

/// "Stage 3 · The whole loop".
pub fn step_name(at: At) -> String {
    format!("Stage {} · {}", at.0 + 1, get(at).title)
}

// ------------------------------------------------------------------ what can I play

/// Same chord however it is spelled.
fn identity(sym: &str) -> Option<(u8, Vec<u8>)> {
    let c = parse_chord(&sym.replace('♭', "b").replace('♯', "#"))?;
    Some((c.root, c.pcs))
}

/// The chords of `song`, moved by `shift`, that are not in `learned`: names in order of use.
pub fn missing(song: &SingSong, shift: i8, learned: &[&str]) -> Vec<String> {
    let known: Vec<_> = learned.iter().filter_map(|c| identity(c)).collect();
    let mut out: Vec<String> = Vec::new();
    for s in song.slots_in(shift) {
        if !known.contains(&(s.chord.root, s.chord.pcs.clone())) && !out.contains(&s.chord.name) {
            out.push(s.chord.name);
        }
    }
    out
}

pub fn chord_count(song: &SingSong, shift: i8) -> usize {
    missing(song, shift, &[]).len()
}

/// Every sing-along song, fewest missing chords first.
pub fn playable(p: &SingPlayProgress) -> Vec<(&'static SingSong, Vec<String>)> {
    let learned = p.learned();
    let mut v: Vec<_> = SONGS.iter().map(|s| (s, missing(s, p.shift(s.id), &learned))).collect();
    v.sort_by_key(|(s, m)| (m.len(), chord_count(s, p.shift(s.id))));
    v
}

/// A song for today: one the learner can play, changing daily; before there is one, the song
/// the path starts with.
pub fn song_for_day(p: &SingPlayProgress, day: i64) -> &'static SingSong {
    let ready: Vec<_> = playable(p).into_iter().filter(|(_, m)| m.is_empty()).map(|(s, _)| s).collect();
    match ready.len() {
        0 => crate::singsongs::find("tumitna").expect("the first song"),
        n => ready[day.rem_euclid(n as i64) as usize],
    }
}

// ------------------------------------------------------------------ judging a drill

/// The result of a drill.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Score {
    pub clean: u32,
    pub changes: u32,
    /// Percent of beats with the chord struck, when the drill asks for a pulse.
    pub pulse: Option<u32>,
}

impl Score {
    pub fn passed(&self) -> bool {
        self.clean * 100 >= self.changes * PASS_PCT && self.pulse.is_none_or(|p| p >= PULSE_PCT)
    }
}

/// A drill being judged, on the beat timeline of the click (beat 0 = the first chord).
pub struct Judge {
    pub run: InTime,
    pulses: Option<Vec<bool>>,
}

impl Judge {
    pub fn new(d: &DrillDef, set: Vec<Voicing>) -> Judge {
        // forgiving enough for the mouse: one and a half beats at the drill's speed
        let window = 1.5 * 60.0 / d.bpm as f64;
        let run = InTime::steady(set, d.beats, d.changes, d.bass, window);
        let pulses = d.pulse.then(|| vec![false; run.end() as usize]);
        Judge { run, pulses }
    }

    /// A key went down: `t` in seconds and `beat` on the same clock.
    pub fn press(&mut self, t: f64, beat: f64, midi: u8) {
        if let (Some(p), Some(i)) = (&mut self.pulses, self.run.slot_at(beat)) {
            let want = &self.run.set[self.run.slots[i].chord].chord;
            let k = beat.round();
            if want.pcs.contains(&(midi % 12)) && (beat - k).abs() <= 0.4 && k >= 0.0 {
                if let Some(x) = p.get_mut(k as usize) {
                    *x = true;
                }
            }
        }
        self.run.press(t, beat, midi);
    }

    pub fn score(&self) -> Score {
        let beats = self.run.slots.first().map(|s| s.beats).unwrap_or(4);
        let (clean, changes) = self.run.score(beats);
        let pulse = self.pulses.as_ref().map(|p| {
            // the starting chord is where you are, not something to be judged
            let v = &p[(beats as usize).min(p.len())..];
            (v.iter().filter(|&&x| x).count() * 100 / v.len().max(1)) as u32
        });
        Score { clean, changes, pulse }
    }
}

#[cfg(test)]
#[path = "singplay_tests.rs"]
mod tests;
