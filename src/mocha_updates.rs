use std::{
    collections::BTreeMap,
    env, fs, io,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

pub const REPOSITORY: &str = "https://github.com/soltros/mocha_hyperland.git";
const RELEASE_BRANCH: &str = "main";
const REPOSITORY_PREFIX: &str = "arch-post-installer/assets";
const HYPRLAND_ASSET: &str = "arch-post-installer/assets/mocha/soltros.lua";

#[derive(Default, Deserialize, Serialize)]
struct Installed {
    revision: String,
    upstream: BTreeMap<String, String>,
    #[serde(default)]
    rollback: Option<RollbackRecord>,
}

#[derive(Clone, Deserialize, Serialize)]
struct RollbackRecord {
    archive: String,
    previous_revision: String,
    previous_upstream: BTreeMap<String, String>,
    present: Vec<String>,
    managed: Vec<String>,
}

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn latest_revision() -> io::Result<String> {
    latest_from(REPOSITORY)
}

fn latest_from(url: &str) -> io::Result<String> {
    let reference = format!("refs/heads/{RELEASE_BRANCH}");
    git(None, &["ls-remote", "--exit-code", url, &reference])?
        .split_whitespace()
        .next()
        .filter(|revision| revision.len() == 40 && revision.bytes().all(|b| b.is_ascii_hexdigit()))
        .map(str::to_owned)
        .ok_or_else(|| io::Error::other("GitHub did not report a valid Mocha commit"))
}

fn update_dir() -> PathBuf {
    super::state_dir().with_file_name("mocha-updates")
}

fn read_installed(state: &Path) -> io::Result<Installed> {
    match fs::read(state.join("installed.json")) {
        Ok(bytes) => {
            let installed: Installed = serde_json::from_slice(&bytes).map_err(io::Error::other)?;
            if installed
                .upstream
                .keys()
                .any(|name| !valid_asset_name(name))
                || installed.rollback.as_ref().is_some_and(|record| {
                    record.managed.iter().any(|name| !valid_asset_name(name))
                        || record.present.iter().any(|path| {
                            !(path.starts_with("hypr/") || path.starts_with("quickshell/"))
                                || path.contains("..")
                        })
                })
            {
                return Err(io::Error::other(
                    "Invalid managed paths in Mocha updater state",
                ));
            }
            Ok(installed)
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Installed::default()),
        Err(error) => Err(error),
    }
}

fn valid_asset_name(name: &str) -> bool {
    name == "soltros.lua"
        || (name.ends_with(".qml")
            && name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-')))
}

pub fn installed_revision() -> Option<String> {
    read_installed(&update_dir())
        .ok()
        .map(|record| record.revision)
        .filter(|revision| !revision.is_empty())
}

pub fn rollback_available() -> bool {
    read_installed(&update_dir())
        .ok()
        .and_then(|record| record.rollback)
        .is_some()
}

pub fn revert_last_install() -> io::Result<String> {
    let state = update_dir();
    let mut installed = read_installed(&state)?;
    let rollback = installed
        .rollback
        .clone()
        .ok_or_else(|| io::Error::other("No Mocha update backup is available"))?;
    let relative = Path::new(&rollback.archive);
    if relative.components().count() != 2
        || relative
            .components()
            .next()
            .is_none_or(|part| part.as_os_str() != "backups")
        || !relative
            .file_name()
            .is_some_and(|name| name.to_string_lossy().ends_with(".tar.gz"))
    {
        return Err(io::Error::other(
            "Invalid Mocha backup path in update state",
        ));
    }
    let archive = state.join(relative);
    let shell = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| super::home_dir().join(".local/share"))
        .join("hyprshell/quickshell");
    let hypr = super::hypr_dir();
    let tar_list = checked(
        Command::new("tar").args(["-tzf"]).arg(&archive).output()?,
        "reading Mocha backup",
    )?;
    let listing = String::from_utf8_lossy(&tar_list.stdout);
    for member in &rollback.present {
        if !listing
            .lines()
            .any(|entry| entry == member || entry == &format!("./{member}"))
        {
            return Err(io::Error::other("Mocha backup archive is incomplete"));
        }
    }
    let mut snapshot = Vec::new();
    for name in &rollback.managed {
        let dest = if name == "soltros.lua" {
            hypr.join(name)
        } else {
            shell.join(name)
        };
        snapshot.push((name.clone(), dest.clone(), read_config(&dest)?));
    }
    let live = env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some_and(|value| !value.is_empty());
    let restore_result = (|| -> io::Result<()> {
        for (name, dest, _) in &snapshot {
            if rollback
                .present
                .iter()
                .any(|entry| entry.ends_with(&format!("/{name}")))
            {
                let member = if name == "soltros.lua" {
                    format!("hypr/{name}")
                } else {
                    format!("quickshell/{name}")
                };
                let output = checked(
                    Command::new("tar")
                        .args(["-xOzf"])
                        .arg(&archive)
                        .arg(&member)
                        .output()?,
                    "reading file from Mocha backup",
                )?;
                super::atomic_write(dest, &output.stdout)?;
            } else if read_config(dest)?.is_some() {
                fs::remove_file(dest)?;
            }
        }
        if live {
            super::hyprctl_checked(&["reload"])?;
            let errors = super::hyprctl_checked(&["configerrors"])?;
            if !errors.is_empty() {
                return Err(io::Error::other(errors));
            }
        }
        installed.revision = rollback.previous_revision.clone();
        installed.upstream = rollback.previous_upstream.clone();
        installed.rollback = None;
        let bytes = serde_json::to_vec(&installed).map_err(io::Error::other)?;
        super::atomic_write(&state.join("installed.json"), &bytes)?;
        Ok(())
    })();
    if let Err(error) = restore_result {
        let mut failures = Vec::new();
        for (_, dest, content) in snapshot.iter().rev() {
            let result = match content {
                Some(content) => super::atomic_write(dest, content.as_bytes()),
                None => fs::remove_file(dest).or_else(|err| {
                    if err.kind() == io::ErrorKind::NotFound {
                        Ok(())
                    } else {
                        Err(err)
                    }
                }),
            };
            if let Err(err) = result {
                failures.push(format!("{}: {err}", dest.display()));
            }
        }
        if live {
            let _ = super::hyprctl_checked(&["reload"]);
        }
        return if failures.is_empty() {
            Err(io::Error::other(format!(
                "Revert canceled; current files restored: {error}"
            )))
        } else {
            Err(io::Error::other(format!(
                "{error} · recovery failed: {}",
                failures.join(", ")
            )))
        };
    }
    Ok(format!("Reverted Mocha update using {}", archive.display()))
}

pub fn install(revision: &str) -> io::Result<String> {
    let shell = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| super::home_dir().join(".local/share"))
        .join("hyprshell/quickshell");
    let hypr = super::hypr_dir();
    let entry = fs::read_to_string(hypr.join("hyprland.lua"))?;
    if !shell.join("shell.qml").is_file()
        || !hypr.join("soltros.lua").is_file()
        || !(entry.contains("require(\"soltros\")") || entry.contains("require('soltros')"))
    {
        return Err(io::Error::other(
            "The Mocha Hyprland module and Quickshell install are required",
        ));
    }
    install_from(REPOSITORY, revision, &hypr, &shell, &update_dir())
}

fn install_from(
    url: &str,
    revision: &str,
    hypr: &Path,
    shell: &Path,
    state: &Path,
) -> io::Result<String> {
    fs::create_dir_all(state)?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let staging_dir = state.join("installing");
    fs::create_dir(&staging_dir).map_err(|error| {
        if error.kind() == io::ErrorKind::AlreadyExists {
            io::Error::other(format!(
                "Update already running or interrupted; staging directory is {}",
                staging_dir.display()
            ))
        } else {
            error
        }
    })?;
    let stage = Scratch(staging_dir);
    let repo = stage.0.join("repo");
    git(
        Some(&stage.0),
        &[
            "clone",
            "--bare",
            "--depth=1",
            "--branch",
            RELEASE_BRANCH,
            "--",
            url,
            "repo",
        ],
    )?;
    let actual = git(Some(&repo), &["rev-parse", "HEAD"])?;
    if actual.trim() != revision {
        return Err(io::Error::other(
            "Mocha main changed after the check. Check for updates again.",
        ));
    }

    let installed = read_installed(state)?;
    let mut upstream = fetch_assets(&repo)?;
    let preferences = super::load_settings();
    if let Some(lua) = upstream.get_mut("soltros.lua") {
        apply_preferred_apps(
            lua,
            [
                ("RETURN", preferences.terminal.as_str()),
                ("SPACE", preferences.launcher.as_str()),
                ("E", preferences.file_manager.as_str()),
            ],
        );
    }
    let backup = state.join("backups").join(format!("{stamp}.tar.gz"));
    let mut changes = Vec::new();
    let mut managed = installed.upstream.keys().cloned().collect::<Vec<_>>();
    managed.extend(upstream.keys().cloned());
    managed.sort();
    managed.dedup();
    let mut present = Vec::new();
    let backup_stage = stage.0.join("backup");
    fs::create_dir_all(backup_stage.join("hypr"))?;
    fs::create_dir_all(backup_stage.join("quickshell"))?;
    for name in &managed {
        let dest = if name == "soltros.lua" {
            hypr.join(name)
        } else {
            shell.join(name)
        };
        let previous = read_config(&dest)?;
        if let Some(value) = &previous {
            let relative = if name == "soltros.lua" {
                format!("hypr/{name}")
            } else {
                format!("quickshell/{name}")
            };
            fs::write(backup_stage.join(&relative), value)?;
            present.push(relative);
        }
        if *name == "soltros.lua" {
            let Some(text) = upstream.get(name) else {
                continue;
            };
            let verifying = stage.0.join("soltros.lua");
            fs::write(&verifying, text)?;
            let runtime = stage.0.join("runtime");
            fs::create_dir(&runtime)?;
            let output = checked(
                Command::new("Hyprland")
                    .env("XDG_RUNTIME_DIR", runtime)
                    .args(["--verify-config", "--config"])
                    .arg(&verifying)
                    .output()?,
                "Hyprland config validation",
            )?;
            if !String::from_utf8_lossy(&output.stdout).contains("config ok") {
                return Err(io::Error::other(
                    "Hyprland could not validate the downloaded Mocha config",
                ));
            }
        }
        if let Some(text) = upstream.get(name) {
            if previous.as_deref() != Some(text.as_str()) {
                changes.push((dest, previous, Some(text.clone())));
            }
        } else if previous.is_some() {
            changes.push((dest, previous, None));
        }
    }

    fs::create_dir_all(backup.parent().expect("backup parent"))?;
    checked(
        Command::new("tar")
            .args(["-czf"])
            .arg(&backup)
            .arg("-C")
            .arg(&backup_stage)
            .arg(".")
            .output()?,
        "creating Mocha backup",
    )?;

    // Install components before updating the bar that references them.
    changes.sort_by_key(|(path, _, _)| path.file_name().is_some_and(|name| name == "Bar.qml"));
    let live = env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some_and(|value| !value.is_empty());
    let mut applied = 0;
    let result = (|| -> io::Result<()> {
        for (dest, previous, text) in &changes {
            if read_config(dest)? != *previous {
                return Err(io::Error::other(format!(
                    "{} changed during the update",
                    dest.display()
                )));
            }
            if let Some(text) = text {
                super::atomic_write(dest, text.as_bytes())?;
            } else {
                fs::remove_file(dest)?;
            }
            applied += 1;
        }
        if live && applied > 0 {
            super::hyprctl_checked(&["reload"])?;
            let errors = super::hyprctl_checked(&["configerrors"])?;
            if !errors.is_empty() {
                return Err(io::Error::other(errors));
            }
        }
        let record = Installed {
            revision: revision.into(),
            upstream,
            rollback: Some(RollbackRecord {
                archive: format!("backups/{}.tar.gz", stamp),
                previous_revision: installed.revision.clone(),
                previous_upstream: installed.upstream.clone(),
                present,
                managed,
            }),
        };
        let bytes = serde_json::to_vec(&record).map_err(io::Error::other)?;
        super::atomic_write(&state.join("installed.json"), &bytes)?;
        Ok(())
    })();
    if let Err(error) = result {
        let mut rollback_errors = Vec::new();
        for (dest, previous, _) in changes.iter().take(applied).rev() {
            let restored = if let Some(previous) = previous {
                super::atomic_write(dest, previous.as_bytes())
            } else {
                fs::remove_file(dest)
            };
            if let Err(restore) = restored {
                rollback_errors.push(format!("{}: {restore}", dest.display()));
            }
        }
        if live && applied > 0 {
            let _ = super::hyprctl_checked(&["reload"]);
        }
        return if rollback_errors.is_empty() {
            Err(io::Error::other(format!(
                "Update canceled; previous files restored: {error}"
            )))
        } else {
            Err(io::Error::other(format!(
                "{error} · Restore from {} · {}",
                backup.display(),
                rollback_errors.join(", ")
            )))
        };
    }
    let mut message = format!(
        "Installed Mocha {} · {applied} config files changed",
        short_revision(revision)
    );
    if backup.is_file() {
        message.push_str(&format!(" · Backup in {}", backup.display()));
    }
    if !live && applied > 0 {
        message.push_str(" · reload Hyprland to apply");
    }
    Ok(message)
}

fn apply_preferred_apps(lua: &mut String, preferences: [(&str, &str); 3]) {
    let mut lines = Vec::new();
    let mut found = [false; 3];
    for line in lua.lines() {
        let trimmed = line.trim_start();
        let mut replacement = None;
        for (index, (key, command)) in preferences.iter().enumerate() {
            let prefix = format!("hl.bind(mod .. \" + {key}\"");
            if trimmed.starts_with(&prefix) {
                let indent = &line[..line.len() - trimmed.len()];
                replacement = Some(format!(
                    "{indent}hl.bind(mod .. \" + {key}\", hl.dsp.exec_cmd(\"{}\"))",
                    super::lua_escape(command)
                ));
                found[index] = true;
                break;
            }
        }
        lines.push(replacement.unwrap_or_else(|| line.to_owned()));
    }

    *lua = lines.join("\n");
    if !lua.ends_with('\n') {
        lua.push('\n');
    }
    for (index, (key, command)) in preferences.iter().enumerate() {
        if !found[index] {
            lua.push_str(&format!(
                "hl.bind(\"SUPER + {key}\", hl.dsp.exec_cmd(\"{}\"))\n",
                super::lua_escape(command)
            ));
        }
    }
}

fn read_config(path: &Path) -> io::Result<Option<String>> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_file() => fs::read_to_string(path).map(Some),
        Ok(_) => Err(io::Error::other(format!(
            "{} is not a regular file",
            path.display()
        ))),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

fn fetch_assets(repo: &Path) -> io::Result<BTreeMap<String, String>> {
    let directory = format!("{REPOSITORY_PREFIX}/quickshell");
    let listing = git(
        Some(repo),
        &["ls-tree", "-rz", "HEAD", "--", &directory, HYPRLAND_ASSET],
    )?;
    let prefix = format!("{directory}/");
    let mut files = BTreeMap::new();
    for item in listing.split_terminator('\0') {
        let Some((header, path)) = item.split_once('\t') else {
            continue;
        };
        if !header.starts_with("100644 blob ") && !header.starts_with("100755 blob ") {
            continue;
        }
        let name = if path == HYPRLAND_ASSET {
            "soltros.lua"
        } else if let Some(name) = path.strip_prefix(&prefix).filter(|name| {
            name.ends_with(".qml")
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
        }) {
            name
        } else {
            continue;
        };
        files.insert(
            name.into(),
            git(Some(repo), &["show", &format!("HEAD:{path}")])?,
        );
    }
    if ![
        "soltros.lua",
        "Bar.qml",
        "DesktopSettings.qml",
        "PanelZone.qml",
        "UtilityWidget.qml",
    ]
    .iter()
    .all(|name| files.contains_key(*name))
    {
        return Err(io::Error::other("The checked Mocha commit does not publish the configuration assets required by this updater"));
    }
    Ok(files)
}

pub fn short_revision(revision: &str) -> &str {
    revision.get(..8).unwrap_or(revision)
}

fn git(cwd: Option<&Path>, args: &[&str]) -> io::Result<String> {
    let mut command = Command::new("git");
    if let Some(path) = cwd {
        command.current_dir(path);
    }
    let output = command
        .args([
            "-c",
            "http.lowSpeedLimit=1000",
            "-c",
            "http.lowSpeedTime=20",
        ])
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .output()?;
    let output = checked(output, args.first().copied().unwrap_or("git"))?;
    String::from_utf8(output.stdout).map_err(io::Error::other)
}

fn checked(output: Output, action: &str) -> io::Result<Output> {
    if output.status.success() {
        return Ok(output);
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let details = stderr
        .lines()
        .chain(stdout.lines())
        .filter(|line| !line.trim().is_empty())
        .last();
    Err(io::Error::other(format!(
        "{action}: {}",
        details.unwrap_or("command failed")
    )))
}
