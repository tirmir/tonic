//! The EventKit side of [`Store`]. Kept thin: no decisions are made here.

use super::{Access, Due, Item, List, Source, Store, Want};
use crate::progress;
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::Bool;
use objc2::{sel, AnyThread};
use objc2_event_kit::{EKAlarm, EKAuthorizationStatus, EKCalendar, EKEntityType, EKEventStore, EKReminder, EKSourceType};
use objc2_foundation::{NSArray, NSCalendar, NSCalendarIdentifierGregorian, NSDate, NSDateComponents, NSError, NSObjectProtocol, NSString, NSTimeZone, NSURL};
use std::collections::HashMap;
use std::sync::mpsc::channel;
use std::time::Duration;

pub struct EventKit {
    store: Retained<EKEventStore>,
    /// Reminders from the last fetch and those added since, by identifier.
    seen: HashMap<String, Retained<EKReminder>>,
}

/// A fetch result on its way from EventKit's queue to ours.
struct Fetched(Retained<NSArray<EKReminder>>);
// SAFETY: the callback gives up the array; only the receiving thread touches it afterwards.
unsafe impl Send for Fetched {}

fn text(e: Retained<NSError>) -> String {
    e.localizedDescription().to_string()
}

fn gregorian() -> Option<Retained<NSCalendar>> {
    NSCalendar::calendarWithIdentifier(unsafe { NSCalendarIdentifierGregorian })
}

/// Local date components for `due`.
fn components(due: Due) -> Retained<NSDateComponents> {
    let date = progress::ymd_string(due.day);
    let mut part = date.split('-').map(|s| s.parse::<isize>().unwrap_or(1));
    let c = NSDateComponents::new();
    c.setCalendar(gregorian().as_deref());
    c.setTimeZone(Some(&NSTimeZone::localTimeZone()));
    c.setYear(part.next().unwrap_or(1970));
    c.setMonth(part.next().unwrap_or(1));
    c.setDay(part.next().unwrap_or(1));
    c.setHour(due.hour as isize);
    c.setMinute(due.min as isize);
    c
}

fn date(c: &NSDateComponents) -> Option<Retained<NSDate>> {
    gregorian()?.dateFromComponents(c)
}

fn due(c: &NSDateComponents) -> Option<Due> {
    let (y, m, d, h, min) = (c.year(), c.month(), c.day(), c.hour(), c.minute());
    // undefined components are NSIntegerMax
    if !(1970..10000).contains(&y) || !(1..=12).contains(&m) || !(1..=31).contains(&d) || !(0..24).contains(&h) || !(0..60).contains(&min) {
        return None;
    }
    Some(Due { day: progress::days_from_civil(y as i32, m as u32, d as u32), hour: h as u32, min: min as u32 })
}

impl EventKit {
    pub fn new() -> EventKit {
        EventKit { store: unsafe { EKEventStore::init(EKEventStore::alloc()) }, seen: HashMap::new() }
    }

    /// Show the system permission prompt; `done` gets the error, if there was one.
    pub fn request_access(&self, done: impl Fn(Option<String>) + 'static) {
        let handler = RcBlock::new(move |_granted: Bool, err: *mut NSError| {
            done(unsafe { err.as_ref() }.map(|e| e.localizedDescription().to_string()));
        });
        let ptr = RcBlock::as_ptr(&handler);
        unsafe {
            // macOS 14 and later; 13 only has the older call
            if self.store.respondsToSelector(sel!(requestFullAccessToRemindersWithCompletion:)) {
                self.store.requestFullAccessToRemindersWithCompletion(ptr);
            } else {
                #[allow(deprecated)]
                self.store.requestAccessToEntityType_completion(EKEntityType::Reminder, ptr);
            }
        }
    }

    fn calendar(&self, id: &str) -> Result<Retained<EKCalendar>, String> {
        unsafe { self.store.calendarWithIdentifier(&NSString::from_str(id)) }.ok_or_else(|| "the Tonic list disappeared".to_string())
    }

    fn reminder(&self, id: &str) -> Result<&Retained<EKReminder>, String> {
        self.seen.get(id).ok_or_else(|| "a reminder disappeared".to_string())
    }

    fn fill(r: &EKReminder, want: &Want) -> Result<(), String> {
        let c = components(want.due);
        let at = date(&c).ok_or("that reminder time does not exist")?;
        unsafe {
            r.setTitle(Some(&NSString::from_str(&want.title)));
            r.setNotes(Some(&NSString::from_str(&want.notes)));
            r.setURL(NSURL::URLWithString(&NSString::from_str(&want.url)).as_deref());
            r.setDueDateComponents(Some(&c));
            for old in r.alarms().iter().flat_map(|a| a.iter()) {
                r.removeAlarm(&old);
            }
            r.addAlarm(&EKAlarm::alarmWithAbsoluteDate(&at));
        }
        Ok(())
    }

    fn save(&self, r: &EKReminder) -> Result<(), String> {
        unsafe { self.store.saveReminder_commit_error(r, false) }.map_err(text)
    }
}

impl Store for EventKit {
    fn access(&mut self) -> Access {
        match unsafe { EKEventStore::authorizationStatusForEntityType(EKEntityType::Reminder) } {
            // FullAccess is what macOS 13 calls Authorized
            EKAuthorizationStatus::FullAccess => Access::Granted,
            EKAuthorizationStatus::NotDetermined => Access::NotAsked,
            _ => Access::Denied,
        }
    }

    fn refresh(&mut self) {
        self.seen.clear();
        unsafe {
            // drop anything staged and read what the other process or iCloud wrote
            self.store.reset();
            self.store.refreshSourcesIfNecessary();
        }
    }

    fn sources(&mut self) -> Vec<Source> {
        unsafe { self.store.sources() }
            .iter()
            .map(|s| unsafe { Source { id: s.sourceIdentifier().to_string(), title: s.title().to_string(), caldav: s.sourceType() == EKSourceType::CalDAV } })
            .collect()
    }

    fn default_source(&mut self) -> Option<String> {
        unsafe { self.store.defaultCalendarForNewReminders()?.source().map(|s| s.sourceIdentifier().to_string()) }
    }

    fn lists(&mut self) -> Vec<List> {
        unsafe { self.store.calendarsForEntityType(EKEntityType::Reminder) }
            .iter()
            .map(|c| unsafe {
                List { id: c.calendarIdentifier().to_string(), title: c.title().to_string(), source: c.source().map(|s| s.sourceIdentifier().to_string()).unwrap_or_default() }
            })
            .collect()
    }

    fn create_list(&mut self, source: &str, title: &str) -> Result<String, String> {
        unsafe {
            let source = self.store.sourceWithIdentifier(&NSString::from_str(source)).ok_or("the iCloud account disappeared")?;
            let cal = EKCalendar::calendarForEntityType_eventStore(EKEntityType::Reminder, &self.store);
            cal.setTitle(&NSString::from_str(title));
            cal.setSource(Some(&source));
            self.store.saveCalendar_commit_error(&cal, true).map_err(text)?;
            Ok(cal.calendarIdentifier().to_string())
        }
    }

    fn delete_list(&mut self, list: &str) -> Result<(), String> {
        let cal = self.calendar(list)?;
        unsafe { self.store.removeCalendar_commit_error(&cal, true) }.map_err(text)
    }

    fn items(&mut self, list: &str) -> Result<Vec<Item>, String> {
        let cal = self.calendar(list)?;
        let (tx, rx) = channel();
        let done = RcBlock::new(move |found: *mut NSArray<EKReminder>| {
            let _ = tx.send(unsafe { Retained::retain(found) }.map(Fetched));
        });
        let _request = unsafe {
            let predicate = self.store.predicateForRemindersInCalendars(Some(&NSArray::from_retained_slice(&[cal])));
            self.store.fetchRemindersMatchingPredicate_completion(&predicate, &done)
        };
        // a failed fetch must never look like an empty list
        let Fetched(found) = rx.recv_timeout(Duration::from_secs(15)).ok().flatten().ok_or("Reminders did not answer")?;
        let mut items = Vec::new();
        for r in found.iter() {
            let item = unsafe {
                let comps = r.dueDateComponents();
                let at = comps.as_deref().and_then(date);
                let alarms: Vec<_> = r.alarms().iter().flat_map(|a| a.iter()).collect();
                let alarm_ok = alarms.len() == 1
                    && match (alarms[0].absoluteDate(), &at) {
                        (Some(a), Some(b)) => (a.timeIntervalSince1970() - b.timeIntervalSince1970()).abs() < 1.0,
                        _ => false,
                    };
                Item {
                    id: r.calendarItemIdentifier().to_string(),
                    url: r.URL().and_then(|u| u.absoluteString()).map(|s| s.to_string()),
                    title: r.title().to_string(),
                    notes: r.notes().map(|n| n.to_string()).unwrap_or_default(),
                    due: comps.as_deref().and_then(due),
                    alarm_ok,
                    completed: r.isCompleted(),
                }
            };
            self.seen.insert(item.id.clone(), r);
            items.push(item);
        }
        Ok(items)
    }

    fn add(&mut self, list: &str, want: &Want) -> Result<String, String> {
        let cal = self.calendar(list)?;
        let r = unsafe { EKReminder::reminderWithEventStore(&self.store) };
        unsafe { r.setCalendar(Some(&cal)) };
        Self::fill(&r, want)?;
        self.save(&r)?;
        let id = unsafe { r.calendarItemIdentifier() }.to_string();
        self.seen.insert(id.clone(), r);
        Ok(id)
    }

    fn update(&mut self, item: &str, want: &Want) -> Result<(), String> {
        let r = self.reminder(item)?;
        Self::fill(r, want)?;
        self.save(r)
    }

    fn complete(&mut self, item: &str) -> Result<(), String> {
        let r = self.reminder(item)?;
        unsafe { r.setCompleted(true) };
        self.save(r)
    }

    fn remove(&mut self, item: &str) -> Result<(), String> {
        let r = self.reminder(item)?;
        unsafe { self.store.removeReminder_commit_error(r, false) }.map_err(text)
    }

    fn commit(&mut self) -> Result<(), String> {
        unsafe { self.store.commit() }.map_err(text)
    }
}
