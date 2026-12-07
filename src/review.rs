//! Spaced review: a Leitner / SM-2-lite scheduler for weak items and finished lessons.
//!
//! Pure logic. Days are plain day numbers (days since 1970-01-01, see `progress::days_from_civil`).
//!
//! * Items (a note name, an interval, a key signature ...) live in boxes 0..=5. A hit moves the
//!   item up one box, a miss drops it to box 0 and due again tomorrow. The wait before the next
//!   review is 1, 2, 4, 8, 16, 32 days by box. Only items that were ever missed are "due".
//! * Lessons get an SM-2-lite record (`ease`, `interval`): finishing a lesson schedules a first
//!   review after 3 days; a good review multiplies the interval by the ease, a bad one resets it.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const BOX_DAYS: [i64; 6] = [1, 2, 4, 8, 16, 32];
pub const MAX_BOX: u8 = 5;
pub const EASE_MIN: f32 = 1.3;
pub const EASE_MAX: f32 = 3.0;
pub const EASE_START: f32 = 2.0;
pub const FIRST_LESSON_GAP: i64 = 3;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct ItemRec {
    pub hits: u32,
    pub misses: u32,
    pub bx: u8,
    pub due: i64,
    pub last: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct LessonRec {
    /// Last day the lesson was completed or reviewed.
    pub last: i64,
    pub ease: f32,
    pub interval: i64,
    pub due: i64,
}

impl Default for LessonRec {
    fn default() -> Self {
        LessonRec { last: 0, ease: EASE_START, interval: FIRST_LESSON_GAP, due: 0 }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct ReviewState {
    pub lessons: BTreeMap<String, LessonRec>,
    pub items: BTreeMap<String, ItemRec>,
}

/// Record one answer for an item.
pub fn record_item(rs: &mut ReviewState, key: &str, correct: bool, today: i64) {
    let r = rs.items.entry(key.to_string()).or_default();
    if correct {
        r.hits += 1;
        r.bx = (r.bx + 1).min(MAX_BOX);
        r.due = today + BOX_DAYS[r.bx as usize];
    } else {
        r.misses += 1;
        r.bx = 0;
        r.due = today + BOX_DAYS[0];
    }
    r.last = today;
}

/// A lesson was completed (first time or again): schedule its first / next review.
pub fn lesson_completed(rs: &mut ReviewState, id: &str, today: i64) {
    let r = rs.lessons.entry(id.to_string()).or_default();
    r.last = today;
    r.interval = FIRST_LESSON_GAP;
    r.due = today + r.interval;
}

/// A lesson question was reviewed.
pub fn record_lesson_review(rs: &mut ReviewState, id: &str, correct: bool, today: i64) {
    let r = rs.lessons.entry(id.to_string()).or_default();
    if correct {
        r.ease = (r.ease + 0.1).min(EASE_MAX);
        r.interval = ((r.interval.max(1) as f32 * r.ease).round() as i64).max(r.interval + 1);
    } else {
        r.ease = (r.ease - 0.2).max(EASE_MIN);
        r.interval = 1;
    }
    r.last = today;
    r.due = today + r.interval;
}

/// Record a result for a tag produced by the drills: `lesson:ID` or an item key.
pub fn record_tag(rs: &mut ReviewState, tag: &str, correct: bool, today: i64) {
    match tag.strip_prefix("lesson:") {
        Some(id) => record_lesson_review(rs, id, correct, today),
        None => record_item(rs, tag, correct, today),
    }
}

/// Make sure every completed lesson has a schedule (older progress files have none).
pub fn backfill_lessons(rs: &mut ReviewState, completed: &BTreeSet<String>, today: i64) -> bool {
    let mut changed = false;
    for id in completed {
        if !rs.lessons.contains_key(id) {
            lesson_completed(rs, id, today);
            changed = true;
        }
    }
    changed
}

impl ItemRec {
    pub fn is_due(&self, today: i64) -> bool {
        self.misses > 0 && self.due <= today
    }
    /// Higher = needs more work.
    pub fn weakness(&self, today: i64) -> f32 {
        let total = (self.hits + self.misses).max(1) as f32;
        let ratio = self.misses as f32 / total;
        let overdue = (today - self.due).max(0) as f32;
        ratio * 10.0 + (MAX_BOX - self.bx) as f32 + overdue.min(30.0) * 0.1 + self.misses.min(6) as f32 * 0.5
    }
}

/// Due items, weakest first. Ties break on key for determinism.
pub fn due_items(rs: &ReviewState, today: i64) -> Vec<(String, f32)> {
    let mut v: Vec<(String, f32)> = rs.items.iter().filter(|(_, r)| r.is_due(today)).map(|(k, r)| (k.clone(), r.weakness(today))).collect();
    v.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap().then(a.0.cmp(&b.0)));
    v
}

/// Completed lessons (that have questions to ask) whose review date has come, most overdue first.
pub fn due_lessons(rs: &ReviewState, completed: &BTreeSet<String>, quizzy: &BTreeSet<String>, today: i64) -> Vec<String> {
    let mut v: Vec<(i64, String)> = completed
        .iter()
        .filter(|id| quizzy.contains(*id))
        .filter_map(|id| rs.lessons.get(id).filter(|r| r.due <= today).map(|r| (r.due, id.clone())))
        .collect();
    v.sort();
    v.into_iter().map(|x| x.1).collect()
}

/// At most this many lesson questions count towards "N DUE" (so old progress never floods it).
pub const LESSON_CAP: usize = 3;

/// The number shown as "REVIEW · N DUE".
pub fn due_count(rs: &ReviewState, completed: &BTreeSet<String>, quizzy: &BTreeSet<String>, today: i64) -> usize {
    due_items(rs, today).len() + due_lessons(rs, completed, quizzy, today).len().min(LESSON_CAP)
}

#[derive(Clone, Debug, PartialEq)]
pub enum Pick {
    Item(String),
    Lesson(String),
}

/// Choose what goes into one review session (at most `max` entries).
/// Due items come first, then due lesson questions (up to `LESSON_CAP`). If nothing is due,
/// fall back to the weakest tracked items, then to the longest-unreviewed lessons.
pub fn pick_session(rs: &ReviewState, completed: &BTreeSet<String>, quizzy: &BTreeSet<String>, today: i64, max: usize) -> Vec<Pick> {
    let mut items: Vec<String> = due_items(rs, today).into_iter().map(|x| x.0).collect();
    let mut lessons = due_lessons(rs, completed, quizzy, today);
    if items.is_empty() && lessons.is_empty() {
        let mut w: Vec<(String, f32)> = rs.items.iter().filter(|(_, r)| r.misses > 0).map(|(k, r)| (k.clone(), r.weakness(today))).collect();
        w.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap().then(a.0.cmp(&b.0)));
        items = w.into_iter().map(|x| x.0).collect();
        let mut l: Vec<(i64, String)> = completed.iter().filter(|id| quizzy.contains(*id)).map(|id| (rs.lessons.get(id).map(|r| r.last).unwrap_or(0), id.clone())).collect();
        l.sort();
        lessons = l.into_iter().map(|x| x.1).collect();
    }
    // reserve a few slots for lesson questions when there are plenty of items
    let reserve = if items.is_empty() { max } else { (max / 3).max(1) }.min(LESSON_CAP).min(lessons.len());
    let item_n = items.len().min(max - reserve);
    let lesson_n = lessons.len().min(max - item_n).min(LESSON_CAP);
    let mut out: Vec<Pick> = items.into_iter().take(item_n).map(Pick::Item).collect();
    out.extend(lessons.into_iter().take(lesson_n).map(Pick::Lesson));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(ids: &[&str]) -> BTreeSet<String> {
        ids.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn miss_then_hits_climb_the_boxes() {
        let mut rs = ReviewState::default();
        let k = "note:treble:G4";
        record_item(&mut rs, k, false, 100);
        let r = &rs.items[k];
        assert_eq!((r.bx, r.due, r.misses), (0, 101, 1));
        assert!(!r.is_due(100));
        assert!(r.is_due(101));
        record_item(&mut rs, k, true, 101);
        assert_eq!((rs.items[k].bx, rs.items[k].due), (1, 103));
        for d in [103, 107, 115, 131, 163] {
            record_item(&mut rs, k, true, d);
        }
        let r = &rs.items[k];
        assert_eq!(r.bx, MAX_BOX);
        assert_eq!(r.due, 163 + 32);
        assert_eq!(r.hits, 6);
        record_item(&mut rs, k, false, 200);
        assert_eq!(rs.items[k].bx, 0);
    }

    #[test]
    fn never_missed_items_are_not_due() {
        let mut rs = ReviewState::default();
        record_item(&mut rs, "interval:5th", true, 10);
        assert!(due_items(&rs, 1000).is_empty());
    }

    #[test]
    fn due_items_weakest_first() {
        let mut rs = ReviewState::default();
        record_item(&mut rs, "a", false, 1);
        record_item(&mut rs, "b", false, 1);
        record_item(&mut rs, "b", false, 2);
        record_item(&mut rs, "c", false, 1);
        record_item(&mut rs, "c", true, 2);
        let d = due_items(&rs, 50);
        assert_eq!(d.len(), 3);
        assert_eq!(d[0].0, "b");
        assert_eq!(d[2].0, "c");
        // on day 2: a (due 2) and b (due 3 -> no)... only items whose date has come
        let on2: Vec<String> = due_items(&rs, 2).into_iter().map(|x| x.0).collect();
        assert_eq!(on2, vec!["a".to_string()]);
    }

    #[test]
    fn lesson_sm2_lite() {
        let mut rs = ReviewState::default();
        lesson_completed(&mut rs, "3.1", 10);
        assert_eq!(rs.lessons["3.1"].due, 13);
        record_lesson_review(&mut rs, "3.1", true, 13);
        let r = rs.lessons["3.1"].clone();
        assert!(r.ease > EASE_START && r.interval > 3, "{:?}", r);
        assert_eq!(r.due, 13 + r.interval);
        record_lesson_review(&mut rs, "3.1", false, 30);
        let r = &rs.lessons["3.1"];
        assert_eq!((r.interval, r.due), (1, 31));
        for i in 0..20 {
            record_lesson_review(&mut rs, "3.1", false, 40 + i);
        }
        assert!((rs.lessons["3.1"].ease - EASE_MIN).abs() < 1e-5);
        for i in 0..40 {
            record_lesson_review(&mut rs, "3.1", true, 100 + i);
        }
        assert!(rs.lessons["3.1"].ease <= EASE_MAX + 1e-5);
    }

    #[test]
    fn due_count_caps_lessons() {
        let mut rs = ReviewState::default();
        let done = set(&["1.1", "1.2", "1.3", "1.4", "1.5", "1.6"]);
        let quiz = done.clone();
        assert!(backfill_lessons(&mut rs, &done, 10));
        assert!(!backfill_lessons(&mut rs, &done, 11));
        assert_eq!(due_count(&rs, &done, &quiz, 11), 0);
        assert_eq!(due_count(&rs, &done, &quiz, 13), LESSON_CAP);
        record_item(&mut rs, "keysig:-3", false, 10);
        assert_eq!(due_count(&rs, &done, &quiz, 13), LESSON_CAP + 1);
        // lessons without questions never count
        assert_eq!(due_lessons(&rs, &done, &set(&["1.1"]), 13), vec!["1.1".to_string()]);
    }

    #[test]
    fn record_tag_routes() {
        let mut rs = ReviewState::default();
        record_tag(&mut rs, "lesson:2.1", false, 5);
        record_tag(&mut rs, "chord:Minor", false, 5);
        assert!(rs.lessons.contains_key("2.1"));
        assert!(rs.items.contains_key("chord:Minor"));
    }

    #[test]
    fn session_mixes_items_and_lessons() {
        let mut rs = ReviewState::default();
        let done = set(&["1.1", "1.2", "1.3", "1.4", "1.5"]);
        backfill_lessons(&mut rs, &done, 0);
        for k in ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l"] {
            record_item(&mut rs, k, false, 0);
        }
        let s = pick_session(&rs, &done, &done, 20, 10);
        assert_eq!(s.len(), 10);
        let lessons = s.iter().filter(|p| matches!(p, Pick::Lesson(_))).count();
        assert!((1..=LESSON_CAP).contains(&lessons), "{:?}", s);
        assert!(matches!(s[0], Pick::Item(_)));
    }

    #[test]
    fn session_falls_back_when_nothing_due() {
        let mut rs = ReviewState::default();
        let done = set(&["1.1", "1.2"]);
        backfill_lessons(&mut rs, &done, 100);
        let s = pick_session(&rs, &done, &done, 100, 8);
        assert_eq!(s.len(), 2);
        assert!(s.iter().all(|p| matches!(p, Pick::Lesson(_))));
        assert!(pick_session(&ReviewState::default(), &BTreeSet::new(), &BTreeSet::new(), 5, 8).is_empty());
    }

    #[test]
    fn old_files_without_review_load() {
        let rs: ReviewState = serde_json::from_str("{}").unwrap();
        assert!(rs.items.is_empty());
        let rs: ReviewState = serde_json::from_str(r#"{"items":{"x":{"misses":2}}}"#).unwrap();
        assert_eq!(rs.items["x"].misses, 2);
    }
}
