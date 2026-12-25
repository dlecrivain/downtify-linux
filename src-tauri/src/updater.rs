//! Updates from GitHub releases, the Toastshot way: list the releases
//! newer than this build (with their notes), download the installer,
//! check it against the SHA-256 digest GitHub publishes for the asset,
//! run it silently and start the new version. No signing key to keep.
//! What differs on Linux is in package.rs.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::PathBuf;
#[cfg(not(windows))]
use tauri::Manager;
use tauri::{AppHandle, Emitter};
use tokio::io::AsyncWriteExt;

/// Each system follows the repository that publishes its package.
#[cfg(windows)]
pub const REPO: &str = "mrcool5556/downtify-windows";
#[cfg(not(windows))]
pub const REPO: &str = "dlecrivain/downtify-linux";
#[cfg(windows)]
const PACKAGE_SUFFIX: &str = "-setup.exe";
#[cfg(not(windows))]
const PACKAGE_SUFFIX: &str = "_amd64.deb";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Release {
    pub tag: String,
    pub version: String,
    pub name: String,
    pub notes: String,
    pub published_at: String,
    pub prerelease: bool,
    pub installer_url: String,
    pub installer_name: String,
    pub installer_size: u64,
    /// `sha256:<hex>` as GitHub reports it, or empty when it has none.
    pub digest: String,
    pub html_url: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct UpdateCheck {
    pub current: String,
    /// `installer` on Windows; on Linux see package.rs.
    pub method: &'static str,
    /// Newer than the running build, newest first.
    pub newer: Vec<Release>,
}

fn parse_version(s: &str) -> Vec<u64> {
    s.trim_start_matches('v')
        .split(|c| c == '.' || c == '-')
        .filter_map(|p| p.parse().ok())
        .collect()
}

fn http() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent(concat!("DowntifyDesktop/", env!("CARGO_PKG_VERSION")))
        // Per read: a slow connection may take its time to download a package.
        .connect_timeout(std::time::Duration::from_secs(20))
        .read_timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())
}

fn releases_url() -> String {
    #[cfg(debug_assertions)]
    if let Ok(url) = std::env::var("DOWNTIFY_UPDATE_URL") {
        return url;
    }
    format!("https://api.github.com/repos/{REPO}/releases?per_page=30")
}

pub async fn check(current: String) -> Result<UpdateCheck, String> {
    let client = http()?;
    #[cfg(windows)]
    let (method, store) = ("installer", None::<String>);
    // A snap only gets what its channel in the Snap Store has.
    #[cfg(not(windows))]
    let (method, store) = match crate::package::method() {
        "snap" => match crate::package::store_version(&client).await? {
            Some(v) if parse_version(&v) > parse_version(&current) => ("snap", Some(v)),
            _ => return Ok(UpdateCheck { current, method: "snap", newer: Vec::new() }),
        },
        method => (method, None),
    };
    let newer = newer_than(&current, releases(&client).await, store)?;
    Ok(UpdateCheck { current, method, newer })
}

/// `store`: the newer version the Snap Store has. GitHub then only tells what
/// changed, and may as well not answer.
fn newer_than(current: &str, releases: Result<Vec<Value>, String>, store: Option<String>) -> Result<Vec<Release>, String> {
    let Some(version) = store else { return Ok(newer_in(&releases?, current, None)) };
    let mut newer = newer_in(&releases.unwrap_or_default(), current, Some(&version));
    if !newer.iter().any(|r| r.version == version) {
        newer.insert(0, Release { tag: format!("v{version}"), version, ..Default::default() });
    }
    Ok(newer)
}

async fn releases(client: &reqwest::Client) -> Result<Vec<Value>, String> {
    let resp = client
        .get(releases_url())
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| e.to_string())?;
    match resp.status().as_u16() {
        200..=299 => resp.json().await.map_err(|e| e.to_string()),
        403 | 429 => Err("GitHub has had too many requests from your internet connection. Try again in an hour".into()),
        code => Err(format!("GitHub answered {code}")),
    }
}

/// The releases after `current`, up to `limit`, newest first.
fn newer_in(list: &[Value], current: &str, limit: Option<&str>) -> Vec<Release> {
    let cur = parse_version(current);
    let limit = limit.map(parse_version);
    let mut newer: Vec<Release> = list
        .iter()
        .filter(|r| !r.get("draft").and_then(|d| d.as_bool()).unwrap_or(false))
        .filter_map(|r| {
            let tag = r.get("tag_name")?.as_str()?.to_string();
            let version = tag.trim_start_matches('v').to_string();
            let v = parse_version(&version);
            if v <= cur || limit.as_ref().is_some_and(|l| v > *l) {
                return None;
            }
            let asset = r
                .get("assets")?
                .as_array()?
                .iter()
                .find(|a| a.get("name").and_then(|n| n.as_str()).map(|n| n.ends_with(PACKAGE_SUFFIX)).unwrap_or(false))?;
            Some(Release {
                tag,
                version,
                name: r.get("name").and_then(|n| n.as_str()).unwrap_or("").to_string(),
                notes: r.get("body").and_then(|b| b.as_str()).unwrap_or("").to_string(),
                published_at: r.get("published_at").and_then(|p| p.as_str()).unwrap_or("").to_string(),
                prerelease: r.get("prerelease").and_then(|p| p.as_bool()).unwrap_or(false),
                installer_url: asset.get("browser_download_url").and_then(|u| u.as_str()).unwrap_or("").to_string(),
                installer_name: asset.get("name").and_then(|u| u.as_str()).unwrap_or("").to_string(),
                installer_size: asset.get("size").and_then(|s| s.as_u64()).unwrap_or(0),
                digest: asset.get("digest").and_then(|d| d.as_str()).unwrap_or("").to_string(),
                html_url: r.get("html_url").and_then(|u| u.as_str()).unwrap_or("").to_string(),
            })
        })
        .collect();
    newer.sort_by(|a, b| parse_version(&b.version).cmp(&parse_version(&a.version)));
    newer
}

#[derive(Debug, Clone, Serialize)]
pub struct UpdateProgress {
    pub stage: String,
    pub received: u64,
    pub total: u64,
    pub message: String,
}

fn emit(app: &AppHandle, stage: &str, received: u64, total: u64, message: &str) {
    let _ = app.emit(
        "update-progress",
        UpdateProgress { stage: stage.into(), received, total, message: message.into() },
    );
}

/// PowerShell's -EncodedCommand form: base64 of the script as UTF-16LE (no quoting to get wrong).
#[cfg(windows)]
fn encode_ps(script: &str) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes: Vec<u8> = script.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    let mut out = String::with_capacity(bytes.len() * 4 / 3 + 4);
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

/// Start the update helper so it outlives this app. Windows keeps the app in a
/// job object (not one we create), and everything started from it normally dies with
/// it: the helper must not, since it runs the installer after we quit.
/// First ask for a breakaway from the job; if the job forbids that, have
/// Windows' own process service (WMI) start it, which is outside any job of ours.
#[cfg(windows)]
fn start_outside_job(script: &str) -> Result<(), String> {
    let encoded = encode_ps(script);
    let args = ["-NoProfile", "-WindowStyle", "Hidden", "-ExecutionPolicy", "Bypass", "-EncodedCommand", &encoded];
    let mut cmd = std::process::Command::new("powershell");
    cmd.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000 | 0x0100_0000); // CREATE_NO_WINDOW | CREATE_BREAKAWAY_FROM_JOB
    }
    if cmd.spawn().is_ok() {
        return Ok(());
    }
    // Breakaway refused: go through WMI, and wait until it says the helper started.
    let line = format!("powershell {}", args.join(" "));
    let wmi = format!(
        "$r = Invoke-CimMethod -ClassName Win32_Process -MethodName Create -Arguments @{{CommandLine='{}'}}; exit $r.ReturnValue",
        line.replace('\'', "''")
    );
    let mut cmd = std::process::Command::new("powershell");
    cmd.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-EncodedCommand", &encode_ps(&wmi)]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let status = cmd.status().map_err(|e| format!("Could not start the installer: {e}"))?;
    if !status.success() {
        return Err(format!("Could not start the installer (Windows said {})", status.code().unwrap_or(-1)));
    }
    Ok(())
}

/// Download, verify and run the newest release's installer, then quit so
/// it can replace this copy. The installer starts the new version.
pub async fn install(app: AppHandle, release: Release) -> Result<(), String> {
    if release.installer_url.is_empty() {
        return Err("That release has no installer attached".into());
    }
    let expected = release
        .digest
        .strip_prefix("sha256:")
        .map(|h| h.to_lowercase())
        .ok_or("GitHub has no checksum for this installer, so it won't be run")?;

    #[cfg(windows)]
    let dir: PathBuf = std::env::temp_dir().join("downtify-update");
    // The package is installed as root: keep it where no other user can swap it.
    #[cfg(not(windows))]
    let dir: PathBuf = app.path().app_cache_dir().map_err(|e| e.to_string())?.join("update");
    tokio::fs::create_dir_all(&dir).await.map_err(|e| e.to_string())?;
    let path = dir.join(&release.installer_name);

    emit(&app, "downloading", 0, release.installer_size, "Downloading");
    let client = http()?;
    let resp = client.get(&release.installer_url).send().await.map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("Download failed ({})", resp.status().as_u16()));
    }
    let total = resp.content_length().unwrap_or(release.installer_size);
    let mut file = tokio::fs::File::create(&path).await.map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut received = 0u64;
    let mut stream = resp.bytes_stream();
    use futures_util::StreamExt;
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| e.to_string())?;
        hasher.update(&chunk);
        file.write_all(&chunk).await.map_err(|e| e.to_string())?;
        received += chunk.len() as u64;
        emit(&app, "downloading", received, total, "Downloading");
    }
    file.flush().await.map_err(|e| e.to_string())?;
    drop(file);

    emit(&app, "verifying", received, total, "Checking the download");
    let got = format!("{:x}", hasher.finalize());
    if got != expected {
        let _ = tokio::fs::remove_file(&path).await;
        return Err("The download doesn't match GitHub's checksum, so it wasn't installed".into());
    }

    #[cfg(not(windows))]
    {
        emit(&app, "installing", total, total, "Installing: your system asks for your password");
        let done = crate::package::install(&path).await;
        let _ = tokio::fs::remove_dir_all(&dir).await;
        done?;
        crate::package::start_after_exit()?;
    }
    #[cfg(windows)]
    hand_over(&app, &path, total)?;
    emit(&app, "restarting", total, total, "Restarting");
    tokio::time::sleep(std::time::Duration::from_millis(400)).await;
    app.exit(0);
    Ok(())
}

#[cfg(windows)]
fn hand_over(app: &AppHandle, path: &std::path::Path, total: u64) -> Result<(), String> {
    emit(app, "installing", total, total, "Installing");
    // Hand off to a hidden PowerShell: wait for us to exit, run the installer
    // silently, then start the (updated) app at the same path.
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let script = format!(
        "Wait-Process -Id {} -Timeout 30 -ErrorAction SilentlyContinue; Start-Sleep -Milliseconds 500; Start-Process -FilePath '{}' -ArgumentList '/S' -Wait; Start-Process -FilePath '{}'",
        std::process::id(),
        path.to_string_lossy().replace('\'', "''"),
        exe.to_string_lossy().replace('\'', "''"),
    );
    start_outside_job(&script)
}

#[cfg(test)]
mod tests {
    use super::{newer_than, parse_version};

    #[test]
    fn linux_package_numbers_sort_after_the_version_they_are_based_on() {
        assert!(parse_version("v0.6.7-1") > parse_version("0.6.7"));
        assert!(parse_version("0.6.7-2") > parse_version("0.6.7-1"));
        assert!(parse_version("0.6.7-10") > parse_version("0.6.7-9"));
        assert!(parse_version("0.6.8-1") > parse_version("0.6.7-10"));
    }

    #[test]
    fn the_snap_store_is_enough_to_know_of_a_version() {
        let versions = |list, store: Option<&str>| {
            newer_than("0.6.7-8", list, store.map(String::from)).map(|l| l.into_iter().map(|r| r.version).collect::<Vec<_>>())
        };
        let release = |tag: &str| serde_json::json!({ "tag_name": tag, "body": "x", "assets": [{ "name": "Downtify_amd64.deb" }, { "name": "x-setup.exe" }] });
        let list = vec![release("v0.6.7-8"), release("v0.6.8"), release("v0.6.7-9")];
        assert_eq!(versions(Ok(list.clone()), None).unwrap(), ["0.6.8", "0.6.7-9"]);
        assert_eq!(versions(Ok(list), Some("0.6.7-9")).unwrap(), ["0.6.7-9"]);
        assert_eq!(versions(Err("refused".into()), Some("0.6.7-9")).unwrap(), ["0.6.7-9"]);
        assert!(versions(Err("refused".into()), None).is_err());
    }
}
