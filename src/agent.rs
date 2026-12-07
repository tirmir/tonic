//! LaunchAgent that runs `Tonic --remind` every day at the chosen time.

use std::path::PathBuf;
use std::process::Command;

pub const LABEL: &str = "com.local.tonic.reminder";

pub fn home() -> String {
    std::env::var("HOME").unwrap_or_default()
}

pub fn plist_path() -> PathBuf {
    PathBuf::from(home()).join("Library/LaunchAgents").join(format!("{}.plist", LABEL))
}

pub fn log_path() -> PathBuf {
    PathBuf::from(home()).join("Library/Application Support/Tonic/remind.log")
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn xml_unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

/// The launchd property list for the reminder.
pub fn plist_xml(binary: &str, hour: u32, minute: u32, log: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>{label}</string>
    <key>ProgramArguments</key>
    <array>
        <string>{bin}</string>
        <string>--remind</string>
    </array>
    <key>StartCalendarInterval</key>
    <dict>
        <key>Hour</key>
        <integer>{hour}</integer>
        <key>Minute</key>
        <integer>{minute}</integer>
    </dict>
    <key>StandardOutPath</key>
    <string>{log}</string>
    <key>StandardErrorPath</key>
    <string>{log}</string>
</dict>
</plist>
"#,
        label = LABEL,
        bin = xml_escape(binary),
        hour = hour.min(23),
        minute = minute.min(59),
        log = xml_escape(log),
    )
}

/// First ProgramArguments entry of a plist written by `plist_xml`.
pub fn plist_binary(xml: &str) -> Option<String> {
    let i = xml.find("<key>ProgramArguments</key>")?;
    let rest = &xml[i..];
    let a = rest.find("<string>")? + "<string>".len();
    let b = rest[a..].find("</string>")? + a;
    Some(xml_unescape(&rest[a..b]))
}

/// True if the plist on disk already matches binary and time.
pub fn is_current(existing: &str, binary: &str, hour: u32, minute: u32) -> bool {
    existing == plist_xml(binary, hour, minute, &log_path().to_string_lossy())
}

/// Never touch launchd when TONIC_NO_AGENT is set (tests, snapshots).
pub fn disabled() -> bool {
    std::env::var("TONIC_NO_AGENT").is_ok()
}

/// Path of the installed app binary, only when running from inside a .app bundle.
pub fn bundle_binary() -> Option<String> {
    if disabled() || !crate::notify::in_bundle() {
        return None;
    }
    std::env::current_exe().ok().map(|p| p.to_string_lossy().to_string())
}

fn uid() -> u32 {
    unsafe { libc::getuid() }
}

fn launchctl(args: &[&str]) -> bool {
    Command::new("launchctl").args(args).output().map(|o| o.status.success()).unwrap_or(false)
}

fn bootout() {
    launchctl(&["bootout", &format!("gui/{}/{}", uid(), LABEL)]);
}

/// Write the plist and (re)load it into launchd.
pub fn install(binary: &str, hour: u32, minute: u32) -> Result<(), String> {
    let path = plist_path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    if let Some(dir) = log_path().parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    std::fs::write(&path, plist_xml(binary, hour, minute, &log_path().to_string_lossy())).map_err(|e| e.to_string())?;
    bootout();
    if launchctl(&["bootstrap", &format!("gui/{}", uid()), &path.to_string_lossy()]) {
        Ok(())
    } else {
        Err("launchctl bootstrap failed".into())
    }
}

/// Unload and delete the plist.
pub fn uninstall() {
    bootout();
    let _ = std::fs::remove_file(plist_path());
}

pub fn installed() -> bool {
    plist_path().exists()
}

/// Apply the reminder setting: install/refresh when enabled, remove when disabled.
pub fn apply(enabled: bool, hour: u32, minute: u32) {
    if disabled() {
        return;
    }
    if enabled {
        if let Some(bin) = bundle_binary() {
            let _ = install(&bin, hour, minute);
        }
    } else {
        uninstall();
    }
}

/// On launch: (re)install if enabled and the plist is missing or stale.
pub fn ensure(enabled: bool, hour: u32, minute: u32) {
    if disabled() || !enabled {
        return;
    }
    let Some(bin) = bundle_binary() else { return };
    let ok = std::fs::read_to_string(plist_path()).map(|x| is_current(&x, &bin, hour, minute)).unwrap_or(false);
    if !ok {
        let _ = install(&bin, hour, minute);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plist_contents() {
        let x = plist_xml("/Applications/Tonic.app/Contents/MacOS/Tonic", 21, 5, "/tmp/x.log");
        assert!(x.contains("<string>com.local.tonic.reminder</string>"));
        assert!(x.contains("<string>/Applications/Tonic.app/Contents/MacOS/Tonic</string>"));
        assert!(x.contains("<string>--remind</string>"));
        assert!(x.contains("<key>Hour</key>\n        <integer>21</integer>"));
        assert!(x.contains("<key>Minute</key>\n        <integer>5</integer>"));
        assert!(x.contains("StartCalendarInterval"));
    }

    #[test]
    fn plist_escapes_and_roundtrips() {
        let bin = "/Users/a&b/My <App>.app/Contents/MacOS/Tonic";
        let x = plist_xml(bin, 7, 30, "/tmp/x.log");
        assert!(!x.contains("a&b"));
        assert_eq!(plist_binary(&x).as_deref(), Some(bin));
    }

    #[test]
    fn staleness_detection() {
        let log = log_path().to_string_lossy().to_string();
        let x = plist_xml("/A/Tonic", 21, 0, &log);
        assert!(is_current(&x, "/A/Tonic", 21, 0));
        assert!(!is_current(&x, "/B/Tonic", 21, 0));
        assert!(!is_current(&x, "/A/Tonic", 20, 0));
    }

    #[test]
    fn clamps_time() {
        let x = plist_xml("/A", 99, 99, "/l");
        assert!(x.contains("<integer>23</integer>") && x.contains("<integer>59</integer>"));
    }
}
