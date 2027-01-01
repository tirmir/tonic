# Tonic

A macOS app for adult beginners to learn piano together with music theory, written in Rust (eframe/egui) with a clean "Nothing"-style dot-matrix design in light and dark.

## Features
- **Course:** 95 lessons in 19 units, from first notes to ABRSM Grade 5-level theory (keys, rhythm, intervals, chords, progressions, modes, form). Steps are interactive: quizzes, play-on-the-keyboard and rhythm tapping.
- **Practice:** drills, spaced review of weak items, endless sight-reading at your level, mock Grade 1–5 theory papers, play by ear and improvise.
- **Technique:** a 3-minute daily warm-up, hand independence in 14 levels, five-finger patterns, scales and arpeggios with a tempo that follows you, pedalling, touch and chord changes.
- **Songbook:** 30 songs on the staff, with a waterfall view, a tempo slider and A–B looping.
- **Piano:** free play, recording with playback and `.mid` export, and a composition sandbox with chord suggestions.
- **Progress:** minutes a day against your goal, technique tempos, best chord changes, song results and weak spots.
- **Feedback:** after a melody you get notes, timing and dynamics scores. Velocity is used when a MIDI keyboard is connected.
- **Sound and input:** built-in synth or an optional sampled piano, and USB MIDI keyboard input, including the sustain pedal.
- **Daily reminder:** a 9 PM notification with today's 15-minute plan.
- **iPhone reminders (optional):** the same daily nudge on your iPhone, through Apple Reminders and iCloud.

### Finger numbers
Songs and exercises can show which finger to use, on the keys and in the waterfall. 1 is the thumb and 5 the little finger. The **FINGERS** button turns them on and off.

### Hands separate
Two-handed songs can be practised with the right hand, the left hand or both, and the app can play the hand you are not playing. The Songbook keeps a result for each.

### Graded songs
The Songbook is arranged in six levels, from tunes for one hand at a time to short classical openings. It suggests the next song you have not finished with both hands, and the daily plan suggests the same one. Every song is open, so you can play in any order.

### Chord changes
Drill a pair of chords, a loop of four or the changes in a sing-along song. Count clean changes in one minute, or change in time with a click. Any inversion counts.

### Play by ear
Hear a short phrase and play it back, in seven levels from two neighbouring notes to chord roots.

### Improvise
Looping backings (a 12-bar blues, the I-V-vi-IV loop in C and G, a minor loop and a drone) with the safe notes lit on the keyboard, an option to use only three of them, and recording of what you play. Nothing is scored.

### Sing-along
Play chords under a song while you sing, with a count-in, several left-hand patterns, the melody on the staff where the app has one, sargam or letter names, and an optional microphone pitch meter. The app ships no lyrics: you can paste in your own, and they stay on your Mac.

### Sing & Play
The short route to accompanying your own singing: chords by shape and name, with no written music. Ten stages run from one chord and a hum to performing a whole song, each ending in a check of chords and timing only (singing is never marked). Any sing-along song can be moved up or down six semitones, and the choice is remembered. "What can I play now" sorts the songs by the chords you still need. "Make this my daily plan" (off by default) points Today's plan and the reminders at your next step.

### Bill Hilton course companion
The Course screen has a tab that links to the videos of Bill Hilton's free beginner piano course on [YouTube](https://www.youtube.com/@BillHilton) and adds practice exercises for them. The videos are Bill Hilton's. The exercises are Tonic's own, written from the video titles, and do not reproduce what the videos teach. Tonic is not affiliated with or endorsed by Bill Hilton.

## iPhone reminders
Off by default. To set it up:

1. Sign in to the same Apple Account on the Mac and the iPhone, and switch **Reminders** on in iCloud on both.
2. In Tonic choose **Settings → iPhone reminders → ON** and allow access to Reminders when macOS asks.
3. On the iPhone, keep notifications on for the Reminders app. A list called **Tonic** appears once iCloud has synced.

Tonic keeps a reminder for each of the next seven days at your reminder time, and ticks today's off when you reach your daily goal. While this is working, the Reminders alert replaces Tonic's own 9 PM notification on the Mac, so check that Reminders notifications are on there too.

Limits:
- Tonic writes reminders while it runs: when you open it, finish a lesson, reach your goal or change these settings, and from the background run at your reminder time. If the Mac is off or asleep for more than a week and you do not open Tonic, the reminders run out.
- Tonic cannot tell whether iCloud has synced or whether the phone showed an alert.
- Practice is measured on the Mac. A reminder for a day you have not yet practised alerts even if the Mac has not synced since.
- After rebuilding the app, macOS may ask for Reminders permission again.

Privacy: the reminders (their title, time and the name of what to learn) are stored in your own iCloud account and nowhere else. Tonic only creates and changes its own reminders in its own list; to find that list again it looks at list names, and inside lists called Tonic. Turning the setting off removes its unfinished reminders, and the list too if Tonic made it and nothing is left in it.

## Build
Requires Rust (rustup) on macOS 13+.

```bash
./build.sh            # builds dist/Tonic.app
./build.sh --install  # also copies it to /Applications
cargo test
```

## Sampled piano (optional)
Put per-note WAV or FLAC files named like `C4v8.wav` or `D#4v12.flac` in `~/Library/Application Support/Tonic/samples/`, for example a subset of the [Salamander Grand Piano](https://freepats.zenvoid.org/Piano/acoustic-grand-piano.html) (CC-BY 3.0, Alexander Holm). Then choose **Settings → Instrument → Sampled piano**.
