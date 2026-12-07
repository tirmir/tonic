//! Performance scoring: notes, timing evenness and dynamics. Pure logic, no UI.
//!
//! A play-through is described as one `Played` per expected onset. `evaluate` turns that into
//! a `Report` with three percentages and one plain-English tip.
//!
//! * NOTES    first-try accuracy.
//! * TIMING   inter-onset intervals versus the written rhythm. In wait mode the player sets the
//!            tempo, so intervals are compared at the player's own median tempo and pauses to
//!            read are ignored; if too little was played in time there is no timing score.
//!            In "in time" mode onsets are compared with the metronome grid.
//! * DYNAMICS velocity consistency (and the marked dynamic, if any). MIDI sources only.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    /// The step waits for the right note.
    Wait,
    /// Metronome count-in; the step does not wait.
    InTime,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dynamic {
    Pp,
    P,
    Mp,
    Mf,
    F,
    Ff,
}

impl Dynamic {
    pub fn parse(s: &str) -> Option<Dynamic> {
        Some(match s.trim().to_ascii_lowercase().as_str() {
            "pp" => Dynamic::Pp,
            "p" => Dynamic::P,
            "mp" => Dynamic::Mp,
            "mf" => Dynamic::Mf,
            "f" => Dynamic::F,
            "ff" => Dynamic::Ff,
            _ => return None,
        })
    }
    pub fn label(self) -> &'static str {
        match self {
            Dynamic::Pp => "pp",
            Dynamic::P => "p",
            Dynamic::Mp => "mp",
            Dynamic::Mf => "mf",
            Dynamic::F => "f",
            Dynamic::Ff => "ff",
        }
    }
    /// Typical normalised key velocity (0..1) for this marking.
    pub fn target(self) -> f32 {
        match self {
            Dynamic::Pp => 0.22,
            Dynamic::P => 0.35,
            Dynamic::Mp => 0.48,
            Dynamic::Mf => 0.60,
            Dynamic::F => 0.76,
            Dynamic::Ff => 0.90,
        }
    }
    /// Nearest marking for an average velocity.
    pub fn nearest(v: f32) -> Dynamic {
        [Dynamic::Pp, Dynamic::P, Dynamic::Mp, Dynamic::Mf, Dynamic::F, Dynamic::Ff]
            .into_iter()
            .min_by(|a, b| (a.target() - v).abs().partial_cmp(&(b.target() - v).abs()).unwrap())
            .unwrap()
    }
}

/// What happened at one expected onset.
#[derive(Clone, Debug)]
pub struct Played {
    /// Written position in beats (quarter = 1).
    pub start: f32,
    /// When the onset was played, in seconds on any common clock. `None` = missed.
    pub t: Option<f64>,
    /// Mean velocity 0..1 of the notes played here; `None` unless it came from MIDI.
    pub vel: Option<f32>,
    /// Wrong notes pressed before this onset was right.
    pub wrongs: u32,
    /// Right first time (no wrong notes, not missed).
    pub hit: bool,
}

#[derive(Clone, Debug)]
pub struct Ctx {
    pub bpm: f32,
    pub mode: Mode,
    /// Beats per bar; `None` when the score has no time signature.
    pub bar_len: Option<f32>,
    pub pickup: f32,
    pub target: Option<Dynamic>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    pub notes: u32,
    pub timing: Option<u32>,
    pub dynamics: Option<u32>,
    pub mode: Mode,
    pub tip: String,
}

impl Report {
    /// Mean of the available percentages, handy for a single headline number.
    pub fn overall(&self) -> u32 {
        let mut v = vec![self.notes];
        v.extend(self.timing);
        v.extend(self.dynamics);
        (v.iter().sum::<u32>() as f32 / v.len() as f32).round() as u32
    }
}

fn clamp01(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = v.len();
    if n == 0 {
        0.0
    } else if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    }
}

/// Score from an error in beats: no penalty inside `free`, zero at `zero`.
fn err_score(err: f32, free: f32, zero: f32) -> f32 {
    clamp01(1.0 - (err.abs() - free) / (zero - free))
}

struct Timing {
    pct: u32,
    /// (onset index at the start of the interval, signed error in beats; negative = early/rushed)
    ioi: Vec<(usize, f32)>,
}

fn timing(ctx: &Ctx, notes: &[Played]) -> Option<Timing> {
    let spb = 60.0 / ctx.bpm.max(20.0) as f64;
    match ctx.mode {
        Mode::InTime => {
            let pts: Vec<(usize, f32, f64)> = notes.iter().enumerate().filter_map(|(i, n)| n.t.map(|t| (i, n.start, t))).collect();
            if pts.len() < 3 {
                return None;
            }
            let mut offs: Vec<f64> = pts.iter().map(|&(_, s, t)| t - s as f64 * spb).collect();
            let off = median(&mut offs);
            let scores: Vec<f32> = pts.iter().map(|&(_, s, t)| err_score(((t - off - s as f64 * spb) / spb) as f32, 0.07, 0.40)).collect();
            let pct = (scores.iter().sum::<f32>() / scores.len() as f32 * 100.0).round() as u32;
            let mut ioi = Vec::new();
            for w in pts.windows(2) {
                if w[1].0 == w[0].0 + 1 {
                    ioi.push((w[0].0, ((w[1].2 - w[0].2) / spb) as f32 - (w[1].1 - w[0].1)));
                }
            }
            Some(Timing { pct, ioi })
        }
        Mode::Wait => {
            // consecutive played onsets with a positive written gap
            let mut pairs: Vec<(usize, f64, f32)> = Vec::new(); // (idx, actual secs, expected beats)
            for i in 0..notes.len().saturating_sub(1) {
                if let (Some(a), Some(b)) = (notes[i].t, notes[i + 1].t) {
                    let e = notes[i + 1].start - notes[i].start;
                    if e > 0.01 && b > a {
                        pairs.push((i, b - a, e));
                    }
                }
            }
            if pairs.len() < 3 {
                return None;
            }
            let mut ratios: Vec<f64> = pairs.iter().map(|&(_, a, e)| a / e as f64).collect();
            let m = median(&mut ratios);
            // drop hesitations: the player stopped to read, which wait mode allows
            let kept: Vec<&(usize, f64, f32)> = pairs.iter().filter(|&&(_, a, e)| a / e as f64 <= m * 1.8).collect();
            if kept.len() < 3 || kept.len() * 10 < pairs.len() * 6 {
                return None;
            }
            let ioi: Vec<(usize, f32)> = kept.iter().map(|&&(i, a, e)| (i, (a / m) as f32 - e)).collect();
            let scores: Vec<f32> = ioi.iter().map(|&(_, e)| err_score(e, 0.10, 0.55)).collect();
            let pct = (scores.iter().sum::<f32>() / scores.len() as f32 * 100.0).round() as u32;
            Some(Timing { pct, ioi })
        }
    }
}

struct Dyn {
    pct: u32,
    tip: Option<String>,
    mean: f32,
}

fn dynamics(ctx: &Ctx, notes: &[Played]) -> Option<Dyn> {
    let v: Vec<(usize, f32)> = notes.iter().enumerate().filter_map(|(i, n)| n.vel.map(|x| (i, x))).collect();
    if v.len() < 3 {
        return None;
    }
    let mean = v.iter().map(|x| x.1).sum::<f32>() / v.len() as f32;
    let var = v.iter().map(|x| (x.1 - mean).powi(2)).sum::<f32>() / v.len() as f32;
    let std = var.sqrt();
    let consistency = clamp01(1.0 - (std - 0.04) / 0.20);
    let mut matchq = 1.0;
    let mut tip = None;
    if let Some(t) = ctx.target {
        let d = mean - t.target();
        matchq = clamp01(1.0 - (d.abs() - 0.05) / 0.25);
        if d.abs() > 0.12 {
            let near = Dynamic::nearest(mean);
            tip = Some(if d > 0.0 {
                format!("This is marked {}: play it softer (you averaged about {}).", t.label(), near.label())
            } else {
                format!("This is marked {}: play it louder (you averaged about {}).", t.label(), near.label())
            });
        }
    }
    let pct = match ctx.target {
        Some(_) => (0.4 * consistency + 0.6 * matchq) * 100.0,
        None => consistency * 100.0,
    }
    .round() as u32;
    if tip.is_none() {
        // runs of notes far from the typical (median) loudness
        let mut vs: Vec<f64> = v.iter().map(|x| x.1 as f64).collect();
        let med = median(&mut vs) as f32;
        let flagged: Vec<bool> = v.iter().map(|x| (x.1 - med).abs() > 0.17).collect();
        let mut best: Option<(usize, usize)> = None; // (start, len) in v-index space
        let mut i = 0;
        while i < v.len() {
            if flagged[i] {
                let s = i;
                while i < v.len() && flagged[i] {
                    i += 1;
                }
                if best.map(|b| i - s > b.1).unwrap_or(true) {
                    best = Some((s, i - s));
                }
            } else {
                i += 1;
            }
        }
        if let Some((s, len)) = best {
            let a = v[s].0 + 1;
            let b = v[s + len - 1].0 + 1;
            tip = Some(if len == 1 {
                let louder = v[s].1 > med;
                format!("Note {} was much {} than the rest.", a, if louder { "louder" } else { "softer" })
            } else {
                format!("Notes {}\u{2013}{} were uneven in loudness.", a, b)
            });
        }
    }
    Some(Dyn { pct, tip, mean })
}

fn bar_of(ctx: &Ctx, start: f32) -> Option<usize> {
    let bl = ctx.bar_len?;
    if bl <= 0.0 || bl > 64.0 {
        return None;
    }
    let s = (start - ctx.pickup).max(0.0);
    Some((s / bl + 1e-4).floor() as usize + 1)
}

fn timing_tip(ctx: &Ctx, notes: &[Played], t: &Timing) -> Option<String> {
    if t.ioi.is_empty() {
        return None;
    }
    // group by bar (or by thirds of the piece when there are no bars)
    let mut groups: Vec<(usize, Vec<f32>, usize, usize)> = Vec::new(); // key, errs, first idx, last idx
    for &(i, e) in &t.ioi {
        let key = bar_of(ctx, notes[i].start).unwrap_or(i / 4);
        match groups.iter_mut().find(|g| g.0 == key) {
            Some(g) => {
                g.1.push(e);
                g.3 = i + 1;
            }
            None => groups.push((key, vec![e], i, i + 1)),
        }
    }
    let mean = |v: &Vec<f32>| v.iter().sum::<f32>() / v.len() as f32;
    let worst = groups.iter().filter(|g| g.1.len() >= 1).max_by(|a, b| mean(&a.1).abs().partial_cmp(&mean(&b.1).abs()).unwrap())?;
    let m = mean(&worst.1);
    if m.abs() >= 0.08 {
        let verb = if m < 0.0 { "rushed" } else { "dragged" };
        return Some(if ctx.bar_len.is_some() {
            format!("You {} bar {}. Count it out loud.", verb, worst.0)
        } else {
            format!("You {} around notes {}\u{2013}{}. Count it out loud.", verb, worst.2 + 1, worst.3 + 1)
        });
    }
    None
}

fn notes_tip(ctx: &Ctx, notes: &[Played]) -> Option<String> {
    let missed = notes.iter().filter(|n| n.t.is_none()).count();
    if missed > 0 && ctx.mode == Mode::InTime {
        return Some(format!("{} note{} slipped by. Lower the tempo until it feels easy.", missed, if missed == 1 { "" } else { "s" }));
    }
    let (i, w) = notes.iter().enumerate().max_by_key(|(_, n)| n.wrongs).map(|(i, n)| (i, n.wrongs))?;
    if w == 0 {
        return None;
    }
    let bar = bar_of(ctx, notes[i].start).filter(|_| ctx.bar_len.is_some());
    Some(match bar {
        Some(b) => format!("Note {} (bar {}) took {} {}. Look ahead and slow down there.", i + 1, b, w + 1, "tries"),
        None => format!("Note {} took {} tries. Look ahead and slow down there.", i + 1, w + 1),
    })
}

/// Turn a play-through into a report.
pub fn evaluate(ctx: &Ctx, notes: &[Played]) -> Report {
    let n = notes.len().max(1);
    let hits = notes.iter().filter(|p| p.hit).count();
    let notes_pct = (hits as f32 * 100.0 / n as f32).round() as u32;
    let tm = timing(ctx, notes);
    let dy = dynamics(ctx, notes);

    // candidate tips as (severity, text); the most severe wins
    let mut cands: Vec<(i32, String)> = Vec::new();
    if let Some(t) = notes_tip(ctx, notes) {
        cands.push((100 - notes_pct as i32, t));
    }
    if let Some(t) = &tm {
        let tip = timing_tip(ctx, notes, t).or_else(|| if t.pct < 70 { Some("Timing was uneven. Tap your foot to a steady beat.".to_string()) } else { None });
        if let Some(tip) = tip {
            cands.push((100 - t.pct as i32 + 5, tip));
        }
    }
    if let Some(d) = &dy {
        if let Some(tip) = d.tip.clone() {
            cands.push((100 - d.pct as i32, tip));
        }
    }
    cands.sort_by(|a, b| b.0.cmp(&a.0));
    let tip = match cands.first() {
        Some((sev, t)) if *sev >= 12 => t.clone(),
        _ => {
            if tm.is_none() && ctx.mode == Mode::Wait {
                "Clean notes. Switch on IN TIME to practise your rhythm with a click.".to_string()
            } else {
                "Even, steady playing. Try a slightly faster tempo.".to_string()
            }
        }
    };
    Report { notes: notes_pct, timing: tm.map(|t| t.pct), dynamics: dy.map(|d| d.pct), mode: ctx.mode, tip }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx(mode: Mode) -> Ctx {
        Ctx { bpm: 60.0, mode, bar_len: Some(4.0), pickup: 0.0, target: None }
    }

    /// Eight quarter notes with given times (seconds at 60 bpm => 1 s per beat).
    fn line(times: &[f64], vels: Option<&[f32]>) -> Vec<Played> {
        times
            .iter()
            .enumerate()
            .map(|(i, &t)| Played { start: i as f32, t: Some(t), vel: vels.map(|v| v[i]), wrongs: 0, hit: true })
            .collect()
    }

    #[test]
    fn perfect_in_time() {
        let t: Vec<f64> = (0..8).map(|i| 0.3 + i as f64).collect(); // constant latency is forgiven
        let r = evaluate(&ctx(Mode::InTime), &line(&t, None));
        assert_eq!(r.notes, 100);
        assert_eq!(r.timing, Some(100));
        assert_eq!(r.dynamics, None);
    }

    #[test]
    fn rushing_second_bar_is_named() {
        // bar 1 on the beat, bar 2 progressively early
        let t = [0.0, 1.0, 2.0, 3.0, 3.85, 4.65, 5.4, 6.1];
        let r = evaluate(&ctx(Mode::InTime), &line(&t, None));
        assert!(r.timing.unwrap() < 85, "{:?}", r);
        assert!(r.tip.contains("rushed bar 2"), "{}", r.tip);
    }

    #[test]
    fn dragging_is_named() {
        let t = [0.0, 1.0, 2.0, 3.0, 4.2, 5.5, 6.9, 8.4];
        let r = evaluate(&ctx(Mode::InTime), &line(&t, None));
        assert!(r.tip.contains("dragged bar 2"), "{}", r.tip);
    }

    #[test]
    fn wait_mode_ignores_pauses_and_tempo() {
        // steady 1.5 s per beat with one long read-pause: still scores well
        let t = [0.0, 1.5, 3.0, 4.5, 9.0, 10.5, 12.0, 13.5];
        let r = evaluate(&ctx(Mode::Wait), &line(&t, None));
        assert!(r.timing.unwrap() >= 90, "{:?}", r);
    }

    #[test]
    fn wait_mode_mostly_hesitating_gives_no_timing() {
        let t = [0.0, 2.0, 7.0, 8.0, 15.0, 17.0, 25.0, 26.0];
        let r = evaluate(&ctx(Mode::Wait), &line(&t, None));
        assert_eq!(r.timing, None);
        let few = line(&[0.0, 1.0], None);
        assert_eq!(evaluate(&ctx(Mode::Wait), &few).timing, None);
    }

    #[test]
    fn uneven_rhythm_scores_lower_than_even() {
        let even = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0];
        let ragged = [0.0, 0.6, 2.0, 2.5, 4.0, 5.4, 5.8, 7.0];
        let a = evaluate(&ctx(Mode::InTime), &line(&even, None)).timing.unwrap();
        let b = evaluate(&ctx(Mode::InTime), &line(&ragged, None)).timing.unwrap();
        assert!(a > b + 20, "{} {}", a, b);
    }

    #[test]
    fn dynamics_consistency_and_outliers() {
        let t: Vec<f64> = (0..8).map(|i| i as f64).collect();
        let flat = [0.6f32; 8];
        let r = evaluate(&ctx(Mode::InTime), &line(&t, Some(&flat)));
        assert_eq!(r.dynamics, Some(100));
        let bumpy = [0.6, 0.6, 0.95, 0.95, 0.95, 0.6, 0.6, 0.6];
        let r = evaluate(&ctx(Mode::InTime), &line(&t, Some(&bumpy)));
        assert!(r.dynamics.unwrap() < 80);
        assert!(r.tip.contains("Notes 3\u{2013}5 were uneven in loudness"), "{}", r.tip);
    }

    #[test]
    fn marked_dynamic_is_checked() {
        let t: Vec<f64> = (0..8).map(|i| i as f64).collect();
        let mut c = ctx(Mode::InTime);
        c.target = Some(Dynamic::P);
        let loud = line(&t, Some(&[0.8; 8]));
        let r = evaluate(&c, &loud);
        assert!(r.dynamics.unwrap() < 50, "{:?}", r);
        assert!(r.tip.contains("marked p") && r.tip.contains("softer"), "{}", r.tip);
        let soft = line(&t, Some(&[0.36; 8]));
        assert!(evaluate(&c, &soft).dynamics.unwrap() >= 95);
    }

    #[test]
    fn non_midi_has_no_dynamics_and_no_penalty() {
        let t: Vec<f64> = (0..8).map(|i| i as f64).collect();
        let r = evaluate(&ctx(Mode::InTime), &line(&t, None));
        assert_eq!(r.dynamics, None);
        assert_eq!(r.overall(), 100);
    }

    #[test]
    fn wrong_notes_reduce_notes_and_drive_tip() {
        let t: Vec<f64> = (0..8).map(|i| i as f64).collect();
        let mut p = line(&t, None);
        p[4].hit = false;
        p[4].wrongs = 3;
        let r = evaluate(&ctx(Mode::InTime), &p);
        assert_eq!(r.notes, 88);
        assert!(r.tip.contains("Note 5"), "{}", r.tip);
    }

    #[test]
    fn missed_notes_in_time() {
        let t: Vec<f64> = (0..8).map(|i| i as f64).collect();
        let mut p = line(&t, None);
        for i in [2, 3, 6] {
            p[i].t = None;
            p[i].hit = false;
        }
        let r = evaluate(&ctx(Mode::InTime), &p);
        assert_eq!(r.notes, 63);
        assert!(r.tip.contains("3 notes slipped"), "{}", r.tip);
    }

    #[test]
    fn nearest_dynamic() {
        assert_eq!(Dynamic::nearest(0.33), Dynamic::P);
        assert_eq!(Dynamic::nearest(0.95), Dynamic::Ff);
        assert_eq!(Dynamic::parse("MF"), Some(Dynamic::Mf));
    }
}
