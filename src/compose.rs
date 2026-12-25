//! Composition sandbox: the editable model, bar-fill rules, theory hints, chord suggestions,
//! saving and MIDI export. The model is a plain `Score` underneath, serialised to the score DSL.

use crate::audio::{onsets_to_events, Action};
use crate::midifile::{self, MidiNote};
use crate::music::{chord_index, interval_name, spell_chord, spell_scale, tonic_for_fifths, SpelledNote, CHORDS, SCALES};
use crate::score::{parse_events, Clef, Event, Score, Staff};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Note values the editor offers (beats; quarter = 1), largest first.
pub const ALLOWED: [f32; 6] = [4.0, 3.0, 2.0, 1.5, 1.0, 0.5];

pub const TIMES: [(u8, u8); 4] = [(2, 4), (3, 4), (4, 4), (6, 8)];

#[derive(Clone, Debug, PartialEq)]
pub struct Composition {
    pub name: String,
    pub key: i8,
    pub time: (u8, u8),
    pub bpm: f32,
    pub grand: bool,
    /// [treble, bass]
    pub staves: [Vec<Event>; 2],
}

impl Default for Composition {
    fn default() -> Self {
        Composition { name: "UNTITLED".into(), key: 0, time: (4, 4), bpm: 96.0, grand: false, staves: [vec![], vec![]] }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Added {
    pub beats: f32,
    pub shortened: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hint {
    /// Some(true) = good, Some(false) = worth a look, None = information.
    pub ok: Option<bool>,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChordSug {
    pub symbol: String,
    pub roman: &'static str,
}

/// "3½" style beat count.
pub fn beats_text(b: f32) -> String {
    let whole = b.floor() as i32;
    let frac = b - whole as f32;
    let f = if frac < 0.01 {
        ""
    } else if (frac - 0.5).abs() < 0.01 {
        "½"
    } else if (frac - 0.25).abs() < 0.01 {
        "¼"
    } else if (frac - 0.75).abs() < 0.01 {
        "¾"
    } else {
        return format!("{:.2}", b);
    };
    if whole == 0 && !f.is_empty() {
        f.to_string()
    } else {
        format!("{}{}", whole, f)
    }
}

fn dur_token(beats: f32) -> String {
    let (c, dot) = match beats {
        b if (b - 4.0).abs() < 0.01 => ('w', false),
        b if (b - 3.0).abs() < 0.01 => ('h', true),
        b if (b - 2.0).abs() < 0.01 => ('h', false),
        b if (b - 1.5).abs() < 0.01 => ('q', true),
        b if (b - 1.0).abs() < 0.01 => ('q', false),
        b if (b - 0.75).abs() < 0.01 => ('e', true),
        b if (b - 0.5).abs() < 0.01 => ('e', false),
        _ => ('s', false),
    };
    format!("{}{}", c, if dot { "." } else { "" })
}

fn pitch_token(n: &SpelledNote) -> String {
    let acc = match n.acc {
        -2 => "bb",
        -1 => "b",
        1 => "#",
        2 => "x",
        _ => "",
    };
    format!("{}{}{}", crate::music::LETTERS[n.letter as usize], acc, n.octave)
}

impl Composition {
    pub fn bar_len(&self) -> f32 {
        self.time.0 as f32 * 4.0 / self.time.1 as f32
    }

    pub fn clef(staff: usize) -> Clef {
        if staff == 0 {
            Clef::Treble
        } else {
            Clef::Bass
        }
    }

    pub fn staff_beats(&self, staff: usize) -> f32 {
        self.staves[staff].iter().map(|e| e.beats).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.staves.iter().all(|s| s.is_empty())
    }

    /// Beats still free in the bar the next note on `staff` would land in.
    pub fn remaining_in_bar(&self, staff: usize) -> f32 {
        let bl = self.bar_len();
        let used = self.staff_beats(staff) % bl;
        if used < 0.001 || bl - used < 0.001 {
            bl
        } else {
            bl - used
        }
    }

    /// Largest allowed value not above `remaining`, preferring `want` when it fits.
    pub fn fit(want: f32, remaining: f32) -> f32 {
        if want <= remaining + 0.001 {
            return want;
        }
        ALLOWED.iter().copied().find(|&b| b <= remaining + 0.001).unwrap_or(0.5)
    }

    /// Append a note (or a rest when `note` is None) to `staff`. Values that would cross a
    /// barline are shortened to fit.
    pub fn add(&mut self, staff: usize, note: Option<SpelledNote>, want: f32) -> Added {
        let rem = self.remaining_in_bar(staff);
        let beats = Self::fit(want, rem);
        self.staves[staff].push(Event { notes: note.into_iter().collect(), beats, fingers: vec![] });
        Added { beats, shortened: (beats - want).abs() > 0.001 }
    }

    pub fn delete_last(&mut self, staff: usize) -> bool {
        self.staves[staff].pop().is_some()
    }

    pub fn clear(&mut self) {
        self.staves = [vec![], vec![]];
    }

    /// Spell a MIDI pitch for this key signature.
    pub fn spell(&self, midi: u8) -> SpelledNote {
        SpelledNote::from_midi(midi as i32, self.key < 0)
    }

    /// The note a click on diatonic step `dia` means: the key signature's accidental unless
    /// `acc` overrides it.
    pub fn note_at(&self, dia: i32, acc: Option<i8>) -> SpelledNote {
        let letter = dia.rem_euclid(7) as u8;
        let a = acc.unwrap_or(crate::music::key_sig_map(self.key)[letter as usize]);
        SpelledNote::new(letter, a, dia.div_euclid(7) as i8)
    }

    /// Change the key: every note keeps its sound and is respelled for the new signature.
    pub fn set_key(&mut self, key: i8) {
        let key = key.clamp(-5, 5);
        self.key = key;
        for st in self.staves.iter_mut() {
            for e in st.iter_mut() {
                for n in e.notes.iter_mut() {
                    *n = SpelledNote::from_midi(n.midi(), key < 0);
                }
            }
        }
    }

    /// Change the time signature and re-flow: notes that now cross a barline are split into
    /// pieces of the same pitch.
    pub fn set_time(&mut self, time: (u8, u8)) {
        self.time = time;
        let bl = self.bar_len();
        for si in 0..2 {
            let old = std::mem::take(&mut self.staves[si]);
            let mut t = 0.0f32;
            for e in old {
                let mut left = e.beats;
                while left > 0.001 {
                    let used = t % bl;
                    let rem = if used < 0.001 || bl - used < 0.001 { bl } else { bl - used };
                    let piece = Self::fit(left, rem).min(left);
                    let piece = if (piece - left).abs() < 0.001 { left } else { Self::fit(piece, rem) };
                    self.staves[si].push(Event { notes: e.notes.clone(), beats: piece, fingers: vec![] });
                    t += piece;
                    left -= piece;
                }
            }
        }
    }

    pub fn to_score(&self) -> Score {
        let mut staves = vec![Staff { clef: Clef::Treble, events: self.staves[0].clone() }];
        if self.grand {
            staves.push(Staff { clef: Clef::Bass, events: self.staves[1].clone() });
        }
        Score { staves, time: Some(self.time), key: self.key, pickup: 0.0 }
    }

    /// One staff as score DSL with bar lines.
    pub fn to_dsl(&self, staff: usize) -> String {
        let bl = self.bar_len();
        let mut out = String::new();
        let mut t = 0.0f32;
        let mut next_bar = bl;
        for e in &self.staves[staff] {
            if t >= next_bar - 0.001 {
                out.push_str("| ");
                next_bar += bl;
            }
            match e.notes.first() {
                Some(n) => out.push_str(&pitch_token(n)),
                None => out.push('r'),
            }
            out.push_str(&dur_token(e.beats));
            out.push(' ');
            t += e.beats;
        }
        out.trim_end().to_string()
    }

    pub fn set_dsl(&mut self, staff: usize, dsl: &str) -> Result<(), String> {
        self.staves[staff] = parse_events(Self::clef(staff), dsl)?;
        Ok(())
    }

    // ------------------------------------------------------------ analysis

    pub fn bar_count(&self) -> usize {
        let t = self.staff_beats(0).max(if self.grand { self.staff_beats(1) } else { 0.0 });
        (t / self.bar_len() - 0.001).ceil().max(0.0) as usize
    }

    /// (start beat, notes as (midi, beats, bass?)) for one bar of the active staves.
    fn bar_notes(&self, bar: usize) -> Vec<(SpelledNote, f32, bool, bool)> {
        let bl = self.bar_len();
        let (lo, hi) = (bar as f32 * bl, (bar + 1) as f32 * bl);
        let mut out = Vec::new();
        for si in 0..if self.grand { 2 } else { 1 } {
            let mut t = 0.0f32;
            let mut first = true;
            for e in &self.staves[si] {
                if t >= lo - 0.001 && t < hi - 0.001 {
                    if let Some(n) = e.notes.first() {
                        out.push((*n, e.beats, si == 1, first));
                        first = false;
                    }
                }
                t += e.beats;
            }
        }
        out
    }

    /// "FULL" or "3½ OF 4 BEATS" for one bar, per staff.
    pub fn bar_status(&self, bar: usize) -> (bool, String) {
        let bl = self.bar_len();
        let mut parts = Vec::new();
        let mut all_full = true;
        for si in 0..if self.grand { 2 } else { 1 } {
            let have = (self.staff_beats(si) - bar as f32 * bl).clamp(0.0, bl);
            let full = (have - bl).abs() < 0.001;
            all_full &= full;
            let label = if self.grand { if si == 0 { "T " } else { "B " } } else { "" };
            parts.push(if full { format!("{}FULL", label) } else if self.grand { format!("{}{}/{}", label, beats_text(have), beats_text(bl)) } else { format!("{} OF {} BEATS", beats_text(have), beats_text(bl)) });
        }
        if all_full {
            return (true, "FULL".to_string());
        }
        (all_full, parts.join("  ·  "))
    }

    /// Best diatonic triad for each bar.
    pub fn chord_for_bar(&self, bar: usize) -> Option<ChordSug> {
        suggest_chord(&self.bar_notes(bar).iter().map(|(n, b, bass, first)| (n.midi().rem_euclid(12) as u8, *b, *bass, *first)).collect::<Vec<_>>(), self.key)
    }

    pub fn hints(&self) -> Vec<Hint> {
        let mut v = Vec::new();
        if self.is_empty() {
            v.push(Hint { ok: None, text: "Click the staff or play a key to place the first note. Bar lines appear by themselves.".into() });
            return v;
        }
        let bl = self.bar_len();
        let nbars = self.bar_count();
        // fill
        for si in 0..if self.grand { 2 } else { 1 } {
            let total = self.staff_beats(si);
            let left = total % bl;
            let who = if self.grand { if si == 0 { "treble" } else { "bass" } } else { "" };
            if total > 0.0 && left > 0.001 && bl - left > 0.001 {
                let bar = (total / bl).floor() as usize + 1;
                v.push(Hint { ok: Some(false), text: format!("The {} bar {} has {} of {} beats. {} more to fill it.", who, bar, beats_text(left), beats_text(bl), beats_text(bl - left)).replace("The  bar", "Bar") });
            }
        }
        if self.grand && (self.staff_beats(0) - self.staff_beats(1)).abs() > 0.001 {
            v.push(Hint { ok: Some(false), text: format!("The staves differ in length: treble {} beats, bass {} beats.", beats_text(self.staff_beats(0)), beats_text(self.staff_beats(1))) });
        }
        // ending
        let tonic = tonic_for_fifths(self.key);
        let tpc = tonic.midi().rem_euclid(12);
        let last = self.staves[0].iter().rev().find(|e| !e.notes.is_empty()).and_then(|e| e.notes.first().copied());
        if let Some(n) = last {
            let complete = self.staff_beats(0) % bl < 0.001;
            let pc = n.midi().rem_euclid(12);
            if pc == tpc {
                v.push(Hint { ok: Some(true), text: format!("{} on the tonic, {}. It sounds finished ✓", if complete { "Ends" } else { "Currently ends" }, tonic.pc_name()) });
            } else if pc == (tpc + 9) % 12 {
                v.push(Hint { ok: Some(true), text: format!("{} on {}, the relative minor of {} major. A settled ending ✓", if complete { "Ends" } else { "Currently ends" }, n.pc_name(), tonic.pc_name()) });
            } else if pc == (tpc + 7) % 12 {
                v.push(Hint { ok: None, text: format!("Ends on {}, the dominant. That leaves the tune hanging. Finish on {} to resolve it.", n.pc_name(), tonic.pc_name()) });
            } else {
                v.push(Hint { ok: Some(false), text: format!("Ends on {}, not the tonic. Try finishing on {} for a sense of home.", n.pc_name(), tonic.pc_name()) });
            }
        }
        // melody shape
        let mel: Vec<i32> = self.staves[0].iter().filter_map(|e| e.notes.first().map(|n| n.midi())).collect();
        if mel.len() >= 2 {
            let steps: Vec<i32> = mel.windows(2).map(|w| (w[1] - w[0]).abs()).collect();
            let big = steps.iter().copied().max().unwrap_or(0);
            let stepwise = steps.iter().filter(|&&s| s <= 2).count() as f32 / steps.len() as f32;
            if big > 12 {
                v.push(Hint { ok: Some(false), text: format!("The biggest leap is a {}. Wide jumps are hard to sing, so try a step or smaller skip.", interval_name(big).to_lowercase()) });
            } else if stepwise >= 0.6 {
                v.push(Hint { ok: Some(true), text: "Mostly stepwise motion. Easy to sing and easy to remember ✓".into() });
            } else {
                v.push(Hint { ok: None, text: format!("Biggest leap: a {}. Lots of skips gives a bold, angular tune.", interval_name(big).to_lowercase()) });
            }
        }
        if nbars > 0 && self.staves[0].iter().all(|e| e.notes.is_empty()) {
            v.push(Hint { ok: None, text: "Only rests so far. Add some notes.".into() });
        }
        v
    }

    // ------------------------------------------------------------ sound and files

    pub fn events(&self) -> Vec<(f64, Action)> {
        onsets_to_events(&self.to_score().onsets(), self.bpm, 0.7)
    }

    pub fn midi_bytes(&self) -> Vec<u8> {
        let sc = self.to_score();
        let mut notes = Vec::new();
        for st in &sc.staves {
            let mut t = 0.0f64;
            for e in &st.events {
                for n in &e.notes {
                    notes.push(MidiNote { start: t, dur: e.beats as f64 * 0.97, midi: n.midi() as u8, vel: 84 });
                }
                t += e.beats as f64;
            }
        }
        midifile::write_smf(self.bpm, self.time, &self.name, &notes, &[])
    }

    pub fn from_saved(s: &Saved) -> Result<Composition, String> {
        let mut c = Composition { name: s.name.clone(), key: s.key.clamp(-7, 7), time: s.time, bpm: s.bpm.clamp(30.0, 240.0), grand: s.grand, staves: [vec![], vec![]] };
        c.set_dsl(0, &s.treble)?;
        c.set_dsl(1, &s.bass)?;
        Ok(c)
    }

    pub fn to_saved(&self, id: &str, created: &str) -> Saved {
        Saved { id: id.to_string(), name: self.name.clone(), created: created.to_string(), key: self.key, time: self.time, bpm: self.bpm, grand: self.grand, treble: self.to_dsl(0), bass: self.to_dsl(1) }
    }
}

/// Pick the diatonic triad that best fits notes given as (pitch class, beats, bass staff, first in bar).
pub fn suggest_chord(notes: &[(u8, f32, bool, bool)], key: i8) -> Option<ChordSug> {
    if notes.is_empty() {
        return None;
    }
    const ROMAN: [&str; 7] = ["I", "ii", "iii", "IV", "V", "vi", "vii°"];
    let scale = spell_scale(tonic_for_fifths(key), &SCALES[0]);
    let mut best: Option<(f32, usize, String)> = None;
    for deg in 0..7 {
        let quality = match deg {
            0 | 3 | 4 => "Major",
            1 | 2 | 5 => "Minor",
            _ => "Diminished",
        };
        let def = &CHORDS[chord_index(quality)];
        let tones = spell_chord(scale[deg], def);
        let pcs: Vec<i32> = tones.iter().map(|t| t.midi().rem_euclid(12)).collect();
        let mut score = 0.0f32;
        for &(pc, beats, bass, first) in notes {
            let w = beats * if bass { 1.4 } else { 1.0 } * if first { 1.5 } else { 1.0 };
            if pcs.contains(&(pc as i32)) {
                score += w;
                if pc as i32 == pcs[0] {
                    score += 0.3 * w;
                }
            } else {
                score -= 0.6 * w;
            }
        }
        // a small taste for the primary chords on ties
        score += [0.05, 0.0, 0.0, 0.03, 0.04, 0.01, 0.0][deg];
        if best.as_ref().map(|b| score > b.0).unwrap_or(true) {
            best = Some((score, deg, format!("{}{}", scale[deg].pc_name(), def.symbol)));
        }
    }
    best.filter(|b| b.0 > 0.0).map(|(_, d, sym)| ChordSug { symbol: sym, roman: ROMAN[d] })
}

// ------------------------------------------------------------------ persistence

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Saved {
    pub id: String,
    pub name: String,
    pub created: String,
    pub key: i8,
    pub time: (u8, u8),
    pub bpm: f32,
    pub grand: bool,
    /// Score DSL, e.g. "E4q E4q F4q G4q | C4w"
    pub treble: String,
    pub bass: String,
}

pub fn dir() -> Option<PathBuf> {
    let home = std::env::var("HOME").ok()?;
    Some(PathBuf::from(home).join("Library/Application Support/Tonic/compositions"))
}

pub fn save(s: &Saved) -> Result<(), String> {
    let d = dir().ok_or("no home folder")?;
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    let j = serde_json::to_string_pretty(s).map_err(|e| e.to_string())?;
    std::fs::write(d.join(format!("{}.json", s.id)), j).map_err(|e| e.to_string())
}

pub fn load_all() -> Vec<Saved> {
    let Some(d) = dir() else { return vec![] };
    let Ok(rd) = std::fs::read_dir(d) else { return vec![] };
    let mut v: Vec<Saved> = rd
        .flatten()
        .filter(|e| e.path().extension().map(|x| x == "json").unwrap_or(false))
        .filter_map(|e| std::fs::read_to_string(e.path()).ok())
        .filter_map(|s| serde_json::from_str::<Saved>(&s).ok())
        .collect();
    v.sort_by(|a, b| b.id.cmp(&a.id));
    v
}

pub fn delete(id: &str) {
    if let Some(d) = dir() {
        let _ = std::fs::remove_file(d.join(format!("{}.json", id)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(s: &str) -> Option<SpelledNote> {
        SpelledNote::parse(s)
    }

    fn comp(dsl: &str) -> Composition {
        let mut c = Composition::default();
        c.set_dsl(0, dsl).unwrap();
        c
    }

    #[test]
    fn bars_fill_and_remaining_tracks() {
        let mut c = Composition::default();
        assert_eq!(c.remaining_in_bar(0), 4.0);
        c.add(0, n("C4"), 1.0);
        c.add(0, n("D4"), 1.0);
        assert_eq!(c.remaining_in_bar(0), 2.0);
        c.add(0, n("E4"), 2.0);
        assert_eq!(c.remaining_in_bar(0), 4.0, "a full bar starts the next one");
        assert_eq!(c.bar_count(), 1);
        c.add(0, n("F4"), 1.0);
        assert_eq!(c.bar_count(), 2);
    }

    #[test]
    fn notes_longer_than_the_bar_are_shortened() {
        let mut c = Composition::default();
        c.add(0, n("C4"), 2.0);
        c.add(0, n("D4"), 1.0);
        let a = c.add(0, n("E4"), 2.0); // only one beat left
        assert_eq!(a, Added { beats: 1.0, shortened: true });
        let b = c.add(0, n("F4"), 4.0);
        assert_eq!(b, Added { beats: 4.0, shortened: false });
        // 3/4 with 2.5 used: half a beat left
        let mut d = Composition { time: (3, 4), ..Default::default() };
        d.add(0, n("C4"), 2.0);
        d.add(0, n("D4"), 0.5);
        assert_eq!(d.add(0, n("E4"), 1.5).beats, 0.5);
    }

    #[test]
    fn fit_picks_the_largest_value_that_fits() {
        assert_eq!(Composition::fit(4.0, 3.0), 3.0);
        assert_eq!(Composition::fit(4.0, 2.5), 2.0);
        assert_eq!(Composition::fit(1.0, 4.0), 1.0);
        assert_eq!(Composition::fit(2.0, 0.5), 0.5);
    }

    #[test]
    fn delete_removes_the_last_event() {
        let mut c = comp("C4q D4q");
        assert!(c.delete_last(0));
        assert_eq!(c.staves[0].len(), 1);
        assert!(c.delete_last(0));
        assert!(!c.delete_last(0));
    }

    #[test]
    fn dsl_round_trip_with_bars_and_rests() {
        let c = comp("E4q E4q F4q G4q | C4+E4+G4h rq");
        // the editor is single-note, but the DSL path keeps whatever it is given
        let dsl = c.to_dsl(0);
        assert!(dsl.starts_with("E4q E4q F4q G4q | "), "{dsl}");
        let c2 = comp("C4q D4q rq E4q | F#4h. Bb4q | C5w");
        let dsl2 = c2.to_dsl(0);
        assert_eq!(dsl2, "C4q D4q rq E4q | F#4h. Bb4q | C5w");
        let mut c3 = Composition::default();
        c3.set_dsl(0, &dsl2).unwrap();
        assert_eq!(c3.staves[0].len(), c2.staves[0].len());
        for (a, b) in c3.staves[0].iter().zip(&c2.staves[0]) {
            assert_eq!(a.beats, b.beats);
            assert_eq!(a.notes, b.notes);
        }
    }

    #[test]
    fn saved_json_round_trip() {
        let mut c = comp("G4q A4q B4q C5q | D5w");
        c.set_key(1);
        c.name = "MY TUNE".into();
        c.grand = true;
        c.set_dsl(1, "G3w | G3w").unwrap();
        let s = c.to_saved("id1", "2026-01-01 10:00");
        let json = serde_json::to_string(&s).unwrap();
        let back: Saved = serde_json::from_str(&json).unwrap();
        let c2 = Composition::from_saved(&back).unwrap();
        assert_eq!(c2, c);
        // old files missing fields still load
        let s2: Saved = serde_json::from_str(r#"{"name":"X","treble":"C4q"}"#).unwrap();
        assert_eq!(s2.name, "X");
    }

    #[test]
    fn key_change_respells_without_changing_pitch() {
        let mut c = comp("Bb4q F#4q C4h");
        let before: Vec<i32> = c.staves[0].iter().map(|e| e.notes[0].midi()).collect();
        c.set_key(-2);
        let after: Vec<i32> = c.staves[0].iter().map(|e| e.notes[0].midi()).collect();
        assert_eq!(before, after);
        assert_eq!(c.staves[0][0].notes[0].pc_name(), "B♭");
        assert_eq!(c.staves[0][1].notes[0].pc_name(), "G♭");
        assert_eq!(c.note_at(34, None).pc_name(), "B♭", "B in a two-flat key is B-flat");
        assert_eq!(c.note_at(34, Some(0)).pc_name(), "B");
    }

    #[test]
    fn time_change_splits_notes_that_cross_barlines() {
        let mut c = comp("C4h D4h | E4w");
        c.set_time((3, 4));
        let total: f32 = c.staves[0].iter().map(|e| e.beats).sum();
        assert_eq!(total, 8.0, "no beats lost");
        let mut t = 0.0;
        for e in &c.staves[0] {
            let end_bar = ((t / 3.0f32 + 1e-4).floor() + 1.0) * 3.0;
            assert!(t + e.beats <= end_bar + 1e-4, "event at {t} crosses a barline");
            t += e.beats;
        }
    }

    #[test]
    fn hints_report_partial_bar_and_tonic() {
        let c = comp("C4q D4q E4q F4q | G4q A4q G4h | C4q D4q E4q");
        let h = c.hints();
        assert!(h.iter().any(|x| x.ok == Some(false) && x.text.contains("3 of 4 beats") && x.text.contains("Bar 3")), "{h:?}");
        let c2 = comp("C4q D4q E4q F4q | G4q A4q G4q E4q | C4q D4q E4q F4q | G4w");
        assert!(c2.hints().iter().any(|x| x.text.contains("dominant")), "{:?}", c2.hints());
        let c3 = comp("C4q D4q E4q F4q | G4q F4q E4q D4q | C4w");
        let h3 = c3.hints();
        assert!(h3.iter().any(|x| x.ok == Some(true) && x.text.contains("tonic")), "{h3:?}");
        assert!(!h3.iter().any(|x| x.ok == Some(false)), "{h3:?}");
        let half = comp("C4q D4q E4q F4q | G4q A4q B4q C5e");
        assert!(half.hints().iter().any(|x| x.text.contains("3½ of 4")), "{:?}", half.hints());
    }

    #[test]
    fn hints_for_an_empty_page_and_a_wide_leap() {
        assert_eq!(Composition::default().hints().len(), 1);
        let c = comp("C4q C6q");
        assert!(c.hints().iter().any(|x| x.text.contains("leap")));
    }

    #[test]
    fn beats_text_uses_fractions() {
        assert_eq!(beats_text(3.5), "3½");
        assert_eq!(beats_text(0.5), "½");
        assert_eq!(beats_text(4.0), "4");
        assert_eq!(beats_text(2.75), "2¾");
    }

    #[test]
    fn chord_suggestions_follow_the_notes() {
        let c = comp("C4q E4q G4q E4q | D4q F4q A4q F4q | G4q B4q D5q B4q | C4w");
        let names: Vec<String> = (0..4).map(|b| c.chord_for_bar(b).unwrap().symbol).collect();
        assert_eq!(names, vec!["C", "Dm", "G", "C"]);
        assert_eq!(c.chord_for_bar(1).unwrap().roman, "ii");
        // key of G: the tonic chord is G, and F# belongs to the dominant D
        let mut g = comp("G4q B4q D5q B4q | D5q F#5q A5q F#5q");
        g.set_key(1);
        assert_eq!(g.chord_for_bar(0).unwrap().symbol, "G");
        assert_eq!(g.chord_for_bar(1).unwrap().symbol, "D");
        assert!(Composition::default().chord_for_bar(0).is_none());
    }

    #[test]
    fn bar_status_text() {
        let c = comp("C4q D4q E4q F4q | G4q A4q B4q");
        assert_eq!(c.bar_status(0), (true, "FULL".to_string()));
        assert_eq!(c.bar_status(1), (false, "3 OF 4 BEATS".to_string()));
    }

    #[test]
    fn midi_export_has_the_right_notes_and_tempo() {
        let mut c = comp("C4q E4q G4h");
        c.bpm = 120.0;
        let b = c.midi_bytes();
        assert_eq!(&b[0..4], b"MThd");
        let ons: Vec<u8> = b.windows(3).filter(|w| w[0] == 0x90 && w[2] == 84).map(|w| w[1]).collect();
        assert_eq!(ons, vec![60, 64, 67]);
        assert!(b.windows(6).any(|w| w == [0xFF, 0x51, 0x03, 0x07, 0xA1, 0x20]));
        // 4/4 time-signature meta is present
        assert!(b.windows(6).any(|w| w == [0xFF, 0x58, 0x04, 4, 2, 24]));
    }

    #[test]
    fn score_has_two_staves_only_when_grand() {
        let mut c = comp("C4q");
        assert_eq!(c.to_score().staves.len(), 1);
        c.grand = true;
        assert_eq!(c.to_score().staves.len(), 2);
        assert_eq!(c.to_score().staves[1].clef, Clef::Bass);
    }
}
