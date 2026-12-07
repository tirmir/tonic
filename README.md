# Tonic

A macOS app for adult beginners to learn piano together with music theory, written in Rust (eframe/egui) with a clean "Nothing"-style dot-matrix design in light and dark.

## Features
- **Course:** 95 lessons in 19 units, from first notes to ABRSM Grade 5-level theory (keys, rhythm, intervals, chords, progressions, modes, form). Steps are interactive: quizzes, play-on-the-keyboard and rhythm tapping.
- **Practice:** drills, spaced review of weak items, endless sight-reading at your level, and mock Grade 1–5 theory papers.
- **Songbook:** songs on the staff with a waterfall view, a tempo slider and A–B looping.
- **Piano:** free play, recording with playback and `.mid` export, and a composition sandbox with chord suggestions.
- **Feedback:** after a melody you get notes, timing and dynamics scores. Velocity is used when a MIDI keyboard is connected.
- **Sound and input:** built-in synth or an optional sampled piano, and USB MIDI keyboard input.
- **Daily reminder:** a 9 PM notification with today's 15-minute plan.

## Build
Requires Rust (rustup) on macOS 13+.

```bash
./build.sh            # builds dist/Tonic.app
./build.sh --install  # also copies it to /Applications
cargo test
```

## Sampled piano (optional)
Put per-note WAV or FLAC files named like `C4v8.wav` or `D#4v12.flac` in `~/Library/Application Support/Tonic/samples/`, for example a subset of the [Salamander Grand Piano](https://freepats.zenvoid.org/Piano/acoustic-grand-piano.html) (CC-BY 3.0, Alexander Holm). Then choose **Settings → Instrument → Sampled piano**.
