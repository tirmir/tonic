//! Minimal Standard MIDI File (SMF) writer: format 0, one track, 480 ticks per quarter note.

use std::path::{Path, PathBuf};

pub const PPQ: u16 = 480;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MidiNote {
    /// Start in quarter-note beats.
    pub start: f64,
    pub dur: f64,
    pub midi: u8,
    /// MIDI velocity 1..=127.
    pub vel: u8,
}

/// A sustain-pedal change (controller 64).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pedal {
    pub at: f64,
    pub down: bool,
}

/// Variable-length quantity (7 bits per byte, high bit set on all but the last).
pub fn vlq(mut v: u32) -> Vec<u8> {
    v = v.min(0x0FFF_FFFF);
    let mut out = vec![(v & 0x7F) as u8];
    v >>= 7;
    while v > 0 {
        out.push(((v & 0x7F) as u8) | 0x80);
        v >>= 7;
    }
    out.reverse();
    out
}

fn ticks(beats: f64) -> u32 {
    (beats.max(0.0) * PPQ as f64).round() as u32
}

/// Encode a one-track format-0 file. `bpm` is quarter notes per minute.
pub fn write_smf(bpm: f32, time: (u8, u8), name: &str, notes: &[MidiNote], pedal: &[Pedal]) -> Vec<u8> {
    // (tick, order, bytes): order puts note-offs before note-ons at the same tick
    let mut ev: Vec<(u32, u8, Vec<u8>)> = Vec::new();
    for n in notes {
        let on = ticks(n.start);
        let off = (on + 1).max(ticks(n.start + n.dur));
        ev.push((on, 2, vec![0x90, n.midi & 0x7F, n.vel.clamp(1, 127)]));
        ev.push((off, 0, vec![0x80, n.midi & 0x7F, 0]));
    }
    for p in pedal {
        ev.push((ticks(p.at), 1, vec![0xB0, 64, if p.down { 127 } else { 0 }]));
    }
    ev.sort_by_key(|e| (e.0, e.1));

    let mut tr: Vec<u8> = Vec::new();
    // track name
    let nm: Vec<u8> = name.bytes().take(120).collect();
    tr.extend([0x00, 0xFF, 0x03]);
    tr.extend(vlq(nm.len() as u32));
    tr.extend(&nm);
    // tempo (microseconds per quarter)
    let us = (60_000_000.0 / bpm.clamp(10.0, 400.0) as f64).round() as u32;
    tr.extend([0x00, 0xFF, 0x51, 0x03, (us >> 16) as u8, (us >> 8) as u8, us as u8]);
    // time signature: denominator as a power of two
    let dd = (time.1.max(1) as f32).log2().round() as u8;
    tr.extend([0x00, 0xFF, 0x58, 0x04, time.0.max(1), dd, 24, 8]);
    let mut last = 0u32;
    for (t, _, bytes) in &ev {
        tr.extend(vlq(t - last));
        tr.extend(bytes);
        last = *t;
    }
    tr.extend([0x00, 0xFF, 0x2F, 0x00]);

    let mut out = Vec::with_capacity(tr.len() + 22);
    out.extend(b"MThd");
    out.extend(6u32.to_be_bytes());
    out.extend(0u16.to_be_bytes()); // format 0
    out.extend(1u16.to_be_bytes()); // one track
    out.extend(PPQ.to_be_bytes());
    out.extend(b"MTrk");
    out.extend((tr.len() as u32).to_be_bytes());
    out.extend(tr);
    out
}

/// ~/Music/Tonic
pub fn export_dir() -> Option<PathBuf> {
    let home = std::env::var("HOME").ok()?;
    Some(PathBuf::from(home).join("Music/Tonic"))
}

/// Write `bytes` into the export folder as `<stem>-<timestamp>.mid`. Returns the full path.
pub fn export(stem: &str, stamp: &str, bytes: &[u8]) -> Result<PathBuf, String> {
    let dir = export_dir().ok_or("no home folder")?;
    export_to(&dir, stem, stamp, bytes)
}

pub fn export_to(dir: &Path, stem: &str, stamp: &str, bytes: &[u8]) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let clean: String = stem.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    let path = dir.join(format!("{}-{}.mid", clean.trim_matches('-'), stamp));
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    Ok(path)
}

/// Show a file in Finder (`open -R`).
pub fn reveal(path: &Path) {
    let _ = std::process::Command::new("open").arg("-R").arg(path).spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vlq_examples_from_the_spec() {
        assert_eq!(vlq(0), vec![0x00]);
        assert_eq!(vlq(0x40), vec![0x40]);
        assert_eq!(vlq(0x7F), vec![0x7F]);
        assert_eq!(vlq(0x80), vec![0x81, 0x00]);
        assert_eq!(vlq(0x2000), vec![0xC0, 0x00]);
        assert_eq!(vlq(0x3FFF), vec![0xFF, 0x7F]);
        assert_eq!(vlq(0x4000), vec![0x81, 0x80, 0x00]);
        assert_eq!(vlq(0x1F_FFFF), vec![0xFF, 0xFF, 0x7F]);
        assert_eq!(vlq(0x20_0000), vec![0x81, 0x80, 0x80, 0x00]);
        assert_eq!(vlq(0x0FFF_FFFF), vec![0xFF, 0xFF, 0xFF, 0x7F]);
    }

    fn read_vlq(b: &[u8], i: &mut usize) -> u32 {
        let mut v = 0u32;
        loop {
            let c = b[*i];
            *i += 1;
            v = (v << 7) | (c & 0x7F) as u32;
            if c & 0x80 == 0 {
                return v;
            }
        }
    }

    fn sample() -> Vec<u8> {
        let notes = [
            MidiNote { start: 0.0, dur: 1.0, midi: 60, vel: 90 },
            MidiNote { start: 1.0, dur: 0.5, midi: 64, vel: 70 },
            MidiNote { start: 1.5, dur: 2.0, midi: 67, vel: 127 },
        ];
        write_smf(120.0, (4, 4), "Test", &notes, &[Pedal { at: 0.5, down: true }, Pedal { at: 2.0, down: false }])
    }

    #[test]
    fn header_and_chunk_lengths() {
        let b = sample();
        assert_eq!(&b[0..4], b"MThd");
        assert_eq!(u32::from_be_bytes(b[4..8].try_into().unwrap()), 6);
        assert_eq!(u16::from_be_bytes(b[8..10].try_into().unwrap()), 0, "format 0");
        assert_eq!(u16::from_be_bytes(b[10..12].try_into().unwrap()), 1, "one track");
        assert_eq!(u16::from_be_bytes(b[12..14].try_into().unwrap()), 480, "PPQ");
        assert_eq!(&b[14..18], b"MTrk");
        let len = u32::from_be_bytes(b[18..22].try_into().unwrap()) as usize;
        assert_eq!(b.len(), 22 + len, "track length covers the rest of the file");
        assert_eq!(&b[b.len() - 4..], &[0x00, 0xFF, 0x2F, 0x00], "end of track");
    }

    #[test]
    fn tempo_meta_is_microseconds_per_quarter() {
        let b = sample();
        let pos = b.windows(5).position(|w| w == [0xFF, 0x51, 0x03, 0x07, 0xA1]).expect("tempo meta for 120 bpm (500000 us)");
        assert_eq!(&b[pos + 3..pos + 6], &[0x07, 0xA1, 0x20]);
        let b2 = write_smf(60.0, (3, 4), "x", &[], &[]);
        assert!(b2.windows(6).any(|w| w == [0xFF, 0x51, 0x03, 0x0F, 0x42, 0x40]));
        // 3/4: numerator 3, denominator 2^2
        assert!(b2.windows(6).any(|w| w == [0xFF, 0x58, 0x04, 3, 2, 24]));
    }

    #[test]
    fn events_decode_back_with_correct_deltas() {
        let b = sample();
        let mut i = 22;
        let end = b.len();
        let mut tick = 0u32;
        let mut ons: Vec<(u32, u8, u8)> = vec![];
        let mut offs: Vec<(u32, u8)> = vec![];
        let mut pedals: Vec<(u32, u8)> = vec![];
        while i < end {
            tick += read_vlq(&b, &mut i);
            match b[i] {
                0xFF => {
                    let ty = b[i + 1];
                    i += 2;
                    let l = read_vlq(&b, &mut i) as usize;
                    i += l;
                    if ty == 0x2F {
                        break;
                    }
                }
                0x90 => {
                    ons.push((tick, b[i + 1], b[i + 2]));
                    i += 3;
                }
                0x80 => {
                    offs.push((tick, b[i + 1]));
                    i += 3;
                }
                0xB0 => {
                    pedals.push((tick, b[i + 2]));
                    i += 3;
                }
                x => panic!("unexpected status {x:#x}"),
            }
        }
        assert_eq!(i, end - 0, "parsed exactly to the end");
        assert_eq!(ons, vec![(0, 60, 90), (480, 64, 70), (720, 67, 127)]);
        assert_eq!(offs, vec![(480, 60), (720, 64), (1680, 67)]);
        assert_eq!(pedals, vec![(240, 127), (960, 0)]);
    }

    #[test]
    fn off_comes_before_on_at_the_same_tick() {
        let n = [MidiNote { start: 0.0, dur: 1.0, midi: 60, vel: 80 }, MidiNote { start: 1.0, dur: 1.0, midi: 60, vel: 80 }];
        let b = write_smf(100.0, (4, 4), "", &n, &[]);
        let body = &b[22..];
        let off = body.windows(3).position(|w| w == [0x80, 60, 0]).unwrap();
        let on2 = body.windows(3).rposition(|w| w == [0x90, 60, 80]).unwrap();
        assert!(off < on2);
    }

    #[test]
    fn export_writes_a_file() {
        let dir = std::env::temp_dir().join(format!("tonic-mid-test-{}", std::process::id()));
        let p = export_to(&dir, "My Tune!", "20260101-120000", &sample()).unwrap();
        assert!(p.file_name().unwrap().to_string_lossy().starts_with("my-tune-20260101"));
        assert_eq!(std::fs::read(&p).unwrap()[0..4], *b"MThd");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
