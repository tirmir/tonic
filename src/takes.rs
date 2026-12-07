//! Record & playback on the Piano screen: takes, piano roll, saving and .mid export.

use crate::app::App;
use crate::audio::{Action, Audio};
use crate::midifile::{self, MidiNote, Pedal};
use crate::theme::{self, caption, caption_col, pal, Pill, PillKind};
use eframe::egui::{self, Align2, CornerRadius, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct TNote {
    /// Seconds from the start of the take.
    pub t: f64,
    pub dur: f64,
    pub midi: u8,
    pub vel: f32,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Take {
    pub id: String,
    pub name: String,
    pub created: String,
    pub bpm: f32,
    pub notes: Vec<TNote>,
    /// (seconds, pedal down)
    pub pedal: Vec<(f64, bool)>,
}

impl Take {
    pub fn duration(&self) -> f64 {
        let n = self.notes.iter().map(|n| n.t + n.dur).fold(0.0, f64::max);
        let p = self.pedal.last().map(|p| p.0).unwrap_or(0.0);
        n.max(p)
    }

    /// Time the sustain pedal is next released at or after `t` (or `t` if it is up).
    fn pedal_release_after(&self, t: f64) -> f64 {
        let mut down = false;
        for &(pt, d) in &self.pedal {
            if pt <= t {
                down = d;
            } else if down && !d {
                return pt;
            }
        }
        if down {
            self.duration()
        } else {
            t
        }
    }

    /// Sequencer events (the synth sequencer has no pedal, so the pedal lengthens the notes).
    pub fn events(&self) -> Vec<(f64, Action)> {
        let mut ev = Vec::new();
        for n in &self.notes {
            ev.push((n.t, Action::On(n.midi, n.vel.clamp(0.05, 1.0))));
            let off = self.pedal_release_after(n.t + n.dur).max(n.t + n.dur);
            ev.push((off, Action::Off(n.midi)));
        }
        let end = ev.iter().map(|e| e.0).fold(0.0, f64::max);
        ev.push((end + 0.6, Action::End));
        ev
    }

    pub fn active_at(&self, t: f64) -> Vec<u8> {
        self.notes.iter().filter(|n| n.t <= t && t < n.t + n.dur.max(0.12)).map(|n| n.midi).collect()
    }

    pub fn to_midi(&self) -> Vec<u8> {
        let bps = self.bpm as f64 / 60.0;
        let notes: Vec<MidiNote> = self
            .notes
            .iter()
            .map(|n| MidiNote { start: n.t * bps, dur: n.dur * bps, midi: n.midi, vel: ((n.vel * 127.0).round() as i32).clamp(1, 127) as u8 })
            .collect();
        let pedal: Vec<Pedal> = self.pedal.iter().map(|&(t, d)| Pedal { at: t * bps, down: d }).collect();
        midifile::write_smf(self.bpm, (4, 4), &self.name, &notes, &pedal)
    }
}

struct Rec {
    t0: Instant,
    open: HashMap<u8, (f64, f32)>,
    notes: Vec<TNote>,
    pedal: Vec<(f64, bool)>,
    pedal_on: bool,
    metro: bool,
}

impl Rec {
    fn secs(&self, at: Instant) -> f64 {
        at.saturating_duration_since(self.t0).as_secs_f64()
    }
    fn snapshot(&self) -> Take {
        let now = self.t0.elapsed().as_secs_f64();
        let mut notes = self.notes.clone();
        for (&m, &(t, v)) in &self.open {
            notes.push(TNote { t, dur: (now - t).max(0.05), midi: m, vel: v });
        }
        Take { notes, pedal: self.pedal.clone(), bpm: 100.0, ..Default::default() }
    }
}

pub struct RecState {
    rec: Option<Rec>,
    pub takes: Vec<Take>,
    pub sel: Option<usize>,
    pub metro: bool,
    pub bpm: f32,
    play: Option<Instant>,
    pub exported: Option<PathBuf>,
    pub msg: Option<String>,
    confirm_clear: bool,
    loaded: bool,
}

impl Default for RecState {
    fn default() -> Self {
        RecState { rec: None, takes: vec![], sel: None, metro: false, bpm: 100.0, play: None, exported: None, msg: None, confirm_clear: false, loaded: false }
    }
}

fn takes_dir() -> Option<PathBuf> {
    let home = std::env::var("HOME").ok()?;
    Some(PathBuf::from(home).join("Library/Application Support/Tonic/takes"))
}

/// (file-safe stamp "20260101-120000", pretty "2026-01-01 12:00")
pub fn stamps() -> (String, String) {
    unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        (
            format!("{:04}{:02}{:02}-{:02}{:02}{:02}", tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday, tm.tm_hour, tm.tm_min, tm.tm_sec),
            format!("{:04}-{:02}-{:02} {:02}:{:02}", tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday, tm.tm_hour, tm.tm_min),
        )
    }
}

pub fn tilde(p: &std::path::Path) -> String {
    let s = p.display().to_string();
    match std::env::var("HOME") {
        Ok(h) if s.starts_with(&h) => format!("~{}", &s[h.len()..]),
        _ => s,
    }
}

fn clock(secs: f64) -> String {
    let s = secs.max(0.0) as u32;
    format!("{:02}:{:02}", s / 60, s % 60)
}

impl RecState {
    pub fn is_recording(&self) -> bool {
        self.rec.is_some()
    }
    pub fn is_playing(&self) -> bool {
        self.play.is_some()
    }

    pub fn load(&mut self) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        let Some(dir) = takes_dir() else { return };
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        let mut v: Vec<Take> = rd
            .flatten()
            .filter(|e| e.path().extension().map(|x| x == "json").unwrap_or(false))
            .filter_map(|e| std::fs::read_to_string(e.path()).ok())
            .filter_map(|s| serde_json::from_str::<Take>(&s).ok())
            .collect();
        v.sort_by(|a, b| a.id.cmp(&b.id));
        self.takes = v;
        self.sel = self.takes.len().checked_sub(1);
    }

    /// Snapshot scenes: one demo take, nothing read from or written to disk.
    pub fn load_demo(&mut self) {
        self.loaded = true;
        self.takes = vec![demo_take()];
        self.sel = Some(0);
        self.exported = Some(PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("Music/Tonic/tonic-take-1-20261207-210500.mid"));
    }

    pub fn note(&mut self, midi: u8, down: bool, vel: f32, at: Instant) {
        let Some(r) = &mut self.rec else { return };
        let t = r.secs(at);
        if down {
            if let Some((t0, v)) = r.open.remove(&midi) {
                r.notes.push(TNote { t: t0, dur: (t - t0).max(0.03), midi, vel: v });
            }
            r.open.insert(midi, (t, vel.clamp(0.05, 1.0)));
        } else if let Some((t0, v)) = r.open.remove(&midi) {
            r.notes.push(TNote { t: t0, dur: (t - t0).max(0.03), midi, vel: v });
        }
    }

    pub fn sustain(&mut self, on: bool) {
        let Some(r) = &mut self.rec else { return };
        if r.pedal_on != on {
            r.pedal_on = on;
            let t = r.t0.elapsed().as_secs_f64();
            r.pedal.push((t, on));
        }
    }

    pub fn start(&mut self, audio: &Audio, sustain_now: bool) {
        self.stop_play(audio);
        self.exported = None;
        self.msg = None;
        self.confirm_clear = false;
        if self.metro {
            audio.metronome_start(60.0 / self.bpm as f64, 4);
        }
        let mut r = Rec { t0: Instant::now(), open: HashMap::new(), notes: vec![], pedal: vec![], pedal_on: false, metro: self.metro };
        if sustain_now {
            r.pedal_on = true;
            r.pedal.push((0.0, true));
        }
        self.rec = Some(r);
    }

    /// Finish recording. Returns the new take's index when something was played.
    pub fn stop(&mut self, audio: &Audio, save: bool) {
        let Some(mut r) = self.rec.take() else { return };
        if r.metro {
            audio.metronome_stop();
        }
        let now = r.t0.elapsed().as_secs_f64();
        let open: Vec<(u8, (f64, f32))> = r.open.drain().collect();
        for (m, (t, v)) in open {
            r.notes.push(TNote { t, dur: (now - t).max(0.05), midi: m, vel: v });
        }
        if r.notes.is_empty() {
            self.msg = Some("NOTHING WAS PLAYED. TRY AGAIN".to_string());
            return;
        }
        r.notes.sort_by(|a, b| a.t.partial_cmp(&b.t).unwrap().then(a.midi.cmp(&b.midi)));
        let mut pedal = r.pedal;
        if pedal.last().map(|p| p.1).unwrap_or(false) {
            pedal.push((now, false));
        }
        // without a click, drop the silence before the first note
        let shift = if r.metro { 0.0 } else { (r.notes[0].t - 0.15).max(0.0) };
        for n in &mut r.notes {
            n.t -= shift;
        }
        let pedal: Vec<(f64, bool)> = pedal.into_iter().map(|(t, d)| ((t - shift).max(0.0), d)).collect();
        let n = self.takes.iter().filter_map(|t| t.name.strip_prefix("TAKE ").and_then(|x| x.parse::<u32>().ok())).max().unwrap_or(0) + 1;
        let (id, pretty) = stamps();
        let take = Take { id, name: format!("TAKE {}", n), created: pretty, bpm: self.bpm, notes: r.notes, pedal };
        if save {
            save_take(&take);
        }
        self.takes.push(take);
        self.sel = Some(self.takes.len() - 1);
    }

    pub fn play(&mut self, audio: &Audio) {
        if let Some(t) = self.sel.and_then(|i| self.takes.get(i)) {
            audio.play_events(t.events());
            self.play = Some(Instant::now());
        }
    }

    pub fn stop_play(&mut self, audio: &Audio) {
        if self.play.take().is_some() {
            audio.stop();
        }
    }

    /// Notes sounding right now during playback (to light the keyboard).
    pub fn playing_notes(&mut self, audio: &Audio) -> Vec<u8> {
        let Some(t0) = self.play else { return vec![] };
        if !audio.seq_active() && t0.elapsed().as_secs_f32() > 0.3 {
            self.play = None;
            return vec![];
        }
        match self.sel.and_then(|i| self.takes.get(i)) {
            Some(t) => t.active_at(t0.elapsed().as_secs_f64()),
            None => vec![],
        }
    }

    pub fn delete_selected(&mut self, audio: &Audio) {
        self.stop_play(audio);
        if let Some(i) = self.sel {
            if i < self.takes.len() {
                let t = self.takes.remove(i);
                if let Some(dir) = takes_dir() {
                    let _ = std::fs::remove_file(dir.join(format!("{}.json", t.id)));
                }
            }
        }
        self.sel = self.takes.len().checked_sub(1);
        self.exported = None;
    }
}

fn save_take(t: &Take) {
    let Some(dir) = takes_dir() else { return };
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(s) = serde_json::to_string_pretty(t) {
        let _ = std::fs::write(dir.join(format!("{}.json", t.id)), s);
    }
}

/// A short demo take for snapshots.
pub fn demo_take() -> Take {
    let mut notes = vec![];
    let mel = [(64u8, 0.0, 0.45, 0.62f32), (67, 0.5, 0.45, 0.70), (72, 1.0, 0.9, 0.82), (71, 2.0, 0.45, 0.66), (67, 2.5, 0.45, 0.60), (64, 3.0, 0.9, 0.74), (62, 4.0, 0.45, 0.58), (65, 4.5, 0.45, 0.64), (69, 5.0, 0.45, 0.70), (67, 5.5, 1.6, 0.86)];
    for (m, t, d, v) in mel {
        notes.push(TNote { t, dur: d, midi: m, vel: v });
    }
    for (m, t, d, v) in [(48u8, 0.0, 1.9, 0.5f32), (55, 0.0, 1.9, 0.45), (43, 2.0, 1.9, 0.5), (50, 2.0, 1.9, 0.45), (41, 4.0, 1.9, 0.52), (48, 4.0, 3.0, 0.45)] {
        notes.push(TNote { t, dur: d, midi: m, vel: v });
    }
    notes.sort_by(|a, b| a.t.partial_cmp(&b.t).unwrap());
    Take { id: "demo".into(), name: "TAKE 1".into(), created: "2026-12-07 21:04".into(), bpm: 100.0, notes, pedal: vec![(0.0, true), (1.9, false), (2.0, true), (3.9, false), (4.0, true), (7.1, false)] }
}

// ------------------------------------------------------------------ piano roll

pub fn piano_roll(ui: &mut Ui, take: Option<&Take>, height: f32, playhead: Option<f64>, live: bool) {
    let p = pal();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, CornerRadius::same(12), p.surface);
    theme::dot_grid(&painter, rect.shrink(1.0), 16.0);
    painter.rect_stroke(rect, CornerRadius::same(12), Stroke::new(1.0, p.line), StrokeKind::Inside);
    let Some(t) = take.filter(|t| !t.notes.is_empty()) else {
        let msg = if live { "LISTENING. PLAY SOMETHING" } else { "NOTHING RECORDED YET. PRESS REC AND PLAY" };
        theme::paint_label(&painter, rect.center(), Align2::CENTER_CENTER, msg, 11.0, p.muted);
        return;
    };
    let inner = rect.shrink2(Vec2::new(16.0, 14.0));
    let axis_h = 16.0;
    let pedal_h = 5.0;
    let roll = Rect::from_min_max(inner.min, Pos2::new(inner.right(), inner.bottom() - axis_h - pedal_h - 4.0));
    let total = t.duration().max(if live { 8.0 } else { 3.0 }) + if live { 0.0 } else { 0.25 };
    let lo = t.notes.iter().map(|n| n.midi).min().unwrap_or(60).saturating_sub(1);
    let hi = t.notes.iter().map(|n| n.midi).max().unwrap_or(72) + 1;
    let (lo, hi) = if hi - lo < 14 { (lo.saturating_sub((14 - (hi - lo)) / 2), lo.saturating_sub((14 - (hi - lo)) / 2) + 14) } else { (lo, hi) };
    let rows = (hi - lo + 1) as f32;
    let rh = roll.height() / rows;
    let x_of = |s: f64| roll.left() + (s / total) as f32 * roll.width();
    let y_of = |m: u8| roll.bottom() - (m.saturating_sub(lo) as f32 + 1.0) * rh;
    // octave guides
    for m in lo..=hi {
        if m % 12 == 0 {
            let y = y_of(m) + rh;
            painter.line_segment([Pos2::new(roll.left(), y), Pos2::new(roll.right(), y)], Stroke::new(1.0, p.line));
            theme::paint_label(&painter, Pos2::new(roll.left() + 2.0, y - 7.0), Align2::LEFT_CENTER, &format!("C{}", m / 12 - 1), 8.5, p.muted);
        }
    }
    // beats
    let spb = 60.0 / t.bpm.max(20.0) as f64;
    let mut b = 0.0;
    while b < total {
        let x = x_of(b);
        painter.line_segment([Pos2::new(x, roll.top()), Pos2::new(x, roll.bottom())], Stroke::new(1.0, p.line.gamma_multiply(0.55)));
        b += spb * 4.0;
    }
    // notes
    for n in &t.notes {
        let x0 = x_of(n.t);
        let x1 = x_of(n.t + n.dur).max(x0 + 3.0);
        let y = y_of(n.midi);
        let r = Rect::from_min_max(Pos2::new(x0, y + 0.5), Pos2::new(x1, y + rh - 0.5));
        let on = playhead.map(|h| h >= n.t && h < n.t + n.dur.max(0.12)).unwrap_or(false);
        let col = if on { p.accent } else { p.text.gamma_multiply(0.38 + 0.62 * n.vel.clamp(0.0, 1.0)) };
        painter.rect_filled(r, CornerRadius::same((rh / 2.0).min(4.0) as u8), col);
    }
    // sustain pedal strip
    let py = roll.bottom() + 4.0;
    let mut down_at: Option<f64> = None;
    let strip = |a: f64, b: f64| {
        let r = Rect::from_min_max(Pos2::new(x_of(a), py), Pos2::new(x_of(b).max(x_of(a) + 2.0), py + pedal_h));
        painter.rect_filled(r, CornerRadius::same(2), p.muted);
    };
    for &(pt, d) in &t.pedal {
        if d {
            down_at = Some(pt);
        } else if let Some(a) = down_at.take() {
            strip(a, pt);
        }
    }
    if let Some(a) = down_at {
        strip(a, total);
    }
    theme::paint_label(&painter, Pos2::new(roll.right(), py + pedal_h + 8.0), Align2::RIGHT_CENTER, "SUSTAIN  ▬", 8.5, p.muted);
    // time axis
    let step = if total > 40.0 { 10.0 } else if total > 16.0 { 5.0 } else { 2.0 };
    let mut s = 0.0;
    while s <= total {
        theme::paint_label(&painter, Pos2::new(x_of(s), roll.bottom() + pedal_h + 12.0), Align2::LEFT_CENTER, &clock(s), 8.5, p.muted);
        s += step;
    }
    if let Some(h) = playhead {
        let x = x_of(h.min(total));
        painter.line_segment([Pos2::new(x, roll.top() - 4.0), Pos2::new(x, roll.bottom())], Stroke::new(1.5, p.accent));
        painter.circle_filled(Pos2::new(x, roll.top() - 4.0), 3.0, p.accent);
    }
}

// ------------------------------------------------------------------ UI

impl App {
    pub fn rec_stop(&mut self) {
        let save = !self.progress.dry;
        self.rec.stop(&self.audio, save);
        self.rec.stop_play(&self.audio);
    }

    pub fn piano_record(&mut self, ui: &mut Ui) {
        let p = pal();
        self.rec.load();
        let recording = self.rec.is_recording();
        let playing = self.rec.is_playing();
        let has_sel = self.rec.sel.is_some();
        let mut act_rec = false;
        let mut act_play = false;
        let mut act_clear = false;
        let mut confirm_yes = false;
        let mut confirm_no = false;
        let mut export_idx: Option<usize> = None;
        let mut select: Option<usize> = None;
        let mut metro_toggle = false;
        let mut bpm_delta = 0.0f32;
        let held = self.input.held_notes();
        let chord = crate::music::detect(&held);

        theme::card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if recording {
                    if Pill::new("■ STOP").kind(PillKind::Accent).show(ui).clicked() {
                        act_rec = true;
                    }
                } else if Pill::new("● REC").kind(PillKind::Accent).show(ui).clicked() {
                    act_rec = true;
                }
                if Pill::new(if playing { "■ STOP" } else { "▶ PLAY" }).enabled(has_sel && !recording).show(ui).clicked() {
                    act_play = true;
                }
                if Pill::new("CLEAR").enabled(has_sel && !recording).show(ui).clicked() {
                    act_clear = true;
                }
                ui.add_space(10.0);
                if Pill::new("METRONOME").small().selected(self.rec.metro).show(ui).clicked() {
                    metro_toggle = true;
                }
                if Pill::new("−").small().enabled(!recording).show(ui).clicked() {
                    bpm_delta = -4.0;
                }
                ui.label(caption(&format!("{} BPM", self.rec.bpm as i32)));
                if Pill::new("+").small().enabled(!recording).show(ui).clicked() {
                    bpm_delta = 4.0;
                }
            });
            ui.add_space(14.0);
            // status line: timer in dot-matrix
            let (cap, secs, col) = match &self.rec.rec {
                Some(r) => ("RECORDING", r.t0.elapsed().as_secs_f64(), p.accent),
                None => {
                    let sel = self.rec.sel.and_then(|i| self.rec.takes.get(i));
                    let el = if playing { self.rec.play.map(|t| t.elapsed().as_secs_f64()).unwrap_or(0.0) } else { sel.map(|t| t.duration()).unwrap_or(0.0) };
                    (if playing { "PLAYING" } else if sel.is_some() { "SELECTED TAKE" } else { "READY" }, el, if playing { p.accent } else { p.text })
                }
            };
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(caption(cap));
                    ui.add_space(6.0);
                    let txt = clock(secs);
                    let cell = 5.0;
                    let (r, _) = ui.allocate_exact_size(Vec2::new(theme::dot_width(&txt, cell), theme::dot_height(cell)), Sense::hover());
                    theme::dot_text(ui.painter(), r.min, &txt, cell, col, Some(p.raised));
                });
                ui.add_space(24.0);
                ui.vertical(|ui| {
                    ui.add_space(4.0);
                    let line = if let Some(r) = &self.rec.rec {
                        format!("{} NOTES SO FAR{}", r.notes.len() + r.open.len(), if r.pedal_on { "  ·  SUSTAIN DOWN" } else { "" })
                    } else if let Some(m) = &self.rec.msg {
                        m.clone()
                    } else {
                        "PRESS REC, THEN PLAY ON THE KEYBOARD BELOW, MIDI OR YOUR MAC KEYS".to_string()
                    };
                    ui.label(caption(&line));
                    if let Some(c) = &chord {
                        ui.add_space(4.0);
                        ui.label(caption_col(&c.to_uppercase(), p.text));
                    }
                });
            });
            ui.add_space(14.0);
            // piano roll
            let live = self.rec.rec.as_ref().map(|r| r.snapshot());
            let sel = self.rec.sel.and_then(|i| self.rec.takes.get(i));
            let head = if playing { self.rec.play.map(|t| t.elapsed().as_secs_f64()) } else { live.as_ref().map(|_| self.rec.rec.as_ref().unwrap().t0.elapsed().as_secs_f64()) };
            let shown = live.as_ref().or(sel);
            piano_roll(ui, shown, 170.0, head, recording);
            if self.rec.confirm_clear {
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.label(caption_col("DELETE THIS TAKE AND ITS FILE?", p.accent));
                    if Pill::new("YES, DELETE").small().kind(PillKind::Accent).show(ui).clicked() {
                        confirm_yes = true;
                    }
                    if Pill::new("CANCEL").small().show(ui).clicked() {
                        confirm_no = true;
                    }
                });
            }
        });

        ui.add_space(18.0);
        ui.label(caption("TAKES"));
        ui.add_space(6.0);
        if self.rec.takes.is_empty() {
            ui.label(theme::muted("No takes yet. Each recording is saved and can be exported as a .mid file for any music app.").size(13.5));
        }
        for (i, t) in self.rec.takes.iter().enumerate().rev() {
            let selected = self.rec.sel == Some(i);
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 58.0), Sense::click());
            let hov = resp.hovered();
            if hov {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            ui.painter().rect_filled(rect, CornerRadius::same(14), if selected || hov { p.surface } else { p.bg });
            ui.painter().rect_stroke(rect, CornerRadius::same(14), Stroke::new(if selected { 1.5 } else { 1.0 }, if selected { p.text } else { p.line }), StrokeKind::Inside);
            let c = Pos2::new(rect.left() + 22.0, rect.center().y);
            if selected {
                ui.painter().circle_filled(c, 3.5, p.accent);
            } else {
                ui.painter().circle_stroke(c, 3.0, Stroke::new(1.0, p.line));
            }
            theme::paint_label(ui.painter(), Pos2::new(rect.left() + 40.0, rect.center().y - 9.0), Align2::LEFT_CENTER, &t.name, 12.0, p.text);
            let info = format!("{}  ·  {}  ·  {} NOTES  ·  {} BPM", t.created, clock(t.duration()), t.notes.len(), t.bpm as i32);
            theme::paint_label(ui.painter(), Pos2::new(rect.left() + 40.0, rect.center().y + 9.0), Align2::LEFT_CENTER, &info, 9.5, p.muted);
            // export pill, painted by hand so the whole row stays one click target
            let pw = 112.0;
            let pr = Rect::from_center_size(Pos2::new(rect.right() - 16.0 - pw / 2.0, rect.center().y), Vec2::new(pw, 28.0));
            let presp = ui.interact(pr, ui.scope_id().with(("export", i)), Sense::click());
            ui.painter().rect_stroke(pr, CornerRadius::same(14), Stroke::new(1.0, if presp.hovered() { p.muted } else { p.line }), StrokeKind::Inside);
            theme::paint_label(ui.painter(), pr.center(), Align2::CENTER_CENTER, "EXPORT .MID", 10.0, p.text);
            if presp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if presp.clicked() {
                export_idx = Some(i);
            } else if resp.clicked() {
                select = Some(i);
            }
            ui.add_space(4.0);
        }
        if let Some(path) = &self.rec.exported {
            ui.add_space(8.0);
            let path = path.clone();
            theme::card(ui, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::new(10.0, 18.0), Sense::hover());
                    ui.painter().circle_filled(r.center(), 3.5, p.accent);
                    ui.vertical(|ui| {
                        ui.label(caption("EXPORTED"));
                        ui.label(egui::RichText::new(tilde(&path)).family(theme::label_family()).size(12.5).color(p.text));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if Pill::new("REVEAL").small().show(ui).clicked() {
                            midifile::reveal(&path);
                        }
                    });
                });
            });
        }

        // apply actions
        if metro_toggle {
            self.rec.metro = !self.rec.metro;
        }
        if bpm_delta != 0.0 {
            self.rec.bpm = (self.rec.bpm + bpm_delta).clamp(40.0, 200.0);
        }
        if act_rec {
            if recording {
                self.rec_stop();
            } else {
                let s = self.sustain || self.pedal_last;
                self.rec.start(&self.audio, s);
            }
        }
        if act_play {
            if playing {
                self.rec.stop_play(&self.audio);
            } else {
                self.rec.play(&self.audio);
            }
        }
        if act_clear {
            self.rec.confirm_clear = true;
        }
        if confirm_yes {
            self.rec.confirm_clear = false;
            self.rec.delete_selected(&self.audio);
        }
        if confirm_no {
            self.rec.confirm_clear = false;
        }
        if let Some(i) = select {
            if self.rec.sel != Some(i) {
                self.rec.stop_play(&self.audio);
                self.rec.sel = Some(i);
                self.rec.confirm_clear = false;
            }
        }
        if let Some(i) = export_idx {
            if let Some(t) = self.rec.takes.get(i) {
                let bytes = t.to_midi();
                let stem = format!("tonic-{}", t.name.to_lowercase());
                let stamp = stamps().0;
                match midifile::export(&stem, &stamp, &bytes) {
                    Ok(path) => {
                        self.rec.exported = Some(path);
                        self.rec.msg = None;
                    }
                    Err(e) => self.rec.msg = Some(format!("EXPORT FAILED: {}", e)),
                }
            }
        }
        if recording || playing {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(30));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pedal_lengthens_notes() {
        let mut t = demo_take();
        t.pedal = vec![(0.0, true), (3.0, false)];
        t.notes = vec![TNote { t: 0.0, dur: 0.5, midi: 60, vel: 0.5 }];
        let ev = t.events();
        let off = ev.iter().find_map(|(at, a)| if let Action::Off(60) = a { Some(*at) } else { None }).unwrap();
        assert!((off - 3.0).abs() < 1e-9);
    }

    #[test]
    fn midi_export_scales_time_by_tempo() {
        let t = Take { bpm: 120.0, name: "T".into(), notes: vec![TNote { t: 1.0, dur: 0.5, midi: 62, vel: 1.0 }], ..Default::default() };
        let b = t.to_midi();
        // at 120 bpm one second is two beats = 960 ticks; the first note-on delta must be 960
        let pos = b.windows(3).position(|w| w == [0x90, 62, 127]).unwrap();
        assert_eq!(&b[pos - 2..pos], &[0x87, 0x40], "vlq(960)");
    }

    #[test]
    fn recorder_pairs_on_and_off() {
        let mut r = RecState::default();
        let audio = Audio::new();
        r.start(&audio, false);
        let t0 = r.rec.as_ref().unwrap().t0;
        r.note(60, true, 0.8, t0 + std::time::Duration::from_millis(500));
        r.note(60, false, 0.0, t0 + std::time::Duration::from_millis(900));
        r.note(64, true, 0.5, t0 + std::time::Duration::from_millis(1000));
        r.stop(&audio, false);
        assert_eq!(r.takes.len(), 1);
        let t = &r.takes[0];
        assert_eq!(t.notes.len(), 2);
        assert!((t.notes[0].dur - 0.4).abs() < 1e-6);
        assert!(t.notes[0].t < 0.2, "leading silence is trimmed");
    }
}
