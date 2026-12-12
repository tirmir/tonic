//! Monophonic pitch detection (YIN) for the SING meter. Pure logic, no audio I/O.
//!
//! `detect` takes a window of mono samples and returns the fundamental in Hz with a
//! clarity value (1 = perfectly periodic). Helpers turn a frequency into a MIDI number,
//! a note name and "cents off" a target note, ignoring the octave (people sing an octave
//! lower or higher than the piano, and that is fine).

/// Lowest and highest fundamental we look for (a low male voice up to a high female one).
pub const FMIN: f32 = 70.0;
pub const FMAX: f32 = 1100.0;
/// YIN absolute threshold: lower is stricter.
const THRESH: f32 = 0.15;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pitch {
    pub hz: f32,
    /// 0..1, how periodic the window is.
    pub clarity: f32,
}

/// Window length that fits at least two periods of `FMIN` at this sample rate.
pub fn window_len(sr: f32) -> usize {
    ((sr / FMIN) * 2.0).ceil() as usize + 16
}

/// YIN pitch estimate. Returns `None` for silence, noise or too short a window.
pub fn detect(samples: &[f32], sr: f32) -> Option<Pitch> {
    let tau_max = (sr / FMIN) as usize;
    let tau_min = ((sr / FMAX) as usize).max(2);
    let w = samples.len().checked_sub(tau_max + 1)?;
    if w < 64 || tau_max <= tau_min + 2 {
        return None;
    }
    let energy: f32 = samples[..w].iter().map(|x| x * x).sum::<f32>() / w as f32;
    if energy < 1e-7 {
        return None;
    }
    // difference function
    let mut d = vec![0.0f32; tau_max + 1];
    for (tau, slot) in d.iter_mut().enumerate().skip(1) {
        let mut s = 0.0f32;
        for i in 0..w {
            let x = samples[i] - samples[i + tau];
            s += x * x;
        }
        *slot = s;
    }
    // cumulative mean normalised difference
    let mut cm = vec![1.0f32; tau_max + 1];
    let mut run = 0.0f32;
    for tau in 1..=tau_max {
        run += d[tau];
        cm[tau] = if run > 0.0 { d[tau] * tau as f32 / run } else { 1.0 };
    }
    // first dip below the threshold, walked down to its local minimum
    let mut tau = tau_min;
    let mut found = None;
    while tau < tau_max {
        if cm[tau] < THRESH {
            while tau + 1 < tau_max && cm[tau + 1] < cm[tau] {
                tau += 1;
            }
            found = Some(tau);
            break;
        }
        tau += 1;
    }
    let t = match found {
        Some(t) => t,
        None => {
            // no clear dip: accept the global minimum only if it is reasonably periodic
            let (t, v) = (tau_min..tau_max).map(|t| (t, cm[t])).min_by(|a, b| a.1.partial_cmp(&b.1).unwrap())?;
            if v > 0.35 {
                return None;
            }
            t
        }
    };
    // parabolic interpolation around the minimum
    let better = if t > 1 && t < tau_max {
        let (a, b, c) = (cm[t - 1], cm[t], cm[t + 1]);
        let den = a - 2.0 * b + c;
        if den.abs() > 1e-9 {
            t as f32 + 0.5 * (a - c) / den
        } else {
            t as f32
        }
    } else {
        t as f32
    };
    let hz = sr / better;
    if !(FMIN * 0.9..=FMAX * 1.1).contains(&hz) {
        return None;
    }
    Some(Pitch { hz, clarity: (1.0 - cm[t]).clamp(0.0, 1.0) })
}

/// Fractional MIDI number of a frequency (A4 = 440 Hz = 69).
pub fn hz_to_midi(hz: f32) -> f32 {
    69.0 + 12.0 * (hz / 440.0).log2()
}

pub fn midi_to_hz(m: f32) -> f32 {
    440.0 * 2f32.powf((m - 69.0) / 12.0)
}

/// Signed cents from `target_midi` to `hz`, folded into -600..=600 so the octave is ignored.
pub fn cents_off_ignoring_octave(hz: f32, target_midi: f32) -> f32 {
    let diff = (hz_to_midi(hz) - target_midi) * 100.0;
    let folded = diff.rem_euclid(1200.0);
    if folded > 600.0 {
        folded - 1200.0
    } else {
        folded
    }
}

/// Nearest semitone (MIDI number, unfolded) and the cents the pitch is away from it.
pub fn nearest_note(hz: f32) -> (i32, f32) {
    let m = hz_to_midi(hz);
    let n = m.round();
    (n as i32, (m - n) * 100.0)
}

/// Running tally for the "% in tune" figure.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Tally {
    pub voiced: u32,
    pub good: u32,
}

impl Tally {
    pub fn add(&mut self, good: bool) {
        self.voiced += 1;
        if good {
            self.good += 1;
        }
    }
    /// Percentage, or `None` before enough voiced frames were heard.
    pub fn percent(&self) -> Option<u32> {
        if self.voiced < 8 {
            None
        } else {
            Some((self.good as f32 * 100.0 / self.voiced as f32).round() as u32)
        }
    }
}

/// How close (cents) counts as "in tune" when singing.
pub const IN_TUNE_CENTS: f32 = 35.0;

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f32 = 44100.0;

    fn tone(hz: f32, harmonics: &[f32], n: usize) -> Vec<f32> {
        (0..n)
            .map(|i| {
                let t = i as f32 / SR;
                let mut s = (2.0 * std::f32::consts::PI * hz * t).sin();
                for (k, a) in harmonics.iter().enumerate() {
                    s += a * (2.0 * std::f32::consts::PI * hz * (k as f32 + 2.0) * t).sin();
                }
                0.4 * s
            })
            .collect()
    }

    fn cents(a: f32, b: f32) -> f32 {
        1200.0 * (a / b).log2()
    }

    #[test]
    fn sine_waves_within_ten_cents() {
        for hz in [100.0, 110.0, 146.83, 196.0, 261.63, 329.63, 440.0, 523.25, 659.26, 784.0, 880.0, 1000.0] {
            let s = tone(hz, &[], window_len(SR).max(3000));
            let p = detect(&s, SR).unwrap_or_else(|| panic!("no pitch at {hz}"));
            assert!(cents(p.hz, hz).abs() < 10.0, "{hz}: got {}", p.hz);
            assert!(p.clarity > 0.8);
        }
    }

    #[test]
    fn no_octave_errors_with_strong_overtones() {
        // a voice-like tone: strong 2nd and 3rd harmonics must not read an octave or a twelfth up
        for hz in [100.0, 130.81, 220.0, 330.0, 440.0] {
            let s = tone(hz, &[0.9, 0.6, 0.3], window_len(SR).max(3000));
            let p = detect(&s, SR).unwrap();
            assert!(cents(p.hz, hz).abs() < 15.0, "{hz}: got {}", p.hz);
        }
        // weak fundamental, strong 2nd harmonic: still the fundamental (YIN looks at periodicity)
        let s: Vec<f32> = (0..3000)
            .map(|i| {
                let t = i as f32 / SR;
                0.3 * (2.0 * std::f32::consts::PI * 200.0 * t).sin() + 0.35 * (2.0 * std::f32::consts::PI * 400.0 * t).sin()
            })
            .collect();
        let p = detect(&s, SR).unwrap();
        assert!(cents(p.hz, 200.0).abs() < 15.0, "got {}", p.hz);
    }

    #[test]
    fn silence_and_noise_are_unvoiced() {
        assert!(detect(&vec![0.0; 3000], SR).is_none());
        let mut seed = 12345u32;
        let noise: Vec<f32> = (0..3000)
            .map(|_| {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                ((seed >> 8) as f32 / 8_388_608.0 - 1.0) * 0.3
            })
            .collect();
        assert!(detect(&noise, SR).map(|p| p.clarity < 0.75).unwrap_or(true));
        assert!(detect(&[0.1; 20], SR).is_none());
    }

    #[test]
    fn other_sample_rate() {
        let sr = 48000.0;
        let s: Vec<f32> = (0..3200).map(|i| 0.4 * (2.0 * std::f32::consts::PI * 311.13 * i as f32 / sr).sin()).collect();
        let p = detect(&s, sr).unwrap();
        assert!(cents(p.hz, 311.13).abs() < 10.0);
    }

    #[test]
    fn cents_ignore_octave() {
        // A3 sung against an A4 target is perfect
        assert!(cents_off_ignoring_octave(220.0, 69.0).abs() < 0.01);
        assert!(cents_off_ignoring_octave(880.0, 69.0).abs() < 0.01);
        // 30 cents sharp, two octaves down
        let hz = 110.0 * 2f32.powf(0.3 / 12.0);
        assert!((cents_off_ignoring_octave(hz, 69.0) - 30.0).abs() < 0.1);
        let hz = 440.0 * 2f32.powf(-0.4 / 12.0);
        assert!((cents_off_ignoring_octave(hz, 69.0) + 40.0).abs() < 0.1);
        // a tritone away folds to +-600
        assert!(cents_off_ignoring_octave(midi_to_hz(75.0), 69.0).abs() > 590.0);
    }

    #[test]
    fn note_and_tally() {
        assert_eq!(nearest_note(440.0).0, 69);
        let (n, c) = nearest_note(midi_to_hz(60.2));
        assert_eq!(n, 60);
        assert!((c - 20.0).abs() < 0.5);
        let mut t = Tally::default();
        assert!(t.percent().is_none());
        for i in 0..10 {
            t.add(i < 7);
        }
        assert_eq!(t.percent(), Some(70));
    }
}
