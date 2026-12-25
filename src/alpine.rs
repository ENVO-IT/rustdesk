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
    // "endsession" only: the portal user whose session ended (empty: every technician's).
    #[serde(default)]
    u: String,
    #[serde(default)]
    build: u32,
    // "update" only: the build pipeline's signature on the release (base64), see release_ok.
    #[serde(default)]
    sig: String,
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
    /// Request tickets: the portal user's id, which ties an accepted session to its technician.
    #[serde(default)]
    uid: String,
}

/// Public keys from a built-in setting (alpine/custom.json): base64, several separated by commas.
/// More than one lets a key be replaced without a moment where devices trust neither.
fn built_in_keys(name: &str) -> Vec<sign::PublicKey> {
    let v = config::HARD_SETTINGS
        .read()
        .unwrap()
        .get(name)
        .cloned()
        .unwrap_or_default();
    parse_keys(&v)
}

fn parse_keys(v: &str) -> Vec<sign::PublicKey> {
    v.split(',')
        .filter_map(|k| crate::common::decode64(k.trim()).ok())
        .filter_map(|k| sign::PublicKey::from_slice(&k))
        .collect()
}

/// The message in something the portal signed, or None if no portal key matches.
fn open_portal(signed: &[u8]) -> Option<Vec<u8>> {
    built_in_keys("alpine-cmd-key")
        .iter()
        .find_map(|pk| sign::verify(signed, pk).ok())
}

/// What the build pipeline signs for each release (.github/workflows/alpine-windows.yml).
fn release_message(build: u32, size: u64, sha256: &str) -> String {
    format!("alpine-release-v1\n{build}\n{size}\n{}\n", sha256.to_lowercase())
}

/// Did our build pipeline make this release? The portal only passes the signature on; the key is
/// not on the portal, so someone who takes over the portal still can't get their own program
/// installed. Until a release key is built in ("alpine-release-key"), the portal's word is enough.
fn release_ok(c: &Command) -> bool {
    let configured = config::HARD_SETTINGS
        .read()
        .unwrap()
        .get("alpine-release-key")
        .map_or(false, |k| !k.trim().is_empty());
    if !configured {
        return true;
    }
    let Some(sig) = crate::common::decode64(c.sig.trim())
        .ok()
        .and_then(|s| sign::Signature::from_bytes(&s).ok())
    else {
        return false;
    };
    let msg = release_message(c.build, c.size, &c.sha256);
    built_in_keys("alpine-release-key")
        .iter()
        .any(|pk| sign::verify_detached(&sig, msg.as_bytes(), pk))
}

/// Is this login "password" a portal sign-in ticket (rather than a password hash)?
pub fn is_login_ticket(password: &[u8]) -> bool {
    password.starts_with(TICKET_PREFIX)
}

/// Checks a sign-in ticket: signed by the portal, for this device and this connection's challenge,
/// and issued within the last few minutes.
pub fn verify_login_ticket(password: &[u8], challenge: &str) -> bool {
    let Some(signed) = password.strip_prefix(TICKET_PREFIX) else {
        return false;
    };
    let Some(msg) = open_portal(signed) else {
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
/// A verified request ticket: the technician's name (for the approval window) and portal user id.
pub struct AskTicket {
    pub name: String,
    pub uid: String,
}

pub fn verify_ask_ticket(password: &[u8], challenge: &str) -> Option<AskTicket> {
    let signed = password.strip_prefix(ASK_PREFIX)?;
    let Some(msg) = open_portal(signed) else {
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
    Some(AskTicket {
        name: if name.is_empty() { "IT support".to_owned() } else { name },
        uid: t.uid.trim().chars().take(64).collect(),
    })
}

// ---- Accepted sessions ("grants") ----
//
// When the user accepts a technician's request, the session stays accepted until it is ended on
// purpose: by the user (Afslut / Afvis in the connection window) or by the technician (the portal
// sends "endsession"). If the connection only drops - the technician's browser tab closes, the
// network blips, the computer restarts - the same technician gets straight back in without a new
// prompt. The user still sees the "connected" box and can end it at any time.
// A grant also lapses after GRANT_MAX_IDLE_SECS without a connection, so a forgotten one can't be
// used days later. Stored in the service's config, so it survives a restart.

const GRANT_OPTION: &str = "alpine-grants";
const GRANT_MAX_IDLE_SECS: i64 = 12 * 3600;

fn grants_load() -> std::collections::HashMap<String, i64> {
    serde_json::from_str(&Config::get_option(GRANT_OPTION)).unwrap_or_default()
}

static GRANTS_CHANGED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn grants_save(g: &std::collections::HashMap<String, i64>) {
    Config::set_option(GRANT_OPTION.to_owned(), if g.is_empty() { String::new() } else { serde_json::to_string(g).unwrap_or_default() });
    GRANTS_CHANGED.store(true, std::sync::atomic::Ordering::SeqCst);
}

/// Live grants (portal user ids), reported in the heartbeat so the portal can show "Deltag"
/// (join) instead of a new request to a technician whose session the user already accepted.
pub fn grants_active() -> Vec<String> {
    let now = now_secs();
    grants_load().into_iter().filter(|(_, last)| now - *last < GRANT_MAX_IDLE_SECS).map(|(uid, _)| uid).collect()
}

/// True once after a grant was added or ended: the heartbeat then goes out right away.
pub fn grants_changed_take() -> bool {
    GRANTS_CHANGED.swap(false, std::sync::atomic::Ordering::SeqCst)
}

fn now_secs() -> i64 {
    hbb_common::get_time() / 1000
}

/// Is there a live grant for this technician (accepted, not ended, used in the last 12 hours)?
pub fn grant_valid(uid: &str) -> bool {
    if uid.is_empty() {
        return false;
    }
    let mut g = grants_load();
    let before = g.len();
    let now = now_secs();
    g.retain(|_, last| now - *last < GRANT_MAX_IDLE_SECS);
    if g.len() != before {
        grants_save(&g);
    }
    g.contains_key(uid)
}

/// The user accepted this technician's request: remember it.
pub fn grant_add(uid: &str) {
    if uid.is_empty() {
        return;
    }
    let mut g = grants_load();
    g.insert(uid.to_owned(), now_secs());
    grants_save(&g);
    log::info!("Alpine Remote: session accepted, kept until ended on purpose");
}

/// Refreshes an existing grant (a resumed or closing connection). Never creates one.
pub fn grant_touch(uid: &str) {
    let mut g = grants_load();
    if let Some(last) = g.get_mut(uid) {
        *last = now_secs();
        // A refresh doesn't change what the portal shows, so no early heartbeat.
        Config::set_option(GRANT_OPTION.to_owned(), serde_json::to_string(&g).unwrap_or_default());
    }
}

/// Ends a grant (one technician's, or every one with None): the next request asks the user again.
pub fn grant_clear(uid: Option<&str>) {
    let mut g = grants_load();
    let before = g.len();
    match uid {
        Some(u) => {
            g.remove(u);
        }
        None => g.clear(),
    }
    if g.len() != before {
        grants_save(&g);
        log::info!("Alpine Remote: session ended on purpose; the next request asks the user again");
    }
}

fn verify(signed_b64: &str) -> Option<Command> {
    let signed = crate::common::decode64(signed_b64.trim()).ok()?;
    let msg = open_portal(&signed)?;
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
        // The technician ended the session in the portal: the next request asks the user again.
        "endsession" => grant_clear(if c.u.is_empty() { None } else { Some(c.u.as_str()) }),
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
    if !release_ok(&c) {
        log::error!("Alpine update refused: the release is not signed by our build pipeline");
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
///
/// Each step is started directly with its full path. Nothing is written to a script file first:
/// the temp folder is open to every user, who could swap such a file before SYSTEM runs it.
#[cfg(windows)]
fn power(cmd: &str) {
    const RUN_ONCE: &str = "HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\RunOnce";
    const LEAVE: &str = "*AlpineLeaveSafeMode";
    let safe_boot = format!(
        "HKLM\\SYSTEM\\CurrentControlSet\\Control\\SafeBoot\\Network\\{}",
        crate::get_app_name()
    );
    // (program, arguments, must it succeed before the next step?)
    let mut steps: Vec<(&str, Vec<&str>, bool)> = match cmd {
        "safemode" => vec![
            ("reg.exe", vec!["add", safe_boot.as_str(), "/ve", "/t", "REG_SZ", "/d", "Service", "/f"], true),
            (
                "reg.exe",
                vec!["add", RUN_ONCE, "/v", LEAVE, "/t", "REG_SZ", "/d", "bcdedit /deletevalue {current} safeboot", "/f"],
                true,
            ),
            ("bcdedit.exe", vec!["/set", "{current}", "safeboot", "network"], true),
        ],
        "normalboot" => vec![
            ("bcdedit.exe", vec!["/deletevalue", "{current}", "safeboot"], false),
            ("reg.exe", vec!["delete", RUN_ONCE, "/v", LEAVE, "/f"], false),
        ],
        _ => vec![],
    };
    steps.push((
        "shutdown.exe",
        vec!["/r", "/t", "5", "/c", "Your IT department is restarting this computer."],
        true,
    ));
    log::info!("Alpine power command: {cmd}");
    let steps: Vec<(String, Vec<String>, bool)> = steps
        .into_iter()
        .map(|(p, a, must)| (p.to_owned(), a.into_iter().map(str::to_owned).collect(), must))
        .collect();
    std::thread::spawn(move || {
        use std::os::windows::process::CommandExt;
        let system32 = std::path::PathBuf::from(
            std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".to_owned()),
        )
        .join("System32");
        for (program, args, must) in steps {
            let r = std::process::Command::new(system32.join(&program))
                .args(&args)
                .creation_flags(0x08000000) // CREATE_NO_WINDOW
                .output();
            let ok = match &r {
                Ok(o) => o.status.success(),
                Err(_) => false,
            };
            if !ok {
                log::error!("Alpine power command: {program} failed: {r:?}");
                if must {
                    return;
                }
            }
        }
        log::info!("Alpine power command done");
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn several_keys() {
        let (a, _) = sign::gen_keypair();
        let (b, _) = sign::gen_keypair();
        let list = format!("{}, {}", crate::encode64(a.0), crate::encode64(b.0));
        assert_eq!(parse_keys(&list), vec![a, b]);
        assert!(parse_keys("").is_empty());
        assert!(parse_keys("not a key").is_empty());
    }

    #[test]
    fn release_message_format() {
        // Must match the "Write Alpine build manifest" step in alpine-windows.yml.
        assert_eq!(release_message(7, 42, "AB"), "alpine-release-v1\n7\n42\nab\n");
    }
}
