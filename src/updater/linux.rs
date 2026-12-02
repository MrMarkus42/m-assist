//! M-Assist: automatic updates for the Debian package on Linux.
//!
//! Runs in the root service (`m-assist --service`, systemd, User=root).
//! The flow matches Windows and macOS: the release metadata must carry a
//! valid minisign signature of the M-Assist update key, the `.deb` must match
//! the signed size and SHA-256, and nothing is installed while a session is
//! active. The package is installed by `apt-get` in its own transient systemd
//! unit, so the install keeps running when the package scripts stop this
//! service.

use super::{
    ensure_verified_update_artifact, get_update_download_file_from_url,
    verified_update_artifact_from_release_page_url, DUR_ONE_DAY, INITIAL_CHECK_DELAY, MIN_INTERVAL,
    RETRY_INTERVAL,
};
use crate::update_metadata::UpdateArtifactQuery;
use base::config::keys;
use hbb_common::{bail, config, log, ResultType};
use std::{
    os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt},
    path::{Path, PathBuf},
    process::Command,
};

/// Where the deb package installs the program.
const INSTALLED_EXE: &str = "/usr/share/m-assist/m-assist";
const PACKAGE_NAME: &str = "m-assist";
/// Root-only folder for the downloaded package.
const UPDATE_DIR: &str = "/var/lib/m-assist/update";
const SYSTEMD_RUN: &str = "/usr/bin/systemd-run";
const APT_GET: &str = "/usr/bin/apt-get";
const DPKG_QUERY: &str = "/usr/bin/dpkg-query";
const DPKG_DEB: &str = "/usr/bin/dpkg-deb";

#[derive(Debug, PartialEq, Eq)]
enum Outcome {
    /// No update, auto-update off, or not a deb install.
    Nothing,
    /// A session is active; try again later.
    Busy,
    /// apt-get ran and failed; the same release would fail again soon.
    InstallFailed,
}

/// Starts the daily update check. Called once from the root service.
pub fn start_auto_update_linux() {
    if !is_root() {
        return;
    }
    let spawn = std::thread::Builder::new()
        .name("m-assist-auto-update".to_owned())
        .spawn(|| {
            std::thread::sleep(INITIAL_CHECK_DELAY);
            // A finished or failed earlier update leaves its file behind.
            remove_update_dir();
            loop {
                let interval = match check_update_as_root() {
                    Ok(Outcome::Nothing) => DUR_ONE_DAY,
                    Ok(Outcome::Busy) => MIN_INTERVAL,
                    Ok(Outcome::InstallFailed) => DUR_ONE_DAY,
                    Err(e) => {
                        log::error!("[linux-update] update check failed: {}", e);
                        RETRY_INTERVAL
                    }
                };
                std::thread::sleep(interval);
            }
        });
    if let Err(e) = spawn {
        log::error!("[linux-update] failed to start the update thread: {}", e);
    }
}

fn is_root() -> bool {
    unsafe { hbb_common::libc::geteuid() == 0 }
}

/// Only the deb install updates itself; an AppImage or a copied binary not.
fn is_deb_install() -> bool {
    let exe_ok = std::env::current_exe()
        .ok()
        .and_then(|p| p.canonicalize().ok())
        .map_or(false, |p| p == Path::new(INSTALLED_EXE));
    if !exe_ok {
        return false;
    }
    Command::new(DPKG_QUERY)
        .args(["-W", "-f=${Status}", PACKAGE_NAME])
        .output()
        .map_or(false, |o| {
            o.status.success()
                && String::from_utf8_lossy(&o.stdout).trim() == "install ok installed"
        })
}

fn deb_query() -> UpdateArtifactQuery<'static> {
    UpdateArtifactQuery {
        platform: "linux",
        arch: std::env::consts::ARCH,
        format: "deb",
    }
}

fn check_update_as_root() -> ResultType<Outcome> {
    if !config::Config::get_bool_option(keys::OPTION_ALLOW_AUTO_UPDATE) {
        log::debug!("[linux-update] auto update is off");
        return Ok(Outcome::Nothing);
    }
    if !is_deb_install() {
        log::debug!("[linux-update] not installed from the deb package");
        return Ok(Outcome::Nothing);
    }
    if !no_active_sessions() {
        return Ok(Outcome::Busy);
    }
    crate::common::do_check_software_update()?;
    let update_url = crate::common::SOFTWARE_UPDATE_URL.lock().unwrap().clone();
    if update_url.is_empty() {
        log::debug!("[linux-update] no update available");
        return Ok(Outcome::Nothing);
    }
    let query = deb_query();
    let artifact = verified_update_artifact_from_release_page_url(&update_url, &query)?;
    let Some(allowed) = get_update_download_file_from_url(&artifact.url) else {
        bail!("download url failed the allowlist check: {}", artifact.url);
    };
    let file_name = allowed
        .file_name()
        .and_then(|n| n.to_str())
        .map(str::to_owned)
        .unwrap_or_default();
    let file_name = safe_file_name(&file_name)?;
    let dir = prepare_update_dir()?;
    let file_path = dir.join(file_name);
    log::info!(
        "[linux-update] new version {}, downloading",
        artifact.version
    );
    if let Err(e) =
        ensure_verified_update_artifact(&artifact.url, &file_path, artifact.size, &artifact.sha256)
    {
        remove_update_dir();
        return Err(e);
    }
    if let Err(e) = check_deb_fields(&file_path, &artifact.version) {
        remove_update_dir();
        return Err(e);
    }
    // The download can take a while: check again right before installing.
    if !no_active_sessions() {
        log::info!("[linux-update] a session started during the download, waiting");
        return Ok(Outcome::Busy);
    }
    log::info!("[linux-update] installing version {}", artifact.version);
    // On success the package scripts stop this service, so normally this
    // call does not return. If it returns, the install did not go through.
    let status = Command::new(SYSTEMD_RUN)
        .args(install_command_args(&file_path))
        .status();
    remove_update_dir();
    match status {
        Ok(s) if s.success() => {
            log::info!("[linux-update] install finished");
            Ok(Outcome::Nothing)
        }
        Ok(s) => {
            log::error!("[linux-update] install failed: {}", s);
            Ok(Outcome::InstallFailed)
        }
        Err(e) => {
            log::error!("[linux-update] could not start the install: {}", e);
            Ok(Outcome::InstallFailed)
        }
    }
}

/// Arguments for `systemd-run`: apt-get in its own transient unit, so it is
/// not killed when the package scripts stop the m-assist service. The deb
/// path comes last; no shell is involved.
fn install_command_args(deb: &Path) -> Vec<std::ffi::OsString> {
    let mut args: Vec<std::ffi::OsString> = [
        "--unit=m-assist-self-update",
        "--description=M-Assist update",
        "--collect",
        "--wait",
        "--quiet",
        "--setenv=DEBIAN_FRONTEND=noninteractive",
        APT_GET,
        "install",
        "-y",
        "--no-install-recommends",
        "-o",
        "Dpkg::Options::=--force-confdef",
        "-o",
        "Dpkg::Options::=--force-confold",
    ]
    .iter()
    .map(|s| s.into())
    .collect();
    args.push(deb.as_os_str().to_owned());
    args
}

/// The file name comes from signed metadata; still allow only a plain name.
fn safe_file_name(name: &str) -> ResultType<&str> {
    let ok = name.starts_with("m-assist-")
        && name.ends_with(".deb")
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'));
    if !ok {
        bail!("unexpected update file name: {}", name);
    }
    Ok(name)
}

/// Package name and version inside the deb must match the signed release.
fn check_deb_fields(deb: &Path, version: &str) -> ResultType<()> {
    let out = Command::new(DPKG_DEB)
        .arg("-f")
        .arg(deb)
        .args(["Package", "Version"])
        .output()?;
    if !out.status.success() {
        bail!("dpkg-deb could not read the update package");
    }
    let text = String::from_utf8_lossy(&out.stdout);
    check_deb_field_text(&text, version)
}

fn check_deb_field_text(text: &str, version: &str) -> ResultType<()> {
    let mut package = None;
    let mut found_version = None;
    for line in text.lines() {
        if let Some(v) = line.strip_prefix("Package: ") {
            package = Some(v.trim());
        } else if let Some(v) = line.strip_prefix("Version: ") {
            found_version = Some(v.trim());
        }
    }
    if package != Some(PACKAGE_NAME) {
        bail!("update package has the wrong name: {:?}", package);
    }
    if found_version != Some(version) {
        bail!(
            "update package has the wrong version: {:?}, expected {}",
            found_version,
            version
        );
    }
    Ok(())
}

/// Creates the root-only download folder and refuses anything that is not
/// a real, root-owned folder (no symlinks).
fn prepare_update_dir() -> ResultType<PathBuf> {
    let dir = PathBuf::from(UPDATE_DIR);
    if let Some(parent) = dir.parent() {
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o755)
            .create(parent)?;
        check_root_dir(parent)?;
    }
    match std::fs::DirBuilder::new().mode(0o700).create(&dir) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(e.into()),
    }
    check_root_dir(&dir)?;
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700))?;
    Ok(dir)
}

fn check_root_dir(dir: &Path) -> ResultType<()> {
    let meta = std::fs::symlink_metadata(dir)?;
    if !meta.file_type().is_dir() || meta.uid() != 0 {
        bail!("{} is not a root-owned folder", dir.display());
    }
    Ok(())
}

fn remove_update_dir() {
    let dir = Path::new(UPDATE_DIR);
    match std::fs::symlink_metadata(dir) {
        Ok(m) if m.file_type().is_dir() => {
            if let Err(e) = std::fs::remove_dir_all(dir) {
                log::warn!("[linux-update] could not remove {}: {}", dir.display(), e);
            }
        }
        Ok(_) => {
            let _ = std::fs::remove_file(dir);
        }
        Err(_) => {}
    }
}

/// Asks every running `m-assist --server` process (one per desktop user,
/// plus root for the login screen) whether a session is active. Any error
/// counts as "busy", so an unclear state never leads to an update.
fn no_active_sessions() -> bool {
    let uids = server_uids();
    let rt = match hbb_common::tokio::runtime::Runtime::new() {
        Ok(rt) => rt,
        Err(e) => {
            log::warn!("[linux-update] no runtime for the session check: {}", e);
            return false;
        }
    };
    for uid in uids {
        match rt.block_on(query_uid(uid)) {
            Ok(true) => {}
            Ok(false) => {
                log::info!("[linux-update] session active (uid {}), waiting", uid);
                return false;
            }
            Err(e) => {
                log::warn!("[linux-update] session check failed for uid {}: {}", uid, e);
                return false;
            }
        }
    }
    true
}

async fn query_uid(uid: u32) -> ResultType<bool> {
    const IPC_TIMEOUT_MS: u64 = 1_000;
    let mut conn = crate::ipc::connect_for_uid(IPC_TIMEOUT_MS, uid, "").await?;
    // The socket lives in a folder the user owns: only trust an answer from
    // this program's own process running as that user.
    let (peer_pid, peer_uid) = crate::ipc::client_peer(&conn);
    if peer_uid != Some(uid) {
        bail!("ipc peer runs as {:?}, expected uid {}", peer_uid, uid);
    }
    let Some(pid) = peer_pid else {
        bail!("ipc peer process unknown");
    };
    let exe = std::fs::read_link(format!("/proc/{pid}/exe"))?;
    if exe != Path::new(INSTALLED_EXE) {
        bail!("ipc peer is not {}", INSTALLED_EXE);
    }
    conn.send(&crate::ipc::Data::HasNoActiveConns(None)).await?;
    match conn.next_timeout(IPC_TIMEOUT_MS).await? {
        Some(crate::ipc::Data::HasNoActiveConns(Some(v))) => Ok(v),
        Some(_) => bail!("unexpected answer"),
        None => bail!("connection closed"),
    }
}

/// User ids of the running `--server` processes of this program.
fn server_uids() -> Vec<u32> {
    let mut uids = Vec::new();
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return uids;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(pid) = name
            .to_str()
            .filter(|s| s.bytes().all(|b| b.is_ascii_digit()))
        else {
            continue;
        };
        let base = Path::new("/proc").join(pid);
        let Ok(exe) = std::fs::read_link(base.join("exe")) else {
            continue;
        };
        if exe != Path::new(INSTALLED_EXE) {
            continue;
        }
        let Ok(cmdline) = std::fs::read(base.join("cmdline")) else {
            continue;
        };
        if !is_server_cmdline(&cmdline) {
            continue;
        }
        if let Ok(meta) = std::fs::metadata(&base) {
            if !uids.contains(&meta.uid()) {
                uids.push(meta.uid());
            }
        }
    }
    uids
}

fn is_server_cmdline(cmdline: &[u8]) -> bool {
    cmdline.split(|b| *b == 0).nth(1) == Some(b"--server".as_slice())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_name_must_be_plain_deb() {
        assert!(safe_file_name("m-assist-1.5.4-x86_64.deb").is_ok());
        assert!(safe_file_name("../m-assist-1.5.4-x86_64.deb").is_err());
        assert!(safe_file_name("m-assist-1.5.4/x.deb").is_err());
        assert!(safe_file_name("m-assist-1.5.4-x86_64.exe").is_err());
        assert!(safe_file_name("other-1.5.4.deb").is_err());
        assert!(safe_file_name("m-assist-1 .deb").is_err());
    }

    #[test]
    fn deb_fields_must_match() {
        let ok = "Package: m-assist\nVersion: 1.5.4\n";
        assert!(check_deb_field_text(ok, "1.5.4").is_ok());
        assert!(check_deb_field_text(ok, "1.5.5").is_err());
        assert!(check_deb_field_text("Package: rustdesk\nVersion: 1.5.4\n", "1.5.4").is_err());
        assert!(check_deb_field_text("Version: 1.5.4\n", "1.5.4").is_err());
    }

    #[test]
    fn server_cmdline_detection() {
        assert!(is_server_cmdline(
            b"/usr/share/m-assist/m-assist\0--server\0"
        ));
        assert!(!is_server_cmdline(
            b"/usr/share/m-assist/m-assist\0--service\0"
        ));
        assert!(!is_server_cmdline(b"/usr/share/m-assist/m-assist\0"));
    }

    #[test]
    fn install_command_has_no_shell_and_deb_last() {
        let args = install_command_args(Path::new(
            "/var/lib/m-assist/update/m-assist-1.5.4-x86_64.deb",
        ));
        let s: Vec<String> = args
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            s.last().unwrap(),
            "/var/lib/m-assist/update/m-assist-1.5.4-x86_64.deb"
        );
        assert!(s.contains(&"--wait".to_owned()));
        assert!(s.contains(&APT_GET.to_owned()));
        assert!(!s.iter().any(|a| a.contains("sh -c")));
        // The service's ExecStop runs `pkill -f "m-assist --"`; the install
        // command line must not match it.
        assert!(!s.join(" ").contains("m-assist --"));
    }

    #[test]
    fn query_is_linux_deb() {
        let q = deb_query();
        assert_eq!((q.platform, q.format), ("linux", "deb"));
    }
}
