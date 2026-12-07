//! Headless entry points: `Tonic --remind` and `Tonic --remind-now`.

use crate::notify::{self, Outcome};
use crate::{curriculum, plan, progress::Progress, progress, songs};
use std::time::Duration;

/// Compose today's notification from saved progress.
pub fn compose(progress: &Progress) -> (String, String) {
    let units = curriculum::all_units();
    let songs = songs::all_songs();
    let (y, m, d) = progress::local_ymd();
    let day = progress::days_from_civil(y, m, d);
    let plan = plan::build(&units, &songs, progress, day);
    plan::message(&plan, progress.minutes_today(), progress.settings.goal_minutes, progress.streak())
}

/// Run headless. `force` skips the "reminder disabled" check (used by --remind-now).
pub fn run(force: bool) -> i32 {
    let progress = Progress::load();
    if !force && !progress.settings.reminder {
        println!("reminder disabled, nothing to do");
        return 0;
    }
    let (title, body) = compose(&progress);
    println!("{} | {}", title, body);
    let wait = Duration::from_secs(if force { 60 } else { 30 });
    match notify::post(&title, &body, wait) {
        Outcome::Sent => {
            println!("notification delivered to Notification Center");
            0
        }
        Outcome::SentFallback => {
            println!("not running inside an app bundle: posted via osascript instead");
            0
        }
        Outcome::Denied => {
            println!("notification permission denied: enable Tonic in System Settings > Notifications");
            1
        }
        Outcome::Failed(e) => {
            println!("notification failed: {}", e);
            1
        }
    }
}
