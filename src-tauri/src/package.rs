//! Updates on Linux: the Debian package is installed by the system after the
//! user's password, a snap is updated by snapd alone, and any other copy (built
//! from source, unpacked by hand) has the download page.

use std::path::Path;
use std::process::Stdio;

use serde_json::Value;

const PROGRAM: &str = "/usr/bin/downtify-desktop";
const SNAP: &str = "downtify-desktop";

/// Is this copy the one inside the snap? `SNAP` alone does not tell: a program
/// started from another snap, a terminal for instance, inherits it.
pub fn in_snap() -> bool {
    let Some(snap) = std::env::var_os("SNAP") else { return false };
    std::env::current_exe().is_ok_and(|exe| exe.starts_with(snap))
}

/// Has the user let the snap reach the keyring?
pub fn keyring_allowed() -> bool {
    std::process::Command::new("snapctl").args(["is-connected", "password-manager-service"]).status().is_ok_and(|s| s.success())
}

/// How this copy is updated: `package`, `snap` or `page`.
pub fn method() -> &'static str {
    #[cfg(debug_assertions)]
    if std::env::var("DOWNTIFY_UPDATE_METHOD").is_ok_and(|m| m == "package") {
        return "package";
    }
    if in_snap() {
        return "snap";
    }
    let installed = std::env::current_exe().is_ok_and(|exe| exe == Path::new(PROGRAM))
        && std::process::Command::new("dpkg-query").args(["-S", PROGRAM]).output().is_ok_and(|o| o.status.success());
    if installed && Path::new("/usr/bin/pkexec").exists() {
        "package"
    } else {
        "page"
    }
}

/// Install a checked package. The system shows its own password window.
pub async fn install(file: &Path) -> Result<(), String> {
    let out = tokio::process::Command::new("pkexec")
        // Wait for another installation to end, and never remove anything.
        .args(["/usr/bin/apt-get", "install", "-y", "--no-remove", "-o", "DPkg::Lock::Timeout=120"])
        .arg(file)
        .stdin(Stdio::null())
        .output()
        .await
        .map_err(|e| format!("The update was not installed: {e}"))?;
    match out.status.code() {
        Some(0) => Ok(()),
        code => Err(refusal(code, &String::from_utf8_lossy(&out.stderr))),
    }
}

fn refusal(code: Option<i32>, stderr: &str) -> String {
    let why = match code {
        // See the exit codes in `man pkexec`.
        Some(126) => "the password window was closed",
        Some(127) => "the system did not allow it",
        _ => stderr.lines().rev().find_map(|l| l.strip_prefix("E: ")).unwrap_or("the package manager failed"),
    };
    format!("The update was not installed: {why}")
}

/// Start the installed version once this one is gone: until then it would only
/// bring this window back.
pub fn start_after_exit() -> Result<(), String> {
    use std::os::unix::process::CommandExt;
    let program = if cfg!(debug_assertions) {
        std::env::current_exe().map_err(|e| e.to_string())?
    } else {
        PROGRAM.into()
    };
    std::process::Command::new("/bin/sh")
        .args(["-c", "n=0; while kill -0 \"$1\" 2>/dev/null && [ $n -lt 100 ]; do n=$((n+1)); sleep 0.1; done; exec \"$2\"", "sh"])
        .arg(std::process::id().to_string())
        .arg(program)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("The update is installed. Start Downtify again to use it ({e})"))
}

/// The version the Snap Store has for this computer, if the snap comes from it.
pub async fn store_version(client: &reqwest::Client) -> Result<Option<String>, String> {
    let out = tokio::process::Command::new("snapctl").args(["refresh", "--tracking"]).output().await.map_err(|e| e.to_string())?;
    let Some((track, risk)) = channel(&String::from_utf8_lossy(&out.stdout)) else { return Ok(None) };
    let info: Value = client
        .get(format!("https://api.snapcraft.io/v2/snaps/info/{SNAP}?fields=version"))
        .header("Snap-Device-Series", "16")
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;
    Ok(version_in(&info, &track, &risk))
}

/// `channel: latest/edge` as snapctl prints it.
fn channel(tracking: &str) -> Option<(String, String)> {
    let name = tracking.lines().find_map(|l| l.strip_prefix("channel:"))?.trim();
    let mut parts = name.split('/');
    Some((parts.next()?.to_string(), parts.next()?.to_string()))
}

fn version_in(info: &Value, track: &str, risk: &str) -> Option<String> {
    info["channel-map"].as_array()?.iter().find_map(|c| {
        let ch = &c["channel"];
        (ch["track"] == track && ch["risk"] == risk && ch["architecture"] == "amd64").then(|| c["version"].as_str().map(String::from))?
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_version_of_the_channel_the_snap_follows() {
        let info = serde_json::json!({ "channel-map": [
            { "channel": { "track": "latest", "risk": "stable", "architecture": "amd64" }, "version": "0.6.7-6" },
            { "channel": { "track": "latest", "risk": "edge", "architecture": "amd64" }, "version": "0.6.7-7" },
        ] });
        let (track, risk) = channel("channel: latest/edge\n").unwrap();
        assert_eq!(version_in(&info, &track, &risk).as_deref(), Some("0.6.7-7"));
        assert_eq!(version_in(&info, "latest", "beta"), None);
        // Installed from a file: snapctl prints no channel.
        assert_eq!(channel("channel: null\n"), None);
    }

    #[test]
    fn says_why_a_package_was_not_installed() {
        assert!(refusal(Some(126), "").contains("closed"));
        assert!(refusal(Some(100), "E: first\nE: No space left\nN: note\n").ends_with(": No space left"));
    }
}
