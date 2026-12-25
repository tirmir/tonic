//! A compact dated log of results, for the PROGRESS screen. Pure data and arithmetic.
//!
//! Minutes per day are not repeated here: `Progress::practice_secs` already records them by date.
//! Nothing is ever invented: a day before the first record is "no data", not zero.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Most entries kept; the oldest go first.
pub const LOG_CAP: usize = 600;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// A technique tempo (value = BPM).
    Tempo,
    /// Clean chord changes in a minute.
    Change,
    /// A finished song (value = notes %).
    Song,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Entry {
    /// Days since 1970-01-01.
    pub d: i64,
    pub k: Kind,
    pub id: String,
    pub v: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timing: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dynamics: Option<u32>,
}

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(default)]
pub struct History {
    pub log: Vec<Entry>,
    /// Best clean changes per minute, by pair or loop name.
    pub changes: BTreeMap<String, u32>,
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct SongAverages {
    pub songs: usize,
    pub notes: u32,
    pub timing: Option<u32>,
    pub dynamics: Option<u32>,
}

fn average(v: impl Iterator<Item = u32>) -> Option<u32> {
    let v: Vec<u32> = v.collect();
    (!v.is_empty()).then(|| (v.iter().sum::<u32>() as f32 / v.len() as f32).round() as u32)
}

impl History {
    fn push(&mut self, e: Entry) {
        self.log.push(e);
        if self.log.len() > LOG_CAP {
            let extra = self.log.len() - LOG_CAP;
            self.log.drain(..extra);
        }
    }

    /// Keep one entry per day and id, holding the highest value.
    fn day_best(&mut self, k: Kind, id: &str, v: u32, day: i64) {
        match self.log.iter_mut().rev().find(|e| e.k == k && e.d == day && e.id == id) {
            Some(e) => e.v = e.v.max(v),
            None => self.push(Entry { d: day, k, id: id.to_string(), v, timing: None, dynamics: None }),
        }
    }

    pub fn tempo(&mut self, id: &str, bpm: u32, day: i64) {
        self.day_best(Kind::Tempo, id, bpm, day);
    }

    /// Record a one-minute result; returns true when it is a new best.
    pub fn change(&mut self, pair: &str, per_min: u32, day: i64) -> bool {
        self.day_best(Kind::Change, pair, per_min, day);
        let best = self.changes.get(pair).copied();
        if best.map(|b| per_min > b).unwrap_or(true) {
            self.changes.insert(pair.to_string(), per_min);
            return best.is_some() || per_min > 0;
        }
        false
    }

    pub fn song(&mut self, id: &str, notes: u32, timing: Option<u32>, dynamics: Option<u32>, day: i64) {
        self.push(Entry { d: day, k: Kind::Song, id: id.to_string(), v: notes, timing, dynamics });
    }

    /// The pair with the lowest best, once there are at least two to compare.
    pub fn slowest(&self) -> Option<&str> {
        if self.changes.len() < 2 {
            return None;
        }
        self.changes.iter().min_by_key(|(k, v)| (**v, (*k).clone())).map(|(k, _)| k.as_str())
    }

    /// Tempo over time per exercise, most recently practised first.
    pub fn tempo_series(&self) -> Vec<(String, Vec<(i64, u32)>)> {
        let mut map: BTreeMap<&str, Vec<(i64, u32)>> = BTreeMap::new();
        for e in self.log.iter().filter(|e| e.k == Kind::Tempo) {
            map.entry(&e.id).or_default().push((e.d, e.v));
        }
        let mut out: Vec<(String, Vec<(i64, u32)>)> = map.into_iter().map(|(k, mut v)| {
            v.sort();
            (k.to_string(), v)
        }).collect();
        out.sort_by(|a, b| b.1.last().unwrap().0.cmp(&a.1.last().unwrap().0).then(a.0.cmp(&b.0)));
        out
    }

    fn recent_songs(&self, n: usize) -> impl Iterator<Item = &Entry> {
        self.log.iter().rev().filter(|e| e.k == Kind::Song).take(n)
    }

    pub fn song_averages(&self, n: usize) -> Option<SongAverages> {
        let songs = self.recent_songs(n).count();
        (songs > 0).then(|| SongAverages {
            songs,
            notes: average(self.recent_songs(n).map(|e| e.v)).unwrap_or(0),
            timing: average(self.recent_songs(n).filter_map(|e| e.timing)),
            dynamics: average(self.recent_songs(n).filter_map(|e| e.dynamics)),
        })
    }

    /// Of the last `n` song results, the song that went worst overall.
    pub fn weakest_song(&self, n: usize) -> Option<&str> {
        self.recent_songs(n)
            .min_by_key(|e| {
                let parts: Vec<u32> = [Some(e.v), e.timing, e.dynamics].into_iter().flatten().collect();
                parts.iter().sum::<u32>() / parts.len() as u32
            })
            .map(|e| e.id.as_str())
    }
}

/// Seconds practised on each of the last `n` days (oldest first). `None` before the first record.
/// Of the recorded days, those with any practice, and how many of them reached the goal.
pub fn days_practised(days: &[(i64, Option<u32>)], goal_minutes: u32) -> (usize, usize) {
    let practised = days.iter().filter_map(|d| d.1).filter(|&s| s > 0);
    let met = practised.clone().filter(|s| s / 60 >= goal_minutes).count();
    (practised.count(), met)
}

pub fn last_days(secs: &BTreeMap<String, u32>, today: i64, n: usize) -> Vec<(i64, Option<u32>)> {
    let first = secs.keys().next().cloned();
    (0..n as i64)
        .rev()
        .map(|back| {
            let day = today - back;
            let key = crate::progress::ymd_string(day);
            let known = first.as_ref().map(|f| key >= *f).unwrap_or(false);
            (day, known.then(|| secs.get(&key).copied().unwrap_or(0)))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_days_with_practice_are_counted() {
        let days = [(1, None), (2, Some(0)), (3, Some(900)), (4, Some(60)), (5, Some(1200))];
        assert_eq!(days_practised(&days, 15), (3, 2));
    }

    #[test]
    fn log_is_capped_and_oldest_dropped() {
        let mut h = History::default();
        for i in 0..(LOG_CAP as i64 + 20) {
            h.song("ode", 90, None, None, i);
        }
        assert_eq!(h.log.len(), LOG_CAP);
        assert_eq!(h.log[0].d, 20);
    }

    #[test]
    fn one_tempo_per_day_and_best_changes() {
        let mut h = History::default();
        h.tempo("five:C", 60, 10);
        h.tempo("five:C", 58, 10);
        h.tempo("five:C", 66, 11);
        assert_eq!(h.tempo_series(), vec![("five:C".to_string(), vec![(10, 60), (11, 66)])]);
        assert!(h.change("C-G", 20, 10));
        assert!(!h.change("C-G", 18, 11));
        assert!(h.slowest().is_none(), "one pair cannot be slowest");
        h.change("Am-F", 12, 11);
        assert_eq!(h.slowest(), Some("Am-F"));
        assert_eq!(h.changes["C-G"], 20);
    }

    #[test]
    fn song_averages_use_only_what_was_measured() {
        let mut h = History::default();
        assert!(h.song_averages(10).is_none());
        h.song("a", 80, Some(60), None, 1);
        h.song("b", 100, None, None, 2);
        let a = h.song_averages(10).unwrap();
        assert_eq!((a.songs, a.notes, a.timing, a.dynamics), (2, 90, Some(60), None));
        assert_eq!(h.weakest_song(10), Some("a"));
    }

    #[test]
    fn days_before_the_first_record_are_unknown_not_zero() {
        let today = crate::progress::days_from_civil(2026, 12, 25);
        let mut secs = BTreeMap::new();
        assert!(last_days(&secs, today, 30).iter().all(|d| d.1.is_none()));
        secs.insert(crate::progress::ymd_string(today - 2), 600);
        let d = last_days(&secs, today, 5);
        assert_eq!(d.iter().map(|x| x.1).collect::<Vec<_>>(), [None, None, Some(600), Some(0), Some(0)]);
    }

    #[test]
    fn old_progress_files_load_without_history() {
        let p: crate::progress::Progress = serde_json::from_str(r#"{"completed":["1.1"]}"#).unwrap();
        assert!(p.history.log.is_empty() && p.history.changes.is_empty());
    }
}
