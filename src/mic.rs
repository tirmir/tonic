//! Microphone capture for the SING meter (cpal input stream) and the macOS permission check.
//! The stream only exists while a `Mic` value is alive: drop it and the microphone stops.

use crate::pitch::{self, Pitch};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

const KEEP: usize = 16384;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Permission {
    Granted,
    Denied,
    NotDetermined,
    Unknown,
}

/// Microphone authorisation as macOS reports it (always `Unknown` elsewhere).
#[cfg(target_os = "macos")]
pub fn permission() -> Permission {
    use objc2::msg_send;
    use objc2::runtime::AnyClass;
    use objc2_foundation::NSString;
    #[link(name = "AVFoundation", kind = "framework")]
    extern "C" {}
    let Some(cls) = AnyClass::get(c"AVCaptureDevice") else { return Permission::Unknown };
    let media = NSString::from_str("soun");
    // AVAuthorizationStatus: 0 not determined, 1 restricted, 2 denied, 3 authorized
    let st: isize = unsafe { msg_send![cls, authorizationStatusForMediaType: &*media] };
    match st {
        0 => Permission::NotDetermined,
        1 | 2 => Permission::Denied,
        3 => Permission::Granted,
        _ => Permission::Unknown,
    }
}

#[cfg(not(target_os = "macos"))]
pub fn permission() -> Permission {
    Permission::Unknown
}

pub const DENIED_HINT: &str = "MICROPHONE ACCESS IS OFF. ENABLE TONIC IN SYSTEM SETTINGS → PRIVACY & SECURITY → MICROPHONE, THEN TURN SING OFF AND ON";

pub struct Mic {
    _stream: cpal::Stream,
    buf: Arc<Mutex<VecDeque<f32>>>,
    sr: f32,
    failed: Arc<AtomicBool>,
    /// Peak of the latest callback in thousandths, to tell a silent (blocked) input from a quiet room.
    peak: Arc<AtomicU32>,
    nonzero: Arc<AtomicBool>,
    started: std::time::Instant,
}

impl Mic {
    pub fn start() -> Result<Mic, String> {
        if permission() == Permission::Denied {
            return Err(DENIED_HINT.to_string());
        }
        let host = cpal::default_host();
        let device = host.default_input_device().ok_or("NO MICROPHONE FOUND")?;
        let supported = device.default_input_config().map_err(|e| format!("MICROPHONE ERROR: {e}"))?;
        let fmt = supported.sample_format();
        let config: cpal::StreamConfig = supported.into();
        let sr = config.sample_rate as f32;
        let ch = (config.channels as usize).max(1);
        let buf = Arc::new(Mutex::new(VecDeque::with_capacity(KEEP + 4096)));
        let failed = Arc::new(AtomicBool::new(false));
        let peak = Arc::new(AtomicU32::new(0));
        let nonzero = Arc::new(AtomicBool::new(false));
        let push = {
            let buf = buf.clone();
            let peak = peak.clone();
            let nonzero = nonzero.clone();
            move |mono: &mut dyn Iterator<Item = f32>| {
                let mut pk = 0.0f32;
                if let Ok(mut b) = buf.lock() {
                    for s in mono {
                        pk = pk.max(s.abs());
                        b.push_back(s);
                    }
                    while b.len() > KEEP {
                        b.pop_front();
                    }
                }
                if pk > 0.0 {
                    nonzero.store(true, Ordering::Relaxed);
                }
                peak.store((pk * 1000.0) as u32, Ordering::Relaxed);
            }
        };
        let ferr = failed.clone();
        let err_cb = move |e| {
            eprintln!("Tonic mic error: {e}");
            ferr.store(true, Ordering::Relaxed);
        };
        let stream = match fmt {
            cpal::SampleFormat::F32 => {
                device.build_input_stream(config, move |d: &[f32], _| push(&mut d.chunks(ch).map(|c| c[0])), err_cb, None)
            }
            cpal::SampleFormat::I16 => {
                device.build_input_stream(config, move |d: &[i16], _| push(&mut d.chunks(ch).map(|c| c[0] as f32 / 32768.0)), err_cb, None)
            }
            other => return Err(format!("UNSUPPORTED MICROPHONE FORMAT {other:?}")),
        }
        .map_err(|e| format!("MICROPHONE ERROR: {e}"))?;
        stream.play().map_err(|e| format!("MICROPHONE ERROR: {e}"))?;
        Ok(Mic { _stream: stream, buf, sr, failed, peak, nonzero, started: std::time::Instant::now() })
    }

    /// Latest voiced pitch in the last ~50 ms of audio, if any.
    pub fn pitch(&self) -> Option<Pitch> {
        let n = pitch::window_len(self.sr).max(2048);
        let win: Vec<f32> = {
            let b = self.buf.lock().ok()?;
            if b.len() < n {
                return None;
            }
            b.iter().skip(b.len() - n).copied().collect()
        };
        let p = pitch::detect(&win, self.sr)?;
        (p.clarity >= 0.8).then_some(p)
    }

    /// Input level 0..1 of the latest block (for a tiny level indicator).
    pub fn level(&self) -> f32 {
        (self.peak.load(Ordering::Relaxed) as f32 / 1000.0).min(1.0)
    }

    /// A problem worth telling the user about: stream failure, or a mic that has only ever
    /// delivered digital silence (what macOS gives an app that was refused access).
    pub fn problem(&self) -> Option<String> {
        if self.failed.load(Ordering::Relaxed) {
            return Some("THE MICROPHONE STOPPED. CHECK THE INPUT DEVICE, THEN TURN SING OFF AND ON".to_string());
        }
        if !self.nonzero.load(Ordering::Relaxed) && self.started.elapsed().as_secs_f32() > 1.5 {
            return Some(DENIED_HINT.to_string());
        }
        None
    }
}
