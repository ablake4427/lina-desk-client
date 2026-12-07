//! Lina Desk client policy.
//!
//! Lina Desk is a human-operated support client: the helper connects by ID,
//! the person at this device sees the request and presses Allow. This module
//! is the single place where the shipped build fixes its server, key and
//! permission defaults. It replaces RustDesk's external `custom.txt`
//! mechanism: nothing read from disk, the executable name or the command line
//! can change these values in this build.
//!
//! The values are written into the stock hbb_common setting maps, so the
//! existing precedence rules apply: OVERWRITE_* values win over saved options
//! and are never persisted as user overrides, HARD_SETTINGS drive the
//! `is_incoming_only`/`is_disable_*` switches, BUILTIN_SETTINGS hide UI.

use hbb_common::config;
use std::sync::Once;

// Two builds come from these sources (selected by LINA_DESK_VARIANT at build
// time, see build.rs):
// - client: the person being helped; incoming only, Allow decides.
// - operator: the owner's helper; outgoing only, nobody can connect to it.

/// Internal app/config name (config folder, IPC names). No spaces on purpose:
/// upstream assumes app names are alphanumeric. Distinct from stock RustDesk
/// so neither build shares RustDesk's folders.
#[cfg(not(lina_operator))]
pub const APP_NAME: &str = "LinaDesk";
#[cfg(lina_operator)]
pub const APP_NAME: &str = "LinaDeskOperator";
/// Name shown to people.
#[cfg(not(lina_operator))]
pub const DISPLAY_NAME: &str = "Lina Desk";
#[cfg(lina_operator)]
pub const DISPLAY_NAME: &str = "Lina Desk Operator";
/// True for the operator helper build.
pub const IS_OPERATOR: bool = cfg!(lina_operator);
/// Legal business name shown on the client.
pub const COMPANY_NAME: &str = "Xcode technologies SRL";
/// The only rendezvous/relay host this build talks to.
pub const SERVER_HOST: &str = "desk.xcode.it.com";
/// Public key of that server.
pub const SERVER_PUBLIC_KEY: &str = "SiKlUxIe00QSAPd1JXGLvb4Vxx8W4mxx4HnfqKWIqQI=";

/// Server options fixed for every session (Config::get_option reads these first).
const OVERWRITE_SETTINGS: &[(&str, &str)] = &[
    // Own server only, no public-server fallback.
    ("custom-rendezvous-server", SERVER_HOST),
    ("relay-server", SERVER_HOST),
    ("key", SERVER_PUBLIC_KEY),
    // Click-to-allow only: no permanent or one-time password access.
    ("approve-mode", "click"),
    ("verification-method", "use-temporary-password"),
    // Control, files and clipboard are ON by default (DEFAULT_SETTINGS below),
    // not fixed here: a fixed value wins over the person's own switch, so the
    // phone's "Transfer file" switch showed Off while files still went through.
    // Shell: never part of a normal session. A helper has to send a separate
    // Shell request, which shows its own Allow/Decline card.
    ("enable-terminal", "Y"),
    // Hidden in the pilot.
    ("enable-audio", "N"),
    ("enable-camera", "N"),
    ("enable-tunnel", "N"),
    ("enable-remote-restart", "N"),
    ("enable-record-session", "N"),
    ("enable-block-input", "N"),
    ("enable-privacy-mode", "N"),
    ("enable-remote-printer", "N"),
    ("allow-remote-config-modification", "N"),
    // Permissions come from the switches above, never from a "full access"
    // preset that would turn the always-off ones back on.
    ("access-mode", "custom"),
    // No LAN discovery and no direct IP access. The web socket transport is
    // off unless this run had to fall back to it (see `transport`).
    ("enable-lan-discovery", "N"),
    ("direct-server", "N"),
    ("allow-websocket", "N"),
];

/// Approved defaults the person at the device may switch off before a session
/// (the phone's Share screen page; during a session, the Allow card's switches
/// work per session): screen + control + files + clipboard on. A saved "N" from
/// the person wins; nothing else in the build saves one.
const DEFAULT_SETTINGS: &[(&str, &str)] = &[
    ("enable-keyboard", "Y"),
    ("enable-file-transfer", "Y"),
    // Text copy/paste both ways during a session, and file copy/paste between
    // the two PCs.
    ("enable-clipboard", "Y"),
    ("enable-file-copy-paste", "Y"),
];

/// Never offered, whatever a saved option, an access preset or the server
/// says: sound, camera, tunnels, remote restart, recording, block input,
/// privacy mode, remote printer.
pub const ALWAYS_OFF: &[&str] = &[
    "enable-audio",
    "enable-camera",
    "enable-tunnel",
    "enable-remote-restart",
    "enable-record-session",
    "enable-block-input",
    "enable-privacy-mode",
    "enable-remote-printer",
];

pub fn is_always_off(option: &str) -> bool {
    ALWAYS_OFF.contains(&option)
}

/// The same list by the names the Allow window uses for its switches.
pub fn is_always_off_switch(name: &str) -> bool {
    matches!(
        name,
        "audio"
            | "camera"
            | "tunnel"
            | "restart"
            | "recording"
            | "block_input"
            | "privacy_mode"
            | "remote_printer"
    )
}

/// Switch sides makes the helped device connect back to the helper. Neither
/// build can take part: the client only receives help (it never connects out)
/// and the operator helper never accepts an incoming session. So the operator
/// never offers it and the client never acts on a request for it.
pub fn refuses_switch_sides() -> bool {
    config::is_incoming_only() || config::is_outgoing_only()
}

/// Whether a device of this operating system can run a Shell (commands typed by the
/// helper) at all. A phone cannot: its client advertises no Shell, so a request for one
/// is refused at once instead of showing a card whose Allow gives the helper nothing.
pub fn shell_is_possible_on(os: &str) -> bool {
    !matches!(os, "android" | "ios")
}

/// How long a screen session the person allowed may stay gone before it ends for good. Within
/// this window a dropped session comes back by itself, and the phone keeps its screen capture
/// (Android asks for a fresh consent for every new capture, so a stopped one cannot resume
/// without a new question).
pub const DROP_RESUME_SECS: u64 = 120;

/// Lina Desk (phone): writes a line about a session where the phone's own log can be read
/// (logcat, tag LOG_SERVICE): the client's normal log goes to a file inside the app.
pub fn phone_log(msg: &str) {
    #[cfg(target_os = "android")]
    {
        let _ = scrap::android::call_main_service_set_by_name("rust_log", Some(msg), None);
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = msg;
    }
}

/// Whether the phone keeps its screen capture and the allowed entry after a connection ended.
/// Only for a screen session the person allowed (not narrowed since) that was lost, not ended:
/// an end by the person, by the helper, a refusal or a switched-off permission stops at once.
pub fn keeps_capture_after_drop(lost: bool, screen_session: bool, allowed: bool, narrowed: bool) -> bool {
    lost && screen_session && allowed && !narrowed
}

/// Local (per-user UI) options that stay fixed.
const OVERWRITE_LOCAL_SETTINGS: &[(&str, &str)] = &[
    // No upstream update check or auto update.
    ("enable-check-update", "N"),
    ("allow-auto-update", "N"),
    // Direct first: try a direct path over UDP and IPv6 before the relay.
    // Upstream leaves both off for any server that is not its public one.
    ("enable-udp-punch", "Y"),
    ("enable-ipv6-punch", "Y"),
    // No session recording, by hand or automatic.
    ("hide-recording-button", "Y"),
    ("allow-auto-record-outgoing", "N"),
    ("allow-auto-record-incoming", "N"),
    // The approved client look is the dark one; the Lina screens are drawn
    // for it, so the theme is fixed in this release.
    ("theme", "dark"),
];

/// Session defaults a new connection starts from. Lowest precedence: a choice
/// the user saves later (Settings, or the toolbar of one peer) overrides it.
const DEFAULT_DISPLAY_SETTINGS: &[(&str, &str)] = &[
    // Phone screens are far larger than the operator's window, so showing them
    // at their pixel size pushes them outside it. Fit them to the window.
    ("view_style", "adaptive"),
];

/// Operator only: every session shows delay, frame rate and codec, so a slow
/// link is seen at once.
const OPERATOR_DISPLAY_SETTINGS: &[(&str, &str)] = &[("show_quality_monitor", "Y")];

/// Switches read by `is_incoming_only`, `is_disable_*`.
const HARD_SETTINGS: &[(&str, &str)] = &[
    // No `disable-installation` for the client: it installs itself on first
    // run (service included), which is what lets the helper see and use
    // administrator prompts. The operator helper stays portable, see `apply`.
    ("disable-account", "Y"),
    ("disable-ab", "Y"),
    // No `disable-tcp-listen` on purpose: with it the client never tries the
    // intranet address or a punch and every session goes through the relay.
    // The helper tries the direct paths first (src/client.rs no longer forces
    // the relay); the relay is the fallback.
    // No server/security settings and no command-line option changes.
    ("disable-settings", "Y"),
];

/// UI switches.
const BUILTIN_SETTINGS: &[(&str, &str)] = &[
    ("hide-security-settings", "Y"),
    ("hide-network-settings", "Y"),
    ("hide-server-settings", "Y"),
    ("hide-proxy-settings", "Y"),
    ("hide-websocket-settings", "Y"),
    ("hide-remote-printer-settings", "Y"),
    ("hide-powered-by-me", "Y"),
    ("disable-change-permanent-password", "Y"),
    ("disable-change-id", "Y"),
    ("disable-unlock-pin", "Y"),
    ("allow-deep-link-password", "N"),
    ("allow-deep-link-server-settings", "N"),
    ("allow-logon-screen-password", "N"),
    ("allow-command-line-settings-when-settings-disabled", "N"),
];

/// Desktop only: no "Stop service" in the Windows tray and settings. On
/// Android the same option hides the Stop button, the Screen Capture row and
/// the floating window's Stop item, the only ways to stop sharing (desk-01).
const DESKTOP_BUILTIN_SETTINGS: &[(&str, &str)] = &[("hide-stop-service", "Y")];

fn builtin_settings(android: bool) -> Vec<(&'static str, &'static str)> {
    let mut values = BUILTIN_SETTINGS.to_vec();
    if !android {
        values.extend_from_slice(DESKTOP_BUILTIN_SETTINGS);
    }
    values
}

static APPLY: Once = Once::new();

fn put(map: &std::sync::RwLock<std::collections::HashMap<String, String>>, values: &[(&str, &str)]) {
    let mut map = map.write().unwrap();
    for (k, v) in values {
        map.insert((*k).to_owned(), (*v).to_owned());
    }
}

/// Apply the fixed Lina Desk policy. Safe to call more than once.
pub fn apply() {
    APPLY.call_once(|| {
        *config::APP_NAME.write().unwrap() = APP_NAME.to_owned();
        *config::PROD_RENDEZVOUS_SERVER.write().unwrap() = SERVER_HOST.to_owned();
        // Never take a server from the executable name.
        config::EXE_RENDEZVOUS_SERVER.write().unwrap().clear();
        put(&config::OVERWRITE_SETTINGS, OVERWRITE_SETTINGS);
        put(&config::DEFAULT_SETTINGS, DEFAULT_SETTINGS);
        put(&config::OVERWRITE_LOCAL_SETTINGS, OVERWRITE_LOCAL_SETTINGS);
        put(&config::DEFAULT_DISPLAY_SETTINGS, DEFAULT_DISPLAY_SETTINGS);
        put(&config::HARD_SETTINGS, HARD_SETTINGS);
        if IS_OPERATOR {
            // Operator helper: connects out only; it never registers for
            // incoming sessions, so this PC/phone cannot be controlled
            // through it.
            put(&config::HARD_SETTINGS, &[("conn-type", "outgoing")]);
            // The Lina app starts the helper as a plain program: no installer,
            // no service.
            put(&config::HARD_SETTINGS, &[("disable-installation", "Y")]);
            put(&config::DEFAULT_DISPLAY_SETTINGS, OPERATOR_DISPLAY_SETTINGS);
        } else {
            // Client: only receives help; no "connect to another PC".
            put(&config::HARD_SETTINGS, &[("conn-type", "incoming")]);
        }
        put(
            &config::BUILTIN_SETTINGS,
            &builtin_settings(cfg!(target_os = "android")),
        );
        install_panic_hook();
    });
}

/// Release builds abort on a panic and leave nothing behind. Write what
/// panicked and where into the log (and a plain `crash.txt` beside it, for a
/// process whose logger was not running yet) before the process goes away.
fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let location = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "unknown location".to_owned());
        let message = if let Some(s) = info.payload().downcast_ref::<&str>() {
            (*s).to_owned()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "no message".to_owned()
        };
        let thread = std::thread::current();
        let line = format!(
            "PANIC {} {} thread '{}' at {}: {}",
            DISPLAY_NAME,
            crate::VERSION,
            thread.name().unwrap_or("unnamed"),
            location,
            message
        );
        hbb_common::log::error!("{}", line);
        hbb_common::log::logger().flush();
        write_crash_line(&line);
        previous(info);
    }));
}

fn write_crash_line(line: &str) {
    use std::io::Write;
    let dir = config::Config::log_path();
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let path = dir.join("crash.txt");
    // Keep the file small: start over once it passes 256 KB.
    if std::fs::metadata(&path).map(|m| m.len() > 256 * 1024).unwrap_or(false) {
        let _ = std::fs::remove_file(&path);
    }
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        let _ = writeln!(
            file,
            "{} {}",
            hbb_common::chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
            line
        );
    }
}

/// How this device reaches the server when the network blocks the normal way.
///
/// A device first registers over UDP, the fastest way in and the one direct
/// connections need. Networks that drop UDP get TCP on the same port; networks
/// that only let web traffic out get a secure web socket on port 443 (the
/// server's web front door forwards `/ws/id` and `/ws/relay`). Each step is
/// taken only after the one before it failed in this run, and a dropped link
/// starts again from the top, so a laptop that leaves the office goes back to
/// the fast path by itself.
pub mod transport {
    use super::{config, SERVER_HOST};
    use std::sync::atomic::{AtomicU8, Ordering};

    pub const UDP: u8 = 0;
    pub const TCP: u8 = 1;
    pub const WEB: u8 = 2;

    static LEVEL: AtomicU8 = AtomicU8::new(UDP);

    pub fn level() -> u8 {
        LEVEL.load(Ordering::SeqCst)
    }

    fn set(level: u8) {
        LEVEL.store(level, Ordering::SeqCst);
        let mut settings = config::OVERWRITE_SETTINGS.write().unwrap();
        if level == WEB {
            settings.insert("allow-websocket".to_owned(), "Y".to_owned());
            // An https api server is what makes the web socket address secure
            // (wss on 443) instead of plain.
            settings.insert("api-server".to_owned(), format!("https://{SERVER_HOST}"));
        } else {
            settings.insert("allow-websocket".to_owned(), "N".to_owned());
            settings.remove("api-server");
        }
    }

    /// The current way in failed: take the next one. After the last one, start
    /// again from the top. Returns the new level.
    pub fn step_down() -> u8 {
        let next = match level() {
            UDP => TCP,
            TCP => WEB,
            _ => UDP,
        };
        set(next);
        hbb_common::log::info!("server link: switching to {}", name(next));
        next
    }

    /// Back to the fastest way in.
    pub fn reset() {
        if level() != UDP {
            set(UDP);
            hbb_common::log::info!("server link: back to {}", name(UDP));
        }
    }

    pub fn name(level: u8) -> &'static str {
        match level {
            UDP => "udp",
            TCP => "tcp",
            _ => "web socket on 443",
        }
    }
}

/// Operator helper only: what happens to a session, for the Lina app that opened it.
///
/// The Lina app starts the operator helper with `LINA_DESK_STATE_FILE` set to a file it owns
/// (named `helper-state.jsonl`, in a folder that exists) and removes that file before each
/// launch. The session code then appends one JSON line per event, so a program can read it:
/// - `connecting`: a connection attempt starts (the first one, and each reconnect);
/// - `message` with a `code` from `message_code`: the session window shows a message that
///   matters to the session (waiting for Allow, reconnecting by itself, why it cannot go on);
/// - `retry` with `retry`: the window's own decision after an error message, made in its
///   Dart code (`FfiModel.handleMsgBox` in `flutter/lib/models/model.dart`, where
///   `shouldAutoRetryOnOffline` and the `hasRetry` of the message decide), reported from there;
/// - `connected`: the session is up;
/// - `closed`: the owner closed the session window.
///
/// Each line carries the time, the client ID and what was opened (screen, files, shell), and
/// only fixed words: never a message's own text, which the other side can choose, and nothing
/// about the features that are always off. The client build never writes, and the operator
/// writes nothing when the variable is not set or names anything else.
pub mod session_report {
    use hbb_common::{log, serde_json};
    use std::{
        io::Write,
        path::{Path, PathBuf},
        sync::OnceLock,
    };

    /// The variable the Lina app sets when it starts the operator helper.
    pub const ENV_VAR: &str = "LINA_DESK_STATE_FILE";
    /// The only file name accepted, so the variable cannot point the helper at another file.
    pub const FILE_NAME: &str = "helper-state.jsonl";
    /// The client ID is what the owner connected to; a longer one is cut.
    const MAX_ID_CHARS: usize = 64;
    /// The Lina app removes the file before each launch; a session that keeps reconnecting for
    /// hours starts the file over instead of growing it without end.
    const MAX_FILE_BYTES: u64 = 256 * 1024;

    /// What one line adds to the time, ID, kind and event.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Extra {
        None,
        Code(&'static str),
        Retry(bool),
    }

    fn target() -> Option<&'static PathBuf> {
        static TARGET: OnceLock<Option<PathBuf>> = OnceLock::new();
        TARGET
            .get_or_init(|| {
                if !super::IS_OPERATOR {
                    return None;
                }
                let path = accept(Path::new(&std::env::var_os(ENV_VAR)?))?;
                log::info!("session states go to the Lina app");
                Some(path)
            })
            .as_ref()
    }

    /// Only an absolute path to a `helper-state.jsonl` whose folder exists.
    pub fn accept(path: &Path) -> Option<PathBuf> {
        if !path.is_absolute() || path.file_name()? != std::ffi::OsStr::new(FILE_NAME) {
            return None;
        }
        if !path.parent()?.is_dir() {
            return None;
        }
        Some(path.to_path_buf())
    }

    /// True when this run reports to the Lina app.
    pub fn enabled() -> bool {
        target().is_some()
    }

    /// A message the session window shows -> the fixed code the Lina app reads, or None for a
    /// message that does not change what the session is (information, the picture arriving,
    /// privacy mode, elevation, any other message). The texts are the fork's own stock words
    /// (src/client.rs, src/server/connection.rs); the message's text is never written.
    /// - `waiting`: the client is asked to press Allow;
    /// - `retrying`: the window reconnects by itself, always (the `restarting` types);
    /// - `direct-failed`: the direct path failed and the window asks the owner what to do;
    /// - an ending code for an error box; whether the window then retries is its own `retry` line:
    ///   `closed-by-peer`, `offline`, `unknown-id`, `no-server`, `shell-refused`,
    ///   `files-refused`, `no-user`, or `error` for any other.
    pub fn message_code(msgtype: &str, title: &str, text: &str) -> Option<&'static str> {
        match msgtype {
            "wait-remote-accept-nook" => Some("waiting"),
            "restarting" | "restarting-show" => Some("retrying"),
            "relay-hint" | "relay-hint2" => Some("direct-failed"),
            "error" if matches!(title, "Connection Error" | "Login Error" | "Error") => {
                let t = text.to_lowercase();
                Some(if t.contains("closed manually by the peer") {
                    "closed-by-peer"
                } else if t.contains("remote desktop is offline") || t == "offline" {
                    "offline"
                } else if t.contains("id does not exist") {
                    "unknown-id"
                } else if t.contains("failed to connect to rendezvous server") {
                    "no-server"
                } else if t.contains("no permission of terminal")
                    || t.contains("terminal service user mismatch")
                {
                    "shell-refused"
                } else if t.contains("no permission of file transfer") {
                    "files-refused"
                } else if t.contains("no active console user logged on") {
                    "no-user"
                } else {
                    "error"
                })
            }
            _ => None,
        }
    }

    /// One line, without the newline.
    pub fn line(at_ms: i64, id: &str, kind: &'static str, event: &'static str, extra: Extra) -> String {
        let id: String = id.chars().take(MAX_ID_CHARS).collect();
        let mut value = serde_json::json!({ "t": at_ms, "id": id, "kind": kind, "event": event });
        match extra {
            Extra::None => {}
            Extra::Code(code) => value["code"] = code.into(),
            Extra::Retry(retry) => value["retry"] = retry.into(),
        }
        value.to_string()
    }

    /// Append one event, when this run reports. Never fails the session.
    pub fn write(id: &str, kind: &'static str, event: &'static str, extra: Extra) {
        let Some(path) = target() else {
            return;
        };
        if std::fs::metadata(path).map_or(false, |m| m.len() > MAX_FILE_BYTES) {
            let _ = std::fs::remove_file(path);
        }
        let mut text = line(
            hbb_common::chrono::Utc::now().timestamp_millis(),
            id,
            kind,
            event,
            extra,
        );
        text.push('\n');
        // One write per line, so the reader never sees half of one unless it reads mid-write
        // (it skips a last line without its newline).
        match std::fs::OpenOptions::new().create(true).append(true).open(path) {
            Ok(mut file) => {
                if let Err(e) = file.write_all(text.as_bytes()) {
                    log::warn!("session state not written: {e}");
                }
            }
            Err(e) => log::warn!("session state file not opened: {e}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lost_allowed_screen_session_keeps_the_capture_and_nothing_else_does() {
        assert!(keeps_capture_after_drop(true, true, true, false));
        // ended on purpose, a file or command session, never allowed, or narrowed since
        assert!(!keeps_capture_after_drop(false, true, true, false));
        assert!(!keeps_capture_after_drop(true, false, true, false));
        assert!(!keeps_capture_after_drop(true, true, false, false));
        assert!(!keeps_capture_after_drop(true, true, true, true));
        assert_eq!(DROP_RESUME_SECS, 120);
    }

    fn builtin(key: &str) -> String {
        config::BUILTIN_SETTINGS
            .read()
            .unwrap()
            .get(key)
            .cloned()
            .unwrap_or_default()
    }

    fn overwritten_display_setting(key: &str) -> String {
        config::OVERWRITE_DISPLAY_SETTINGS
            .read()
            .unwrap()
            .get(key)
            .cloned()
            .unwrap_or_default()
    }

    /// A policy table's value, read without touching the saved config.
    fn table(
        map: &std::sync::RwLock<std::collections::HashMap<String, String>>,
        key: &str,
    ) -> Option<String> {
        map.read().unwrap().get(key).cloned()
    }

    const PERSONS_OWN_SWITCHES: [&str; 4] = [
        "enable-keyboard",
        "enable-file-transfer",
        "enable-clipboard",
        "enable-file-copy-paste",
    ];

    #[test]
    fn policy_opens_admin_shell_and_clipboard() {
        apply();
        // Control, files and clipboard are on unless the person switched them off. Read from
        // the policy tables, not Config::get_option: get_option also reads the saved config of
        // the PC running the tests, where a real person may have switched one off.
        for key in PERSONS_OWN_SWITCHES {
            assert_eq!(table(&config::DEFAULT_SETTINGS, key).as_deref(), Some("Y"), "{key}");
        }
        // Fixed: whatever is saved, Config::get_option reads the fixed value first.
        assert_eq!(config::Config::get_option("enable-terminal"), "Y");
        for key in [
            "enable-audio",
            "enable-camera",
            "enable-tunnel",
            "enable-remote-restart",
            "enable-record-session",
            "enable-block-input",
            "enable-privacy-mode",
            "enable-remote-printer",
        ] {
            assert_eq!(config::Config::get_option(key), "N", "{key}");
        }
        // The helper's admin ask reaches the person instead of being hidden away.
        assert_ne!(builtin("hide-elevate-button-in-accept-window"), "Y");
        // Neither build forces clipboard off in its own sessions.
        assert_ne!(overwritten_display_setting("disable_clipboard"), "Y");
    }

    #[test]
    fn policy_fixes_server_key_and_click_approval() {
        apply();
        assert_eq!(config::Config::get_option("custom-rendezvous-server"), SERVER_HOST);
        assert_eq!(config::Config::get_option("key"), SERVER_PUBLIC_KEY);
        assert_eq!(config::Config::get_option("approve-mode"), "click");
        config::Config::set_option("key".to_owned(), "other".to_owned());
        assert_eq!(config::Config::get_option("key"), SERVER_PUBLIC_KEY);
        assert_eq!(config::is_incoming_only(), !IS_OPERATOR);
        assert_eq!(config::is_outgoing_only(), IS_OPERATOR);
        assert_eq!(crate::get_app_name(), APP_NAME);
    }

    // 5 Dec 2026 (hunt-desk D2): the person's own switch for control, files and
    // clipboard was overwritten by the build, so "Off" never took effect.
    // Read-only on purpose (desk-2): it checks the tables that decide the precedence
    // and never saves a value, because the saved config is shared by every test in
    // this process and lives on disk. hbb_common's rules: Config::get_option reads
    // OVERWRITE_SETTINGS, then the saved options, then DEFAULT_SETTINGS; set_option
    // refuses to save a key that is in OVERWRITE_SETTINGS.
    #[test]
    fn persons_own_switch_turns_control_files_and_clipboard_off() {
        apply();
        for key in PERSONS_OWN_SWITCHES {
            // Not fixed, so the person's saved "N" is kept and read first.
            assert_eq!(table(&config::OVERWRITE_SETTINGS, key), None, "{key} is not fixed");
            // On while nothing is saved.
            assert_eq!(table(&config::DEFAULT_SETTINGS, key).as_deref(), Some("Y"), "{key} is on by default");
            // A saved "N" reads as off.
            assert!(!config::option2bool(key, "N"), "{key}");
        }
        // The always-off list and the Shell stay fixed whatever is saved.
        assert_eq!(table(&config::OVERWRITE_SETTINGS, "enable-terminal").as_deref(), Some("Y"));
        for key in ALWAYS_OFF {
            assert_eq!(table(&config::OVERWRITE_SETTINGS, key).as_deref(), Some("N"), "{key}");
            assert_eq!(table(&config::DEFAULT_SETTINGS, key), None, "{key} has no default to fall back to");
        }
    }

    // desk-01: on the phone the person can stop sharing; on Windows the tray
    // and settings still have no "Stop service".
    #[test]
    fn phone_keeps_stop_sharing_desktop_hides_stop_service() {
        let hides_stop = |android: bool| {
            builtin_settings(android).contains(&("hide-stop-service", "Y"))
        };
        assert!(!hides_stop(true), "Android must keep Stop");
        assert!(hides_stop(false), "Windows hides Stop service");
        // Every other UI switch is the same on both.
        for pair in BUILTIN_SETTINGS {
            assert!(builtin_settings(true).contains(pair), "{pair:?}");
        }
        apply();
        assert_eq!(builtin("hide-stop-service") == "Y", !cfg!(target_os = "android"));
    }

    // desk-2: the line the Lina app reads, and the only file the variable may name.
    #[test]
    fn session_report_lines_carry_only_the_event() {
        use session_report::{line, Extra};
        let l = line(1_700_000_000_000, "482913507", "screen", "connecting", Extra::None);
        let v: hbb_common::serde_json::Value = hbb_common::serde_json::from_str(&l).unwrap();
        assert_eq!(v["t"], 1_700_000_000_000i64);
        assert_eq!(v["id"], "482913507");
        assert_eq!(v["kind"], "screen");
        assert_eq!(v["event"], "connecting");
        assert_eq!(v.as_object().unwrap().len(), 4, "nothing else");
        assert!(!l.contains('\n'));
        let v: hbb_common::serde_json::Value =
            hbb_common::serde_json::from_str(&line(1, "482913507", "shell", "message", Extra::Code("offline"))).unwrap();
        assert_eq!(v["code"], "offline");
        assert_eq!(v.as_object().unwrap().len(), 5);
        let v: hbb_common::serde_json::Value =
            hbb_common::serde_json::from_str(&line(1, "482913507", "files", "retry", Extra::Retry(false))).unwrap();
        assert_eq!(v["retry"], false);
        // the ID is capped and stays one line of valid JSON whatever it holds
        let l = line(1, &format!("a\"b\n{}", "9".repeat(500)), "files", "closed", Extra::None);
        assert!(!l.contains('\n'));
        let v: hbb_common::serde_json::Value = hbb_common::serde_json::from_str(&l).unwrap();
        assert_eq!(v["id"].as_str().unwrap().chars().count(), 64);
    }

    // desk-2, review: only fixed codes leave the helper. A message's own text (which the other
    // side can choose), privacy mode, elevation and every other message are never written.
    #[test]
    fn session_report_writes_fixed_codes_only() {
        use session_report::message_code as code;
        assert_eq!(code("wait-remote-accept-nook", "Prompt", "Please wait for the remote side to accept your session request..."), Some("waiting"));
        assert_eq!(code("restarting-show", "Connecting...", "Connection in progress. Please wait."), Some("retrying"));
        assert_eq!(code("restarting", "Restarting remote device", "x"), Some("retrying"));
        assert_eq!(code("relay-hint", "Connection Error", "deadline has elapsed"), Some("direct-failed"));
        assert_eq!(code("relay-hint2", "Connection Error", "os error 10054"), Some("direct-failed"));
        assert_eq!(code("error", "Connection Error", "Closed manually by the peer"), Some("closed-by-peer"));
        assert_eq!(code("error", "Connection Error", "Remote desktop is offline"), Some("offline"));
        assert_eq!(code("error", "Login Error", "Offline"), Some("offline"));
        assert_eq!(code("error", "Connection Error", "ID does not exist"), Some("unknown-id"));
        assert_eq!(code("error", "Connection Error", "Failed to connect to rendezvous server: timeout"), Some("no-server"));
        assert_eq!(code("error", "Login Error", "No permission of terminal"), Some("shell-refused"));
        assert_eq!(code("error", "Login Error", "No permission of file transfer"), Some("files-refused"));
        assert_eq!(code("error", "Error", "No active console user logged on, please connect and logon first."), Some("no-user"));
        assert_eq!(code("error", "Connection Error", "Reset by the peer"), Some("error"));
        assert_eq!(code("error", "Connection Error", &"any text the peer chose ".repeat(1000)), Some("error"));
        for (t, ti, tx) in [
            ("custom-error", "Privacy mode", "Unsupported"),
            ("custom-nocancel", "Privacy mode", "Enter privacy mode"),
            ("error", "Privacy mode", "Peer denied"),
            ("elevation-error", "Elevation Error", "x"),
            ("wait-uac", "", ""),
            ("on-uac", "Prompt", "x"),
            ("success", "Successful", "Connected, waiting for image..."),
            ("info", "Connection Error", "Remote desktop is offline"),
            ("error", "Anything the peer chose", "Closed manually by the peer"),
        ] {
            assert_eq!(code(t, ti, tx), None, "{t} / {ti}");
        }
    }

    #[test]
    fn session_report_accepts_only_its_own_file_name_in_a_real_folder() {
        let dir = std::env::temp_dir();
        assert!(session_report::accept(&dir.join(session_report::FILE_NAME)).is_some());
        assert!(session_report::accept(&dir.join("other.jsonl")).is_none());
        assert!(session_report::accept(std::path::Path::new(session_report::FILE_NAME)).is_none(), "relative");
        assert!(session_report::accept(&dir.join("no-such-folder-lina-desk-2").join(session_report::FILE_NAME)).is_none());
    }

    // 5 Dec 2026 (hunt-desk D3): "Switch Sides" ended the session; neither
    // build can be on the other end of a switch.
    #[test]
    fn neither_build_takes_part_in_switch_sides() {
        apply();
        assert!(refuses_switch_sides());
    }

    #[test]
    fn a_phone_refuses_a_shell_request_at_once() {
        assert!(!shell_is_possible_on("android"));
        assert!(!shell_is_possible_on("ios"));
        assert!(shell_is_possible_on("windows"));
    }

    #[test]
    fn always_off_survives_a_full_access_preset() {
        apply();
        config::Config::set_option("access-mode".to_owned(), "full".to_owned());
        assert_eq!(config::Config::get_option("access-mode"), "custom");
        for key in ALWAYS_OFF {
            assert_eq!(config::Config::get_option(key), "N", "{key}");
            assert!(is_always_off(key));
        }
        assert!(!is_always_off("enable-keyboard"));
        assert!(is_always_off_switch("audio"));
        assert!(!is_always_off_switch("keyboard"));
    }

    #[test]
    fn client_installs_and_operator_stays_portable() {
        apply();
        assert_eq!(config::is_disable_installation(), IS_OPERATOR);
    }

    #[test]
    fn server_link_falls_back_step_by_step_and_recovers() {
        apply();
        transport::reset();
        assert_eq!(transport::level(), transport::UDP);
        assert!(!config::use_ws());
        assert_eq!(transport::step_down(), transport::TCP);
        assert!(!config::use_ws());
        assert_eq!(transport::step_down(), transport::WEB);
        assert!(config::use_ws());
        assert_eq!(
            config::Config::get_option("api-server"),
            format!("https://{SERVER_HOST}")
        );
        // Nothing left to try: start again from the fastest way in.
        assert_eq!(transport::step_down(), transport::UDP);
        assert!(!config::use_ws());
        assert_eq!(config::Config::get_option("api-server"), "");
    }

    #[test]
    fn policy_connects_directly_and_fits_new_sessions() {
        apply();
        // The relay is the fallback, not the only route.
        assert!(!config::is_disable_tcp_listen());
        assert_eq!(config::LocalConfig::get_option("enable-udp-punch"), "Y");
        assert_eq!(config::LocalConfig::get_option("enable-ipv6-punch"), "Y");
        assert_eq!(config::Config::get_option("direct-server"), "N");
        assert_eq!(config::Config::get_option("enable-lan-discovery"), "N");
        // A new session fits the window; a saved user choice still wins.
        let mut defaults = config::UserDefaultConfig::load();
        defaults.set("view_style".to_owned(), String::new());
        assert_eq!(config::UserDefaultConfig::load().get("view_style"), "adaptive");
        defaults.set("view_style".to_owned(), "original".to_owned());
        assert_eq!(config::UserDefaultConfig::load().get("view_style"), "original");
        defaults.set("view_style".to_owned(), "adaptive".to_owned());
        assert_eq!(config::UserDefaultConfig::load().get("view_style"), "adaptive");
    }
}
