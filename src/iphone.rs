//! iPhone reminders: a week of practice reminders written to a dedicated "Tonic" list
//! in Apple Reminders. iCloud carries them to the phone, which alerts on its own, so
//! this works while the Mac sleeps.
//!
//! Everything that decides what to write is pure and talks to a [`Store`]; the only
//! code that knows about EventKit is the thin backend in `mac`. EventKit is never
//! touched outside an app bundle, in snapshot mode or with TONIC_NO_AGENT set.

use crate::curriculum::{self, Unit};
use crate::progress::{self, Progress};
use crate::songs::{self, Song};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub const LIST_TITLE: &str = "Tonic";
const MARKER: &str = "tonic://practice/";
/// Days kept in Reminders, today included.
pub const WINDOW: i64 = 7;

// ------------------------------------------------------------------ model

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Access {
    NotAsked,
    Denied,
    Granted,
}

/// A local wall-clock time. The backend turns it into a date, so DST is the system's job.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Due {
    /// Days since 1970-01-01, local calendar.
    pub day: i64,
    pub hour: u32,
    pub min: u32,
}

#[derive(Clone, Debug)]
pub struct Source {
    pub id: String,
    pub title: String,
    pub caldav: bool,
}

#[derive(Clone, Debug)]
pub struct List {
    pub id: String,
    pub title: String,
    pub source: String,
}

#[derive(Clone, Debug)]
pub struct Item {
    pub id: String,
    pub url: Option<String>,
    pub title: String,
    pub notes: String,
    pub due: Option<Due>,
    /// Exactly one alarm, at the due time.
    pub alarm_ok: bool,
    pub completed: bool,
}

/// What one of our reminders should look like.
#[derive(Clone, Debug, PartialEq)]
pub struct Want {
    pub url: String,
    pub title: String,
    pub notes: String,
    pub due: Due,
}

/// The parts of a reminders database that syncing needs. Changes are staged until `commit`.
pub trait Store {
    fn access(&mut self) -> Access;
    fn refresh(&mut self);
    fn sources(&mut self) -> Vec<Source>;
    /// Source of the default list for new reminders.
    fn default_source(&mut self) -> Option<String>;
    fn lists(&mut self) -> Vec<List>;
    fn create_list(&mut self, source: &str, title: &str) -> Result<String, String>;
    fn delete_list(&mut self, list: &str) -> Result<(), String>;
    fn items(&mut self, list: &str) -> Result<Vec<Item>, String>;
    /// Returns the new item's identifier.
    fn add(&mut self, list: &str, want: &Want) -> Result<String, String>;
    fn update(&mut self, item: &str, want: &Want) -> Result<(), String>;
    fn complete(&mut self, item: &str) -> Result<(), String>;
    fn remove(&mut self, item: &str) -> Result<(), String>;
    fn commit(&mut self) -> Result<(), String>;
}

/// What Tonic remembers between syncs (`iphone.json`, apart from progress.json so the
/// headless run never rewrites the learner's progress).
#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct State {
    pub calendar_id: Option<String>,
    /// We made that list, so we may delete it once it is empty.
    pub created: bool,
    /// The setting was turned off and our reminders have been removed.
    pub cleaned: bool,
    /// Identifiers of our reminders and their day, in case the URL marker is lost.
    pub items: BTreeMap<String, i64>,
    /// Days whose reminder was completed, so they are not made again.
    pub done: BTreeSet<i64>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Status {
    Off,
    /// Not running from Tonic.app, so Reminders cannot be used.
    Unavailable,
    Syncing,
    Waiting,
    Denied,
    NoICloud,
    Synced,
    Error(String),
}

impl Status {
    /// The line shown in Settings. It never says anything reached the phone: we cannot know.
    pub fn line(&self) -> String {
        match self {
            Status::Off => "Off.".into(),
            Status::Unavailable => "Works only when Tonic runs from the app bundle (Tonic.app).".into(),
            Status::Syncing => "Updating Reminders…".into(),
            Status::Waiting => "Waiting for permission to use Reminders.".into(),
            Status::Denied => "Permission denied. Allow Tonic in System Settings > Privacy & Security > Reminders.".into(),
            Status::NoICloud => "No iCloud Reminders account found, so nothing was created. Switch on Reminders in iCloud settings.".into(),
            Status::Synced => format!("Next {} days added to the {} list in Reminders.", WINDOW, LIST_TITLE),
            Status::Error(e) => format!("Could not update Reminders: {}", e),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Report {
    pub status: Status,
    /// Today has one of our incomplete reminders, alarmed at the reminder time.
    pub today_alert: bool,
}

impl Report {
    fn of(status: Status) -> Report {
        Report { status, today_alert: false }
    }
}

/// Everything a sync needs to know about the learner and the clock.
#[derive(Clone, Debug)]
pub struct Input {
    pub enabled: bool,
    pub today: i64,
    /// Minutes since local midnight.
    pub now_min: u32,
    pub hour: u32,
    pub min: u32,
    pub goal_met: bool,
    pub title: String,
    /// The plan text for each day of the window.
    pub plans: Vec<String>,
    /// Wording for days further ahead than the next reminder.
    pub later: String,
}

pub fn input(p: &Progress, units: &[Unit], songs: &[Song], today: i64, now_min: u32) -> Input {
    let goal = p.settings.goal_minutes;
    let secs = p.practice_secs.get(&progress::ymd_string(today)).copied().unwrap_or(0);
    let plans = (0..WINDOW)
        .map(|i| crate::plan::message(&crate::plan::build(units, songs, p, today + i), 0, goal.max(1), 0).1)
        .collect();
    // further ahead, only the next unfinished lesson is certain: any progress syncs again
    let later = match units.iter().flat_map(|u| u.lessons.iter()).find(|l| !p.is_done(&l.id)) {
        _ if p.singplay.daily_plan => match p.singplay.next() {
            Some(at) => format!("Next in Sing & Play: {}. Open Tonic for the full plan.", crate::singplay::step_name(at)),
            None => "Open Tonic and sing a song you know.".to_string(),
        },
        Some(l) => format!("Next lesson in your course: {}. Open Tonic for the full plan.", l.title),
        None => "Open Tonic for the day's plan.".to_string(),
    };
    Input {
        enabled: p.settings.iphone_reminders,
        today,
        now_min,
        hour: p.settings.reminder_hour.min(23),
        min: p.settings.reminder_min.min(59),
        goal_met: secs / 60 >= goal,
        title: format!("{} minutes of piano", goal),
        plans,
        later,
    }
}

pub fn marker(day: i64) -> String {
    format!("{}{}", MARKER, progress::ymd_string(day))
}

fn marker_day(url: &str) -> Option<i64> {
    let mut it = url.strip_prefix(MARKER)?.split('-');
    let y: i32 = it.next()?.parse().ok()?;
    let m: u32 = it.next()?.parse().ok()?;
    let d: u32 = it.next()?.parse().ok()?;
    Some(progress::days_from_civil(y, m, d))
}

// ------------------------------------------------------------------ sync

type Persist<'a> = dyn FnMut(&State) -> Result<(), String> + 'a;

/// The day of a reminder we made, or `None` for anything else.
fn ours(state: &State, item: &Item) -> Option<i64> {
    item.url.as_deref().and_then(marker_day).or_else(|| state.items.get(&item.id).copied())
}

/// Bring Reminders in line with `input`. Safe to repeat.
pub fn sync(store: &mut dyn Store, state: &mut State, input: &Input, persist: &mut Persist) -> Report {
    let result = if input.enabled { publish(store, state, input, persist) } else { withdraw(store, state, persist) };
    result.unwrap_or_else(|e| Report::of(Status::Error(e)))
}

enum Found {
    List(String),
    NoICloud,
}

/// Our list: the remembered one, else one of ours found again, else a new one in iCloud.
/// A list is never taken over just because it is called "Tonic".
fn our_list(store: &mut dyn Store, state: &mut State, persist: &mut Persist) -> Result<Found, String> {
    let lists = store.lists();
    if let Some(id) = &state.calendar_id {
        if lists.iter().any(|l| &l.id == id) {
            return Ok(Found::List(id.clone()));
        }
    }
    let sources = store.sources();
    let icloud = sources.iter().find(|s| s.caldav && s.title.eq_ignore_ascii_case("icloud")).map(|s| s.id.clone());
    let source = icloud.or_else(|| {
        let d = store.default_source()?;
        sources.iter().find(|s| s.id == d && s.caldav).map(|s| s.id.clone())
    });
    let Some(source) = source else { return Ok(Found::NoICloud) };
    // identifiers can change when an account resyncs: our marker inside says it is ours
    for l in lists.iter().filter(|l| l.source == source && l.title == LIST_TITLE) {
        if store.items(&l.id)?.iter().any(|i| i.url.as_deref().and_then(marker_day).is_some()) {
            state.created &= state.calendar_id.is_some();
            state.calendar_id = Some(l.id.clone());
            persist(state)?;
            return Ok(Found::List(l.id.clone()));
        }
    }
    // make sure we can remember the list before making one
    persist(state)?;
    let id = store.create_list(&source, LIST_TITLE)?;
    state.calendar_id = Some(id.clone());
    state.created = true;
    state.items.clear();
    persist(state)?;
    Ok(Found::List(id))
}

fn publish(store: &mut dyn Store, state: &mut State, input: &Input, persist: &mut Persist) -> Result<Report, String> {
    match store.access() {
        Access::NotAsked => return Ok(Report::of(Status::Waiting)),
        Access::Denied => return Ok(Report::of(Status::Denied)),
        Access::Granted => {}
    }
    store.refresh();
    state.cleaned = false;
    let list = match our_list(store, state, persist)? {
        Found::List(id) => id,
        Found::NoICloud => return Ok(Report::of(Status::NoICloud)),
    };
    let today = input.today;
    let window = today..today + WINDOW;

    let mut days: BTreeMap<i64, Vec<Item>> = BTreeMap::new();
    for item in store.items(&list)? {
        if let Some(day) = ours(state, &item) {
            days.entry(day).or_default().push(item);
        }
    }

    // Sort out what is there: keep at most one open reminder per day in the window.
    let mut keep: BTreeMap<i64, Item> = BTreeMap::new();
    let mut ids: BTreeMap<String, i64> = BTreeMap::new();
    for (day, items) in days {
        let (completed, mut open): (Vec<Item>, Vec<Item>) = items.into_iter().partition(|i| i.completed);
        ids.extend(completed.iter().map(|i| (i.id.clone(), day)));
        if !completed.is_empty() {
            state.done.insert(day);
        } else if !open.is_empty() {
            // present and open (perhaps un-ticked on the phone): that is the truth
            state.done.remove(&day);
        }
        open.sort_by(|a, b| b.url.is_some().cmp(&a.url.is_some()).then(a.id.cmp(&b.id)));
        let mut open = open.into_iter();
        if completed.is_empty() && window.contains(&day) {
            if let Some(first) = open.next() {
                keep.insert(day, first);
            }
        }
        // stale days and duplicates
        for extra in open {
            store.remove(&extra.id)?;
        }
    }

    let ahead = |day: i64| day > today || input.now_min < input.hour * 60 + input.min;
    let next = window.clone().find(|&d| ahead(d) && !state.done.contains(&d) && !(d == today && input.goal_met));
    let mut today_alert = false;
    for (i, day) in window.clone().enumerate() {
        let item = keep.get(&day);
        if day == today && input.goal_met {
            if let Some(item) = item {
                store.complete(&item.id)?;
                state.done.insert(day);
                ids.insert(item.id.clone(), day);
            }
            continue;
        }
        let notes = if day == today || Some(day) == next { input.plans.get(i).unwrap_or(&input.later) } else { &input.later };
        let want = Want { url: marker(day), title: input.title.clone(), notes: notes.clone(), due: Due { day, hour: input.hour, min: input.min } };
        match item {
            Some(item) => {
                ids.insert(item.id.clone(), day);
                // once its time has passed today's reminder is left exactly as it is
                let changed = item.title != want.title || item.notes != want.notes || item.due != Some(want.due) || !item.alarm_ok;
                if ahead(day) && changed {
                    store.update(&item.id, &want)?;
                }
                if day == today {
                    today_alert = if ahead(day) { true } else { item.due == Some(want.due) && item.alarm_ok };
                }
            }
            None if ahead(day) && !state.done.contains(&day) => {
                let id = store.add(&list, &want)?;
                ids.insert(id, day);
                today_alert |= day == today;
            }
            None => {}
        }
    }
    store.commit()?;
    state.items = ids;
    state.done.retain(|&d| d >= today - 1);
    persist(state)?;
    Ok(Report { status: Status::Synced, today_alert })
}

/// The setting is off: take back our open reminders, and the list if we made it and
/// nothing at all is left in it.
fn withdraw(store: &mut dyn Store, state: &mut State, persist: &mut Persist) -> Result<Report, String> {
    let Some(list) = state.calendar_id.clone() else { return Ok(Report::of(Status::Off)) };
    if state.cleaned {
        return Ok(Report::of(Status::Off));
    }
    if store.access() != Access::Granted {
        return Ok(Report::of(Status::Error("no permission, so Tonic's reminders could not be removed.".into())));
    }
    store.refresh();
    if store.lists().iter().any(|l| l.id == list) {
        let mut left = 0;
        for item in store.items(&list)? {
            if !item.completed && ours(state, &item).is_some() {
                store.remove(&item.id)?;
            } else {
                left += 1;
            }
        }
        store.commit()?;
        if state.created && left == 0 {
            store.delete_list(&list)?;
            state.calendar_id = None;
            state.created = false;
        }
    } else {
        state.calendar_id = None;
        state.created = false;
    }
    state.items.clear();
    state.cleaned = true;
    persist(state)?;
    Ok(Report::of(Status::Off))
}

// ------------------------------------------------------------------ files

fn support_dir() -> PathBuf {
    PathBuf::from(crate::agent::home()).join("Library/Application Support/Tonic")
}

fn load_state(dir: &Path) -> State {
    std::fs::read_to_string(dir.join("iphone.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

fn save_state(dir: &Path, state: &State) -> Result<(), String> {
    let text = serde_json::to_string_pretty(state).map_err(|e| e.to_string())?;
    let tmp = dir.join("iphone.json.tmp");
    std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, dir.join("iphone.json"))).map_err(|e| e.to_string())
}

/// Held while syncing, so the app and the headless run never write at once.
fn lock(dir: &Path, wait: std::time::Duration) -> Option<std::fs::File> {
    use std::os::fd::AsRawFd;
    std::fs::create_dir_all(dir).ok()?;
    let file = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(dir.join("iphone.lock")).ok()?;
    let start = std::time::Instant::now();
    loop {
        // released when the file is closed
        if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 {
            return Some(file);
        }
        if start.elapsed() > wait {
            return None;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

fn local_now() -> (i64, u32) {
    unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        let day = progress::days_from_civil(tm.tm_year + 1900, tm.tm_mon as u32 + 1, tm.tm_mday as u32);
        (day, (tm.tm_hour * 60 + tm.tm_min) as u32)
    }
}

/// Whether this process may use EventKit at all.
pub fn available() -> bool {
    cfg!(target_os = "macos") && !crate::agent::disabled() && crate::notify::in_bundle()
}

/// One locked sync against the real store. `load` runs under the lock.
fn run_once(store: &mut dyn Store, load: impl FnOnce() -> Option<Progress>) -> Report {
    let dir = support_dir();
    let Some(_held) = lock(&dir, std::time::Duration::from_secs(20)) else {
        return Report::of(Status::Error("another copy of Tonic is still updating them.".into()));
    };
    let Some(progress) = load() else { return Report::of(Status::Off) };
    let mut state = load_state(&dir);
    let (today, now_min) = local_now();
    let input = input(&progress, &curriculum::all_units(), &songs::all_songs(), today, now_min);
    sync(store, &mut state, &input, &mut |s| save_state(&dir, s))
}

// ------------------------------------------------------------------ worker

#[cfg(target_os = "macos")]
mod mac;
#[cfg(target_os = "macos")]
mod worker;

#[cfg(target_os = "macos")]
pub use worker::{headless_sync, start, status, submit};

#[cfg(not(target_os = "macos"))]
mod other {
    use super::*;
    pub fn start(_ctx: &eframe::egui::Context) {}
    pub fn submit(_p: &Progress, _ask: bool) {}
    pub fn status() -> Status {
        Status::Unavailable
    }
    pub fn headless_sync(_wait: std::time::Duration) -> Option<Report> {
        None
    }
}
#[cfg(not(target_os = "macos"))]
pub use other::{headless_sync, start, status, submit};

#[cfg(test)]
mod tests;
