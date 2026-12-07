//! Local notifications through UserNotifications (macOS), with an osascript fallback
//! when the binary is not running from inside a .app bundle (UNUserNotificationCenter
//! raises an exception without a bundle).

#[derive(Debug, PartialEq)]
pub enum Outcome {
    Sent,
    /// Posted through `osascript` because we are not inside an app bundle.
    SentFallback,
    Denied,
    Failed(String),
}

/// True when the running executable lives in `Something.app/Contents/MacOS/`.
pub fn in_bundle() -> bool {
    std::env::current_exe().map(|p| p.to_string_lossy().contains(".app/Contents/MacOS/")).unwrap_or(false)
}

fn applescript_quote(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

pub fn fallback(title: &str, body: &str) -> Outcome {
    let script = format!("display notification \"{}\" with title \"{}\"", applescript_quote(body), applescript_quote(title));
    match std::process::Command::new("osascript").arg("-e").arg(script).output() {
        Ok(o) if o.status.success() => Outcome::SentFallback,
        Ok(o) => Outcome::Failed(String::from_utf8_lossy(&o.stderr).trim().to_string()),
        Err(e) => Outcome::Failed(e.to_string()),
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use super::Outcome;
    use block2::RcBlock;
    use objc2::runtime::Bool;
    use objc2_foundation::{NSDate, NSError, NSRunLoop, NSString};
    use objc2_user_notifications::{UNAuthorizationOptions, UNMutableNotificationContent, UNNotificationRequest, UNNotificationSound, UNUserNotificationCenter};
    use std::sync::atomic::{AtomicU8, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    const PENDING: u8 = 0;
    const OK: u8 = 1;
    const NO: u8 = 2;

    fn pump_until(flag: &AtomicU8, timeout: Duration) -> u8 {
        let start = Instant::now();
        let rl = NSRunLoop::currentRunLoop();
        while flag.load(Ordering::SeqCst) == PENDING && start.elapsed() < timeout {
            let until = NSDate::dateWithTimeIntervalSinceNow(0.05);
            rl.runUntilDate(&until);
        }
        flag.load(Ordering::SeqCst)
    }

    /// Ask for permission (alert + sound). Fire and forget; used from the GUI.
    pub fn request_authorization() {
        let center = UNUserNotificationCenter::currentNotificationCenter();
        let handler = RcBlock::new(|_granted: Bool, _err: *mut NSError| {});
        center.requestAuthorizationWithOptions_completionHandler(UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound, &handler);
    }

    /// Post a notification and wait for the completion handlers (headless use).
    pub fn post(title: &str, body: &str, wait: Duration) -> Outcome {
        let center = UNUserNotificationCenter::currentNotificationCenter();
        let granted = Arc::new(AtomicU8::new(PENDING));
        let g2 = granted.clone();
        let handler = RcBlock::new(move |ok: Bool, _err: *mut NSError| {
            g2.store(if ok.as_bool() { OK } else { NO }, Ordering::SeqCst);
        });
        center.requestAuthorizationWithOptions_completionHandler(UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound, &handler);
        match pump_until(&granted, wait) {
            OK => {}
            NO => return Outcome::Denied,
            _ => return Outcome::Failed("timed out waiting for notification permission".into()),
        }

        let content = UNMutableNotificationContent::new();
        content.setTitle(&NSString::from_str(title));
        content.setBody(&NSString::from_str(body));
        content.setSound(Some(&UNNotificationSound::defaultSound()));
        let id = NSString::from_str("tonic.daily.reminder");
        let request = UNNotificationRequest::requestWithIdentifier_content_trigger(&id, &content, None);

        let done = Arc::new(AtomicU8::new(PENDING));
        let err_msg: Arc<Mutex<String>> = Arc::new(Mutex::new(String::new()));
        let (d2, e2) = (done.clone(), err_msg.clone());
        let added = RcBlock::new(move |err: *mut NSError| {
            if err.is_null() {
                d2.store(OK, Ordering::SeqCst);
            } else {
                let msg = unsafe { (*err).localizedDescription().to_string() };
                if let Ok(mut m) = e2.lock() {
                    *m = msg;
                }
                d2.store(NO, Ordering::SeqCst);
            }
        });
        center.addNotificationRequest_withCompletionHandler(&request, Some(&added));
        match pump_until(&done, wait) {
            OK => Outcome::Sent,
            NO => Outcome::Failed(err_msg.lock().map(|m| m.clone()).unwrap_or_default()),
            _ => Outcome::Failed("timed out adding notification".into()),
        }
    }
}

/// Request notification permission from inside the GUI (no-op outside a bundle).
pub fn request_authorization() {
    #[cfg(target_os = "macos")]
    if in_bundle() {
        mac::request_authorization();
    }
}

/// Post a notification, preferring UserNotifications, falling back to osascript.
pub fn post(title: &str, body: &str, wait: std::time::Duration) -> Outcome {
    #[cfg(target_os = "macos")]
    if in_bundle() {
        return mac::post(title, body, wait);
    }
    let _ = wait;
    fallback(title, body)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quoting() {
        assert_eq!(applescript_quote("a\"b\\c"), "a\\\"b\\\\c");
    }
}
