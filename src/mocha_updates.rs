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
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(io::Error::other),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Installed::default()),
        Err(error) => Err(error),
    }
}

pub fn installed_revision() -> Option<String> {
    read_installed(&update_dir())
        .ok()
        .map(|record| record.revision)
        .filter(|revision| !revision.is_empty())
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
    let upstream = fetch_assets(&repo)?;
    let backup = state.join("backups").join(stamp.to_string());
    let mut changes = Vec::new();
    for (name, next) in &upstream {
        let dest = if name == "soltros.lua" {
            hypr.join(name)
        } else {
            shell.join(name)
        };
        let previous = read_config(&dest)?;
        let mut text = next.clone();
        if let Some(current) = &previous {
            if let Some(base) = installed.upstream.get(name) {
                if base != current && current != next {
                    text = merge_file(&stage.0, name, current, base, next)?;
                }
            }
            if name == "soltros.lua" {
                text = preserve_preferred_bindings(&text, current);
            }
        }
        if name == "soltros.lua" {
            let verifying = stage.0.join("soltros.lua");
            fs::write(&verifying, &text)?;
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
        if previous.as_ref() != Some(&text) {
            changes.push((dest, previous, text));
        }
    }

    // Install components before updating the bar that references them.
    changes.sort_by_key(|(path, _, _)| path.file_name().is_some_and(|name| name == "Bar.qml"));
    for (dest, previous, _) in &changes {
        if let Some(previous) = previous {
            fs::create_dir_all(&backup)?;
            fs::write(
                backup.join(dest.file_name().expect("managed config filename")),
                previous,
            )?;
        }
    }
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
            super::atomic_write(dest, text.as_bytes())?;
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
    if backup.is_dir() {
        message.push_str(&format!(" · Backup in {}", backup.display()));
    }
    if !live && applied > 0 {
        message.push_str(" · reload Hyprland to apply");
    }
    Ok(message)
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

fn merge_file(
    stage: &Path,
    name: &str,
    current: &str,
    base: &str,
    next: &str,
) -> io::Result<String> {
    for (file, value) in [("current", current), ("base", base), ("next", next)] {
        fs::write(stage.join(file), value)?;
    }
    git(
        Some(stage),
        &["merge-file", "--stdout", "current", "base", "next"],
    )
    .map_err(|_| {
        io::Error::other(format!(
            "Local edits conflict with the Mocha update in {name}. No files changed."
        ))
    })
}

fn preserve_preferred_bindings(next: &str, current: &str) -> String {
    ["RETURN", "SPACE", "E"]
        .iter()
        .fold(next.to_owned(), |text, key| {
            let prefix = format!("hl.bind(mod .. \" + {key}\", hl.dsp.exec_cmd(");
            match (
                current.lines().find(|line| line.starts_with(&prefix)),
                text.lines().find(|line| line.starts_with(&prefix)),
            ) {
                (Some(current), Some(upstream)) => text.replacen(upstream, current, 1),
                _ => text,
            }
        })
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
