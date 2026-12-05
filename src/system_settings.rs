use std::process::Command;

const POWER_PROFILES: &str = "/usr/bin/powerprofilesctl";
const HOSTNAME: &str = "/usr/bin/hostnamectl";
const TIME_DATE: &str = "/usr/bin/timedatectl";
const PKEXEC: &str = "/usr/bin/pkexec";

#[derive(Default)]
pub struct PowerState {
    pub current: Option<String>,
    pub available: Vec<String>,
    pub battery_aware: Option<bool>,
}

impl PowerState {
    pub fn read() -> Self {
        let available = read(POWER_PROFILES, &["list"])
            .unwrap_or_default()
            .lines()
            .filter_map(|line| match line.trim().trim_start_matches('*').trim() {
                "performance:" => Some("performance"),
                "balanced:" => Some("balanced"),
                "power-saver:" => Some("power-saver"),
                _ => None,
            })
            .map(str::to_owned)
            .collect();
        let battery_aware = read(POWER_PROFILES, &["query-battery-aware"]).and_then(|text| {
            match text.rsplit_once(':')?.1.trim() {
                "True" | "true" => Some(true),
                "False" | "false" => Some(false),
                _ => None,
            }
        });
        Self {
            current: read(POWER_PROFILES, &["get"]),
            available,
            battery_aware,
        }
    }
}

#[derive(Default)]
pub struct SystemState {
    pub hostname: Option<String>,
    pub timezone: Option<String>,
    pub ntp: Option<bool>,
}

impl SystemState {
    pub fn read() -> Self {
        let ntp_supported = read(TIME_DATE, &["show", "-P", "CanNTP"]).as_deref() == Some("yes");
        Self {
            hostname: read(HOSTNAME, &["--static"]),
            timezone: read(TIME_DATE, &["show", "-P", "Timezone"]),
            ntp: ntp_supported
                .then(|| read(TIME_DATE, &["show", "-P", "NTP"]))
                .flatten()
                .and_then(|value| match value.as_str() {
                    "yes" => Some(true),
                    "no" => Some(false),
                    _ => None,
                }),
        }
    }
}

pub enum AdminChange {
    PowerProfile(String),
    BatteryAware(bool),
    Hostname(String),
    Timezone(String),
    Ntp(bool),
}

impl AdminChange {
    pub fn summary(&self) -> String {
        match self {
            Self::PowerProfile(profile) => format!("Set the power profile to {profile}"),
            Self::BatteryAware(value) => {
                format!("{} battery-aware power profiles", enabled(*value))
            }
            Self::Hostname(value) => format!("Set the system hostname to {value}"),
            Self::Timezone(value) => format!("Set the system time zone to {value}"),
            Self::Ntp(value) => format!("{} automatic time synchronization", enabled(*value)),
        }
    }

    pub fn command(&self) -> Command {
        let mut command = Command::new(PKEXEC);
        match self {
            Self::PowerProfile(profile) => command.args([POWER_PROFILES, "set", profile]),
            Self::BatteryAware(true) => {
                command.args([POWER_PROFILES, "configure-battery-aware", "--enable"])
            }
            Self::BatteryAware(false) => {
                command.args([POWER_PROFILES, "configure-battery-aware", "--disable"])
            }
            Self::Hostname(value) => {
                command.args([HOSTNAME, "--static", "--transient", "hostname", value])
            }
            Self::Timezone(value) => command.args([TIME_DATE, "set-timezone", value]),
            Self::Ntp(value) => {
                command.args([TIME_DATE, "set-ntp", if *value { "true" } else { "false" }])
            }
        };
        command
    }
}

pub fn valid_hostname(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value.split('.').all(|part| {
            !part.is_empty()
                && part.len() <= 63
                && !part.starts_with('-')
                && !part.ends_with('-')
                && part.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
        })
}

pub fn known_timezone(value: &str) -> bool {
    read(TIME_DATE, &["list-timezones"])
        .is_some_and(|zones| zones.lines().any(|zone| zone == value))
}

fn enabled(value: bool) -> &'static str {
    if value {
        "Enable"
    } else {
        "Disable"
    }
}

fn read(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program)
        .args(args)
        .env("LC_ALL", "C")
        .output()
        .ok()?;
    output.status.success().then(|| {
        String::from_utf8_lossy(&output.stdout)
            .trim_end()
            .to_string()
    })
}
