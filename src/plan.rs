//! Daily practice plan: warm-up drill, next lesson, review (song or weakest drill).

use crate::curriculum::{self, Unit};
use crate::drills::DRILLS;
use crate::progress::Progress;
use crate::songs::Song;

#[derive(Clone, Debug, PartialEq)]
pub enum PlanAct {
    Drill(String),
    Lesson(String),
    Song(String),
    /// Spaced review session.
    Review,
    /// The 3-minute finger warm-up.
    Warmup,
    /// A SING & PLAY step.
    SingStep(crate::singplay::At),
    /// A song in the SING & PLAY player.
    SingSong(String),
    /// Nothing to launch (e.g. no lesson left).
    None,
}

#[derive(Clone, Debug)]
pub struct PlanItem {
    pub label: &'static str,
    pub title: String,
    pub minutes: u32,
    pub act: PlanAct,
}

#[derive(Clone, Debug)]
pub struct Plan {
    /// Finger warm-up from TECHNIQUE.
    pub hands: PlanItem,
    /// Short drill to warm up the head.
    pub warmup: PlanItem,
    pub lesson: PlanItem,
    pub review: PlanItem,
    /// The SING & PLAY plan: only its step (`lesson`) and a song (`review`).
    pub sing: bool,
}

impl Plan {
    pub fn items(&self) -> Vec<&PlanItem> {
        if self.sing {
            return vec![&self.lesson, &self.review];
        }
        vec![&self.hands, &self.warmup, &self.lesson, &self.review]
    }
    pub fn total_minutes(&self) -> u32 {
        self.items().iter().map(|i| i.minutes).sum()
    }
}

fn units_all(u: &[Unit]) -> &[Unit] {
    u
}

fn drill_title(id: &str) -> String {
    DRILLS.iter().find(|d| d.id == id).map(|d| d.title.to_string()).unwrap_or_else(|| id.to_string())
}

/// Minutes for the finger warm-up: 3, or less for very short goals.
pub fn hands_minutes(goal: u32) -> u32 {
    (goal / 5).clamp(1, 3)
}

/// Split minutes into drill / lesson / review (3 / 8 / 4 of 15).
pub fn split_minutes(goal: u32) -> (u32, u32, u32) {
    let goal = goal.max(3);
    let w = ((goal as f32 * 0.2).round() as u32).max(1);
    let r = ((goal as f32 * 0.27).round() as u32).max(1);
    (w, goal - w - r, r)
}

/// The next SING & PLAY step, then a song.
fn sing_plan(progress: &Progress, day: i64) -> Plan {
    let goal = progress.settings.goal_minutes.max(5);
    let song_min = (goal / 3).max(1);
    let sp = &progress.singplay;
    let song = crate::singplay::song_for_day(sp, day);
    let lesson = match sp.next() {
        Some(at) => PlanItem { label: "SING & PLAY", title: crate::singplay::step_name(at), minutes: goal - song_min, act: PlanAct::SingStep(at) },
        None => PlanItem { label: "SING & PLAY", title: "Sing a song you know".into(), minutes: goal - song_min, act: PlanAct::SingSong(song.id.to_string()) },
    };
    // until the first chords are in, the song is for listening to
    let ready = crate::singplay::missing(song, sp.shift(song.id), &sp.learned()).is_empty();
    let title = if ready { song.title.to_string() } else { format!("{} (listen and hum)", song.title) };
    let review = PlanItem { label: "SONG", title, minutes: song_min, act: PlanAct::SingSong(song.id.to_string()) };
    let none = PlanItem { label: "", title: String::new(), minutes: 0, act: PlanAct::None };
    Plan { hands: none.clone(), warmup: none, lesson, review, sing: true }
}

/// `day` is any number that changes daily (days since epoch) and rotates the choices.
pub fn build(units: &[Unit], songs: &[Song], progress: &Progress, day: i64) -> Plan {
    if progress.singplay.daily_plan {
        return sing_plan(progress, day);
    }
    let goal = progress.settings.goal_minutes.max(5);
    let hm = hands_minutes(goal);
    let (wm, lm, rm) = split_minutes(goal - hm);
    let next = units.iter().flat_map(|u| u.lessons.iter()).find(|l| !progress.is_done(&l.id));
    let unit_no = next.and_then(|l| curriculum::find_lesson(units, &l.id)).map(|(u, _)| u.number).unwrap_or(99);
    let suggested = crate::songs_b::suggested(progress).and_then(|id| songs.iter().find(|s| s.id == id));

    // warm-up by level
    let even = day.rem_euclid(2) == 0;
    let warm_id = if unit_no <= 3 {
        "keyfinder"
    } else if unit_no >= 8 || even {
        "scales"
    } else {
        "keyfinder"
    };
    let hands = PlanItem { label: "WARM-UP", title: "Finger warm-up".into(), minutes: hm, act: PlanAct::Warmup };
    let warmup = PlanItem { label: "DRILL", title: drill_title(warm_id), minutes: wm, act: PlanAct::Drill(warm_id.to_string()) };

    // review: weakest played drill below 8/10, otherwise a song suited to the level
    let weakest = DRILLS
        .iter()
        .filter(|d| d.id != warm_id)
        .filter_map(|d| progress.best.get(&format!("drill:{}", d.id)).map(|b| (d, *b)))
        .filter(|(_, b)| *b < 8)
        .min_by_key(|(_, b)| *b);
    let due = crate::review_session::due_count(progress, units_all(units), day);
    let review = match weakest {
        _ if due > 0 => PlanItem { label: "REVIEW", title: format!("Spaced review ({} due)", due), minutes: rm, act: PlanAct::Review },
        Some((d, _)) => PlanItem { label: "REVIEW", title: d.title.to_string(), minutes: rm, act: PlanAct::Drill(d.id.to_string()) },
        None if !songs.is_empty() => {
            // the Songbook's suggestion; once the course is over that takes the lesson slot,
            // so the review goes back over an earlier song
            let s = next.and(suggested).unwrap_or(&songs[day.rem_euclid(songs.len() as i64) as usize]);
            PlanItem { label: "REVIEW", title: s.title.to_string(), minutes: rm, act: PlanAct::Song(s.id.to_string()) }
        }
        None => PlanItem { label: "REVIEW", title: "Free play".into(), minutes: rm, act: PlanAct::None },
    };

    let lesson = match next {
        Some(l) => PlanItem { label: "LESSON", title: l.title.clone(), minutes: lm, act: PlanAct::Lesson(l.id.clone()) },
        None => {
            let s = suggested.or_else(|| songs.get(day.rem_euclid(songs.len().max(1) as i64) as usize));
            match s {
                Some(s) => PlanItem { label: "SONG", title: s.title.to_string(), minutes: lm, act: PlanAct::Song(s.id.to_string()) },
                None => PlanItem { label: "FREE PLAY", title: "Free play".into(), minutes: lm, act: PlanAct::None },
            }
        }
    };
    Plan { hands, warmup, lesson, review, sing: false }
}

/// Notification (title, body) for the daily reminder.
pub fn message(plan: &Plan, minutes_today: u32, goal: u32, streak: u32) -> (String, String) {
    if minutes_today >= goal {
        let days = if streak == 1 { "1 day".to_string() } else { format!("{} days", streak) };
        return ("Nice work today".to_string(), format!("Streak {}. See you tomorrow.", days));
    }
    let title = format!("{} minutes at the piano", goal);
    if plan.sing {
        return (title, format!("Today: Sing & Play, {} · then a song: {}", plan.lesson.title, plan.review.title));
    }
    let body = format!("Today: {} · warm-up: {} min fingers + {} · then {}", plan.lesson.title, plan.hands.minutes, plan.warmup.title, plan.review.title);
    (title, body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::songs::all_songs;

    #[test]
    fn splits_sum_to_goal() {
        assert_eq!(split_minutes(15), (3, 8, 4));
        for g in [5, 10, 15, 20, 30, 45, 60] {
            let (a, b, c) = split_minutes(g);
            assert_eq!(a + b + c, g);
            assert!(a >= 1 && b >= 1 && c >= 1);
        }
    }

    #[test]
    fn fresh_learner_plan() {
        let units = curriculum::all_units();
        let songs = all_songs();
        let p = Progress::default();
        let plan = build(&units, &songs, &p, 100);
        assert_eq!(plan.lesson.act, PlanAct::Lesson("1.1".into()));
        assert_eq!(plan.warmup.act, PlanAct::Drill("keyfinder".into()));
        assert_eq!(plan.review.act, PlanAct::Song("mary".into()));
        assert_eq!(plan.hands.act, PlanAct::Warmup);
        assert_eq!(plan.hands.minutes, 3);
        assert_eq!(plan.total_minutes(), 15);
    }

    #[test]
    fn plan_keeps_the_daily_goal() {
        let units = curriculum::all_units();
        let songs = all_songs();
        let mut p = Progress::default();
        for g in [5, 10, 15, 20, 30, 45, 60] {
            p.settings.goal_minutes = g;
            let plan = build(&units, &songs, &p, 1);
            assert_eq!(plan.total_minutes(), g);
            assert!(plan.items().iter().all(|i| i.minutes >= 1), "{g}");
        }
    }

    #[test]
    fn next_lesson_advances_and_weak_drill_reviews() {
        let units = curriculum::all_units();
        let songs = all_songs();
        let mut p = Progress::default();
        p.dry = true;
        for id in ["1.1", "1.2"] {
            p.completed.insert(id.to_string());
        }
        p.best.insert("drill:treble".into(), 4);
        p.best.insert("drill:bass".into(), 9);
        let plan = build(&units, &songs, &p, 7);
        assert_eq!(plan.lesson.act, PlanAct::Lesson("1.3".into()));
        assert_eq!(plan.review.act, PlanAct::Drill("treble".into()));
    }

    #[test]
    fn finished_course_has_no_lesson_act() {
        let units = curriculum::all_units();
        let songs = all_songs();
        let mut p = Progress::default();
        for u in &units {
            for l in &u.lessons {
                p.completed.insert(l.id.clone());
            }
        }
        let plan = build(&units, &songs, &p, 3);
        assert_eq!(plan.lesson.act, PlanAct::Song("mary".into()));
        assert_eq!(plan.warmup.act, PlanAct::Drill("scales".into()));
        // the suggestion moves on with the learner, as the Songbook's does
        p.song_hands.entry("mary".into()).or_default().both = Some(90);
        let plan = build(&units, &songs, &p, 3);
        assert_eq!(plan.lesson.act, PlanAct::Song(crate::songs_b::suggested(&p).unwrap().into()));
        assert_ne!(plan.lesson.act, PlanAct::Song("mary".into()));
    }

    #[test]
    fn due_review_takes_the_review_slot_and_is_in_the_message() {
        let units = curriculum::all_units();
        let songs = all_songs();
        let mut p = Progress::default();
        crate::review::record_item(&mut p.review, "interval:5th", false, 90);
        crate::review::record_item(&mut p.review, "keysig:-3", false, 90);
        let plan = build(&units, &songs, &p, 100);
        assert_eq!(plan.review.act, PlanAct::Review);
        let (_, body) = message(&plan, 0, 15, 1);
        assert!(body.contains("Spaced review (2 due)"), "{}", body);
    }

    #[test]
    fn messages() {
        let units = curriculum::all_units();
        let songs = all_songs();
        let p = Progress::default();
        let plan = build(&units, &songs, &p, 0);
        let (t, b) = message(&plan, 3, 15, 4);
        assert_eq!(t, "15 minutes at the piano");
        assert!(b.starts_with("Today: ") && b.contains(" · warm-up: 3 min fingers + ") && b.contains(" · then "));
        let (t, b) = message(&plan, 15, 15, 4);
        assert_eq!(t, "Nice work today");
        assert!(b.contains("4 days"));
    }
}
