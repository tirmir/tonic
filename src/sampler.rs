//! Sampled piano: finds, parses and decodes a folder of per-note WAV / FLAC files.
//!
//! Layout (Salamander Grand Piano style): one file per sampled note and velocity layer, named
//! `C4v8.flac`, `D#4v8.flac`, `Ab2v3.wav` ... (every minor third is typical). Files without a
//! velocity suffix count as layer 1. Pure logic only; the audio engine lives in audio.rs.

use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Velocity layers kept in memory (evenly spread over what the folder offers).
pub const MAX_LAYERS: usize = 4;
/// Longest sample kept, in seconds (longer files are cut with a short fade-out).
pub const MAX_SECS: f64 = 10.0;
const TAIL_FADE_SECS: f64 = 0.6;

/// One decoded sample: interleaved stereo, 16 bit.
pub struct Zone {
    pub midi: u8,
    pub layer: u8,
    pub sr: u32,
    pub data: Arc<Vec<i16>>,
}

impl Zone {
    pub fn frames(&self) -> usize {
        self.data.len() / 2
    }
}

#[derive(Default)]
pub struct SampleSet {
    pub zones: Vec<Zone>,
    /// Distinct layer numbers, ascending (soft to loud).
    pub layers: Vec<u8>,
}

/// Parse a file name such as `C#4v8.flac` into (MIDI note, velocity layer). `None` when the name
/// or extension is not a sample.
pub fn parse_sample_name(file_name: &str) -> Option<(u8, u8)> {
    let (stem, ext) = file_name.rsplit_once('.')?;
    if !matches!(ext.to_ascii_lowercase().as_str(), "wav" | "flac") {
        return None;
    }
    // tolerate prefixes ("Piano_C4v8") and a separate velocity token ("G#3_v5")
    let toks: Vec<&str> = stem.split(|c| c == '_' || c == '-' || c == ' ').collect();
    let vel_tok = toks.iter().rev().find_map(|t| {
        let r = t.strip_prefix('v').or_else(|| t.strip_prefix('V'))?;
        r.parse::<u8>().ok().filter(|&l| l >= 1)
    });
    for tok in toks.iter().rev() {
        if let Some((m, l)) = parse_token(tok) {
            let has_own_layer = tok.contains('v') || tok.contains('V');
            return Some((m, if has_own_layer { l } else { vel_tok.unwrap_or(l) }));
        }
    }
    None
}

fn parse_token(tok: &str) -> Option<(u8, u8)> {
    let mut it = tok.chars().peekable();
    let letter = it.next()?.to_ascii_uppercase();
    let base: i32 = match letter {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let mut acc = 0;
    while let Some(&c) = it.peek() {
        match c {
            '#' | '♯' => acc += 1,
            'b' | '♭' => acc -= 1,
            _ => break,
        }
        it.next();
    }
    let rest: String = it.collect();
    let (oct_s, layer_s) = match rest.find(|c| c == 'v' || c == 'V') {
        Some(i) => (&rest[..i], Some(&rest[i + 1..])),
        None => (rest.as_str(), None),
    };
    let octave: i32 = oct_s.parse().ok()?;
    if !(-1..=9).contains(&octave) {
        return None;
    }
    let layer: u8 = match layer_s {
        Some(s) => s.parse().ok().filter(|&l| l >= 1)?,
        None => 1,
    };
    let midi = (octave + 1) * 12 + base + acc;
    if !(0..=127).contains(&midi) {
        return None;
    }
    Some((midi as u8, layer))
}

/// Playback-rate ratio that turns a sample recorded at `zone_note` into `note`.
pub fn pitch_ratio(note: u8, zone_note: u8) -> f64 {
    2f64.powf((note as f64 - zone_note as f64) / 12.0)
}

/// Index into `layers` (soft to loud) for a velocity in 0..=1.
pub fn layer_index(vel: f32, n_layers: usize) -> usize {
    if n_layers == 0 {
        return 0;
    }
    ((vel.clamp(0.0, 1.0) * n_layers as f32) as usize).min(n_layers - 1)
}

impl SampleSet {
    pub fn is_empty(&self) -> bool {
        self.zones.is_empty()
    }

    /// Sample to play for `note` at `vel`, and its pitch ratio (before the sample-rate ratio).
    /// Chooses the velocity layer, then the nearest sampled note (the lower one on a tie, so the
    /// sample is shifted up rather than down).
    pub fn pick(&self, note: u8, vel: f32) -> Option<(usize, f64)> {
        if self.layers.is_empty() {
            return None;
        }
        let layer = self.layers[layer_index(vel, self.layers.len())];
        let mut best: Option<(usize, i32)> = None;
        for (i, z) in self.zones.iter().enumerate() {
            if z.layer != layer {
                continue;
            }
            let d = (z.midi as i32 - note as i32).abs();
            let better = match best {
                None => true,
                Some((bi, bd)) => d < bd || (d == bd && z.midi < self.zones[bi].midi),
            };
            if better {
                best = Some((i, d));
            }
        }
        best.map(|(i, _)| (i, pitch_ratio(note, self.zones[i].midi)))
    }
}

// ---------------------------------------------------------------- locations

/// `~/Library/Application Support/Tonic/samples`
pub fn user_dir() -> Option<PathBuf> {
    let home = std::env::var("HOME").ok()?;
    Some(PathBuf::from(home).join("Library/Application Support/Tonic/samples"))
}

/// Candidate folders in priority order: `$TONIC_SAMPLES` (testing), the user folder, the app bundle.
pub fn candidate_dirs() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Ok(d) = std::env::var("TONIC_SAMPLES") {
        if !d.is_empty() {
            v.push(PathBuf::from(d));
        }
    }
    if let Some(d) = user_dir() {
        v.push(d);
    }
    if let Ok(exe) = std::env::current_exe() {
        // Tonic.app/Contents/MacOS/Tonic -> Tonic.app/Contents/Resources/samples
        if let Some(contents) = exe.parent().and_then(|p| p.parent()) {
            v.push(contents.join("Resources/samples"));
        }
    }
    v
}

/// Sample files in a folder, parsed and sorted.
pub fn scan_dir(dir: &Path) -> Vec<(PathBuf, u8, u8)> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if let Some((m, l)) = parse_sample_name(&name) {
                out.push((e.path(), m, l));
            }
        }
    }
    out.sort_by_key(|(_, m, l)| (*l, *m));
    out
}

/// First candidate folder that holds at least one sample.
pub fn find_dir() -> Option<PathBuf> {
    candidate_dirs().into_iter().find(|d| !scan_dir(d).is_empty())
}

// ---------------------------------------------------------------- decoding

fn to_i16(v: f32) -> i16 {
    (v.clamp(-1.0, 1.0) * 32767.0) as i16
}

/// Interleave to stereo, cut to MAX_SECS with a fade-out when cut.
fn finish(frames: Vec<(i16, i16)>, sr: u32) -> Option<(u32, Vec<i16>)> {
    if frames.is_empty() || sr == 0 {
        return None;
    }
    let max = (MAX_SECS * sr as f64) as usize;
    let cut = frames.len() > max;
    let n = frames.len().min(max);
    let fade = ((TAIL_FADE_SECS * sr as f64) as usize).min(n);
    let mut data = Vec::with_capacity(n * 2);
    for (i, &(l, r)) in frames.iter().take(n).enumerate() {
        let g = if cut && i + fade > n { (n - i) as f32 / fade as f32 } else { 1.0 };
        data.push((l as f32 * g) as i16);
        data.push((r as f32 * g) as i16);
    }
    Some((sr, data))
}

pub fn decode_wav(path: &Path) -> Result<(u32, Vec<i16>), String> {
    let mut rd = hound::WavReader::open(path).map_err(|e| e.to_string())?;
    let spec = rd.spec();
    let ch = spec.channels.max(1) as usize;
    let mut mono_or_stereo: Vec<f32> = Vec::new();
    match spec.sample_format {
        hound::SampleFormat::Float => {
            for s in rd.samples::<f32>() {
                mono_or_stereo.push(s.map_err(|e| e.to_string())?);
            }
        }
        hound::SampleFormat::Int => {
            let scale = 1.0 / (1u64 << (spec.bits_per_sample.clamp(8, 32) - 1)) as f32;
            for s in rd.samples::<i32>() {
                mono_or_stereo.push(s.map_err(|e| e.to_string())? as f32 * scale);
            }
        }
    }
    let frames: Vec<(i16, i16)> = mono_or_stereo
        .chunks(ch)
        .filter(|c| c.len() == ch)
        .map(|c| (to_i16(c[0]), to_i16(if ch > 1 { c[1] } else { c[0] })))
        .collect();
    finish(frames, spec.sample_rate).ok_or_else(|| "empty wav".to_string())
}

pub fn decode_flac(path: &Path) -> Result<(u32, Vec<i16>), String> {
    let mut rd = claxon::FlacReader::open(path).map_err(|e| e.to_string())?;
    let info = rd.streaminfo();
    let ch = info.channels.max(1) as usize;
    let scale = 1.0 / (1u64 << (info.bits_per_sample.clamp(8, 32) - 1)) as f32;
    let max_frames = (MAX_SECS * info.sample_rate as f64) as usize + 1;
    let mut raw: Vec<f32> = Vec::new();
    for s in rd.samples() {
        raw.push(s.map_err(|e| e.to_string())? as f32 * scale);
        if raw.len() >= max_frames * ch + ch * 8 {
            break;
        }
    }
    let frames: Vec<(i16, i16)> = raw
        .chunks(ch)
        .filter(|c| c.len() == ch)
        .map(|c| (to_i16(c[0]), to_i16(if ch > 1 { c[1] } else { c[0] })))
        .collect();
    finish(frames, info.sample_rate).ok_or_else(|| "empty flac".to_string())
}

pub fn decode(path: &Path) -> Result<(u32, Vec<i16>), String> {
    match path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref() {
        Some("wav") => decode_wav(path),
        Some("flac") => decode_flac(path),
        _ => Err("unsupported file".into()),
    }
}

/// Keep at most `max` layers, evenly spread over the sorted list.
pub fn choose_layers(all: &[u8], max: usize) -> Vec<u8> {
    if all.len() <= max || max == 0 {
        return all.to_vec();
    }
    if max == 1 {
        return vec![all[all.len() / 2]];
    }
    let mut v: Vec<u8> = (0..max).map(|i| all[(i * (all.len() - 1) + (max - 1) / 2) / (max - 1)]).collect();
    v.dedup();
    v
}

/// Decode a whole folder. `progress(done, total)` is called as files finish.
pub fn load_dir(dir: &Path, progress: &dyn Fn(u32, u32)) -> Result<SampleSet, String> {
    let files = scan_dir(dir);
    if files.is_empty() {
        return Err("no samples".into());
    }
    let mut all_layers: Vec<u8> = files.iter().map(|f| f.2).collect();
    all_layers.sort();
    all_layers.dedup();
    let keep = choose_layers(&all_layers, MAX_LAYERS);
    let todo: Vec<&(PathBuf, u8, u8)> = files.iter().filter(|f| keep.contains(&f.2)).collect();
    let total = todo.len() as u32;
    let mut set = SampleSet::default();
    for (i, (path, midi, layer)) in todo.iter().enumerate() {
        match decode(path) {
            Ok((sr, data)) => set.zones.push(Zone { midi: *midi, layer: *layer, sr, data: Arc::new(data) }),
            Err(e) => eprintln!("Tonic: skipped sample {}: {e}", path.display()),
        }
        progress(i as u32 + 1, total);
    }
    if set.zones.is_empty() {
        return Err("no readable samples".into());
    }
    let mut layers: Vec<u8> = set.zones.iter().map(|z| z.layer).collect();
    layers.sort();
    layers.dedup();
    set.layers = layers;
    Ok(set)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_salamander_names() {
        assert_eq!(parse_sample_name("C4v8.flac"), Some((60, 8)));
        assert_eq!(parse_sample_name("D#4v8.flac"), Some((63, 8)));
        assert_eq!(parse_sample_name("A0v1.wav"), Some((21, 1)));
        assert_eq!(parse_sample_name("F#1v16.FLAC"), Some((30, 16)));
        assert_eq!(parse_sample_name("Ab2v3.wav"), Some((44, 3)));
        assert_eq!(parse_sample_name("C8v1.flac"), Some((108, 1)));
    }

    #[test]
    fn parses_variants_and_rejects_junk() {
        assert_eq!(parse_sample_name("E3.wav"), Some((52, 1)));
        assert_eq!(parse_sample_name("Piano_G#3_v5.wav"), Some((56, 5)));
        assert_eq!(parse_sample_name("Salamander-C4v2.flac"), Some((60, 2)));
        assert_eq!(parse_sample_name("C4v8.mp3"), None);
        assert_eq!(parse_sample_name("README.txt"), None);
        assert_eq!(parse_sample_name("H4v1.wav"), None);
        assert_eq!(parse_sample_name("C4v0.wav"), None);
        assert_eq!(parse_sample_name("Cx.wav"), None);
        assert_eq!(parse_sample_name("noext"), None);
    }

    fn set_of(notes: &[u8], layers: &[u8]) -> SampleSet {
        let mut s = SampleSet::default();
        for &l in layers {
            for &n in notes {
                s.zones.push(Zone { midi: n, layer: l, sr: 48000, data: Arc::new(vec![0; 8]) });
            }
        }
        s.layers = layers.to_vec();
        s
    }

    #[test]
    fn pitch_ratio_is_equal_tempered() {
        assert!((pitch_ratio(60, 60) - 1.0).abs() < 1e-12);
        assert!((pitch_ratio(72, 60) - 2.0).abs() < 1e-12);
        assert!((pitch_ratio(48, 60) - 0.5).abs() < 1e-12);
        assert!((pitch_ratio(61, 60) - 1.059_463_094).abs() < 1e-6);
    }

    #[test]
    fn picks_nearest_sample_and_ratio() {
        // every minor third from A0, as in Salamander
        let s = set_of(&[57, 60, 63, 66], &[1]);
        let (i, r) = s.pick(60, 0.5).unwrap();
        assert_eq!(s.zones[i].midi, 60);
        assert!((r - 1.0).abs() < 1e-12);
        let (i, r) = s.pick(61, 0.5).unwrap();
        assert_eq!(s.zones[i].midi, 60);
        assert!((r - pitch_ratio(61, 60)).abs() < 1e-12);
        let (i, r) = s.pick(62, 0.5).unwrap();
        assert_eq!(s.zones[i].midi, 63);
        assert!(r < 1.0);
        // outside the sampled range: nearest end
        let (i, _) = s.pick(100, 0.5).unwrap();
        assert_eq!(s.zones[i].midi, 66);
        let (i, _) = s.pick(21, 0.5).unwrap();
        assert_eq!(s.zones[i].midi, 57);
    }

    #[test]
    fn tie_shifts_the_lower_sample_up() {
        let s = set_of(&[60, 64], &[1]);
        let (i, r) = s.pick(62, 0.5).unwrap();
        assert_eq!(s.zones[i].midi, 60);
        assert!(r > 1.0);
    }

    #[test]
    fn velocity_picks_layer() {
        assert_eq!(layer_index(0.0, 4), 0);
        assert_eq!(layer_index(0.3, 4), 1);
        assert_eq!(layer_index(0.6, 4), 2);
        assert_eq!(layer_index(1.0, 4), 3);
        assert_eq!(layer_index(5.0, 4), 3);
        assert_eq!(layer_index(0.5, 1), 0);
        let s = set_of(&[60], &[2, 5, 9]);
        assert_eq!(s.zones[s.pick(60, 0.1).unwrap().0].layer, 2);
        assert_eq!(s.zones[s.pick(60, 0.5).unwrap().0].layer, 5);
        assert_eq!(s.zones[s.pick(60, 0.95).unwrap().0].layer, 9);
    }

    #[test]
    fn layers_are_thinned_evenly() {
        let all: Vec<u8> = (1..=16).collect();
        let k = choose_layers(&all, 4);
        assert_eq!(k.len(), 4);
        assert_eq!(k[0], 1);
        assert_eq!(*k.last().unwrap(), 16);
        assert_eq!(choose_layers(&[1, 2], 4), vec![1, 2]);
    }

    #[test]
    fn loads_a_generated_wav_folder() {
        let dir = std::env::temp_dir().join(format!("tonic_samples_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for (name, ch) in [("C4v1.wav", 1u16), ("C4v2.wav", 2), ("D#4v2.wav", 2)] {
            let spec = hound::WavSpec { channels: ch, sample_rate: 22050, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
            let mut w = hound::WavWriter::create(dir.join(name), spec).unwrap();
            for i in 0..2205 {
                let v = ((i as f32 * 0.1).sin() * 12000.0) as i16;
                for _ in 0..ch {
                    w.write_sample(v).unwrap();
                }
            }
            w.finalize().unwrap();
        }
        std::fs::write(dir.join("notes.txt"), "x").unwrap();
        let set = load_dir(&dir, &|_, _| {}).unwrap();
        assert_eq!(set.zones.len(), 3);
        assert_eq!(set.layers, vec![1, 2]);
        assert!(set.zones.iter().all(|z| z.sr == 22050 && z.frames() == 2205));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
