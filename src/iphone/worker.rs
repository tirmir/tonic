//! The one background thread that talks to EventKit, so the UI never waits on it.

use super::mac::EventKit;
use super::*;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

enum Msg {
    /// Sync with this progress; `ask` means the user just asked to turn it on.
    Sync(Box<Progress>, bool),
    /// The permission prompt was answered.
    Answered(Option<String>),
}

static QUEUE: OnceLock<Sender<Msg>> = OnceLock::new();
static STATUS: Mutex<Status> = Mutex::new(Status::Off);

pub fn status() -> Status {
    if !available() {
        return Status::Unavailable;
    }
    STATUS.lock().map(|s| s.clone()).unwrap_or(Status::Off)
}

fn set_status(s: Status, ctx: &eframe::egui::Context) {
    if let Ok(mut held) = STATUS.lock() {
        *held = s;
    }
    ctx.request_repaint();
}

/// Start the worker. Call from the app only (not in snapshot mode); without it `submit`
/// does nothing.
pub fn start(ctx: &eframe::egui::Context) {
    if !available() || QUEUE.get().is_some() {
        return;
    }
    let (tx, rx) = channel::<Msg>();
    if QUEUE.set(tx.clone()).is_err() {
        return;
    }
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let mut store: Option<EventKit> = None;
        let mut latest: Option<Box<Progress>> = None;
        while let Ok(first) = rx.recv() {
            let mut ask = false;
            let mut failed = None;
            let mut msg = Ok(first);
            // coalesce: a burst of clicks becomes one sync of the newest progress
            loop {
                match msg {
                    Ok(Msg::Sync(p, a)) => {
                        ask |= a;
                        latest = Some(p);
                    }
                    Ok(Msg::Answered(e)) => {
                        failed = e;
                        // a store made before the answer does not see the reminders
                        store = None;
                    }
                    Err(RecvTimeoutError::Timeout) | Err(RecvTimeoutError::Disconnected) => break,
                }
                msg = rx.recv_timeout(Duration::from_millis(400));
            }
            let Some(p) = latest.as_deref().cloned() else { continue };
            let enabled = p.settings.iphone_reminders;
            // never used and not wanted: leave EventKit alone
            if !enabled {
                let state = load_state(&support_dir());
                if state.calendar_id.is_none() || state.cleaned {
                    set_status(Status::Off, &ctx);
                    continue;
                }
            }
            objc2::rc::autoreleasepool(|_| {
                let store = store.get_or_insert_with(EventKit::new);
                if enabled && store.access() == Access::NotAsked {
                    if ask {
                        let answered = tx.clone();
                        store.request_access(move |e| {
                            let _ = answered.send(Msg::Answered(e));
                        });
                    }
                    set_status(Status::Waiting, &ctx);
                    return;
                }
                let mut report = run_once(store, || Some(p));
                if let (Status::Denied, Some(e)) = (&report.status, failed) {
                    report.status = Status::Error(e);
                }
                set_status(report.status, &ctx);
            });
        }
    });
}

/// Queue a sync. `ask` may show the system permission prompt, so it is only for a click.
pub fn submit(p: &Progress, ask: bool) {
    let Some(tx) = QUEUE.get() else { return };
    if p.settings.iphone_reminders {
        if let Ok(mut s) = STATUS.lock() {
            *s = Status::Syncing;
        }
    }
    let _ = tx.send(Msg::Sync(Box::new(p.clone()), ask));
}

/// The 9 PM run: sync if already allowed (never prompts) and wait, at most `wait`.
pub fn headless_sync(wait: Duration) -> Option<Report> {
    if !available() {
        return None;
    }
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        objc2::rc::autoreleasepool(|_| {
            let mut store = EventKit::new();
            let report = if store.access() == Access::Granted {
                // The setting is read under the lock, in case the app has just changed
                // it. Only the app removes reminders, after the user turns them off.
                run_once(&mut store, || Some(Progress::load()).filter(|p| p.settings.iphone_reminders))
            } else {
                Report::of(Status::Denied)
            };
            let _ = tx.send(report);
        });
    });
    rx.recv_timeout(wait).ok()
}
