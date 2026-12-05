use std::{collections::BTreeMap, io, process::Command};

use serde::Deserialize;

use super::lua_escape;

const SHORTCUT_DESCRIPTION: &str = "Managed by Hyprland Settings";

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct LiveBind {
    pub key: String,
    pub keycode: u32,
    pub modmask: u32,
    pub submap: String,
    pub description: String,
    pub dispatcher: String,
    pub arg: String,
}

pub fn read_json<T: serde::de::DeserializeOwned>(query: &str) -> io::Result<T> {
    let output = Command::new("hyprctl").args(["-j", query]).output()?;
    if !output.status.success() {
        return Err(io::Error::other(format!("hyprctl {query} failed")));
    }
    serde_json::from_slice(&output.stdout).map_err(io::Error::other)
}

const MODIFIERS: &[(&str, u32)] = &[
    ("SUPER", 64),
    ("CTRL", 4),
    ("ALT", 8),
    ("SHIFT", 1),
    ("CAPS", 2),
    ("MOD2", 16),
    ("MOD3", 32),
    ("MOD5", 128),
];

impl LiveBind {
    pub fn chord(&self) -> String {
        let key = if self.key.is_empty() {
            format!("code:{}", self.keycode)
        } else {
            self.key.clone()
        };
        chord(&key, self.modmask)
    }

    pub fn managed(&self) -> bool {
        self.description == SHORTCUT_DESCRIPTION
    }
}

fn chord(key: &str, mask: u32) -> String {
    MODIFIERS
        .iter()
        .filter(|(_, bit)| mask & bit != 0)
        .map(|(name, _)| *name)
        .chain(std::iter::once(key))
        .collect::<Vec<_>>()
        .join(" + ")
}

pub fn parse_shortcut(input: &str) -> Result<(String, String), &'static str> {
    let (keys, action) = input.split_once('=').ok_or("Use CHORD = ACTION")?;
    let mut keys = keys.split('+').map(str::trim).collect::<Vec<_>>();
    let key = keys
        .pop()
        .filter(|key| {
            !key.is_empty() && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        })
        .ok_or("Enter a key name such as Return, F5, or a")?;
    let mut mask = 0;
    for modifier in keys {
        let (_, bit) = MODIFIERS
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(modifier))
            .ok_or("Use modifier names such as Super, Ctrl, Alt, or Shift")?;
        mask |= bit;
    }
    if mask & (64 | 4 | 8) == 0 {
        return Err("Use at least one of Super, Ctrl, or Alt for custom shortcuts");
    }
    let action = action.trim();
    if shortcut_action(action).is_none() {
        return Err("Use exec COMMAND, workspace N, move N, fullscreen, float, or close");
    }
    Ok((chord(key, mask), action.into()))
}

fn shortcut_action(action: &str) -> Option<String> {
    match action.split_once(' ').unwrap_or((action, "")) {
        ("exec", command) if !command.trim().is_empty() => Some(format!(
            "hl.dsp.exec_cmd(\"{}\")",
            lua_escape(command.trim())
        )),
        (kind @ ("workspace" | "move"), number) => {
            let number = number.trim().parse::<u32>().ok().filter(|n| *n > 0)?;
            let dispatcher = if kind == "move" {
                "window.move"
            } else {
                "focus"
            };
            Some(format!("hl.dsp.{dispatcher}({{ workspace = {number} }})"))
        }
        ("fullscreen", "") => Some("hl.dsp.window.fullscreen()".into()),
        ("float", "") => Some("hl.dsp.window.float({ action = \"toggle\" })".into()),
        ("close", "") => Some("hl.dsp.window.close()".into()),
        _ => None,
    }
}

pub fn shortcut_conflicts(
    shortcuts: &BTreeMap<String, String>,
    live: &[LiveBind],
) -> Option<String> {
    shortcuts
        .keys()
        .find(|key| {
            live.iter().any(|bind| {
                !bind.managed() && bind.submap.is_empty() && bind.chord().eq_ignore_ascii_case(key)
            })
        })
        .cloned()
}

#[derive(Deserialize)]
pub struct Client {
    #[serde(rename = "initialClass")]
    pub class: String,
}

pub fn window_effects(input: &str) -> Option<String> {
    let mut mode = None;
    let mut workspace = None;
    for part in input.split(',').map(str::trim) {
        match part {
            "float" if mode.is_none() => mode = Some("float = true"),
            "fullscreen" if mode.is_none() => mode = Some("fullscreen = true"),
            _ if workspace.is_none() => {
                workspace = Some(
                    part.strip_prefix("workspace ")?
                        .parse::<u32>()
                        .ok()
                        .filter(|n| *n > 0)?,
                );
            }
            _ => return None,
        }
    }
    let mut effects = mode.map(str::to_owned).into_iter().collect::<Vec<_>>();
    if let Some(number) = workspace {
        effects.push(format!("workspace = \"{number}\""));
    }
    Some(effects.join(", "))
}

pub fn append_lua(
    lua: &mut String,
    shortcuts: &BTreeMap<String, String>,
    rules: &BTreeMap<String, String>,
) {
    for (keys, action) in shortcuts {
        if let Some(action) = shortcut_action(action) {
            lua.push_str(&format!(
                "hl.bind(\"{}\", {action}, {{ description = \"{SHORTCUT_DESCRIPTION}\" }})\n",
                lua_escape(keys)
            ));
        }
    }
    for (class, rule) in rules {
        if let Some(effects) = window_effects(rule) {
            let exact: String = class
                .chars()
                .flat_map(|ch| {
                    if "\\.^$|?*+()[]{}".contains(ch) {
                        vec!['\\', ch]
                    } else {
                        vec![ch]
                    }
                })
                .collect();
            lua.push_str(&format!(
                "hl.window_rule({{ match = {{ initial_class = \"^{}$\" }}, {effects} }})\n",
                lua_escape(&exact)
            ));
        }
    }
}
