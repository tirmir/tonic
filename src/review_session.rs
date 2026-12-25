//! Builds a short review session from due items and older lessons' quiz questions.

use crate::curriculum::{Lesson, Step, Unit};
use crate::drills;
use crate::progress::Progress;
use crate::review::{self, Pick};
use crate::score::Clef;
use std::collections::BTreeSet;

pub const SESSION_LEN: usize = 8;

/// Ids of lessons that contain at least one quiz question.
pub fn quizzy_lessons(units: &[Unit]) -> BTreeSet<String> {
    units
        .iter()
        .flat_map(|u| u.lessons.iter())
        .filter(|l| l.steps.iter().any(|s| matches!(s, Step::Quiz(_))))
        .map(|l| l.id.clone())
        .collect()
}

/// How many review items are due today.
pub fn due_count(progress: &Progress, units: &[Unit], today: i64) -> usize {
    let (units, completed) = with_companions(progress, units);
    review::due_count(&progress.review, &completed, &quizzy_lessons(&units), today)
}

/// The course plus the Bill Hilton companion lessons, which are tracked separately from it.
fn with_companions(progress: &Progress, units: &[Unit]) -> (Vec<Unit>, BTreeSet<String>) {
    let mut units = units.to_vec();
    units.push(crate::hilton::review_unit());
    (units, progress.completed.union(&progress.hilton.done).cloned().collect())
}

/// Build the session: `(lesson, tag per step)`.
pub fn build(progress: &Progress, units: &[Unit], today: i64) -> (Lesson, Vec<Option<String>>) {
    let (units, completed) = with_companions(progress, units);
    let quiz = quizzy_lessons(&units);
    let picks = review::pick_session(&progress.review, &completed, &quiz, today, SESSION_LEN);
    let mut steps: Vec<Step> = Vec::new();
    let mut tags: Vec<Option<String>> = Vec::new();
    for p in picks {
        match p {
            Pick::Item(key) => {
                if let Some(s) = drills::step_for_tag(&key) {
                    steps.push(s);
                    tags.push(Some(key));
                }
            }
            Pick::Lesson(id) => {
                let qs: Vec<&Step> = units.iter().flat_map(|u| u.lessons.iter()).find(|l| l.id == id).map(|l| l.steps.iter().filter(|s| matches!(s, Step::Quiz(_))).collect()).unwrap_or_default();
                if !qs.is_empty() {
                    steps.push(qs[fastrand::usize(0..qs.len())].clone());
                    tags.push(Some(format!("lesson:{}", id)));
                }
            }
        }
    }
    if steps.is_empty() {
        // nothing tracked yet: a few warm-up notes
        for d in [30, 32, 34, 31, 33, 29] {
            let s = drills::note_step(Clef::Treble, d);
            tags.push(drills::tag_of(&s));
            steps.push(s);
        }
    }
    (Lesson { id: "review".into(), title: "Spaced review".into(), minutes: 4, steps }, tags)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::curriculum;

    #[test]
    fn builds_from_weak_items_and_lessons() {
        let units = curriculum::all_units();
        let mut p = Progress::default();
        p.dry = true;
        for id in ["1.1", "3.1", "3.2"] {
            p.completed.insert(id.to_string());
            review::lesson_completed(&mut p.review, id, 0);
        }
        for k in ["note:treble:G4", "interval:5th", "keysig:-3", "chord:Minor", "scale:B♭", "letter:F"] {
            review::record_item(&mut p.review, k, false, 0);
        }
        let (l, tags) = build(&p, &units, 50);
        assert_eq!(l.steps.len(), tags.len());
        assert!(l.steps.len() >= 6 && l.steps.len() <= SESSION_LEN);
        assert!(tags.iter().flatten().any(|t| t.starts_with("lesson:")));
        assert!(tags.iter().flatten().any(|t| t == "keysig:-3"));
        assert!(l.steps.iter().all(|s| s.is_interactive()));
    }

    #[test]
    fn empty_progress_still_gives_a_session() {
        let units = curriculum::all_units();
        let (l, _) = build(&Progress::default(), &units, 5);
        assert!(!l.steps.is_empty());
    }
}
