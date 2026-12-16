//! Alpine Remote: commands the portal sends in heartbeat responses, and sign-in tickets.
//!
//! A command is accepted only if it is signed with the portal's key (public half built in as
//! the "alpine-cmd-key" hard setting from alpine/custom.json), names this device's ID and is
//! fresh. A hijacked server address or a replayed message can't trigger anything.
//!
//! A sign-in ticket is the portal's signed "this technician may connect to device X now". It is
//! tied to the one-time challenge the device sent for this connection, so it works only once, and
//! the portal doesn't have to keep any device password.
use hbb_common::{
    config::{self, Config},
    log,
    sodiumoxide::crypto::sign,
};
use serde::Deserialize;

/// Commands older (or further in the future) than this are ignored.
const MAX_AGE_SECS: i64 = 600;
/// Sign-in tickets: allowed clock difference between portal and device.
const TICKET_MAX_SKEW_SECS: i64 = 300;
/// What a sign-in ticket starts with, in place of a password hash.
const TICKET_PREFIX: &[u8] = b"ALPT1";
/// What a request ticket starts with: "this technician may ask the user for access now".
const ASK_PREFIX: &[u8] = b"ALPA1";

/// This client's build number (the CI run that built it); 0 for a local build.
pub fn build() -> u32 {
    option_env!("ALPINE_BUILD")
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0)
}

#[derive(Deserialize)]
struct Command {
    cmd: String,
    id: String,
    ts: i64,
    // "update" only.
    #[serde(default)]
    url: String,
    #[serde(default)]
    sha256: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    build: u32,
}

#[derive(Deserialize)]
struct Ticket {
    typ: String,
    id: String,
    /// The connection's login challenge.
    ch: String,
    ts: i64,
    /// Who it was issued to, for the log.
    #[serde(default)]
    u: String,
}

fn portal_key() -> Option<sign::PublicKey> {
    let key = config::HARD_SETTINGS
        .read()
        .unwrap()
        .get("alpine-cmd-key")
        .cloned()
        .unwrap_or_default();
    let pk = crate::common::decode64(key.trim()).ok()?;
    sign::PublicKey::from_slice(&pk)
}

/// Is this login "password" a portal sign-in ticket (rather than a password hash)?
pub fn is_login_ticket(password: &[u8]) -> bool {
    password.starts_with(TICKET_PREFIX)
}

/// Checks a sign-in ticket: signed by the portal, for this device and this connection's challenge,
/// and issued within the last few minutes.
pub fn verify_login_ticket(password: &[u8], challenge: &str) -> bool {
    let Some(pk) = portal_key() else {
        return false;
    };
    let Some(signed) = password.strip_prefix(TICKET_PREFIX) else {
        return false;
    };
    let Ok(msg) = sign::verify(signed, &pk) else {
        log::warn!("Sign-in ticket rejected: bad signature");
        return false;
    };
    let Ok(t) = serde_json::from_slice::<Ticket>(&msg) else {
        return false;
    };
    if t.typ != "login" || t.id != Config::get_id() || t.ch.is_empty() || t.ch != challenge {
        log::warn!("Sign-in ticket rejected: not for this device or connection");
        return false;
    }
    let now = hbb_common::get_time() / 1000;
    if (now - t.ts).abs() > TICKET_MAX_SKEW_SECS {
        log::warn!("Sign-in ticket rejected: expired (check the device clock)");
        return false;
    }
    log::info!("Signed in with a portal ticket for {}", t.u);
    true
}

/// Checks a request ticket (the portal's signed "technician X may ask the user for access to this
/// device now"): signed by the portal, for this device and this connection's challenge, and fresh.
/// Returns the technician's name from the ticket, which is what the approval window shows: the
/// name a connecting client sends about itself can't be trusted.
///
/// Without a valid request ticket the device shows no approval window at all, so only technicians
/// signed in to the portal (with access to the device) can ask a user to let them in.
pub fn verify_ask_ticket(password: &[u8], challenge: &str) -> Option<String> {
    let pk = portal_key()?;
    let signed = password.strip_prefix(ASK_PREFIX)?;
    let Ok(msg) = sign::verify(signed, &pk) else {
        log::warn!("Access request rejected: bad signature");
        return None;
    };
    let t = serde_json::from_slice::<Ticket>(&msg).ok()?;
    if t.typ != "ask" || t.id != Config::get_id() || t.ch.is_empty() || t.ch != challenge {
        log::warn!("Access request rejected: not for this device or connection");
        return None;
    }
    let now = hbb_common::get_time() / 1000;
    if (now - t.ts).abs() > TICKET_MAX_SKEW_SECS {
        log::warn!("Access request rejected: expired (check the device clock)");
        return None;
    }
    let name = t.u.trim().to_owned();
    Some(if name.is_empty() { "IT support".to_owned() } else { name })
}

fn verify(signed_b64: &str) -> Option<Command> {
    let pk = portal_key()?;
    let signed = crate::common::decode64(signed_b64.trim()).ok()?;
    let msg = sign::verify(&signed, &pk).ok()?;
    let c: Command = serde_json::from_slice(&msg).ok()?;
    if c.id != Config::get_id() {
        log::warn!("Alpine command for another device ignored");
        return None;
    }
    let now = hbb_common::get_time() / 1000;
    if (now - c.ts).abs() > MAX_AGE_SECS {
        log::warn!("Stale Alpine command ignored");
        return None;
    }
    Some(c)
}

/// Handles the "alpine_cmd" field of a heartbeat response.
pub fn handle(signed_b64: &str) {
    let Some(c) = verify(signed_b64) else {
        log::warn!("Rejected Alpine command: bad signature or not for this device");
        return;
    };
    match c.cmd.as_str() {
        "uninstall" => {
            log::info!("Removed from the Alpine Remote portal: uninstalling");
            // Let the heartbeat thread finish its log line first.
            std::thread::spawn(|| {
                std::thread::sleep(std::time::Duration::from_secs(1));
                uninstall();
            });
        }
        "update" => start_update(c),
        "reboot" | "safemode" | "normalboot" => power(&c.cmd),
        other => log::warn!("Unknown Alpine command {other}"),
    }
}

/// Installs a newer build the portal pointed to: downloads it, checks its size and SHA-256 (part
/// of the signed command), and runs RustDesk's own silent updater. Skipped while someone is
/// connected; the portal asks again later.
#[cfg(windows)]
fn start_update(c: Command) {
    use std::sync::atomic::{AtomicBool, Ordering};
    static UPDATING: AtomicBool = AtomicBool::new(false);
    if c.build <= build() {
        return;
    }
    if c.sha256.len() != 64 || c.size == 0 || !c.url.starts_with("https://") {
        log::warn!("Alpine update command incomplete, ignored");
        return;
    }
    if UPDATING.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        log::info!("Updating Alpine Remote from build {} to {}", build(), c.build);
        if let Err(e) = crate::updater::alpine_update(&c.url, c.size, &c.sha256, c.build) {
            log::warn!("Alpine update not done: {e}");
        }
        UPDATING.store(false, Ordering::SeqCst);
    });
}

#[cfg(not(windows))]
fn start_update(_c: Command) {
    log::info!("Alpine update: not supported on this platform yet");
}

/// Restarts the computer, optionally into (or back out of) Safe Mode with Networking.
/// Runs in the service's own process (SYSTEM), so the user needn't be an administrator.
/// Safe Mode is one-time: Alpine Remote is registered to start in Safe Mode, and a RunOnce entry
/// that also runs in Safe Mode (the "*" prefix) clears the Safe Mode flag again at the first
/// sign-in, so the computer can never get stuck in it.
#[cfg(windows)]
fn power(cmd: &str) {
    let app = crate::get_app_name();
    let script = match cmd {
        "safemode" => format!(
            "reg add \"HKLM\\SYSTEM\\CurrentControlSet\\Control\\SafeBoot\\Network\\{app}\" /ve /t REG_SZ /d Service /f\r\n\
             reg add HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\RunOnce /v \"*AlpineLeaveSafeMode\" /t REG_SZ /d \"bcdedit /deletevalue {{current}} safeboot\" /f\r\n\
             bcdedit /set {{current}} safeboot network\r\n\
             shutdown /r /t 5 /c \"Your IT department is restarting this computer.\"\r\n"
        ),
        "normalboot" => "bcdedit /deletevalue {current} safeboot\r\n\
             reg delete HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\RunOnce /v \"*AlpineLeaveSafeMode\" /f\r\n\
             shutdown /r /t 5 /c \"Your IT department is restarting this computer.\"\r\n"
            .to_owned(),
        _ => "shutdown /r /t 5 /c \"Your IT department is restarting this computer.\"\r\n".to_owned(),
    };
    log::info!("Alpine power command: {cmd}");
    std::thread::spawn(move || {
        let path = std::env::temp_dir().join("alpine-power.cmd");
        if let Err(e) = std::fs::write(&path, script) {
            log::error!("Alpine power command: {e}");
            return;
        }
        let mut c = std::process::Command::new("cmd");
        c.arg("/C").arg(&path);
        {
            use std::os::windows::process::CommandExt;
            c.creation_flags(0x08000000); // CREATE_NO_WINDOW
        }
        match c.output() {
            Ok(o) => log::info!("Alpine power command done: {}", String::from_utf8_lossy(&o.stdout)),
            Err(e) => log::error!("Alpine power command failed: {e}"),
        }
    });
}

#[cfg(not(windows))]
fn power(cmd: &str) {
    log::info!("Alpine power command {cmd}: Windows only for now");
}

#[cfg(windows)]
fn uninstall() {
    if crate::platform::is_installed() {
        // RustDesk's own uninstaller: service, program folder, shortcuts. Runs in the service's
        // process, which has the rights; it ends this process too.
        if let Err(e) = crate::platform::uninstall_me(true) {
            log::error!("Uninstall failed: {e}");
        }
    } else {
        // A portable copy (support invitation): nothing is installed, just stop.
        std::process::exit(0);
    }
}

#[cfg(not(windows))]
fn uninstall() {
    // Removing the app here needs an administrator password, so switch the client off for good:
    // it stops serving connections and this process ends.
    Config::set_option("stop-service".to_owned(), "Y".to_owned());
    std::thread::sleep(std::time::Duration::from_millis(500));
    std::process::exit(0);
}

/// Enrolls this computer with the portal: the MSI runs this when it's installed with
/// ENROLL_TOKEN (and optionally ENROLL_GROUP), e.g. as an Intune line-of-business app.
/// Same steps as the deployment script: wait for the service's ID, set a random unattended
/// password (only kept by the portal until the client reports ticket sign-in), and register
/// the device with the organisation's enrollment token. Returns the device ID.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub fn enroll(token: &str, group: &str) -> hbb_common::ResultType<String> {
    use hbb_common::bail;
    let api = crate::ui_interface::get_api_server();
    if api.is_empty() {
        bail!("no portal address is configured");
    }
    let mut id = String::new();
    for _ in 0..90 {
        id = crate::ipc::get_id();
        if !id.is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
    if id.is_empty() {
        bail!("could not read the device ID (the Alpine Remote service did not start)");
    }
    let password = Config::get_auto_password(20);
    crate::ipc::set_permanent_password(password.clone())?;
    let body = serde_json::json!({
        "id": id,
        "password": password,
        "hostname": crate::common::hostname(),
        "group": group,
    })
    .to_string();
    let header = format!("Authorization: Bearer {token}");
    let text = crate::post_request_sync(format!("{api}/api/enroll"), body, &header)?;
    let ok = serde_json::from_str::<serde_json::Value>(&text)
        .ok()
        .and_then(|v| v.get("ok").and_then(|b| b.as_bool()))
        .unwrap_or(false);
    if !ok {
        bail!("the portal refused the enrollment: {text}");
    }
    Ok(id)
}
