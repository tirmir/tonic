//! Persistent progress, settings and date helpers.

use crate::score::HandChoice;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Default, Debug)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeMode {
    pub fn next(self) -> ThemeMode {
        match self {
            ThemeMode::System => ThemeMode::Light,
            ThemeMode::Light => ThemeMode::Dark,
            ThemeMode::Dark => ThemeMode::System,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            ThemeMode::System => "SYSTEM",
            ThemeMode::Light => "LIGHT",
            ThemeMode::Dark => "DARK",
        }
    }
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Settings {
    pub theme_mode: ThemeMode,
    pub volume: f32,
    pub midi_sound: bool,
    pub names_default: bool,
    pub reminder: bool,
    pub reminder_hour: u32,
    pub reminder_min: u32,
    pub goal_minutes: u32,
    /// Play the piano from the sample library (when one is installed).
    pub instrument_sampled: bool,
    /// The sing-along intro card has been dismissed.
    pub sing_intro_seen: bool,
    /// Show finger numbers on the staff, keyboard and waterfall.
    pub fingers: bool,
    /// Write practice reminders to Apple Reminders so the iPhone alerts too.
    pub iphone_reminders: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            theme_mode: ThemeMode::System,
            volume: 0.8,
            midi_sound: true,
            names_default: false,
            reminder: true,
            reminder_hour: 21,
            reminder_min: 0,
            goal_minutes: 15,
            instrument_sampled: false,
            sing_intro_seen: false,
            fingers: true,
            iphone_reminders: false,
        }
    }
}

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct SightPrefs {
    /// 0 = follow completed lessons, otherwise a fixed level.
    pub level: u8,
    /// Melodies finished.
    pub played: u32,
}

/// Best result of a two-hand song per hand choice; `None` = never finished that way.
#[derive(Serialize, Deserialize, Default, Clone, Copy, PartialEq, Debug)]
#[serde(default)]
pub struct HandBest {
    pub right: Option<u32>,
    pub left: Option<u32>,
    pub both: Option<u32>,
}

impl HandBest {
    pub fn get(&self, hand: HandChoice) -> Option<u32> {
        match hand {
            HandChoice::Right => self.right,
            HandChoice::Left => self.left,
            HandChoice::Both => self.both,
        }
    }
}

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct Progress {
    pub completed: BTreeSet<String>,
    pub practice_days: BTreeSet<String>,
    pub best: BTreeMap<String, u32>,
    /// Active practice seconds per day ("YYYY-MM-DD").
    pub practice_secs: BTreeMap<String, u32>,
    pub settings: Settings,
    /// Spaced-review schedule (weak items and lessons).
    pub review: crate::review::ReviewState,
    /// Sight-reading preferences.
    pub sight: SightPrefs,
    /// Mock exam results.
    pub exams: crate::exam::ExamRecords,
    /// Bill Hilton course: videos watched and companion lessons done.
    #[serde(default)]
    pub hilton: crate::hilton::HiltonProgress,
    /// TECHNIQUE section: independence, warm-ups, pedalling and touch.
    #[serde(default)]
    pub technique: crate::technique::TechniqueProgress,
    /// Dated results for the PROGRESS screen and best chord changes.
    #[serde(default)]
    pub history: crate::history::History,
    /// SING & PLAY: steps done, the key kept for each song and the daily plan switch.
    #[serde(default)]
    pub singplay: crate::singplay::SingPlayProgress,
    /// Song id to best results per hand choice.
    pub song_hands: BTreeMap<String, HandBest>,
    #[serde(skip)]
    pub dry: bool,
}

fn path() -> Option<PathBuf> {
    let home = std::env::var("HOME").ok()?;
    let mut p = PathBuf::from(home);
    p.push("Library/Application Support/Tonic");
    Some(p)
}

impl Progress {
    pub fn load() -> Progress {
        let Some(mut p) = path() else { return Progress::default() };
        p.push("progress.json");
        std::fs::read_to_string(p).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    pub fn save(&self) {
        if self.dry {
            return;
        }
        let Some(mut p) = path() else { return };
        let _ = std::fs::create_dir_all(&p);
        p.push("progress.json");
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(p, s);
        }
    }

    pub fn is_done(&self, id: &str) -> bool {
        self.completed.contains(id)
    }

    pub fn complete(&mut self, id: &str) {
        // companion lessons stay out of `completed`, so they never count towards the course
        if id.starts_with(crate::hilton::PREFIX) {
            self.hilton.done.insert(id.to_string());
        } else {
            self.completed.insert(id.to_string());
        }
        crate::review::lesson_completed(&mut self.review, id, today_num());
        self.mark_today();
    }

    pub fn mark_today(&mut self) {
        self.practice_days.insert(today_string());
        self.save();
    }

    pub fn record_song_hand(&mut self, song: &str, hand: HandChoice, score: u32) {
        let b = self.song_hands.entry(song.to_string()).or_default();
        let slot = match hand {
            HandChoice::Right => &mut b.right,
            HandChoice::Left => &mut b.left,
            HandChoice::Both => &mut b.both,
        };
        *slot = Some(slot.map_or(score, |s| s.max(score)));
        self.mark_today();
    }

    pub fn record_best(&mut self, drill: &str, score: u32) {
        let e = self.best.entry(drill.to_string()).or_insert(0);
        if score > *e {
            *e = score;
        }
        self.mark_today();
    }

    /// Add active practice time to today. Does not save (callers batch saves).
    pub fn add_active_secs(&mut self, secs: u32) {
        if secs == 0 {
            return;
        }
        let day = today_string();
        *self.practice_secs.entry(day.clone()).or_insert(0) += secs;
        self.practice_days.insert(day);
    }

    pub fn secs_today(&self) -> u32 {
        self.practice_secs.get(&today_string()).copied().unwrap_or(0)
    }

    pub fn minutes_today(&self) -> u32 {
        self.secs_today() / 60
    }

    pub fn reset(&mut self) {
        self.completed.clear();
        self.practice_days.clear();
        self.practice_secs.clear();
        self.best.clear();
        self.song_hands.clear();
        self.review = Default::default();
        self.sight = Default::default();
        self.exams = Default::default();
        self.hilton = Default::default();
        self.singplay = Default::default();
        self.technique = Default::default();
        self.history = Default::default();
        self.save();
    }

    /// Consecutive practice days ending today (or yesterday).
    pub fn streak(&self) -> u32 {
        let (y, m, d) = local_ymd();
        let mut day = days_from_civil(y, m, d);
        if !self.practice_days.contains(&ymd_string(day)) {
            day -= 1;
        }
        let mut n = 0;
        while self.practice_days.contains(&ymd_string(day)) {
            n += 1;
            day -= 1;
        }
        n
    }
}

pub fn local_ymd() -> (i32, u32, u32) {
    unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        (tm.tm_year + 1900, (tm.tm_mon + 1) as u32, tm.tm_mday as u32)
    }
}

pub fn local_hour() -> u32 {
    unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        tm.tm_hour as u32
    }
}

/// Today as days since 1970-01-01.
pub fn today_num() -> i64 {
    let (y, m, d) = local_ymd();
    days_from_civil(y, m, d)
}

pub fn today_string() -> String {
    let (y, m, d) = local_ymd();
    format!("{:04}-{:02}-{:02}", y, m, d)
}

pub fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y } as i64;
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

pub fn ymd_string(days: i64) -> String {
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{:04}-{:02}-{:02}", y, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn date_roundtrip() {
        let d = days_from_civil(2026, 11, 18);
        assert_eq!(ymd_string(d), "2026-11-18");
        assert_eq!(ymd_string(d + 14), "2026-12-02");
        assert_eq!(ymd_string(days_from_civil(2024, 2, 29) + 1), "2024-03-01");
    }
    #[test]
    fn active_time_accumulates() {
        let mut p = Progress::default();
        p.add_active_secs(90);
        p.add_active_secs(45);
        assert_eq!(p.secs_today(), 135);
        assert_eq!(p.minutes_today(), 2);
        assert!(p.practice_days.contains(&today_string()));
    }
    #[test]
    fn old_settings_files_still_load() {
        let p: Progress = serde_json::from_str(r#"{"completed":["1.1"],"settings":{"dark":false,"volume":0.5}}"#).unwrap();
        assert_eq!(p.settings.theme_mode, ThemeMode::System);
        assert!(p.settings.reminder);
        assert_eq!(p.settings.goal_minutes, 15);
        assert!(!p.settings.iphone_reminders);
        assert!(p.is_done("1.1"));
    }
    #[test]
    fn review_fields_are_backwards_compatible_and_roundtrip() {
        let p: Progress = serde_json::from_str(r#"{"completed":["1.1"]}"#).unwrap();
        assert!(p.review.items.is_empty() && p.sight.level == 0);
        let mut p = Progress::default();
        p.dry = true;
        p.complete("2.1");
        crate::review::record_item(&mut p.review, "interval:5th", false, today_num());
        p.sight.level = 3;
        let s = serde_json::to_string(&p).unwrap();
        let q: Progress = serde_json::from_str(&s).unwrap();
        assert_eq!(q.review.items["interval:5th"].misses, 1);
        assert!(q.review.lessons.contains_key("2.1"));
        assert_eq!(q.sight.level, 3);
    }

    #[test]
    fn fingers_and_hand_results_are_backwards_compatible() {
        let p: Progress = serde_json::from_str(r#"{"completed":["1.1"],"settings":{"volume":0.5}}"#).unwrap();
        assert!(p.settings.fingers && p.song_hands.is_empty());
        let mut p = Progress::default();
        p.dry = true;
        p.settings.fingers = false;
        p.record_song_hand("ode", HandChoice::Left, 80);
        p.record_song_hand("ode", HandChoice::Left, 60);
        let q: Progress = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert!(!q.settings.fingers);
        assert_eq!(q.song_hands["ode"].get(HandChoice::Left), Some(80));
        assert_eq!(q.song_hands["ode"].get(HandChoice::Right), None);
    }

    /// A file as written before songs, technique, history and the companion were stored.
    #[test]
    fn an_older_save_keeps_lessons_streak_and_settings() {
        let today = today_string();
        let old = format!(
            r#"{{"completed":["1.1","1.2"],"practice_days":["{today}"],"best":{{"drill:treble":7}},
            "practice_secs":{{"{today}":600}},
            "settings":{{"goal_minutes":20,"theme_mode":"dark","reminder":false,"volume":0.4}},
            "song_hands":{{"saints":{{"both":80}},"no-such-song":{{"both":50}}}}}}"#
        );
        let p: Progress = serde_json::from_str(&old).expect("old saves must load");
        assert!(p.is_done("1.1") && p.is_done("1.2"));
        assert_eq!(p.streak(), 1);
        assert_eq!((p.settings.goal_minutes, p.settings.reminder, p.settings.theme_mode), (20, false, ThemeMode::Dark));
        assert_eq!((p.secs_today(), p.best["drill:treble"]), (600, 7));
        assert!(crate::songs_b::suggested(&p).is_some());
    }

    #[test]
    fn streak_counts() {
        let mut p = Progress::default();
        let (y, m, d) = local_ymd();
        let t = days_from_civil(y, m, d);
        for i in 0..3 {
            p.practice_days.insert(ymd_string(t - i));
        }
        assert_eq!(p.streak(), 3);
    }
}
