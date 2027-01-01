//! Syncing against an in-memory store. Nothing here goes near EventKit.

use super::*;
use crate::progress::days_from_civil;

#[derive(Clone)]
struct Fake {
    access: Access,
    sources: Vec<Source>,
    default_source: Option<String>,
    lists: Vec<List>,
    /// (list, item)
    items: Vec<(String, Item)>,
    next: u32,
    /// Every change asked of the store.
    writes: u32,
    /// Mimic an account that does not keep the URL field.
    drops_urls: bool,
    fail_fetch: bool,
}

impl Fake {
    fn new() -> Fake {
        let src = |id: &str, title: &str, caldav| Source { id: id.into(), title: title.into(), caldav };
        Fake {
            access: Access::Granted,
            sources: vec![src("local", "On My Mac", false), src("icl", "iCloud", true)],
            default_source: Some("icl".into()),
            lists: vec![List { id: "home".into(), title: "Reminders".into(), source: "icl".into() }],
            items: vec![],
            next: 0,
            writes: 0,
            drops_urls: false,
            fail_fetch: false,
        }
    }
    fn id(&mut self) -> String {
        self.next += 1;
        self.writes += 1;
        format!("id{:03}", self.next)
    }
    fn user_item(&mut self, list: &str, title: &str) -> String {
        let id = self.id();
        self.items.push((list.into(), Item { id: id.clone(), url: None, title: title.into(), notes: String::new(), due: None, alarm_ok: false, completed: false }));
        id
    }
    fn find(&mut self, id: &str) -> Result<&mut Item, String> {
        self.items.iter_mut().find(|(_, i)| i.id == id).map(|(_, i)| i).ok_or_else(|| "gone".into())
    }
    fn ours(&self) -> Vec<&Item> {
        let mut v: Vec<&Item> = self.items.iter().map(|(_, i)| i).filter(|i| i.url.is_some() || i.title.ends_with("minutes of piano")).collect();
        v.sort_by_key(|i| i.due.map(|d| d.day));
        v
    }
    fn days(&self) -> Vec<i64> {
        self.ours().iter().filter_map(|i| i.due.map(|d| d.day)).collect()
    }
}

impl Store for Fake {
    fn access(&mut self) -> Access {
        self.access
    }
    fn refresh(&mut self) {}
    fn sources(&mut self) -> Vec<Source> {
        self.sources.clone()
    }
    fn default_source(&mut self) -> Option<String> {
        self.default_source.clone()
    }
    fn lists(&mut self) -> Vec<List> {
        self.lists.clone()
    }
    fn create_list(&mut self, source: &str, title: &str) -> Result<String, String> {
        let id = self.id();
        self.lists.push(List { id: id.clone(), title: title.into(), source: source.into() });
        Ok(id)
    }
    fn delete_list(&mut self, list: &str) -> Result<(), String> {
        self.writes += 1;
        self.lists.retain(|l| l.id != list);
        self.items.retain(|(l, _)| l != list);
        Ok(())
    }
    fn items(&mut self, list: &str) -> Result<Vec<Item>, String> {
        if self.fail_fetch {
            return Err("Reminders did not answer".into());
        }
        Ok(self.items.iter().filter(|(l, _)| l == list).map(|(_, i)| i.clone()).collect())
    }
    fn add(&mut self, list: &str, w: &Want) -> Result<String, String> {
        let id = self.id();
        let url = Some(w.url.clone()).filter(|_| !self.drops_urls);
        self.items.push((list.into(), Item { id: id.clone(), url, title: w.title.clone(), notes: w.notes.clone(), due: Some(w.due), alarm_ok: true, completed: false }));
        Ok(id)
    }
    fn update(&mut self, item: &str, w: &Want) -> Result<(), String> {
        self.writes += 1;
        let keep_url = !self.drops_urls;
        let i = self.find(item)?;
        i.url = Some(w.url.clone()).filter(|_| keep_url);
        (i.title, i.notes, i.due, i.alarm_ok) = (w.title.clone(), w.notes.clone(), Some(w.due), true);
        Ok(())
    }
    fn complete(&mut self, item: &str) -> Result<(), String> {
        self.writes += 1;
        self.find(item)?.completed = true;
        Ok(())
    }
    fn remove(&mut self, item: &str) -> Result<(), String> {
        self.writes += 1;
        self.find(item)?;
        self.items.retain(|(_, i)| i.id != item);
        Ok(())
    }
    fn commit(&mut self) -> Result<(), String> {
        Ok(())
    }
}

const NOON: u32 = 12 * 60;

fn day() -> i64 {
    days_from_civil(2026, 12, 28)
}

fn on() -> Progress {
    let mut p = Progress::default();
    p.dry = true;
    p.settings.iphone_reminders = true;
    p
}

fn inp(p: &Progress, today: i64, now: u32) -> Input {
    input(p, &curriculum::all_units(), &songs::all_songs(), today, now)
}

fn run(f: &mut Fake, s: &mut State, i: &Input) -> Report {
    sync(f, s, i, &mut |_| Ok(()))
}

fn practised(p: &mut Progress, day: i64, minutes: u32) {
    p.practice_secs.insert(progress::ymd_string(day), minutes * 60);
}

fn list_id(s: &State) -> String {
    s.calendar_id.clone().unwrap()
}

#[test]
fn plans_seven_days_across_the_year_end() {
    let (mut f, mut s, p) = (Fake::new(), State::default(), on());
    let r = run(&mut f, &mut s, &inp(&p, day(), NOON));
    assert_eq!(r.status, Status::Synced);
    assert!(r.today_alert);
    assert_eq!(f.days(), (day()..day() + 7).collect::<Vec<_>>());
    let ours = f.ours();
    assert_eq!(ours[0].url.as_deref(), Some("tonic://practice/2026-12-28"));
    assert_eq!(ours[6].url.as_deref(), Some("tonic://practice/2027-01-03"));
    assert!(ours.iter().all(|i| i.title == "15 minutes of piano" && i.alarm_ok && i.due.map(|d| (d.hour, d.min)) == Some((21, 0))));
    assert!(ours[0].notes.starts_with("Today: "), "{}", ours[0].notes);
    assert!(ours[1..].iter().all(|i| i.notes.starts_with("Next lesson in your course: ")), "{}", ours[1].notes);
    let list = f.lists.iter().find(|l| l.id == list_id(&s)).unwrap();
    assert_eq!((list.title.as_str(), list.source.as_str(), s.created), ("Tonic", "icl", true));
}

#[test]
fn marker_round_trips_over_leap_days_and_years() {
    for (y, m, d) in [(2028, 2, 29), (2026, 12, 31), (2027, 1, 1), (2027, 3, 14)] {
        let n = days_from_civil(y, m, d);
        assert_eq!(marker_day(&marker(n)), Some(n));
    }
    assert_eq!(marker_day("https://example.com"), None);
}

#[test]
fn a_passed_time_starts_tomorrow() {
    let (mut f, mut s, p) = (Fake::new(), State::default(), on());
    let r = run(&mut f, &mut s, &inp(&p, day(), 21 * 60));
    assert!(!r.today_alert, "nothing will alert today, so the Mac must");
    assert_eq!(f.days(), (day() + 1..day() + 7).collect::<Vec<_>>());
    assert!(f.ours()[0].notes.starts_with("Today: "), "the next one carries the plan");
}

#[test]
fn repeating_changes_nothing() {
    for drops_urls in [false, true] {
        let (mut f, mut s, p) = (Fake::new(), State::default(), on());
        f.drops_urls = drops_urls;
        let i = inp(&p, day(), NOON);
        run(&mut f, &mut s, &i);
        let (writes, state) = (f.writes, s.clone());
        run(&mut f, &mut s, &i);
        run(&mut f, &mut s, &i);
        assert_eq!((f.writes, f.items.len()), (writes, 7), "drops_urls {drops_urls}");
        assert_eq!(s, state);
    }
}

#[test]
fn a_time_or_goal_change_updates_in_place() {
    let (mut f, mut s, mut p) = (Fake::new(), State::default(), on());
    run(&mut f, &mut s, &inp(&p, day(), NOON));
    let ids: Vec<String> = f.ours().iter().map(|i| i.id.clone()).collect();
    p.settings.reminder_hour = 18;
    p.settings.goal_minutes = 20;
    run(&mut f, &mut s, &inp(&p, day(), NOON));
    assert_eq!(ids, f.ours().iter().map(|i| i.id.clone()).collect::<Vec<_>>());
    assert!(f.ours().iter().all(|i| i.title == "20 minutes of piano" && i.due.unwrap().hour == 18));
}

#[test]
fn meeting_the_goal_completes_today_only() {
    let (mut f, mut s, mut p) = (Fake::new(), State::default(), on());
    run(&mut f, &mut s, &inp(&p, day(), NOON));
    practised(&mut p, day(), 15);
    let r = run(&mut f, &mut s, &inp(&p, day(), NOON));
    assert!(!r.today_alert);
    let done: Vec<bool> = f.ours().iter().map(|i| i.completed).collect();
    assert_eq!(done, [true, false, false, false, false, false, false]);
    let writes = f.writes;
    run(&mut f, &mut s, &inp(&p, day(), NOON));
    assert_eq!(f.writes, writes);
}

#[test]
fn a_goal_already_met_makes_nothing_for_today() {
    let (mut f, mut s, mut p) = (Fake::new(), State::default(), on());
    practised(&mut p, day(), 40);
    run(&mut f, &mut s, &inp(&p, day(), NOON));
    assert_eq!(f.days(), (day() + 1..day() + 7).collect::<Vec<_>>());
}

#[test]
fn completed_on_the_phone_stays_completed() {
    for drops_urls in [false, true] {
        let (mut f, mut s, p) = (Fake::new(), State::default(), on());
        f.drops_urls = drops_urls;
        run(&mut f, &mut s, &inp(&p, day(), NOON));
        let third = f.ours()[2].id.clone();
        f.find(&third).unwrap().completed = true;
        run(&mut f, &mut s, &inp(&p, day(), NOON));
        assert!(f.find(&third).unwrap().completed);
        assert_eq!(f.items.len(), 7, "no replacement");
        // cleared away on the phone afterwards: still not made again
        f.items.retain(|(_, i)| i.id != third);
        run(&mut f, &mut s, &inp(&p, day(), NOON));
        assert_eq!(f.items.len(), 6);
    }
}

#[test]
fn old_open_reminders_go_and_completed_ones_stay() {
    let (mut f, mut s, p) = (Fake::new(), State::default(), on());
    run(&mut f, &mut s, &inp(&p, day(), NOON));
    let second = f.ours()[1].id.clone();
    f.find(&second).unwrap().completed = true;
    run(&mut f, &mut s, &inp(&p, day() + 3, NOON));
    let open: Vec<i64> = f.ours().iter().filter(|i| !i.completed).map(|i| i.due.unwrap().day).collect();
    assert_eq!(open, (day() + 3..day() + 10).collect::<Vec<_>>());
    assert!(f.find(&second).is_ok());
}

#[test]
fn the_evening_run_leaves_today_alone() {
    let (mut f, mut s, p) = (Fake::new(), State::default(), on());
    run(&mut f, &mut s, &inp(&p, day(), NOON));
    let today = f.ours()[0].clone();
    let r = run(&mut f, &mut s, &inp(&p, day(), 21 * 60));
    assert!(r.today_alert, "Reminders is alerting, so Tonic need not");
    let after = f.find(&today.id).unwrap();
    assert_eq!((after.completed, &after.notes, after.due), (false, &today.notes, today.due));
    assert_eq!(f.items.len(), 7);
}

#[test]
fn duplicates_are_folded_into_one() {
    let (mut f, mut s, p) = (Fake::new(), State::default(), on());
    run(&mut f, &mut s, &inp(&p, day(), NOON));
    let mut twin = f.ours()[0].clone();
    twin.id = "zz".into();
    f.items.push((list_id(&s), twin));
    run(&mut f, &mut s, &inp(&p, day(), NOON));
    assert_eq!(f.items.len(), 7);
}

#[test]
fn the_users_own_items_are_left_alone() {
    let (mut f, mut s, mut p) = (Fake::new(), State::default(), on());
    run(&mut f, &mut s, &inp(&p, day(), NOON));
    let inside = f.user_item(&list_id(&s), "Buy a metronome");
    let outside = f.user_item("home", "Milk");
    run(&mut f, &mut s, &inp(&p, day() + 30, NOON));
    assert!(f.find(&inside).is_ok() && f.find(&outside).is_ok());
    p.settings.iphone_reminders = false;
    run(&mut f, &mut s, &inp(&p, day() + 30, NOON));
    assert!(f.find(&inside).is_ok() && f.find(&outside).is_ok());
    assert!(f.lists.iter().any(|l| l.title == "Tonic"), "the list holds something, so it stays");
    assert_eq!(f.items.len(), 2);
}

#[test]
fn a_users_list_named_tonic_is_not_adopted() {
    let (mut f, mut s, mut p) = (Fake::new(), State::default(), on());
    f.lists.push(List { id: "mine".into(), title: "Tonic".into(), source: "icl".into() });
    let note = f.user_item("mine", "Gin and");
    run(&mut f, &mut s, &inp(&p, day(), NOON));
    assert_ne!(list_id(&s), "mine");
    assert_eq!(f.items.iter().filter(|(l, _)| l == "mine").count(), 1);
    p.settings.iphone_reminders = false;
    run(&mut f, &mut s, &inp(&p, day(), NOON));
    assert!(f.find(&note).is_ok() && f.lists.iter().any(|l| l.id == "mine"));
}

#[test]
fn a_deleted_list_is_made_again_once() {
    let (mut f, mut s, p) = (Fake::new(), State::default(), on());
    run(&mut f, &mut s, &inp(&p, day(), NOON));
    let old = list_id(&s);
    f.delete_list(&old).unwrap();
    run(&mut f, &mut s, &inp(&p, day(), NOON));
    run(&mut f, &mut s, &inp(&p, day(), NOON));
    assert_eq!(f.lists.iter().filter(|l| l.title == "Tonic").count(), 1);
    assert_eq!(f.items.len(), 7);
    assert_ne!(list_id(&s), old);
}

#[test]
fn our_list_is_found_again_by_its_marker() {
    let (mut f, mut s, p) = (Fake::new(), State::default(), on());
    run(&mut f, &mut s, &inp(&p, day(), NOON));
    // the account resynced and the list has a new identifier
    let old = list_id(&s);
    f.lists.iter_mut().find(|l| l.id == old).unwrap().id = "renamed".into();
    f.items.iter_mut().for_each(|(l, _)| *l = "renamed".into());
    run(&mut f, &mut s, &inp(&p, day(), NOON));
    assert_eq!((list_id(&s).as_str(), f.items.len(), s.created), ("renamed", 7, true));
    // the state file was lost: found, but no longer ours to delete
    let mut fresh = State::default();
    run(&mut f, &mut fresh, &inp(&p, day(), NOON));
    assert_eq!((list_id(&fresh).as_str(), f.items.len(), fresh.created), ("renamed", 7, false));
}

#[test]
fn turning_off_removes_our_reminders_and_our_empty_list() {
    let (mut f, mut s, mut p) = (Fake::new(), State::default(), on());
    run(&mut f, &mut s, &inp(&p, day(), NOON));
    p.settings.iphone_reminders = false;
    let r = run(&mut f, &mut s, &inp(&p, day(), NOON));
    assert_eq!((r.status, r.today_alert), (Status::Off, false));
    assert!(f.items.is_empty());
    assert_eq!((f.lists.len(), s.calendar_id.clone()), (1, None));
    let writes = f.writes;
    run(&mut f, &mut s, &inp(&p, day(), NOON));
    assert_eq!(f.writes, writes);
}

#[test]
fn a_list_with_history_is_kept_and_reused() {
    let (mut f, mut s, mut p) = (Fake::new(), State::default(), on());
    run(&mut f, &mut s, &inp(&p, day(), NOON));
    practised(&mut p, day(), 15);
    run(&mut f, &mut s, &inp(&p, day(), NOON));
    p.settings.iphone_reminders = false;
    run(&mut f, &mut s, &inp(&p, day(), NOON));
    assert_eq!(f.items.len(), 1);
    assert!(s.cleaned && f.lists.len() == 2);
    p.settings.iphone_reminders = true;
    run(&mut f, &mut s, &inp(&p, day(), NOON));
    assert_eq!((f.lists.len(), f.items.len()), (2, 7));
}

#[test]
fn never_used_and_off_touches_nothing() {
    let (mut f, mut s) = (Fake::new(), State::default());
    let r = run(&mut f, &mut s, &inp(&Progress::default(), day(), NOON));
    assert_eq!((r.status, f.writes), (Status::Off, 0));
}

#[test]
fn without_permission_nothing_is_written() {
    for (access, status) in [(Access::Denied, Status::Denied), (Access::NotAsked, Status::Waiting)] {
        let (mut f, mut s) = (Fake::new(), State::default());
        f.access = access;
        let r = run(&mut f, &mut s, &inp(&on(), day(), NOON));
        assert_eq!((r.status, r.today_alert, f.writes), (status, false, 0));
        assert_eq!(s, State::default());
    }
}

#[test]
fn without_icloud_nothing_is_created_locally() {
    let (mut f, mut s) = (Fake::new(), State::default());
    f.sources.retain(|x| !x.caldav);
    f.default_source = Some("local".into());
    let r = run(&mut f, &mut s, &inp(&on(), day(), NOON));
    assert_eq!((r.status, f.writes, s.calendar_id), (Status::NoICloud, 0, None));
}

#[test]
fn another_caldav_default_account_is_the_fallback() {
    let (mut f, mut s) = (Fake::new(), State::default());
    f.sources[1].title = "Fastmail".into();
    run(&mut f, &mut s, &inp(&on(), day(), NOON));
    assert_eq!(f.lists.last().unwrap().source, "icl");
}

#[test]
fn failures_are_reported_and_change_nothing() {
    let (mut f, mut s, p) = (Fake::new(), State::default(), on());
    run(&mut f, &mut s, &inp(&p, day(), NOON));
    f.fail_fetch = true;
    let writes = f.writes;
    let r = run(&mut f, &mut s, &inp(&p, day(), NOON));
    assert_eq!((r.status, r.today_alert, f.writes), (Status::Error("Reminders did not answer".into()), false, writes));
    // nothing is created if the list could not be remembered
    let (mut f, mut s) = (Fake::new(), State::default());
    let r = sync(&mut f, &mut s, &inp(&p, day(), NOON), &mut |_| Err("disk full".into()));
    assert_eq!((r.status, f.writes), (Status::Error("disk full".into()), 0));
}

#[test]
fn the_state_file_round_trips_and_the_lock_excludes() {
    let dir = std::env::temp_dir().join(format!("tonic-iphone-{}", std::process::id()));
    let held = lock(&dir, std::time::Duration::ZERO).expect("free");
    assert!(lock(&dir, std::time::Duration::ZERO).is_none());
    drop(held);
    assert!(lock(&dir, std::time::Duration::ZERO).is_some());
    let s = State { calendar_id: Some("x".into()), created: true, done: [day()].into(), items: [("a".to_string(), day())].into(), cleaned: false };
    save_state(&dir, &s).unwrap();
    assert_eq!(load_state(&dir), s);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn tests_never_reach_eventkit() {
    assert!(!available());
    assert!(headless_sync(std::time::Duration::from_secs(1)).is_none());
}
