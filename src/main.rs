mod mocha_updates;
mod system_settings;
mod window_controls;

use std::{
    collections::BTreeMap,
    env, fs,
    io::{self, Read, Stdout, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc::{self, Receiver},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use crossterm::{
    event::{
        self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEvent, KeyModifiers,
        MouseButton, MouseEvent, MouseEventKind,
    },
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::CrosstermBackend,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span, Text},
    widgets::{Block, Borders, Clear, List, ListItem, ListState, Paragraph, Wrap},
    Frame, Terminal,
};
use serde::{Deserialize, Serialize};
use system_settings::{AdminChange, PowerState, SystemState};

type Tui = Terminal<CrosstermBackend<Stdout>>;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct PanelConfig {
    id: String,
    name: String,
    output: String,
    position: String,
    length: u8,
    thickness: u8,
    hide_behavior: String,
    enabled: bool,
    widgets: [Vec<String>; 3],
}

impl PanelConfig {
    fn empty(id: String, name: String) -> Self {
        Self {
            id,
            name,
            output: "*".into(),
            position: "Top".into(),
            length: 100,
            thickness: 38,
            hide_behavior: "Always visible".into(),
            enabled: true,
            widgets: [Vec::new(), Vec::new(), Vec::new()],
        }
    }

    fn default_main() -> Self {
        Self {
            widgets: default_panel(),
            ..Self::empty("main".into(), "Main panel".into())
        }
    }
}

impl Default for PanelConfig {
    fn default() -> Self {
        Self::empty(String::new(), "Panel".into())
    }
}

const CATEGORIES: &[(&str, &str)] = &[
    ("Appearance", "Wallpaper, colors, themes, fonts, and icons"),
    ("Windows", "Tiling, focus, borders, and effects"),
    ("Workspaces", "Workspace behavior and layout"),
    ("Displays", "Connected monitors and display state"),
    ("Keyboard", "Keyboard layout and repeat behavior"),
    ("Mouse & Touchpad", "Pointer speed and touchpad preferences"),
    ("Sound", "Output volume and mute"),
    ("Power", "Brightness and session idle behavior"),
    ("Preferred Apps", "Terminal, file manager, and launcher"),
    ("Startup Apps", "Commands launched with Hyprland"),
    ("Network", "NetworkManager connections"),
    ("Bluetooth", "Bluetooth devices and pairing"),
    ("Printers", "CUPS printer status"),
    ("Accessibility", "Text scale and accessible colors"),
    ("Privacy", "Lock and idle settings"),
    ("Quickshell", "Bar, clock, widgets, and notifications"),
    (
        "Shortcuts",
        "Search active bindings and manage custom shortcuts",
    ),
    ("Window Rules", "Choose how specific apps open"),
    (
        "Profiles",
        "Export and import Hyprland Settings preferences",
    ),
    ("System", "Hostname, time zone, and time synchronization"),
    (
        "Quickshell Widgets",
        "Choose which widgets appear on the bar",
    ),
    (
        "Panels",
        "Create and arrange one or more Quickshell panels",
    ),
    ("Updates", "Check and install Mocha configuration updates"),
];

const MOCHA: Palette = Palette {
    base: Color::Rgb(30, 30, 46),
    mantle: Color::Rgb(24, 24, 37),
    surface: Color::Rgb(49, 50, 68),
    text: Color::Rgb(205, 214, 244),
    subtext: Color::Rgb(166, 173, 200),
    mauve: Color::Rgb(203, 166, 247),
    green: Color::Rgb(166, 227, 161),
};

struct Palette {
    base: Color,
    mantle: Color,
    surface: Color,
    text: Color,
    subtext: Color,
    mauve: Color,
    green: Color,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    layout: String,
    inner_gaps: u8,
    outer_gaps: u8,
    border_size: u8,
    rounding: u8,
    animations: bool,
    blur: bool,
    active_border: String,
    inactive_border: String,
    flavor: String,
    gtk_theme: String,
    icon_theme: String,
    cursor_theme: String,
    font_name: String,
    wallpaper: String,
    keyboard_layout: String,
    mouse_sensitivity: i8,
    natural_scroll: bool,
    terminal: String,
    file_manager: String,
    launcher: String,
    startup_apps: Vec<String>,
    text_scale: u8,
    high_contrast: bool,
    lock_timeout: u16,
    monitors: Vec<MonitorProfile>,
    bar_scales: BTreeMap<String, u8>,
    shell: BTreeMap<String, u8>,
    bars: BTreeMap<String, String>,
    panels: Vec<PanelConfig>,
    // Read once when migrating settings.json files created before panel profiles.
    panel: [Vec<String>; 3],
    notification_output: String,
    weather_location: String,
    touchpad: BTreeMap<String, u8>,
    splash_quotes: bool,
    shortcuts: BTreeMap<String, String>,
    window_rules: BTreeMap<String, String>,
    workspace_global: bool,
    window_global: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            layout: "dwindle".into(),
            inner_gaps: 6,
            outer_gaps: 12,
            border_size: 2,
            rounding: 0,
            animations: true,
            blur: true,
            active_border: "cba6f7".into(),
            inactive_border: "45475a".into(),
            flavor: "Mocha".into(),
            gtk_theme: "catppuccin-mocha-blue-standard".into(),
            icon_theme: "Papirus-Dark".into(),
            cursor_theme: "catppuccin-mocha-dark-cursors".into(),
            font_name: "Inter 9".into(),
            wallpaper: String::new(),
            keyboard_layout: "us".into(),
            mouse_sensitivity: 0,
            natural_scroll: true,
            terminal: "kitty".into(),
            file_manager: "thunar".into(),
            launcher: "fuzzel".into(),
            startup_apps: Vec::new(),
            text_scale: 100,
            high_contrast: false,
            lock_timeout: 600,
            monitors: Vec::new(),
            bar_scales: BTreeMap::new(),
            shell: BTreeMap::new(),
            bars: BTreeMap::new(),
            panels: vec![PanelConfig::default_main()],
            panel: default_panel(),
            notification_output: String::new(),
            weather_location: String::new(),
            touchpad: BTreeMap::new(),
            splash_quotes: false,
            shortcuts: BTreeMap::new(),
            window_rules: BTreeMap::new(),
            workspace_global: true,
            window_global: true,
        }
    }
}

#[derive(Clone, Copy)]
struct SettingOption {
    key: &'static str,
    label: &'static str,
    default: u8,
    min: u8,
    max: u8,
    step: u8,
    unit: &'static str,
}

impl SettingOption {
    const fn toggle(key: &'static str, label: &'static str, default: bool) -> Self {
        Self {
            key,
            label,
            default: default as u8,
            min: 0,
            max: 1,
            step: 1,
            unit: "",
        }
    }

    fn row(self, values: &BTreeMap<String, u8>, field: Field) -> Row {
        let value = values.get(self.key).copied().unwrap_or(self.default);
        let value = if self.key == "clock_24h" {
            if value == 0 {
                "12-hour".into()
            } else {
                "24-hour".into()
            }
        } else if self.key == "notification_seconds" && value == 0 {
            "App default".into()
        } else if self.key == "tray_mode" {
            ["Inline", "Drawer", "Hidden"]
                .get(value as usize)
                .unwrap_or(&"Inline")
                .to_string()
        } else if self.max == 1 {
            on_off(value != 0)
        } else {
            format!("{value}{}", self.unit)
        };
        row(
            self.label,
            value,
            "←/→ changes the value · Ctrl+S applies",
            field,
        )
    }

    fn change(self, values: &mut BTreeMap<String, u8>, delta: i8) {
        let value = values.entry(self.key.into()).or_insert(self.default);
        *value = if self.max == 1 {
            (*value == 0) as u8
        } else {
            (i16::from(*value) + i16::from(self.step) * i16::from(delta))
                .clamp(i16::from(self.min), i16::from(self.max)) as u8
        };
    }
}

const SHELL_OPTIONS: &[SettingOption] = &[
    SettingOption::toggle("clock_24h", "Clock format", false),
    SettingOption::toggle("clock_date", "Clock date", true),
    SettingOption::toggle("clock_seconds", "Clock seconds", false),
    SettingOption::toggle("quiet", "Do Not Disturb", false),
    SettingOption {
        key: "notification_seconds",
        label: "Notification duration",
        default: 0,
        min: 0,
        max: 30,
        step: 1,
        unit: " s",
    },
    SettingOption::toggle("tv_enabled", "Enable TV mode", true),
];

const TRAY_MODE_OPTION: SettingOption = SettingOption {
    key: "tray_mode",
    label: "System tray display",
    default: 0,
    min: 0,
    max: 2,
    step: 1,
    unit: "",
};

const PANEL_OPTIONS: &[SettingOption] = &[
    SettingOption {
        key: "opacity",
        label: "Bar opacity",
        default: 100,
        min: 0,
        max: 100,
        step: 5,
        unit: "%",
    },
    SettingOption {
        key: "spacing",
        label: "Bar widget spacing",
        default: 4,
        min: 0,
        max: 24,
        step: 1,
        unit: " px",
    },
];

const WIDGET_OPTIONS: &[SettingOption] = &[
    SettingOption::toggle("workspaces", "Workspaces", true),
    SettingOption::toggle("window", "Active window title", true),
    SettingOption::toggle("tv", "TV mode button", true),
    SettingOption::toggle("media", "Media", true),
    SettingOption::toggle("tray", "System tray", true),
    SettingOption::toggle("network", "Network", true),
    SettingOption::toggle("bluetooth", "Bluetooth", true),
    SettingOption::toggle("status", "System status", true),
    SettingOption::toggle("battery", "Battery", true),
    SettingOption::toggle("audio", "Volume", true),
    SettingOption::toggle("clock", "Clock", true),
    SettingOption::toggle("uptime", "System uptime", false),
    SettingOption::toggle("disk", "Root disk usage", false),
    SettingOption::toggle("brightness", "Screen brightness", false),
    SettingOption::toggle("power_profile", "Power profile", false),
    SettingOption::toggle("microphone", "Microphone", false),
    SettingOption::toggle("vpn", "VPN", false),
    SettingOption::toggle("keyboard", "Keyboard layout", false),
    SettingOption::toggle("notifications", "Notification history", false),
    SettingOption::toggle("idle_inhibitor", "Idle inhibitor", false),
    SettingOption::toggle("system_updates", "System updates", false),
    SettingOption::toggle("tailscale", "Tailscale", false),
    SettingOption::toggle("app_menu", "Applications and session menu", false),
    SettingOption::toggle("clipboard", "Clipboard and QR tools", false),
    SettingOption::toggle("weather", "Weather", false),
];

const TOUCHPAD_OPTIONS: &[SettingOption] = &[
    SettingOption::toggle("tap_to_click", "Tap to click", true),
    SettingOption::toggle("tap_and_drag", "Tap and drag", true),
    SettingOption::toggle("disable_while_typing", "Disable while typing", true),
    SettingOption {
        key: "scroll_factor",
        label: "Touchpad scroll speed",
        default: 100,
        min: 10,
        max: 250,
        step: 10,
        unit: "%",
    },
];

#[derive(Clone, Copy)]
enum Field {
    Wallpaper,
    Flavor,
    GtkTheme,
    IconTheme,
    CursorTheme,
    FontName,
    Layout,
    InnerGaps,
    OuterGaps,
    BorderSize,
    Rounding,
    Animations,
    Blur,
    ActiveBorder,
    InactiveBorder,
    KeyboardLayout,
    MouseSensitivity,
    NaturalScroll,
    Volume,
    Mute,
    Brightness,
    Terminal,
    FileManager,
    Launcher,
    StartupApps,
    TextScale,
    HighContrast,
    LockTimeout,
    NetworkRefresh,
    WifiRadio,
    Networking,
    WifiNetwork(usize),
    NetworkDevice(usize),
    NetworkProfile(usize),
    VpnImport,
    BluetoothPower,
    BluetoothScan,
    BluetoothDevice(usize),
    PrinterStatus,
    MonitorPosition(usize),
    MonitorMode(usize),
    MonitorScale(usize),
    BarScale(usize),
    TvMode,
    ShellOption(SettingOption),
    TouchpadOption(SettingOption),
    NotificationOutput,
    WeatherLocation,
    SplashQuotes,
    WallpaperStatus,
    ShortcutSearch,
    ShortcutAdd,
    ShortcutEdit(usize),
    WindowRule(usize),
    WindowRuleRefresh,
    ExportProfile,
    ImportProfile,
    PowerProfile,
    BatteryAware,
    Hostname,
    Timezone,
    Ntp,
    PanelWidgetIn(usize, &'static str),
    PanelWidgetToggle(usize, &'static str),
    AddPanel,
    ClonePanel(usize),
    DeletePanel(usize),
    PanelName(usize),
    PanelOutput(usize),
    PanelPosition(usize),
    PanelLength(usize),
    PanelThickness(usize),
    PanelBehavior(usize),
    PanelEnabled(usize),
    WorkspaceGlobal,
    WindowGlobal,
    ResetPanel,
    CheckMochaUpdate,
    InstallMochaUpdate,
    RevertMochaUpdate,
    Info,
}

fn row(label: &str, value: String, help: &'static str, field: Field) -> Row {
    Row {
        label: label.into(),
        value,
        help,
        field,
    }
}

#[derive(Clone)]
struct Row {
    label: String,
    value: String,
    help: &'static str,
    field: Field,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct MonitorProfile {
    name: String,
    mode: String,
    x: i32,
    y: i32,
    scale: f64,
}

impl Default for MonitorProfile {
    fn default() -> Self {
        Self {
            name: String::new(),
            mode: "preferred".into(),
            x: 0,
            y: 0,
            scale: 1.0,
        }
    }
}

#[derive(Clone)]
struct MonitorInfo {
    profile: MonitorProfile,
    description: String,
    modes: Vec<String>,
    pixel_width: u32,
}

#[derive(Clone, Default)]
struct NetworkSnapshot {
    wifi_on: bool,
    networking_on: bool,
    wifi: Vec<WifiEntry>,
    devices: Vec<NetworkDeviceInfo>,
    profiles: Vec<NetworkProfileInfo>,
}

#[derive(Clone)]
struct WifiEntry {
    ssid: String,
    security: String,
    signal: String,
    active: bool,
}
#[derive(Clone)]
struct NetworkDeviceInfo {
    name: String,
    kind: String,
    state: String,
    connection: String,
}
#[derive(Clone)]
struct NetworkProfileInfo {
    name: String,
    kind: String,
    device: String,
    autoconnect: bool,
}

#[derive(Clone, Default)]
struct BluetoothSnapshot {
    powered: bool,
    available: bool,
    error: String,
    devices: Vec<BluetoothDeviceInfo>,
}
#[derive(Clone)]
struct BluetoothDeviceInfo {
    mac: String,
    name: String,
    paired: bool,
    connected: bool,
    trusted: bool,
}

struct BluetoothPairing {
    child: Child,
    input: ChildStdin,
    output: Receiver<String>,
    log: String,
    input_text: String,
    prompt: PairingPrompt,
    finish_sent: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PairingPrompt {
    None,
    Confirm,
    Text,
}

#[derive(Clone)]
enum PromptAction {
    WifiPassword(String),
    VpnImport,
    ProfileRename(usize),
}

enum MochaUpdateResult {
    Checked(String),
    Installed(String, String),
    Reverted(String),
}

struct App {
    settings: Settings,
    category: usize,
    selected: usize,
    list_offset: usize,
    status: String,
    editing: Option<String>,
    picker: Option<Vec<PathBuf>>,
    picker_index: usize,
    in_picker: bool,
    help: bool,
    shortcut_query: String,
    live_binds: Vec<window_controls::LiveBind>,
    window_classes: Vec<String>,
    display_preview: Option<(std::time::Instant, Vec<MonitorInfo>)>,
    preview_imported_displays: bool,
    power_state: PowerState,
    system_state: SystemState,
    admin_change: Option<AdminChange>,
    latest_mocha: Option<String>,
    installed_mocha: Option<String>,
    update_job: Option<Receiver<io::Result<MochaUpdateResult>>>,
    confirm_mocha_update: bool,
    confirm_mocha_revert: bool,
    installing_mocha: bool,
    monitors: Vec<MonitorInfo>,
    network: NetworkSnapshot,
    bluetooth: BluetoothSnapshot,
    prompt_action: Option<PromptAction>,
    pairing: Option<BluetoothPairing>,
    bluetooth_scan: Option<Receiver<Result<std::process::Output, String>>>,
}

impl App {
    fn new(mut settings: Settings) -> Self {
        let mut monitors = read_monitors();
        load_monitor_profiles(&mut settings, &mut monitors);
        Self {
            settings,
            category: 0,
            selected: 0,
            list_offset: 0,
            status: "↑/↓ navigate · ←/→ change · Enter edit · Ctrl+S save · ? help · q quit".into(),
            editing: None,
            picker: None,
            picker_index: 0,
            in_picker: false,
            help: false,
            shortcut_query: String::new(),
            live_binds: Vec::new(),
            window_classes: Vec::new(),
            display_preview: None,
            preview_imported_displays: false,
            power_state: PowerState::default(),
            system_state: SystemState::default(),
            admin_change: None,
            latest_mocha: None,
            installed_mocha: mocha_updates::installed_revision(),
            update_job: None,
            confirm_mocha_update: false,
            confirm_mocha_revert: false,
            installing_mocha: false,
            monitors,
            network: read_network(),
            bluetooth: read_bluetooth(),
            prompt_action: None,
            pairing: None,
            bluetooth_scan: None,
        }
    }

    fn rows(&self) -> Vec<Row> {
        let s = &self.settings;
        match self.category {
            0 => vec![
                row(
                    "Wallpaper",
                    if s.wallpaper.is_empty() {
                        "Choose an image".into()
                    } else {
                        s.wallpaper.clone()
                    },
                    "Press Enter or w to browse common image folders; e to enter a path",
                    Field::Wallpaper,
                ),
                row("Wallpaper status", "Check Hyprpaper".into(), "Enter checks the running daemon and wallpaper layer", Field::WallpaperStatus),
                row("Show splash quotes", on_off(s.splash_quotes), "Applies to Hyprland and Hyprpaper on the next login", Field::SplashQuotes),
                row(
                    "Catppuccin flavor",
                    s.flavor.clone(),
                    "Cycle Mocha, Frappe, Macchiato, and Latte",
                    Field::Flavor,
                ),
                row(
                    "GTK theme",
                    s.gtk_theme.clone(),
                    "Applied through gsettings when available",
                    Field::GtkTheme,
                ),
                row(
                    "Icon theme",
                    s.icon_theme.clone(),
                    "Applied to GTK and Qt applications",
                    Field::IconTheme,
                ),
                row(
                    "Cursor theme",
                    s.cursor_theme.clone(),
                    "Applied to GTK and Hyprland applications",
                    Field::CursorTheme,
                ),
                row(
                    "Interface font",
                    s.font_name.clone(),
                    "GTK interface font; press e to enter a font name",
                    Field::FontName,
                ),
            ],
            1 => vec![
                row(
                    "Tiling layout",
                    s.layout.clone(),
                    "Cycle Dwindle, Master, Scrolling, and Monocle. Monocle stacks tiled windows across the full workspace area; use layoutmsg cyclenext/cycleprev to switch the visible window.",
                    Field::Layout,
                ),
                row(
                    "Inner gaps",
                    s.inner_gaps.to_string(),
                    "Space between tiled windows",
                    Field::InnerGaps,
                ),
                row(
                    "Outer gaps",
                    s.outer_gaps.to_string(),
                    "Space around the workspace edges",
                    Field::OuterGaps,
                ),
                row(
                    "Border size",
                    s.border_size.to_string(),
                    "Hyprland window border width",
                    Field::BorderSize,
                ),
                row(
                    "Window corner radius",
                    s.rounding.to_string(),
                    "Set to 0 for square window corners",
                    Field::Rounding,
                ),
                row(
                    "Animations",
                    on_off(s.animations),
                    "Enable or disable Hyprland animations",
                    Field::Animations,
                ),
                row(
                    "Background blur",
                    on_off(s.blur),
                    "Enable or disable the Hyprland blur effect",
                    Field::Blur,
                ),
                row(
                    "Active border color",
                    s.active_border.clone(),
                    "Catppuccin hex color without #",
                    Field::ActiveBorder,
                ),
                row(
                    "Inactive border color",
                    s.inactive_border.clone(),
                    "Catppuccin hex color without #",
                    Field::InactiveBorder,
                ),
            ],
            2 => vec![
                row(
                    "Workspace model",
                    "Hyprland dynamic workspaces".into(),
                    "Hyprland creates workspaces as you use them; use Super+number to switch",
                    Field::Info,
                ),
                row(
                    "Inner gaps",
                    s.inner_gaps.to_string(),
                    "Shared with Windows → Inner gaps",
                    Field::InnerGaps,
                ),
                row(
                    "Outer gaps",
                    s.outer_gaps.to_string(),
                    "Shared with Windows → Outer gaps",
                    Field::OuterGaps,
                ),
            ],
            3 => {
                let mut rows = vec![row(
                    "Connected outputs",
                    monitor_summary(&self.monitors),
                    "Live output data; use the per-monitor controls below",
                    Field::Info,
                )];
                for (index, monitor) in self.monitors.iter().enumerate() {
                    let title = monitor_title(monitor);
                    rows.push(row(
                        &format!("{title} placement"),
                        monitor_placement(index, &self.monitors),
                        "←/→ moves this output left or right; press Enter to keep the preview",
                        Field::MonitorPosition(index),
                    ));
                    rows.push(row(
                        &format!("{title} resolution / refresh"),
                        monitor.profile.mode.clone(),
                        "←/→ cycles the modes Hyprland reports; press Enter to keep the preview",
                        Field::MonitorMode(index),
                    ));
                    rows.push(row(
                        &format!("{title} scale"),
                        format!("{:.2}", monitor.profile.scale),
                        "←/→ previews supported scales; Enter keeps the change",
                        Field::MonitorScale(index),
                    ));
                    rows.push(row(
                        &format!("{title} bar scale"),
                        format!("{}%", s.bar_scales.get(&monitor.profile.name).copied().unwrap_or(100)),
                        "Quickshell bar size · ←/→ adjusts by 5% · Ctrl+S applies",
                        Field::BarScale(index),
                    ));
                }
                rows.push(row(
                    "TV gaming mode",
                    "Toggle Steam Big Picture and monitor mode".into(),
                    "Uses the same Quickshell TV mode action as Super+F12",
                    Field::TvMode,
                ));
                rows
            }
            4 => vec![row(
                "Keyboard layout",
                s.keyboard_layout.clone(),
                "XKB layout name, for example us or us,ru",
                Field::KeyboardLayout,
            )],
            5 => {
                let mut rows = vec![
                row(
                    "Pointer sensitivity",
                    s.mouse_sensitivity.to_string(),
                    "Hyprland sensitivity from -1.0 to 1.0; use ←/→",
                    Field::MouseSensitivity,
                ),
                row(
                    "Natural scrolling",
                    on_off(s.natural_scroll),
                    "Toggle natural scrolling for touchpads",
                    Field::NaturalScroll,
                ),
                ];
                rows.extend(TOUCHPAD_OPTIONS.iter().map(|&option| option.row(&s.touchpad, Field::TouchpadOption(option))));
                rows
            }
            6 => vec![
                row(
                    "Output volume",
                    read_command(
                        "wpctl",
                        &["get-volume", "@DEFAULT_AUDIO_SINK@"],
                        "PipeWire unavailable",
                    ),
                    "←/→ changes the default PipeWire sink by 5%",
                    Field::Volume,
                ),
                row(
                    "Mute output",
                    "Toggle with Enter".into(),
                    "Toggle mute on the default PipeWire sink",
                    Field::Mute,
                ),
            ],
            7 => vec![
                row(
                    "Screen brightness",
                    brightness_summary(),
                    "←/→ adjusts brightness by 5% using brightnessctl",
                    Field::Brightness,
                ),
                row("Power profile", self.power_state.current.clone().unwrap_or_else(|| "Power Profiles Daemon unavailable".into()), "Enter selects one of the available profiles", Field::PowerProfile),
                row("Battery-aware profiles", self.power_state.battery_aware.map(on_off).unwrap_or_else(|| "Unavailable".into()), "Enter toggles adjustments triggered by charger and battery events", Field::BatteryAware),
                row(
                    "Lock after idle",
                    format!("{} seconds", s.lock_timeout),
                    "Idle lock timeout used by the generated Hypridle configuration",
                    Field::LockTimeout,
                ),
            ],
            8 => vec![
                row(
                    "Terminal",
                    s.terminal.clone(),
                    "Default terminal command; e to edit",
                    Field::Terminal,
                ),
                row(
                    "File manager",
                    s.file_manager.clone(),
                    "Default file manager command; e to edit",
                    Field::FileManager,
                ),
                row(
                    "Application launcher",
                    s.launcher.clone(),
                    "Application launcher command; e to edit",
                    Field::Launcher,
                ),
            ],
            9 => vec![row(
                "Startup commands",
                if s.startup_apps.is_empty() {
                    "None".into()
                } else {
                    s.startup_apps.join("; ")
                },
                "Semicolon-separated commands; runs once when Hyprland starts",
                Field::StartupApps,
            )],
            10 => {
                let mut rows = vec![
                    row(
                        "Wi-Fi radio",
                        on_off(self.network.wifi_on),
                        "Enter or ←/→ toggles Wi-Fi",
                        Field::WifiRadio,
                    ),
                    row(
                        "Networking",
                        on_off(self.network.networking_on),
                        "Enter or ←/→ toggles NetworkManager networking",
                        Field::Networking,
                    ),
                    row(
                        "Refresh network list",
                        "Scan and reload".into(),
                        "Rescan Wi-Fi and reload devices and saved connections",
                        Field::NetworkRefresh,
                    ),
                ];
                for (i, device) in self.network.devices.iter().enumerate() {
                    rows.push(row(
                        &format!("{} · {}", device.name, device.kind),
                        format!("{} · {}", device.state, device.connection),
                        "Enter connects or disconnects this interface",
                        Field::NetworkDevice(i),
                    ));
                }
                rows.push(row(
                    "Available Wi-Fi",
                    "Select a network to connect".into(),
                    "Secured networks prompt for a password; open networks connect directly",
                    Field::Info,
                ));
                for (i, wifi) in self.network.wifi.iter().enumerate() {
                    rows.push(row(
                        &wifi.ssid,
                        format!(
                            "{} · {}%{}",
                            wifi.security,
                            wifi.signal,
                            if wifi.active { " · connected" } else { "" }
                        ),
                        "Enter connects; secured networks ask for a password",
                        Field::WifiNetwork(i),
                    ));
                }
                rows.push(row(
                    "Saved connections",
                    "Activate, rename, autoconnect, or delete".into(),
                    "NetworkManager saved profiles",
                    Field::Info,
                ));
                for (i, profile) in self.network.profiles.iter().enumerate() {
                    rows.push(row(&profile.name, format!("{} · {} · autoconnect {}", profile.kind, profile.device, on_off(profile.autoconnect == true)), "Enter activates/deactivates; e renames; a toggles autoconnect; Delete removes", Field::NetworkProfile(i)));
                }
                rows.push(row("Import VPN profile", "OpenVPN or WireGuard config".into(), "Enter an .ovpn file or a wg-quick .conf file; NetworkManager imports it as a saved connection", Field::VpnImport));
                rows
            }
            11 => {
                let mut rows = vec![
                    row(
                        "Bluetooth adapter",
                        if self.bluetooth.available {
                            on_off(self.bluetooth.powered)
                        } else {
                            format!("Unavailable · {}", self.bluetooth.error)
                        },
                        "Enter or ←/→ toggles adapter power; errors are shown in the footer",
                        Field::BluetoothPower,
                    ),
                    row(
                        "Scan for devices",
                        "Start 10-second scan".into(),
                        "Enter scans nearby Bluetooth devices then refreshes the list",
                        Field::BluetoothScan,
                    ),
                ];
                for (i, device) in self.bluetooth.devices.iter().enumerate() {
                    rows.push(row(
                        &device.name,
                        format!(
                            "{} · {} · {}",
                            if device.paired {
                                "paired"
                            } else {
                                "not paired"
                            },
                            if device.connected {
                                "connected"
                            } else {
                                "disconnected"
                            },
                            if device.trusted {
                                "trusted"
                            } else {
                                "not trusted"
                            }
                        ),
                        "Enter pairs or connects/disconnects; t trust toggle; Delete forget device",
                        Field::BluetoothDevice(i),
                    ));
                }
                rows
            }
            12 => vec![row(
                "Printer status",
                read_command("lpstat", &["-p", "-d"], "CUPS is not installed"),
                "Read-only printer status from CUPS",
                Field::PrinterStatus,
            )],
            13 => vec![
                row(
                    "Text scaling",
                    format!("{}%", s.text_scale),
                    "Adjust GTK text scaling",
                    Field::TextScale,
                ),
                row(
                    "High contrast",
                    on_off(s.high_contrast),
                    "Toggle GTK high-contrast preference",
                    Field::HighContrast,
                ),
            ],
            14 => vec![row(
                "Idle lock timeout",
                format!("{} seconds", s.lock_timeout),
                "Used by Hypridle; choose 0 to disable automatic locking",
                Field::LockTimeout,
            )],
            15 => self.shell_rows(),
            16 => self.shortcut_rows(),
            17 => self.rule_rows(),
            18 => vec![
                row("Export profile", "Write a JSON profile".into(), "Enter a new file path. Leave blank for ~/hyprland-settings-profile.json.", Field::ExportProfile),
                row("Import profile", "Load a JSON profile for review".into(), "Enter a profile path from a trusted source. Ctrl+S applies the imported preferences.", Field::ImportProfile),
            ],
            19 => vec![
                row("Hostname", self.system_state.hostname.clone().unwrap_or_else(|| "Unavailable".into()), "Enter edits the system hostname", Field::Hostname),
                row("Time zone", self.system_state.timezone.clone().unwrap_or_else(|| "Unavailable".into()), "Enter an IANA time zone such as America/Detroit", Field::Timezone),
                row("Automatic time sync", self.system_state.ntp.map(on_off).unwrap_or_else(|| "Unavailable".into()), "Enter enables or disables network time synchronization", Field::Ntp),
            ],
            20 => {
                let mut rows = WIDGET_OPTIONS.iter().map(|&option| {
                    let mut item = option.row(&s.shell, Field::ShellOption(option));
                    item.help = match option.key {
                    "uptime" => "Shows time since boot · Enter toggles · Ctrl+S applies",
                    "disk" => "Shows root filesystem usage · Enter toggles · Ctrl+S applies",
                    "brightness" => "Shows screen brightness and supports scrolling · Enter toggles",
                    "power_profile" => "Shows the current power profile · click opens Power settings",
                    "microphone" => "Shows the default microphone state · click toggles mute",
                    "vpn" => "Shows NetworkManager VPN and WireGuard status · click opens Network",
                    "keyboard" => "Shows the current keyboard layout · click cycles layouts",
                    "notifications" => "Shows unread notifications · click opens recent history",
                    "idle_inhibitor" => "Temporarily prevents automatic idle actions · click chooses a duration",
                    "system_updates" => "Opens a terminal to update Arch packages and installed Flatpaks",
                    "tailscale" => "Left/right-click for device status · use the send icon for file transfers",
                    "tray" => "Show or hide the system tray widget · Ctrl+S applies",
                    "app_menu" => "Search installed apps and open session actions",
                    "clipboard" => "Browse clipboard history and optionally create QR codes",
                    "weather" => "Open-Meteo forecast · set a city under Quickshell → Weather location",
                    _ => "Enter or ←/→ toggles · Ctrl+S applies",
                    };
                    item
                }).collect::<Vec<_>>();
                let insert_at = rows.iter().position(|item| item.label == "System tray")
                    .map_or(rows.len(), |index| index + 1);
                rows.insert(insert_at, TRAY_MODE_OPTION.row(&s.shell, Field::ShellOption(TRAY_MODE_OPTION)));
                rows[insert_at].help = "Choose Inline, Drawer, or Hidden · Ctrl+S applies";
                rows
            }
            21 => self.panel_rows(),
            22 => vec![
                row("Installed revision", self.installed_mocha.as_deref().map(mocha_updates::short_revision).unwrap_or("Not tracked yet").into(), "Revision last installed by this updater", Field::Info),
                row("Check for Mocha updates", self.latest_mocha.as_deref().map(mocha_updates::short_revision).unwrap_or("GitHub · main").into(), "Enter checks the default Mocha branch", Field::CheckMochaUpdate),
                row("Install Mocha configuration", "Hyprland and Quickshell".into(), "Enter reviews the checked commit before applying it", Field::InstallMochaUpdate),
                row("Revert last Mocha update", if mocha_updates::rollback_available() { "Backup archive available" } else { "No backup available" }.into(), "Restore managed config files from the previous update archive", Field::RevertMochaUpdate),
            ],
            _ => Vec::new(),
        }
    }

    fn start_mocha_update(&mut self, revision: Option<String>) {
        if self.update_job.is_some() {
            self.status = "A Mocha update operation is already running".into();
            return;
        }
        self.installing_mocha = revision.is_some();
        if !self.installing_mocha {
            self.latest_mocha = None;
        }
        self.status = if self.installing_mocha {
            "Installing Mocha configuration…"
        } else {
            "Checking GitHub for Mocha updates…"
        }
        .into();
        let (sender, receiver) = std::sync::mpsc::channel();
        self.update_job = Some(receiver);
        thread::spawn(move || {
            let result = if let Some(revision) = revision {
                mocha_updates::install(&revision)
                    .map(|message| MochaUpdateResult::Installed(revision, message))
            } else {
                mocha_updates::latest_revision().map(MochaUpdateResult::Checked)
            };
            let _ = sender.send(result);
        });
    }

    fn start_mocha_revert(&mut self) {
        if self.update_job.is_some() {
            self.status = "A Mocha update operation is already running".into();
            return;
        }
        self.installing_mocha = true;
        self.status = "Reverting the last Mocha update…".into();
        let (sender, receiver) = std::sync::mpsc::channel();
        self.update_job = Some(receiver);
        thread::spawn(move || {
            let result = mocha_updates::revert_last_install().map(MochaUpdateResult::Reverted);
            let _ = sender.send(result);
        });
    }

    fn poll_mocha_update(&mut self) {
        let Some(job) = &self.update_job else {
            return;
        };
        let result = match job.try_recv() {
            Ok(result) => result,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                Err(io::Error::other("Update worker stopped unexpectedly"))
            }
        };
        self.update_job = None;
        self.installing_mocha = false;
        self.status = match result {
            Ok(MochaUpdateResult::Checked(revision)) => {
                let message = if self.installed_mocha.as_ref() == Some(&revision) {
                    format!(
                        "Mocha is up to date · {}",
                        mocha_updates::short_revision(&revision)
                    )
                } else {
                    format!(
                        "Mocha {} is available · Select Install Mocha configuration",
                        mocha_updates::short_revision(&revision)
                    )
                };
                self.latest_mocha = Some(revision);
                message
            }
            Ok(MochaUpdateResult::Installed(revision, message)) => {
                self.installed_mocha = Some(revision);
                message
            }
            Ok(MochaUpdateResult::Reverted(message)) => {
                self.installed_mocha = mocha_updates::installed_revision();
                message
            }
            Err(error) => format!("Mocha update: {error}"),
        };
    }

    fn refresh_section(&mut self) {
        match self.category {
            7 => self.power_state = PowerState::read(),
            19 => self.system_state = SystemState::read(),
            16 => match window_controls::read_json("binds") {
                Ok(binds) => self.live_binds = binds,
                Err(error) => self.status = error.to_string(),
            },
            17 => match window_controls::read_json::<Vec<window_controls::Client>>("clients") {
                Ok(clients) => {
                    self.window_classes = clients
                        .into_iter()
                        .map(|client| client.class)
                        .filter(|class| !class.is_empty())
                        .collect();
                    self.window_classes.sort();
                    self.window_classes.dedup();
                }
                Err(error) => self.status = error.to_string(),
            },
            _ => {}
        }
    }

    fn shortcut_rows(&self) -> Vec<Row> {
        let query = self.shortcut_query.to_lowercase();
        let matches =
            |label: &str, value: &str| format!("{label} {value}").to_lowercase().contains(&query);
        let mut rows = vec![
            row("Search shortcuts", self.shortcut_query.clone(), "Enter filters by key, description, or action", Field::ShortcutSearch),
            row("Add shortcut", "Create a custom binding".into(), "Enter CHORD = ACTION, e.g. Super + F8 = exec kitty. Other actions: workspace N, move N, fullscreen, float, close", Field::ShortcutAdd),
        ];
        for (index, (keys, action)) in self.settings.shortcuts.iter().enumerate() {
            if matches(keys, action) {
                rows.push(row(
                    keys,
                    action.clone(),
                    "Custom shortcut · Enter edits · Delete removes",
                    Field::ShortcutEdit(index),
                ));
            }
        }
        for bind in self.live_binds.iter().filter(|bind| !bind.managed()) {
            let keys = bind.chord();
            let value = format!("{} {} {}", bind.description, bind.dispatcher, bind.arg)
                .trim()
                .to_owned();
            let label = if bind.submap.is_empty() {
                keys
            } else {
                format!("{keys} [{}]", bind.submap)
            };
            if matches(&label, &value) {
                rows.push(row(
                    &label,
                    value,
                    "Active binding from Hyprland",
                    Field::Info,
                ));
            }
        }
        rows
    }

    fn rule_classes(&self) -> Vec<&str> {
        let mut classes: Vec<_> = self
            .window_classes
            .iter()
            .chain(self.settings.window_rules.keys())
            .map(String::as_str)
            .collect();
        classes.sort_unstable();
        classes.dedup();
        classes
    }

    fn rule_rows(&self) -> Vec<Row> {
        let mut rows = vec![row(
            "Refresh running apps",
            "Scan open windows".into(),
            "Enter reads current window classes",
            Field::WindowRuleRefresh,
        )];
        for (index, class) in self.rule_classes().into_iter().enumerate() {
            let effect = self
                .settings
                .window_rules
                .get(class)
                .map(String::as_str)
                .unwrap_or("Default");
            rows.push(row(class, effect.into(), "Enter float, fullscreen, workspace N, or e.g. float, workspace 2. Clear to remove.", Field::WindowRule(index)));
        }
        rows
    }

    fn edit_shortcut(&mut self, index: Option<usize>, value: &str) -> Result<(), String> {
        let (keys, action) = window_controls::parse_shortcut(value)?;
        let old = index.and_then(|index| self.settings.shortcuts.keys().nth(index).cloned());
        let mut proposed = self.settings.shortcuts.clone();
        if let Some(old) = old {
            proposed.remove(&old);
        }
        if proposed
            .keys()
            .any(|existing| existing.eq_ignore_ascii_case(&keys))
        {
            return Err(format!("{keys} is already used by a custom shortcut"));
        }
        proposed.insert(keys, action);
        self.live_binds = window_controls::read_json("binds").map_err(|error| error.to_string())?;
        if let Some(conflict) = window_controls::shortcut_conflicts(&proposed, &self.live_binds) {
            return Err(format!("{conflict} is already bound in Hyprland"));
        }
        self.settings.shortcuts = proposed;
        Ok(())
    }

    fn shell_rows(&self) -> Vec<Row> {
        let s = &self.settings;
        let mut rows = vec![row(
            "Notification output",
            if s.notification_output.is_empty() {
                "Focused display".into()
            } else {
                s.notification_output.clone()
            },
            "Choose a display for new popups",
            Field::NotificationOutput,
        )];
        rows.push(row(
            "Weather location",
            if s.weather_location.is_empty() { "Not set".into() } else { s.weather_location.clone() },
            "City or town used by the Open-Meteo weather widget; press e to edit",
            Field::WeatherLocation,
        ));
        rows.extend(
            SHELL_OPTIONS
                .iter()
                .map(|&option| option.row(&s.shell, Field::ShellOption(option))),
        );
        rows
    }

    fn panel_rows(&self) -> Vec<Row> {
        let s = &self.settings;
        let mut rows = vec![row(
            "Reset layout",
            "Restore one default Mocha panel".into(),
            "Enter restores the default panel and widget layout · Ctrl+S applies",
            Field::ResetPanel,
        ), row(
            "Create empty panel",
            format!("{} configured", s.panels.len()),
            "Enter adds a blank panel. Choose its output, edge, size, behavior, and widgets below.",
            Field::AddPanel,
        )];
        rows.push(row(
            "Show workspaces from all outputs",
            (if s.workspace_global { "Global" } else { "This output" }).into(),
            "Global mode lets this panel switch to workspaces on every monitor",
            Field::WorkspaceGlobal,
        ));
        rows.push(row(
            "Show globally focused window title",
            (if s.window_global { "Global" } else { "This output" }).into(),
            "Global mode shows the focused window title even when it is on another monitor",
            Field::WindowGlobal,
        ));
        for (index, monitor) in self.monitors.iter().enumerate() {
            let name = &monitor.profile.name;
            rows.push(row(
                &format!("{name} panel scale"),
                format!("{}%", s.bar_scales.get(name).copied().unwrap_or(100)),
                "Scales panel contents on this display · ←/→ adjusts by 5%",
                Field::BarScale(index),
            ));
        }
        rows.extend(
            PANEL_OPTIONS
                .iter()
                .map(|&option| option.row(&s.shell, Field::ShellOption(option))),
        );
        let legacy_radius = s.shell.get("bar_rounding").copied().unwrap_or(0).min(24);
        for (key, label) in [
            ("bar_rounding_top", "Top corner radius"),
            ("bar_rounding_bottom", "Bottom corner radius"),
        ] {
            let option = SettingOption {
                key,
                label,
                default: legacy_radius,
                min: 0,
                max: 24,
                step: 1,
                unit: " px",
            };
            rows.push(option.row(&s.shell, Field::ShellOption(option)));
        }
        for (index, panel) in s.panels.iter().enumerate() {
            rows.push(row(
                &format!("Panel {} · {}", index + 1, panel.name),
                if panel.enabled { "Enabled".into() } else { "Disabled".into() },
                "Panel definition · Enter edits the name · clone or remove it below",
                Field::PanelEnabled(index),
            ));
            rows.push(row(
                "  Name",
                panel.name.clone(),
                "Enter edits this panel's name",
                Field::PanelName(index),
            ));
            rows.push(row(
                "  Display",
                if panel.output == "*" { "All displays".into() } else { panel.output.clone() },
                "←/→ selects all displays or a connected display",
                Field::PanelOutput(index),
            ));
            rows.push(row(
                "  Screen edge",
                panel.position.clone(),
                "←/→ selects Top, Bottom, Left, or Right",
                Field::PanelPosition(index),
            ));
            rows.push(row(
                "  Length",
                format!("{}%", panel.length),
                "←/→ adjusts the panel's length in 5% steps",
                Field::PanelLength(index),
            ));
            rows.push(row(
                "  Thickness",
                format!("{} px", panel.thickness),
                "←/→ adjusts cross-axis thickness in 2 px steps",
                Field::PanelThickness(index),
            ));
            rows.push(row(
                "  Hide behavior",
                panel.hide_behavior.clone(),
                "Always visible, hide until pointer approach, or hide under overlapping windows",
                Field::PanelBehavior(index),
            ));
            rows.push(row(
                "  Clone panel",
                "Copy layout and behavior".into(),
                "Enter duplicates this panel, including its widgets and placement",
                Field::ClonePanel(index),
            ));
            rows.push(row(
                "  Remove panel",
                "Stage removal".into(),
                "Enter removes this panel from the saved layout",
                Field::DeletePanel(index),
            ));
            for &option in WIDGET_OPTIONS {
                let included = panel.widgets.iter().any(|zone| zone.iter().any(|key| key == option.key));
                rows.push(row(
                    &format!("  Widget · {}", option.label),
                    if included { "On this panel".into() } else { "Add to panel".into() },
                    "←/→ adds or removes this widget from this panel",
                    Field::PanelWidgetToggle(index, option.key),
                ));
            }
            for (zone, keys) in panel.widgets.iter().enumerate() {
                for (position, key) in keys.iter().enumerate() {
                    if let Some(widget) = WIDGET_OPTIONS.iter().find(|widget| widget.key == key) {
                        let shown = s.shell.get(key).copied().unwrap_or(widget.default) != 0;
                        rows.push(row(
                            &format!("    {} · {}", widget.label, position + 1),
                            format!("{}{}", ["Left", "Center", "Right"][zone], if shown { "" } else { " · hidden" }),
                            "←/→ moves between zones · u/d reorders across the panel",
                            Field::PanelWidgetIn(index, widget.key),
                        ));
                    }
                }
            }
        }
        rows
    }

    fn move_panel_widget(&mut self, panel_index: usize, key: &str, direction: i8, between_zones: bool) {
        let Some(panel) = self.settings.panels.get_mut(panel_index) else {
            return;
        };
        let Some((zone, position)) =
            panel.widgets
                .iter()
                .enumerate()
                .find_map(|(zone, keys)| {
                    keys.iter()
                        .position(|existing| existing == key)
                        .map(|position| (zone, position))
                })
        else {
            return;
        };
        if between_zones {
            let target = (zone as i8 + direction).clamp(0, 2) as usize;
            if target != zone {
                let key = panel.widgets[zone].remove(position);
                panel.widgets[target].push(key);
            }
        } else if direction < 0 {
            if position > 0 {
                panel.widgets[zone].swap(position, position - 1);
            } else if zone > 0 {
                let key = panel.widgets[zone].remove(position);
                panel.widgets[zone - 1].push(key);
            }
        } else if position + 1 < panel.widgets[zone].len() {
            panel.widgets[zone].swap(position, position + 1);
        } else if zone < 2 {
            let key = panel.widgets[zone].remove(position);
            panel.widgets[zone + 1].insert(0, key);
        }
        if let Some(index) = self
            .rows()
            .iter()
            .position(|row| matches!(row.field, Field::PanelWidgetIn(panel, id) if panel == panel_index && id == key))
        {
            self.selected = index;
        }
        self.status = "Panel layout edited · Ctrl+S applies".into();
    }

    fn toggle_panel_widget(&mut self, panel_index: usize, key: &'static str) {
        let Some(panel) = self.settings.panels.get_mut(panel_index) else {
            return;
        };
        if let Some(zone) = panel.widgets.iter_mut().find(|zone| zone.iter().any(|item| item == key)) {
            zone.retain(|item| item != key);
            self.status = format!("Removed {key} from {} · Ctrl+S applies", panel.name);
        } else {
            panel.widgets[2].push(key.into());
            self.status = format!("Added {key} to {} · Ctrl+S applies", panel.name);
        }
    }

    fn add_panel(&mut self) {
        let id = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos().to_string();
        let name = format!("Panel {}", self.settings.panels.len() + 1);
        self.settings.panels.push(PanelConfig::empty(id, name));
        self.selected = self.rows().iter().position(|row| matches!(row.field, Field::PanelName(i) if i + 1 == self.settings.panels.len())).unwrap_or(self.selected);
        self.status = "Added an empty panel · Ctrl+S saves and applies".into();
    }

    fn clone_panel(&mut self, index: usize) {
        let Some(mut panel) = self.settings.panels.get(index).cloned() else { return; };
        panel.id = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos().to_string();
        panel.name = format!("{} copy", panel.name);
        self.settings.panels.insert(index + 1, panel);
        self.status = "Cloned panel layout · Ctrl+S saves and applies".into();
    }

    fn delete_panel(&mut self, index: usize) {
        if index < self.settings.panels.len() {
            let name = self.settings.panels.remove(index).name;
            self.selected = self.selected.min(self.rows().len().saturating_sub(1));
            self.status = format!("Removed {name} · Ctrl+S saves and applies");
        }
    }

    fn change_selected(&mut self, delta: i8) {
        let Some(row) = self.rows().get(self.selected).cloned() else {
            return;
        };
        match row.field {
            Field::PanelWidgetIn(panel, key) => {
                self.move_panel_widget(panel, key, delta, true);
                return;
            }
            Field::PanelWidgetToggle(panel, key) => {
                self.toggle_panel_widget(panel, key);
                return;
            }
            Field::PanelLength(index) => {
                if let Some(panel) = self.settings.panels.get_mut(index) {
                    panel.length = (i16::from(panel.length) + i16::from(delta) * 5).clamp(20, 100) as u8;
                    self.status = format!("{} length set to {}% · Ctrl+S applies", panel.name, panel.length);
                }
                return;
            }
            Field::PanelThickness(index) => {
                if let Some(panel) = self.settings.panels.get_mut(index) {
                    panel.thickness = (i16::from(panel.thickness) + i16::from(delta) * 2).clamp(20, 100) as u8;
                    self.status = format!("{} thickness set to {} px · Ctrl+S applies", panel.name, panel.thickness);
                }
                return;
            }
            Field::PanelPosition(index) => {
                if let Some(panel) = self.settings.panels.get_mut(index) {
                    cycle(&mut panel.position, &["Top", "Bottom", "Left", "Right"], delta);
                }
                return;
            }
            Field::PanelBehavior(index) => {
                if let Some(panel) = self.settings.panels.get_mut(index) {
                    cycle(&mut panel.hide_behavior, &["Always visible", "Auto-hide", "Intellihide"], delta);
                }
                return;
            }
            Field::PanelOutput(index) => {
                if let Some(panel) = self.settings.panels.get_mut(index) {
                    let mut outputs = vec!["*"];
                    outputs.extend(self.monitors.iter().map(|monitor| monitor.profile.name.as_str()));
                    cycle(&mut panel.output, &outputs, delta);
                }
                return;
            }
            Field::PanelEnabled(index) => {
                if let Some(panel) = self.settings.panels.get_mut(index) {
                    panel.enabled = !panel.enabled;
                    self.status = format!("{} {} · Ctrl+S applies", panel.name, if panel.enabled { "enabled" } else { "disabled" });
                }
                return;
            }
            Field::MonitorPosition(index) => {
                self.move_monitor(index, delta);
                return;
            }
            Field::MonitorMode(index) => {
                self.change_monitor_mode(index, delta);
                return;
            }
            Field::MonitorScale(index) => {
                self.change_monitor_scale(index, delta);
                return;
            }
            _ => {}
        }
        let s = &mut self.settings;
        match row.field {
            Field::TouchpadOption(option) => option.change(&mut s.touchpad, delta),
            Field::ShellOption(option) => option.change(&mut s.shell, delta),
            Field::WorkspaceGlobal => s.workspace_global = !s.workspace_global,
            Field::WindowGlobal => s.window_global = !s.window_global,
            Field::SplashQuotes => s.splash_quotes = !s.splash_quotes,
            Field::NotificationOutput => {
                let mut outputs = vec![""];
                outputs.extend(
                    self.monitors
                        .iter()
                        .map(|monitor| monitor.profile.name.as_str()),
                );
                cycle(&mut s.notification_output, &outputs, delta);
            }
            Field::Layout => cycle(
                &mut s.layout,
                &["dwindle", "master", "scrolling", "monocle"],
                delta,
            ),
            Field::InnerGaps => {
                s.inner_gaps = (s.inner_gaps as i16 + delta as i16).clamp(0, 64) as u8
            }
            Field::OuterGaps => {
                s.outer_gaps = (s.outer_gaps as i16 + delta as i16).clamp(0, 128) as u8
            }
            Field::BorderSize => {
                s.border_size = (s.border_size as i16 + delta as i16).clamp(0, 12) as u8
            }
            Field::Rounding => s.rounding = (s.rounding as i16 + delta as i16).clamp(0, 32) as u8,
            Field::Animations => s.animations = !s.animations,
            Field::Blur => s.blur = !s.blur,
            Field::ActiveBorder => cycle_color(&mut s.active_border, delta),
            Field::InactiveBorder => cycle_color(&mut s.inactive_border, delta),
            Field::Flavor => {
                cycle(
                    &mut s.flavor,
                    &["Mocha", "Frappe", "Macchiato", "Latte"],
                    delta,
                );
                s.gtk_theme = format!("catppuccin-{}-blue-standard", s.flavor.to_lowercase());
                let (active, inactive) = match s.flavor.as_str() {
                    "Frappe" => ("ca9ee6", "51576d"),
                    "Macchiato" => ("c6a0f6", "494d64"),
                    "Latte" => ("8839ef", "acb0be"),
                    _ => ("cba6f7", "45475a"),
                };
                s.active_border = active.into();
                s.inactive_border = inactive.into();
            }
            Field::GtkTheme => cycle(
                &mut s.gtk_theme,
                &[
                    "catppuccin-mocha-blue-standard",
                    "catppuccin-frappe-blue-standard",
                    "Adwaita-dark",
                ],
                delta,
            ),
            Field::IconTheme => cycle(
                &mut s.icon_theme,
                &["Papirus-Dark", "Papirus", "Adwaita"],
                delta,
            ),
            Field::CursorTheme => cycle(
                &mut s.cursor_theme,
                &[
                    "catppuccin-mocha-dark-cursors",
                    "Adwaita",
                    "Bibata-Modern-Classic",
                ],
                delta,
            ),
            Field::FontName => cycle(
                &mut s.font_name,
                &["Inter 9", "Noto Sans 10", "JetBrains Mono 10"],
                delta,
            ),
            Field::BarScale(index) => {
                let output = self.monitors[index].profile.name.clone();
                let scale = s.bar_scales.entry(output).or_insert(100);
                *scale = (i16::from(*scale) + 5 * i16::from(delta)).clamp(60, 150) as u8;
            }
            Field::MouseSensitivity => {
                s.mouse_sensitivity =
                    (s.mouse_sensitivity as i16 + delta as i16).clamp(-100, 100) as i8
            }
            Field::NaturalScroll => s.natural_scroll = !s.natural_scroll,
            Field::Volume => adjust_volume(delta),
            Field::Mute => toggle_mute(),
            Field::Brightness => adjust_brightness(delta),
            Field::TextScale => {
                s.text_scale = (s.text_scale as i16 + 5 * delta as i16).clamp(75, 200) as u8
            }
            Field::HighContrast => s.high_contrast = !s.high_contrast,
            Field::LockTimeout => {
                s.lock_timeout = (s.lock_timeout as i32 + 60 * delta as i32).clamp(0, 3600) as u16
            }
            _ => {}
        }
        self.status = format!(
            "{}: {}",
            row.label,
            self.rows()
                .get(self.selected)
                .map(|r| r.value.clone())
                .unwrap_or_default()
        );
    }

    fn move_monitor(&mut self, index: usize, delta: i8) {
        if self.monitors.len() < 2 || index >= self.monitors.len() || delta == 0 {
            self.status = "Connect at least two monitors to change their left/right order".into();
            return;
        }
        let mut order = (0..self.monitors.len()).collect::<Vec<_>>();
        order.sort_by_key(|i| self.monitors[*i].profile.x);
        let Some(current) = order.iter().position(|i| *i == index) else {
            return;
        };
        let target = (current as isize + delta.signum() as isize)
            .clamp(0, order.len().saturating_sub(1) as isize) as usize;
        if current == target {
            self.status = "Monitor is already at that edge of the layout".into();
            return;
        }
        order.swap(current, target);
        if !self.begin_display_preview() {
            self.monitors = read_monitors();
            return;
        }
        self.reflow_monitors(&order);
        self.apply_monitors();
    }

    fn change_monitor_mode(&mut self, index: usize, delta: i8) {
        let Some(monitor) = self.monitors.get(index) else {
            return;
        };
        if monitor.modes.is_empty() {
            self.status = format!("Hyprland did not report modes for {}", monitor.profile.name);
            return;
        }
        let modes = monitor.modes.clone();
        let current = modes
            .iter()
            .position(|mode| mode == &monitor.profile.mode)
            .unwrap_or(0);
        let next =
            (current as isize + delta.signum() as isize).rem_euclid(modes.len() as isize) as usize;
        self.monitors[index].profile.mode = modes[next].clone();
        let mut order = (0..self.monitors.len()).collect::<Vec<_>>();
        order.sort_by_key(|i| self.monitors[*i].profile.x);
        if !self.begin_display_preview() {
            self.monitors = read_monitors();
            return;
        }
        self.reflow_monitors(&order);
        self.apply_monitors();
    }

    fn change_monitor_scale(&mut self, index: usize, delta: i8) {
        let Some(monitor) = self.monitors.get(index) else {
            return;
        };
        let current = monitor.profile.scale;
        let (width, height) = mode_dimensions(&monitor.profile.mode);
        let mut scales = supported_scales(width, height);
        if !scales.iter().any(|scale| (scale - current).abs() < 0.001) {
            scales.push(current);
            scales.sort_by(f64::total_cmp);
        }
        let current_index = scales
            .iter()
            .position(|scale| (scale - current).abs() < 0.001)
            .unwrap_or(0);
        let next = (current_index as isize + delta.signum() as isize)
            .rem_euclid(scales.len() as isize) as usize;
        self.monitors[index].profile.scale = scales[next];
        let mut order = (0..self.monitors.len()).collect::<Vec<_>>();
        order.sort_by_key(|i| self.monitors[*i].profile.x);
        if !self.begin_display_preview() {
            self.monitors = read_monitors();
            return;
        }
        self.reflow_monitors(&order);
        self.apply_monitors();
    }

    fn reflow_monitors(&mut self, order: &[usize]) {
        let mut x = 0;
        for index in order {
            let monitor = &mut self.monitors[*index];
            monitor.profile.x = x;
            monitor.profile.y = 0;
            let (mode_width, _) = mode_dimensions(&monitor.profile.mode);
            let pixel_width = if mode_width > 0 {
                mode_width
            } else {
                monitor.pixel_width
            };
            x += (pixel_width as f64 / monitor.profile.scale).round() as i32;
        }
    }

    fn begin_display_preview(&mut self) -> bool {
        if self.display_preview.is_some() {
            return true;
        }
        let previous = read_monitors();
        if previous.is_empty() {
            self.status = "Could not read the live layout for rollback".into();
            return false;
        }
        self.display_preview = Some((
            std::time::Instant::now() + Duration::from_secs(15),
            previous,
        ));
        true
    }

    fn apply_monitors(&mut self) {
        for monitor in &self.monitors {
            if let Err(error) = apply_monitor(&monitor.profile) {
                let message = format!("Could not apply {}: {error}", monitor.profile.name);
                self.revert_display_preview(&message);
                return;
            }
        }
        if let Some((deadline, _)) = &mut self.display_preview {
            *deadline = std::time::Instant::now() + Duration::from_secs(15);
        }
    }

    fn update_display_preview(&mut self) {
        if let Some((deadline, _)) = &self.display_preview {
            let remaining = deadline.saturating_duration_since(std::time::Instant::now());
            if remaining.is_zero() {
                self.revert_display_preview("Display preview timed out");
            } else {
                self.status = format!(
                    "Keep this display layout? Enter keeps · Esc reverts · {} s",
                    remaining.as_millis().div_ceil(1000)
                );
            }
        }
    }

    fn revert_display_preview(&mut self, reason: &str) {
        if let Some((_, previous)) = self.display_preview.take() {
            self.preview_imported_displays = false;
            let failures: Vec<_> = previous
                .iter()
                .filter_map(|monitor| {
                    apply_monitor(&monitor.profile)
                        .err()
                        .map(|error| format!("{}: {error}", monitor.profile.name))
                })
                .collect();
            self.monitors = read_monitors();
            self.status = if failures.is_empty() {
                format!("{reason} · previous display layout restored")
            } else {
                format!("{reason} · rollback failed for {}", failures.join(", "))
            };
        }
    }

    fn persist_monitor_profiles(&mut self) {
        for monitor in &self.monitors {
            if let Some(saved) = self
                .settings
                .monitors
                .iter_mut()
                .find(|profile| profile.name == monitor.profile.name)
            {
                *saved = monitor.profile.clone();
            } else {
                self.settings.monitors.push(monitor.profile.clone());
            }
        }
    }

    fn begin_edit(&mut self) {
        let Some(row) = self.rows().get(self.selected).cloned() else {
            return;
        };
        match row.field {
            Field::Wallpaper => self.open_picker(),
            Field::CheckMochaUpdate => self.start_mocha_update(None),
            Field::InstallMochaUpdate => {
                if self.update_job.is_some() {
                    self.status = "Wait for the current update operation".into();
                } else if self.latest_mocha.is_none() {
                    self.status = "Check GitHub for updates first".into();
                } else if self.latest_mocha == self.installed_mocha {
                    self.status = "Mocha is already up to date".into();
                } else {
                    self.confirm_mocha_update = true;
                }
            }
            Field::RevertMochaUpdate => {
                if self.update_job.is_some() {
                    self.status = "Wait for the current update operation".into();
                } else if mocha_updates::rollback_available() {
                    self.confirm_mocha_revert = true;
                } else {
                    self.status = "No Mocha update backup is available".into();
                }
            }
            Field::ResetPanel => {
                self.settings.panels = vec![PanelConfig::default_main()];
                self.settings.panel = [Vec::new(), Vec::new(), Vec::new()];
                self.status = "Restored the default panel layout · Ctrl+S applies".into();
            }
            Field::AddPanel => self.add_panel(),
            Field::ClonePanel(index) => self.clone_panel(index),
            Field::DeletePanel(index) => self.delete_panel(index),
            Field::PanelEnabled(index) => {
                if let Some(panel) = self.settings.panels.get_mut(index) {
                    panel.enabled = !panel.enabled;
                }
            }
            Field::ExportProfile | Field::ImportProfile => self.editing = Some(String::new()),
            Field::PowerProfile => {
                if self.power_state.available.is_empty() {
                    self.status = "Power Profiles Daemon did not report any profiles".into();
                } else {
                    self.editing = Some(self.power_state.current.clone().unwrap_or_default());
                    self.status = format!(
                        "Available profiles: {}",
                        self.power_state.available.join(", ")
                    );
                }
            }
            Field::BatteryAware => {
                if let Some(value) = self.power_state.battery_aware {
                    self.admin_change = Some(AdminChange::BatteryAware(!value));
                } else {
                    self.status = "Battery-aware profiles are unavailable".into();
                }
            }
            Field::Hostname => self.editing = self.system_state.hostname.clone(),
            Field::Timezone => self.editing = self.system_state.timezone.clone(),
            Field::Ntp => {
                if let Some(value) = self.system_state.ntp {
                    self.admin_change = Some(AdminChange::Ntp(!value));
                } else {
                    self.status = "No supported network time synchronization service".into();
                }
            }
            Field::ShortcutSearch => self.editing = Some(self.shortcut_query.clone()),
            Field::ShortcutAdd => self.editing = Some(String::new()),
            Field::ShortcutEdit(index) => {
                self.editing = self
                    .settings
                    .shortcuts
                    .iter()
                    .nth(index)
                    .map(|(keys, action)| format!("{keys} = {action}"));
            }
            Field::WindowRuleRefresh => self.refresh_section(),
            Field::WindowRule(index) => {
                self.editing = self.rule_classes().get(index).map(|class| {
                    self.settings
                        .window_rules
                        .get(*class)
                        .cloned()
                        .unwrap_or_default()
                });
            }
            Field::WallpaperStatus => {
                self.status = match hyprctl_checked(&["hyprpaper", "listactive"]) {
                    Ok(active) if !active.is_empty() => {
                        active.lines().collect::<Vec<_>>().join(" · ")
                    }
                    Ok(_) => "Hyprpaper is running; no active wallpaper reported".into(),
                    Err(error) => format!("Hyprpaper IPC unavailable: {error}"),
                };
            }
            Field::FontName => self.editing = Some(self.settings.font_name.clone()),
            Field::Terminal => self.editing = Some(self.settings.terminal.clone()),
            Field::WeatherLocation => self.editing = Some(self.settings.weather_location.clone()),
            Field::PanelName(index) => {
                self.editing = self.settings.panels.get(index).map(|panel| panel.name.clone())
            }
            Field::FileManager => self.editing = Some(self.settings.file_manager.clone()),
            Field::Launcher => self.editing = Some(self.settings.launcher.clone()),
            Field::KeyboardLayout => self.editing = Some(self.settings.keyboard_layout.clone()),
            Field::ActiveBorder => self.editing = Some(self.settings.active_border.clone()),
            Field::InactiveBorder => self.editing = Some(self.settings.inactive_border.clone()),
            Field::StartupApps => self.editing = Some(self.settings.startup_apps.join("; ")),
            Field::NetworkRefresh => self.refresh_network(),
            Field::WifiRadio => self.network_action(&[
                "radio",
                "wifi",
                if self.network.wifi_on { "off" } else { "on" },
            ]),
            Field::Networking => self.network_action(&[
                "networking",
                if self.network.networking_on {
                    "off"
                } else {
                    "on"
                },
            ]),
            Field::NetworkDevice(i) => self.network_device_action(i),
            Field::WifiNetwork(i) => self.connect_wifi(i),
            Field::NetworkProfile(i) => self.activate_profile(i),
            Field::VpnImport => {
                self.editing = Some(String::new());
                self.prompt_action = Some(PromptAction::VpnImport);
            }
            Field::BluetoothPower => self.bluetooth_power(),
            Field::BluetoothScan => self.bluetooth_scan(),
            Field::BluetoothDevice(i) => self.bluetooth_device_action(i),
            Field::PrinterStatus => self.run_tool("lpstat"),
            Field::TvMode => self.toggle_tv_mode(),
            Field::Info => self.status = row.value,
            _ => self.change_selected(1),
        }
    }

    fn begin_text_edit(&mut self) {
        let Some(row) = self.rows().get(self.selected).cloned() else {
            return;
        };
        if matches!(row.field, Field::NetworkProfile(i) if i < self.network.profiles.len()) {
            let i = match row.field {
                Field::NetworkProfile(i) => i,
                _ => unreachable!(),
            };
            self.editing = Some(self.network.profiles[i].name.clone());
            self.prompt_action = Some(PromptAction::ProfileRename(i));
        } else if matches!(row.field, Field::Wallpaper) {
            self.editing = Some(self.settings.wallpaper.clone());
        } else {
            self.begin_edit();
        }
    }

    fn commit_edit(&mut self) {
        let Some(value) = self.editing.take() else {
            return;
        };
        let value = value.trim().to_string();
        if let Some(action) = self.prompt_action.take() {
            match action {
                PromptAction::WifiPassword(ssid) => self.connect_wifi_with_password(&ssid, &value),
                PromptAction::VpnImport => self.import_vpn(&value),
                PromptAction::ProfileRename(i) => self.rename_profile(i, &value),
            }
            return;
        }
        let Some(row) = self.rows().get(self.selected).cloned() else {
            return;
        };
        match row.field {
            Field::PowerProfile | Field::Hostname | Field::Timezone => {
                self.admin_change = match row.field {
                    Field::PowerProfile if self.power_state.available.contains(&value) => {
                        Some(AdminChange::PowerProfile(value))
                    }
                    Field::Hostname if system_settings::valid_hostname(&value) => {
                        Some(AdminChange::Hostname(value))
                    }
                    Field::Timezone if system_settings::known_timezone(&value) => {
                        Some(AdminChange::Timezone(value))
                    }
                    _ => {
                        self.status = match row.field {
                            Field::PowerProfile => format!(
                                "Available profiles: {}",
                                self.power_state.available.join(", ")
                            ),
                            Field::Hostname => {
                                "Enter a valid hostname with letters, digits, hyphens, or dots"
                                    .into()
                            }
                            _ => "Enter a time zone listed by timedatectl list-timezones".into(),
                        };
                        None
                    }
                };
                return;
            }
            Field::ExportProfile | Field::ImportProfile => {
                let export = matches!(row.field, Field::ExportProfile);
                let path = if value.is_empty() && export {
                    home_dir().join("hyprland-settings-profile.json")
                } else if value.is_empty() {
                    self.status = "Enter the path to a profile file".into();
                    return;
                } else if let Some(path) = value.strip_prefix("~/") {
                    home_dir().join(path)
                } else {
                    PathBuf::from(value)
                };
                self.status = if export {
                    self.persist_monitor_profiles();
                    match export_profile(&path, &self.settings) {
                        Ok(()) => format!("Exported profile to {}", path.display()),
                        Err(error) => format!("Could not export {}: {error}", path.display()),
                    }
                } else {
                    match import_profile(&path) {
                        Ok(mut settings) => {
                            self.monitors = read_monitors();
                            let live_profiles: Vec<_> = self
                                .monitors
                                .iter()
                                .map(|monitor| monitor.profile.clone())
                                .collect();
                            load_monitor_profiles(&mut settings, &mut self.monitors);
                            self.preview_imported_displays = self
                                .monitors
                                .iter()
                                .zip(&live_profiles)
                                .any(|(monitor, live)| monitor.profile != *live);
                            self.settings = settings;
                            "Profile loaded for review · Ctrl+S applies".into()
                        }
                        Err(error) => format!("Could not import {}: {error}", path.display()),
                    }
                };
                return;
            }
            Field::ShortcutSearch => {
                self.shortcut_query = value;
                self.selected = 0;
                self.refresh_section();
                return;
            }
            Field::ShortcutAdd | Field::ShortcutEdit(_) => {
                let index = match row.field {
                    Field::ShortcutEdit(index) => Some(index),
                    _ => None,
                };
                if let Err(error) = self.edit_shortcut(index, &value) {
                    self.status = error;
                    return;
                }
                self.selected = 0;
            }
            Field::WindowRule(index) => {
                let Some(class) = self
                    .rule_classes()
                    .get(index)
                    .map(|class| class.to_string())
                else {
                    return;
                };
                if value.is_empty() {
                    self.settings.window_rules.remove(&class);
                } else if window_controls::window_effects(&value).is_some() {
                    self.settings.window_rules.insert(class, value);
                } else {
                    self.status =
                        "Use float, fullscreen, workspace N, or combine a mode with a workspace"
                            .into();
                    return;
                }
                self.selected = 0;
            }
            Field::Terminal => self.settings.terminal = value,
            Field::WeatherLocation => self.settings.weather_location = value,
            Field::PanelName(index) => {
                if let Some(panel) = self.settings.panels.get_mut(index) {
                    panel.name = if value.is_empty() { format!("Panel {}", index + 1) } else { value };
                }
            }
            Field::FileManager => self.settings.file_manager = value,
            Field::Launcher => self.settings.launcher = value,
            Field::KeyboardLayout => self.settings.keyboard_layout = value,
            Field::FontName => self.settings.font_name = value,
            Field::Wallpaper => self.settings.wallpaper = value,
            Field::ActiveBorder => self.settings.active_border = normalize_color(&value),
            Field::InactiveBorder => self.settings.inactive_border = normalize_color(&value),
            Field::StartupApps => {
                self.settings.startup_apps = value
                    .split(';')
                    .map(str::trim)
                    .filter(|v| !v.is_empty())
                    .map(str::to_string)
                    .collect()
            }
            _ => {}
        }
        self.status = format!("{} saved in memory; press Ctrl+S to apply", row.label);
    }

    fn open_picker(&mut self) {
        let items = wallpaper_files();
        if items.is_empty() {
            self.status =
                "No images found in Pictures, Pictures/Wallpapers, or /usr/share/backgrounds"
                    .into();
            self.editing = Some(String::new());
            return;
        }
        self.picker_index = items
            .iter()
            .position(|p| p.to_string_lossy() == self.settings.wallpaper)
            .unwrap_or(0);
        self.picker = Some(items);
        self.in_picker = true;
    }

    fn save(&mut self) {
        if !self.settings.shortcuts.is_empty() {
            match window_controls::read_json("binds") {
                Ok(binds) => self.live_binds = binds,
                Err(error) => {
                    self.status = format!("Could not verify shortcut conflicts: {error}");
                    return;
                }
            }
            if let Some(conflict) =
                window_controls::shortcut_conflicts(&self.settings.shortcuts, &self.live_binds)
            {
                self.status = format!("{conflict} is already bound in Hyprland");
                return;
            }
        }
        if self.preview_imported_displays {
            if self.begin_display_preview() {
                self.preview_imported_displays = false;
                self.apply_monitors();
            }
            return;
        }
        self.persist_monitor_profiles();
        normalize_panel(&mut self.settings);
        match save_settings(&self.settings) {
            Ok(path) => match apply_settings(&self.settings) {
                Ok(message) => self.status = format!("Saved {} · {}", path.display(), message),
                Err(err) => self.status = format!("Saved settings; runtime apply issue: {err}"),
            },
            Err(err) => self.status = format!("Could not save settings: {err}"),
        }
    }

    fn run_tool(&mut self, program: &str) {
        let command = if program == "lpstat" {
            "lpstat"
        } else {
            program
        };
        if !command_exists(command) {
            self.status = format!("{command} is not installed");
            return;
        }
        if let Err(err) = suspend_tui_run(command) {
            self.status = format!("Could not run {command}: {err}");
        } else {
            self.status = format!("Returned from {command}");
        }
    }

    fn refresh_network(&mut self) {
        if command_exists("nmcli") {
            let _ = Command::new("nmcli")
                .args(["device", "wifi", "rescan"])
                .output();
        }
        self.network = read_network();
        self.bluetooth = read_bluetooth();
        self.status =
            "Network, saved connections, Wi-Fi scan, and Bluetooth devices refreshed".into();
    }

    fn network_action(&mut self, args: &[&str]) {
        match Command::new("nmcli").args(args).output() {
            Ok(out) if out.status.success() => {
                self.status = "NetworkManager setting updated".into()
            }
            Ok(out) => {
                self.status = format!(
                    "NetworkManager: {}",
                    String::from_utf8_lossy(&out.stderr).trim()
                )
            }
            Err(_) => self.status = "nmcli is unavailable; install NetworkManager".into(),
        }
        self.network = read_network();
    }

    fn connect_wifi(&mut self, index: usize) {
        let Some(entry) = self.network.wifi.get(index).cloned() else {
            return;
        };
        if entry.active {
            self.status = format!("Already connected to {}", entry.ssid);
            return;
        }
        if entry.security.is_empty() || entry.security == "--" {
            self.run_nmcli(&["device", "wifi", "connect", &entry.ssid]);
        } else {
            self.editing = Some(String::new());
            self.prompt_action = Some(PromptAction::WifiPassword(entry.ssid));
        }
    }

    fn connect_wifi_with_password(&mut self, ssid: &str, password: &str) {
        self.run_nmcli(&["device", "wifi", "connect", ssid, "password", password]);
    }

    fn run_nmcli(&mut self, args: &[&str]) {
        match Command::new("nmcli").args(args).output() {
            Ok(out) if out.status.success() => {
                self.status = String::from_utf8_lossy(&out.stdout).trim().to_string()
            }
            Ok(out) => {
                self.status = format!(
                    "NetworkManager: {}",
                    String::from_utf8_lossy(&out.stderr).trim()
                )
            }
            Err(_) => self.status = "nmcli is unavailable; install NetworkManager".into(),
        }
        self.network = read_network();
    }

    fn network_device_action(&mut self, index: usize) {
        let Some(device) = self.network.devices.get(index).cloned() else {
            return;
        };
        let args = if device.state.starts_with("connected") {
            vec!["device", "disconnect", device.name.as_str()]
        } else {
            vec!["device", "connect", device.name.as_str()]
        };
        self.run_nmcli(&args);
    }

    fn activate_profile(&mut self, index: usize) {
        let Some(profile) = self.network.profiles.get(index).cloned() else {
            return;
        };
        if profile.device == "--" {
            self.run_nmcli(&["connection", "up", "id", &profile.name]);
        } else if self
            .network
            .devices
            .iter()
            .any(|d| d.connection == profile.name)
        {
            self.run_nmcli(&["connection", "down", "id", &profile.name]);
        } else {
            self.run_nmcli(&["connection", "up", "id", &profile.name]);
        }
    }

    fn toggle_profile_autoconnect(&mut self, index: usize) {
        let Some(p) = self.network.profiles.get(index).cloned() else {
            return;
        };
        self.run_nmcli(&[
            "connection",
            "modify",
            "id",
            &p.name,
            "connection.autoconnect",
            if p.autoconnect { "no" } else { "yes" },
        ]);
    }

    fn delete_profile(&mut self, index: usize) {
        let Some(p) = self.network.profiles.get(index).cloned() else {
            return;
        };
        self.run_nmcli(&["connection", "delete", "id", &p.name]);
    }

    fn rename_profile(&mut self, index: usize, name: &str) {
        let Some(p) = self.network.profiles.get(index).cloned() else {
            return;
        };
        self.run_nmcli(&["connection", "modify", "id", &p.name, "connection.id", name]);
    }

    fn import_vpn(&mut self, path: &str) {
        if path.is_empty() {
            self.status = "Choose an OpenVPN .ovpn or WireGuard .conf file".into();
            return;
        }
        let config = match fs::read_to_string(path) {
            Ok(config) => config,
            Err(error) => {
                self.status = format!("Could not read VPN config: {error}");
                return;
            }
        };
        let is_wireguard = config
            .lines()
            .any(|line| line.trim().eq_ignore_ascii_case("[Interface]"))
            && config
                .lines()
                .any(|line| line.trim().eq_ignore_ascii_case("[Peer]"));
        let vpn_type = if is_wireguard { "wireguard" } else { "openvpn" };
        match Command::new("nmcli")
            .args(["connection", "import", "type", vpn_type, "file", path])
            .output()
        {
            Ok(out) if out.status.success() => {
                self.status = format!("{}", String::from_utf8_lossy(&out.stdout).trim())
            }
            Ok(out) => {
                self.status = format!(
                    "{} import failed: {}",
                    if is_wireguard { "WireGuard" } else { "OpenVPN" },
                    String::from_utf8_lossy(&out.stderr).trim()
                )
            }
            Err(_) => self.status = "nmcli is unavailable".into(),
        }
        self.network = read_network();
    }

    fn bluetooth_power(&mut self) {
        let cmd = if self.bluetooth.powered { "off" } else { "on" };
        self.bt_command(&["power", cmd]);
    }

    fn bluetooth_scan(&mut self) {
        if self.bluetooth_scan.is_some() {
            self.status = "Bluetooth scan is already running".into();
            return;
        }
        let (sender, receiver) = mpsc::channel();
        thread::spawn(move || {
            let result = Command::new("bluetoothctl")
                .args(["--timeout", "10", "scan", "on"])
                .output()
                .map_err(|error| error.to_string());
            let _ = sender.send(result);
        });
        self.bluetooth_scan = Some(receiver);
        self.status = "Scanning for Bluetooth devices…".into();
    }

    fn bluetooth_device_action(&mut self, index: usize) {
        let Some(device) = self.bluetooth.devices.get(index).cloned() else {
            return;
        };
        if device.connected {
            self.bt_command(&["disconnect", &device.mac]);
        } else if device.paired {
            self.bt_command(&["connect", &device.mac]);
        } else {
            self.start_bluetooth_pairing(&device.mac);
        }
    }

    fn start_bluetooth_pairing(&mut self, mac: &str) {
        let spawn = Command::new("bluetoothctl")
            .args(["--agent", "KeyboardDisplay"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn();
        let mut child = match spawn {
            Ok(child) => child,
            Err(error) => {
                self.status = format!("Could not start bluetoothctl: {error}");
                return;
            }
        };
        let Some(mut input) = child.stdin.take() else {
            self.status = "bluetoothctl did not open its command input".into();
            let _ = child.kill();
            return;
        };
        let (sender, output) = mpsc::channel();
        if let Some(stdout) = child.stdout.take() {
            let tx = sender.clone();
            thread::spawn(move || forward_output(stdout, tx));
        }
        if let Some(stderr) = child.stderr.take() {
            thread::spawn(move || forward_output(stderr, sender));
        }
        if let Err(error) = writeln!(input, "default-agent\npair {mac}") {
            self.status = format!("Could not send Bluetooth pairing command: {error}");
            let _ = child.kill();
            return;
        }
        self.status = format!("Pairing with {mac} · follow any confirmation prompt");
        self.pairing = Some(BluetoothPairing {
            child,
            input,
            output,
            log: String::new(),
            input_text: String::new(),
            prompt: PairingPrompt::None,
            finish_sent: false,
        });
    }

    fn poll_bluetooth_pairing(&mut self) {
        let scan_result = self
            .bluetooth_scan
            .as_ref()
            .and_then(|receiver| receiver.try_recv().ok());
        if let Some(result) = scan_result {
            self.bluetooth_scan = None;
            self.bluetooth = read_bluetooth();
            self.status = match result {
                Ok(out) if out.status.success() => format!(
                    "Bluetooth scan complete · {} device(s) found",
                    self.bluetooth.devices.len()
                ),
                Ok(out) => format!(
                    "Bluetooth scan failed: {}",
                    command_message(&out.stdout, &out.stderr, out.status.code())
                ),
                Err(error) => format!("Could not start Bluetooth scan: {error}"),
            };
        }
        let Some(pairing) = self.pairing.as_mut() else {
            return;
        };
        while let Ok(chunk) = pairing.output.try_recv() {
            pairing.log.push_str(&chunk);
            if pairing.log.len() > 6000 {
                pairing.log.drain(..pairing.log.len() - 6000);
            }
            let lower = chunk.to_lowercase();
            if lower.contains("(yes/no)") || lower.contains("confirm passkey") {
                pairing.prompt = PairingPrompt::Confirm;
            } else if lower.contains("enter passkey")
                || lower.contains("passkey:")
                || lower.contains("pin code")
            {
                pairing.prompt = PairingPrompt::Text;
            }
            if !pairing.finish_sent
                && (lower.contains("pairing successful")
                    || lower.contains("failed to pair")
                    || lower.contains("already paired"))
            {
                let _ = writeln!(pairing.input, "quit");
                pairing.finish_sent = true;
            }
        }
        match pairing.child.try_wait() {
            Ok(Some(status)) => {
                let pairing = self.pairing.take().expect("pairing is present");
                let result = pairing
                    .log
                    .lines()
                    .rev()
                    .find(|line| !line.trim().is_empty());
                self.status = if status.success() {
                    result
                        .unwrap_or("Bluetooth pairing finished")
                        .trim()
                        .to_string()
                } else {
                    format!(
                        "Bluetooth pairing failed: {}",
                        result
                            .unwrap_or("bluetoothctl exited without a response")
                            .trim()
                    )
                };
                self.bluetooth = read_bluetooth();
            }
            Ok(None) => {}
            Err(error) => self.status = format!("Could not check Bluetooth pairing: {error}"),
        }
    }

    fn handle_bluetooth_pairing_key(&mut self, key: KeyEvent) {
        let Some(pairing) = self.pairing.as_mut() else {
            return;
        };
        if key.code == KeyCode::Esc {
            let _ = pairing.child.kill();
            self.pairing = None;
            self.status = "Bluetooth pairing cancelled".into();
            self.bluetooth = read_bluetooth();
            return;
        }
        match (pairing.prompt, key.code) {
            (PairingPrompt::Confirm, KeyCode::Char('y' | 'Y')) => {
                let _ = writeln!(pairing.input, "yes");
                pairing.prompt = PairingPrompt::None;
            }
            (PairingPrompt::Confirm, KeyCode::Char('n' | 'N')) => {
                let _ = writeln!(pairing.input, "no");
                pairing.prompt = PairingPrompt::None;
            }
            (PairingPrompt::Text, KeyCode::Enter) => {
                let response = std::mem::take(&mut pairing.input_text);
                let _ = writeln!(pairing.input, "{response}");
                pairing.prompt = PairingPrompt::None;
            }
            (PairingPrompt::Text, KeyCode::Backspace) => {
                pairing.input_text.pop();
            }
            (PairingPrompt::Text, KeyCode::Char(c))
                if !key.modifiers.contains(KeyModifiers::CONTROL) =>
            {
                pairing.input_text.push(c);
            }
            _ => {}
        }
    }

    fn bt_command(&mut self, args: &[&str]) {
        match Command::new("bluetoothctl").args(args).output() {
            Ok(out) if out.status.success() => {
                self.status = command_message(&out.stdout, &out.stderr, out.status.code())
            }
            Ok(out) => {
                self.status = format!(
                    "Bluetooth: {}",
                    command_message(&out.stdout, &out.stderr, out.status.code())
                )
            }
            Err(_) => self.status = "bluetoothctl is unavailable; install bluez-utils".into(),
        }
        self.bluetooth = read_bluetooth();
    }

    fn toggle_tv_mode(&mut self) {
        match load_settings().shell.get("tv_enabled").copied() {
            Some(0) => {
                self.status = "TV mode is disabled in Quickshell settings".into();
                return;
            }
            _ => {}
        }
        let data_home = env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home_dir().join(".local/share"));
        let shell_path = data_home.join("hyprshell/quickshell");
        let shell_path = shell_path.to_string_lossy();
        let result = Command::new("quickshell")
            .args([
                "--path",
                shell_path.as_ref(),
                "ipc",
                "call",
                "tvMode",
                "toggle",
            ])
            .status();
        self.status = match result {
            Ok(status) if status.success() => "TV mode toggled".into(),
            Ok(_) => "Could not toggle TV mode; is Quickshell running?".into(),
            Err(_) => "Quickshell is not installed".into(),
        };
    }
}

fn main() -> io::Result<()> {
    let mut settings = load_settings();
    let mut initial_category = 0;
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--help" | "-h" => {
                println!("Hyprland Settings — Cinnamon-inspired Ratatui settings center\n\nUsage: hyprland-settings [--section SECTION]\n\nSections: appearance, windows, workspaces, displays, keyboard, mouse, sound, power, preferred-apps, startup-apps, network, bluetooth, printers, accessibility, privacy, quickshell, shortcuts, window-rules, profiles, system, quickshell-widgets, panel, updates");
                return Ok(());
            }
            "--section" => {
                let Some(section) = args.next() else {
                    eprintln!("--section requires a section name\nTry --help");
                    std::process::exit(2);
                };
                initial_category = match section.to_ascii_lowercase().as_str() {
                    "appearance" => 0,
                    "windows" => 1,
                    "workspaces" => 2,
                    "displays" => 3,
                    "keyboard" => 4,
                    "mouse" | "mouse-touchpad" => 5,
                    "sound" => 6,
                    "power" => 7,
                    "preferred-apps" => 8,
                    "startup-apps" => 9,
                    "network" => 10,
                    "bluetooth" => 11,
                    "printers" => 12,
                    "accessibility" => 13,
                    "privacy" => 14,
                    "quickshell" => 15,
                    "shortcuts" => 16,
                    "window-rules" => 17,
                    "profiles" => 18,
                    "system" => 19,
                    "quickshell-widgets" | "widgets" => 20,
                    "panel" | "panels" => 21,
                    "updates" => 22,
                    _ => {
                        eprintln!("Unknown section: {section}\nTry --help");
                        std::process::exit(2);
                    }
                };
            }
            _ => {
                eprintln!("Unknown option: {arg}\nTry --help");
                std::process::exit(2);
            }
        }
    }
    if settings.flavor.is_empty() {
        settings.flavor = "Mocha".into();
    }
    let mut app = App::new(settings);
    app.category = initial_category;
    app.refresh_section();
    let mut terminal = init_terminal()?;
    let result = run(&mut terminal, &mut app);
    app.revert_display_preview("Settings closed");
    restore_terminal(&mut terminal)?;
    result
}

fn init_terminal() -> io::Result<Tui> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    Terminal::new(CrosstermBackend::new(stdout))
}

fn restore_terminal(terminal: &mut Tui) -> io::Result<()> {
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), DisableMouseCapture, LeaveAlternateScreen)?;
    terminal.show_cursor()
}

fn apply_admin_change(terminal: &mut Tui, app: &mut App, change: AdminChange) -> io::Result<()> {
    restore_terminal(terminal)?;
    eprintln!("{} · Waiting for Polkit authorization.", change.summary());
    let result = change.command().status();
    enable_raw_mode()?;
    execute!(terminal.backend_mut(), EnterAlternateScreen, EnableMouseCapture)?;
    terminal.clear()?;
    app.refresh_section();
    app.status = match result {
        Ok(status) if status.success() => "System change applied".into(),
        Ok(status) if status.code() == Some(126) => "System authentication canceled".into(),
        Ok(status) if status.code() == Some(127) => {
            "System authentication failed or was unavailable".into()
        }
        Ok(status) => format!("System change failed ({status})"),
        Err(error) => format!("Could not start pkexec: {error}"),
    };
    Ok(())
}

fn run(terminal: &mut Tui, app: &mut App) -> io::Result<()> {
    loop {
        app.poll_mocha_update();
        app.update_display_preview();
        app.poll_bluetooth_pairing();
        terminal.draw(|frame| draw(frame, app))?;
        if !event::poll(Duration::from_millis(100))? {
            continue;
        }
        let event = event::read()?;
        if let Event::Mouse(mouse) = &event {
            if !app.installing_mocha {
                let size = terminal.size()?;
                handle_mouse(mouse, app, size.width, size.height);
            }
            continue;
        }
        if let Event::Key(key) = event {
            if app.installing_mocha {
                continue;
            }
            if app.confirm_mocha_update {
                match key.code {
                    KeyCode::Char('y') => {
                        app.confirm_mocha_update = false;
                        app.start_mocha_update(app.latest_mocha.clone());
                    }
                    KeyCode::Esc | KeyCode::Char('n') => {
                        app.confirm_mocha_update = false;
                        app.status = "Mocha update canceled".into();
                    }
                    _ => {}
                }
                continue;
            }
            if app.confirm_mocha_revert {
                match key.code {
                    KeyCode::Char('y') => {
                        app.confirm_mocha_revert = false;
                        app.start_mocha_revert();
                    }
                    KeyCode::Esc | KeyCode::Char('n') => {
                        app.confirm_mocha_revert = false;
                        app.status = "Mocha revert canceled".into();
                    }
                    _ => {}
                }
                continue;
            }
            if app.display_preview.is_some() {
                match key.code {
                    KeyCode::Enter if key.kind == crossterm::event::KeyEventKind::Press => {
                        app.display_preview = None;
                        app.preview_imported_displays = false;
                        app.persist_monitor_profiles();
                        app.status =
                            "Display layout kept · Ctrl+S saves it for future logins".into();
                    }
                    KeyCode::Left | KeyCode::Char('h') => app.change_selected(-1),
                    KeyCode::Right | KeyCode::Char('l') => app.change_selected(1),
                    KeyCode::Esc => app.revert_display_preview("Display preview canceled"),
                    KeyCode::Char('q') => break,
                    _ => {}
                }
                continue;
            }
            if app.admin_change.is_some() {
                match key.code {
                    KeyCode::Enter if key.kind == crossterm::event::KeyEventKind::Press => {
                        if let Some(change) = app.admin_change.take() {
                            apply_admin_change(terminal, app, change)?;
                        }
                    }
                    KeyCode::Esc => {
                        app.admin_change = None;
                        app.status = "System change canceled".into();
                    }
                    _ => {}
                }
                continue;
            }
            if app.pairing.is_some() {
                app.handle_bluetooth_pairing_key(key);
                continue;
            }
            if app.in_picker {
                handle_picker(key, app);
                continue;
            }
            if app.editing.is_some() {
                handle_edit(key, app);
                continue;
            }
            if app.help {
                if key.code == KeyCode::Esc
                    || key.code == KeyCode::Char('?')
                    || key.code == KeyCode::Char('q')
                {
                    app.help = false;
                }
                continue;
            }
            match key {
                KeyEvent {
                    code: KeyCode::Char('q'),
                    ..
                }
                | KeyEvent {
                    code: KeyCode::Esc, ..
                } => break,
                KeyEvent {
                    code: KeyCode::Char('s'),
                    modifiers,
                    ..
                } if modifiers.contains(KeyModifiers::CONTROL) => app.save(),
                KeyEvent {
                    code: KeyCode::Char('?'),
                    ..
                } => app.help = true,
                KeyEvent {
                    code: KeyCode::Tab, ..
                } => {
                    app.category = (app.category + 1) % CATEGORIES.len();
                    app.selected = 0;
                    app.list_offset = 0;
                    if app.category == 10 {
                        app.network = read_network();
                    }
                    if app.category == 11 {
                        app.bluetooth = read_bluetooth();
                    }
                    app.refresh_section();
                }
                KeyEvent {
                    code: KeyCode::BackTab,
                    ..
                } => {
                    app.category = (app.category + CATEGORIES.len() - 1) % CATEGORIES.len();
                    app.selected = 0;
                    app.list_offset = 0;
                    if app.category == 10 {
                        app.network = read_network();
                    }
                    if app.category == 11 {
                        app.bluetooth = read_bluetooth();
                    }
                    app.refresh_section();
                }
                KeyEvent {
                    code: KeyCode::Up, ..
                }
                | KeyEvent {
                    code: KeyCode::Char('k'),
                    ..
                } => app.selected = app.selected.saturating_sub(1),
                KeyEvent {
                    code: KeyCode::Down,
                    ..
                }
                | KeyEvent {
                    code: KeyCode::Char('j'),
                    ..
                } => app.selected = (app.selected + 1).min(app.rows().len().saturating_sub(1)),
                KeyEvent {
                    code: KeyCode::Left,
                    ..
                }
                | KeyEvent {
                    code: KeyCode::Char('h'),
                    ..
                } => app.change_selected(-1),
                KeyEvent {
                    code: KeyCode::Right,
                    ..
                }
                | KeyEvent {
                    code: KeyCode::Char('l'),
                    ..
                } => app.change_selected(1),
                KeyEvent {
                    code: KeyCode::Char(key @ ('u' | 'd')),
                    ..
                } if app.category == 21 => {
                    if let Some(Row {
                        field: Field::PanelWidgetIn(panel, widget),
                        ..
                    }) = app.rows().get(app.selected)
                    {
                        app.move_panel_widget(*panel, widget, if key == 'u' { -1 } else { 1 }, false);
                    }
                }
                KeyEvent {
                    code: KeyCode::Char('w'),
                    ..
                } => app.open_picker(),
                KeyEvent {
                    code: KeyCode::Char('e'),
                    ..
                } => app.begin_text_edit(),
                KeyEvent {
                    code: KeyCode::Char('a'),
                    ..
                } => {
                    if let Some(Row {
                        field: Field::NetworkProfile(i),
                        ..
                    }) = app.rows().get(app.selected).cloned()
                    {
                        app.toggle_profile_autoconnect(i);
                    }
                }
                KeyEvent {
                    code: KeyCode::Char('t'),
                    ..
                } => {
                    if let Some(Row {
                        field: Field::BluetoothDevice(i),
                        ..
                    }) = app.rows().get(app.selected).cloned()
                    {
                        if let Some(device) = app.bluetooth.devices.get(i).cloned() {
                            app.bt_command(&["trust", &device.mac]);
                        }
                    }
                }
                KeyEvent {
                    code: KeyCode::Delete,
                    ..
                } => {
                    if let Some(Row {
                        field: Field::ShortcutEdit(index),
                        ..
                    }) = app.rows().get(app.selected)
                    {
                        if let Some(key) = app.settings.shortcuts.keys().nth(*index).cloned() {
                            app.settings.shortcuts.remove(&key);
                            app.selected = 0;
                            app.status = "Shortcut removed · Ctrl+S applies".into();
                        }
                    } else if let Some(Row {
                        field: Field::NetworkProfile(i),
                        ..
                    }) = app.rows().get(app.selected).cloned()
                    {
                        app.delete_profile(i);
                    } else if let Some(Row {
                        field: Field::BluetoothDevice(i),
                        ..
                    }) = app.rows().get(app.selected).cloned()
                    {
                        if let Some(device) = app.bluetooth.devices.get(i).cloned() {
                            app.bt_command(&["remove", &device.mac]);
                        }
                    }
                }
                KeyEvent {
                    code: KeyCode::Enter,
                    ..
                } => app.begin_edit(),
                _ => {}
            }
        }
    }
    Ok(())
}

fn handle_mouse(mouse: &MouseEvent, app: &mut App, width: u16, height: u16) {
    if mouse.kind != MouseEventKind::Down(MouseButton::Left)
        || app.confirm_mocha_update
        || app.confirm_mocha_revert
        || app.display_preview.is_some()
        || app.admin_change.is_some()
        || app.pairing.is_some()
        || app.in_picker
        || app.editing.is_some()
        || app.help
    {
        return;
    }

    let area = Rect::new(0, 0, width, height);
    let outer = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(0),
            Constraint::Length(2),
        ])
        .split(area);
    let body = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(25), Constraint::Min(0)])
        .split(outer[1]);

    let category_rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(0)])
        .split(body[0])[1];
    if mouse.column >= category_rows.x
        && mouse.column < category_rows.right()
        && mouse.row >= category_rows.y
        && mouse.row < category_rows.bottom()
    {
        let category = (mouse.row - category_rows.y) as usize;
        if category < CATEGORIES.len() {
            app.category = category;
            app.selected = 0;
            app.list_offset = 0;
            app.refresh_section();
        }
        return;
    }

    if mouse.column < body[1].x || mouse.row < body[1].y {
        return;
    }
    let content = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(4), Constraint::Min(0)])
        .split(body[1]);
    let list_area = content[1];
    if mouse.column >= list_area.x
        && mouse.column < list_area.right()
        && mouse.row >= list_area.y
        && mouse.row < list_area.bottom()
    {
        let row = app.list_offset + ((mouse.row - list_area.y) / 2) as usize;
        if row < app.rows().len() {
            app.selected = row;
            app.begin_edit();
        }
    }
}

fn draw(frame: &mut Frame, app: &mut App) {
    frame.render_widget(
        Block::default().style(Style::default().bg(MOCHA.base)),
        frame.area(),
    );
    let outer = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(0),
            Constraint::Length(2),
        ])
        .split(frame.area());
    let header = Paragraph::new(Line::from(vec![
        Span::styled(
            " ⚙  Hyprland Settings ",
            Style::default()
                .fg(MOCHA.mauve)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            "· system control center",
            Style::default().fg(MOCHA.subtext),
        ),
    ]))
    .block(
        Block::default()
            .borders(Borders::BOTTOM)
            .border_style(Style::default().fg(MOCHA.surface))
            .style(Style::default().bg(MOCHA.base)),
    )
    .alignment(Alignment::Left);
    frame.render_widget(header, outer[0]);

    let body = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(25), Constraint::Min(0)])
        .split(outer[1]);
    let items: Vec<ListItem> = CATEGORIES
        .iter()
        .enumerate()
        .map(|(i, (name, _))| {
            let mark = if i == app.category { "› " } else { "  " };
            ListItem::new(format!("{mark}{name}"))
        })
        .collect();
    let mut state = ListState::default();
    state.select(Some(app.category));
    let category_sidebar = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(0)])
        .split(body[0]);
    frame.render_widget(
        Block::default()
            .borders(Borders::RIGHT)
            .border_style(Style::default().fg(MOCHA.surface))
            .style(Style::default().bg(MOCHA.mantle)),
        body[0],
    );
    frame.render_widget(
        Paragraph::new("CATEGORIES").style(Style::default().fg(MOCHA.subtext)),
        category_sidebar[0],
    );
    frame.render_stateful_widget(
        List::new(items)
            .highlight_style(
                Style::default()
                    .fg(MOCHA.mauve)
                    .add_modifier(Modifier::BOLD),
            )
            .style(Style::default().fg(MOCHA.text).bg(MOCHA.mantle)),
        category_sidebar[1],
        &mut state,
    );

    draw_category(frame, body[1], app);
    let footer = Paragraph::new(Text::from(vec![
        Line::from(Span::styled(
            &app.status,
            Style::default().fg(MOCHA.subtext),
        )),
        Line::from(Span::styled(
            " mouse click select   ↑/↓ navigate   ←/→ adjust   Enter edit   Ctrl+S save/apply   ? help   q quit",
            Style::default().fg(MOCHA.mauve),
        )),
    ]))
    .style(Style::default().bg(MOCHA.base));
    frame.render_widget(footer, outer[2]);

    if app.help {
        draw_help(frame);
    }
    if app.in_picker {
        draw_picker(frame, app);
    }
    if app.editing.is_some() {
        draw_edit(frame, app);
    }
    if app.confirm_mocha_update {
        let area = centered(frame.area(), 69, 11);
        let revision = app
            .latest_mocha
            .as_deref()
            .map(mocha_updates::short_revision)
            .unwrap_or("");
        frame.render_widget(Clear, area);
        frame.render_widget(
            Paragraph::new(format!("Install Mocha {revision} from GitHub?\n\nCurrent managed files are saved to a timestamped tar.gz archive, then replaced with a clean copy. Local edits to those files are replaced but can be restored with Revert last Mocha update. Personal settings and wallpapers are kept.\n\nY installs · Esc cancels"))
                .wrap(Wrap { trim: true })
                .block(Block::default().title(" Mocha configuration update ").borders(Borders::ALL))
                .style(Style::default().bg(MOCHA.mantle).fg(MOCHA.text)),
            area,
        );
    }
    if app.confirm_mocha_revert {
        let area = centered(frame.area(), 66, 8);
        frame.render_widget(Clear, area);
        frame.render_widget(
            Paragraph::new("Restore the managed Hyprland and Quickshell files from the last update backup? This replaces the current managed files.\n\nY reverts · Esc cancels")
                .wrap(Wrap { trim: true })
                .block(Block::default().title(" Revert Mocha update ").borders(Borders::ALL))
                .style(Style::default().bg(MOCHA.mantle).fg(MOCHA.text)),
            area,
        );
    }
    if let Some(change) = &app.admin_change {
        let area = centered(frame.area(), 66, 7);
        frame.render_widget(Clear, area);
        frame.render_widget(
            Paragraph::new(format!(
                "{}\n\nEnter opens system authentication · Esc cancels",
                change.summary()
            ))
            .wrap(Wrap { trim: true })
            .block(
                Block::default()
                    .title(" Administrator authorization ")
                    .borders(Borders::ALL),
            )
            .style(Style::default().bg(MOCHA.mantle).fg(MOCHA.text)),
            area,
        );
    }
    if app.pairing.is_some() {
        draw_bluetooth_pairing(frame, app);
    }
}

fn draw_bluetooth_pairing(frame: &mut Frame, app: &App) {
    let area = centered(frame.area(), 82, 18);
    frame.render_widget(Clear, area);
    let Some(pairing) = app.pairing.as_ref() else {
        return;
    };
    let instructions = match pairing.prompt {
        PairingPrompt::Confirm => {
            "Confirm the code/device on both ends · y approve · n reject · Esc cancel"
        }
        PairingPrompt::Text => {
            "Enter the PIN or passkey requested by the device · Enter submit · Esc cancel"
        }
        PairingPrompt::None => "Waiting for the Bluetooth device · Esc cancel",
    };
    let content = format!(
        "{}\n\n{}\n\n{}▏",
        instructions,
        pairing
            .log
            .lines()
            .rev()
            .take(7)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join("\n"),
        pairing.input_text
    );
    frame.render_widget(
        Paragraph::new(content)
            .block(
                Block::default()
                    .title(" BLUETOOTH PAIRING ")
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(MOCHA.mauve))
                    .style(Style::default().bg(MOCHA.mantle)),
            )
            .style(Style::default().fg(MOCHA.text))
            .wrap(Wrap { trim: true }),
        area,
    );
}

fn draw_category(frame: &mut Frame, area: Rect, app: &mut App) {
    let (title, description) = CATEGORIES[app.category];
    let rows = app.rows();
    let layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(4), Constraint::Min(0)])
        .split(area);
    let heading = Paragraph::new(Text::from(vec![
        Line::from(Span::styled(
            title,
            Style::default().fg(MOCHA.text).add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(
            description,
            Style::default().fg(MOCHA.subtext),
        )),
    ]))
    .block(
        Block::default()
            .borders(Borders::BOTTOM)
            .border_style(Style::default().fg(MOCHA.surface))
            .style(Style::default().bg(MOCHA.base)),
    )
    .wrap(Wrap { trim: true });
    frame.render_widget(heading, layout[0]);

    let items = rows
        .iter()
        .map(|row| {
            ListItem::new(Text::from(vec![
                Line::from(vec![
                    Span::styled(
                        row.label.as_str(),
                        Style::default()
                            .fg(MOCHA.mauve)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::raw("    "),
                    Span::styled(row.value.clone(), Style::default().fg(MOCHA.green)),
                ]),
                Line::from(Span::styled(row.help, Style::default().fg(MOCHA.subtext))),
            ]))
        })
        .collect::<Vec<_>>();
    let mut state = ListState::default();
    if !rows.is_empty() {
        state.select(Some(app.selected.min(rows.len() - 1)));
    }
    let list = List::new(items)
        .block(Block::default().style(Style::default().bg(MOCHA.base)))
        .highlight_symbol("▌ ")
        .highlight_style(Style::default().bg(Color::Rgb(38, 38, 58)));
    frame.render_stateful_widget(list, layout[1], &mut state);
    app.list_offset = state.offset();
}

fn draw_help(frame: &mut Frame) {
    let area = centered(frame.area(), 72, 23);
    frame.render_widget(Clear, area);
    let text = [
        "Keyboard guide",
        "",
        "Mouse             Click a category to switch; click a setting to activate it",
        "↑ / ↓ or j / k   Move through categories and settings",
        "← / → or h / l   Change a value",
        "Enter             Edit, connect, pair, or activate the selected item",
        "w                 Choose a wallpaper",
        "e                 Edit text, rename a connection, or enter a VPN path",
        "a                 Toggle saved connection autoconnect",
        "t                 Trust selected Bluetooth device",
        "Delete            Remove saved connection or forget Bluetooth device",
        "Network/Bluetooth  Refresh row, Wi-Fi scan, and per-device/profile actions",
        "Ctrl+S            Save preferences and apply supported settings",
        "Tab / Shift+Tab   Change category",
        "? / Esc           Close this guide",
        "q / Esc           Quit",
        "",
        "Files written under ~/.config/hypr and ~/.config/hyprland-settings.",
        "Network and Bluetooth controls use NetworkManager and BlueZ through nmcli/bluetoothctl.",
        "",
        "Press ? or Esc to return.",
    ];
    let panel = Paragraph::new(text.join("\n"))
        .block(
            Block::default()
                .title(" HELP ")
                .borders(Borders::ALL)
                .border_style(Style::default().fg(MOCHA.mauve))
                .style(Style::default().bg(MOCHA.mantle)),
        )
        .style(Style::default().fg(MOCHA.text))
        .wrap(Wrap { trim: true });
    frame.render_widget(panel, area);
}

fn draw_picker(frame: &mut Frame, app: &App) {
    let area = centered(frame.area(), 92, 24);
    frame.render_widget(Clear, area);
    let files = app.picker.as_deref().unwrap_or_default();
    let items = files
        .iter()
        .map(|p| {
            ListItem::new(
                p.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
            )
        })
        .collect::<Vec<_>>();
    let mut state = ListState::default();
    if !files.is_empty() {
        state.select(Some(app.picker_index));
    }
    let list = List::new(items)
        .block(
            Block::default()
                .title(" WALLPAPER · Enter select · Esc cancel ")
                .borders(Borders::ALL)
                .border_style(Style::default().fg(MOCHA.mauve))
                .style(Style::default().bg(MOCHA.mantle)),
        )
        .highlight_style(Style::default().bg(MOCHA.surface).fg(MOCHA.green));
    frame.render_stateful_widget(list, area, &mut state);
}

fn draw_edit(frame: &mut Frame, app: &App) {
    let area = centered(frame.area(), 84, 7);
    frame.render_widget(Clear, area);
    let raw_prompt = app.editing.as_deref().unwrap_or_default();
    let masked;
    let prompt = if matches!(app.prompt_action, Some(PromptAction::WifiPassword(_))) {
        masked = "•".repeat(raw_prompt.chars().count());
        masked.as_str()
    } else {
        raw_prompt
    };
    let panel = Paragraph::new(format!(
        "{}\n\n{}▏",
        app.rows()
            .get(app.selected)
            .map(|r| r.help)
            .unwrap_or("Enter a value"),
        prompt
    ))
    .block(
        Block::default()
            .title(" EDIT · Enter save · Esc cancel ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(MOCHA.mauve))
            .style(Style::default().bg(MOCHA.mantle)),
    )
    .style(Style::default().fg(MOCHA.text))
    .wrap(Wrap { trim: true });
    frame.render_widget(panel, area);
}

fn handle_edit(key: KeyEvent, app: &mut App) {
    match key.code {
        KeyCode::Esc => {
            app.editing = None;
            app.prompt_action = None;
        }
        KeyCode::Enter => app.commit_edit(),
        KeyCode::Backspace => {
            if let Some(v) = app.editing.as_mut() {
                v.pop();
            }
        }
        KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
            if let Some(v) = app.editing.as_mut() {
                v.push(c);
            }
        }
        _ => {}
    }
}

fn handle_picker(key: KeyEvent, app: &mut App) {
    let len = app.picker.as_ref().map_or(0, Vec::len);
    match key.code {
        KeyCode::Esc => {
            app.in_picker = false;
            app.picker = None;
        }
        KeyCode::Up | KeyCode::Char('k') => app.picker_index = app.picker_index.saturating_sub(1),
        KeyCode::Down | KeyCode::Char('j') => {
            app.picker_index = (app.picker_index + 1).min(len.saturating_sub(1))
        }
        KeyCode::Enter if len > 0 => {
            if let Some(path) = app.picker.as_ref().and_then(|v| v.get(app.picker_index)) {
                app.settings.wallpaper = path.to_string_lossy().into_owned();
            }
            app.in_picker = false;
            app.picker = None;
            app.status = "Wallpaper selected; press Ctrl+S to save and apply".into();
        }
        _ => {}
    }
}

fn centered(area: Rect, width: u16, height: u16) -> Rect {
    let width = width.min(area.width.saturating_sub(2));
    let height = height.min(area.height.saturating_sub(2));
    Rect {
        x: area.x + (area.width.saturating_sub(width)) / 2,
        y: area.y + (area.height.saturating_sub(height)) / 2,
        width,
        height,
    }
}

fn load_monitor_profiles(settings: &mut Settings, monitors: &mut [MonitorInfo]) {
    for monitor in monitors {
        if let Some(saved) = settings
            .monitors
            .iter()
            .find(|profile| profile.name == monitor.profile.name)
        {
            monitor.profile = saved.clone();
        } else {
            settings.monitors.push(monitor.profile.clone());
        }
    }
}

const PROFILE_VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct SettingsProfile<T> {
    version: u32,
    settings: T,
}

fn export_profile(path: &Path, settings: &Settings) -> io::Result<()> {
    let mut json = serde_json::to_vec_pretty(&SettingsProfile {
        version: PROFILE_VERSION,
        settings,
    })
    .map_err(io::Error::other)?;
    json.push(b'\n');
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    if let Err(error) = file.write_all(&json).and_then(|()| file.sync_all()) {
        drop(file);
        let _ = fs::remove_file(path);
        return Err(error);
    }
    Ok(())
}

fn import_profile(path: &Path) -> io::Result<Settings> {
    let bytes = fs::read(path)?;
    let has_panel_profiles = serde_json::from_slice::<serde_json::Value>(&bytes)
        .ok()
        .and_then(|value| value.get("settings").and_then(|settings| settings.get("panels")).cloned())
        .is_some();
    let profile: SettingsProfile<Settings> = serde_json::from_slice(&bytes)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    if profile.version != PROFILE_VERSION {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Unsupported profile version {}", profile.version),
        ));
    }
    let mut settings = profile.settings;
    if !has_panel_profiles {
        settings.panels = migrate_legacy_panels(&settings);
    }
    normalize_panel(&mut settings);
    Ok(settings)
}

fn default_panel() -> [Vec<String>; 3] {
    [
        &["workspaces", "window"][..],
        &["clock"][..],
        &[
            "tv",
            "media",
            "tray",
            "network",
            "bluetooth",
            "status",
            "battery",
            "audio",
            "uptime",
            "disk",
            "brightness",
            "power_profile",
            "microphone",
            "vpn",
            "keyboard",
            "notifications",
            "idle_inhibitor",
            "system_updates",
            "tailscale",
            "app_menu",
            "clipboard",
            "weather",
        ][..],
    ]
    .map(|zone| zone.iter().map(|widget| (*widget).into()).collect())
}

fn normalize_panel(settings: &mut Settings) {
    let valid_widgets = WIDGET_OPTIONS.iter().map(|option| option.key).collect::<std::collections::BTreeSet<_>>();
    let mut ids = std::collections::BTreeSet::new();
    for (index, panel) in settings.panels.iter_mut().enumerate() {
        if panel.id.is_empty() || !ids.insert(panel.id.clone()) {
            panel.id = format!("panel-{index}-{}", SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos());
            ids.insert(panel.id.clone());
        }
        if panel.name.trim().is_empty() {
            panel.name = format!("Panel {}", index + 1);
        }
        panel.length = panel.length.clamp(20, 100);
        panel.thickness = panel.thickness.clamp(20, 100);
        if !["Top", "Bottom", "Left", "Right"].contains(&panel.position.as_str()) {
            panel.position = "Top".into();
        }
        if !["Always visible", "Auto-hide", "Intellihide"].contains(&panel.hide_behavior.as_str()) {
            panel.hide_behavior = "Always visible".into();
        }
        let mut seen = std::collections::BTreeSet::new();
        for zone in &mut panel.widgets {
            zone.retain(|key| valid_widgets.contains(key.as_str()) && seen.insert(key.clone()));
        }
    }
    settings.panel = settings
        .panels
        .first()
        .map(|panel| panel.widgets.clone())
        .unwrap_or_default();
}

fn migrate_legacy_panels(settings: &Settings) -> Vec<PanelConfig> {
    let targets = if settings.bars.is_empty() {
        vec![("*".to_string(), "Top".to_string())]
    } else {
        settings.bars.iter().map(|(output, position)| (output.clone(), position.clone())).collect()
    };
    targets.into_iter().enumerate().map(|(index, (output, position))| {
        let hidden = position == "Hidden";
        let thickness = if position == "Left" || position == "Right" { 88 } else { 38 };
        PanelConfig {
            id: format!("migrated-{index}"),
            name: if output == "*" { "Main panel".into() } else { format!("{} panel", output) },
            output,
            position: if hidden { "Top".into() } else { position },
            length: 100,
            thickness,
            hide_behavior: "Always visible".into(),
            enabled: !hidden,
            widgets: settings.panel.clone(),
        }
    }).collect()
}

fn load_settings() -> Settings {
    let path = settings_path();
    let mut settings = fs::read(path).ok().and_then(|data| {
        let has_panel_profiles = serde_json::from_slice::<serde_json::Value>(&data)
            .ok()
            .and_then(|value| value.get("panels").cloned())
            .is_some();
        let mut settings: Settings = serde_json::from_slice(&data).ok()?;
        if !has_panel_profiles {
            settings.panels = migrate_legacy_panels(&settings);
        }
        Some(settings)
    }).unwrap_or_default();
    normalize_panel(&mut settings);
    settings
}

fn save_settings(settings: &Settings) -> io::Result<PathBuf> {
    let path = settings_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_vec_pretty(settings).map_err(io::Error::other)?;
    atomic_write_with_backup(&path, &json)?;
    Ok(path)
}

fn settings_path() -> PathBuf {
    let base = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home_dir().join(".config"));
    base.join("hyprland-settings/settings.json")
}

fn hypr_dir() -> PathBuf {
    let base = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home_dir().join(".config"));
    base.join("hypr")
}

fn state_dir() -> PathBuf {
    env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home_dir().join(".local/state"))
        .join("hyprland-settings/backups")
}

fn home_dir() -> PathBuf {
    env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

fn apply_settings(s: &Settings) -> io::Result<String> {
    let config_dir = hypr_dir();
    fs::create_dir_all(&config_dir)?;
    let missing_binds = update_preferred_app_binds(&config_dir.join("soltros.lua"), s)?;
    let module = generate_lua(s, missing_binds);
    let module_path = config_dir.join("hyprland-settings.lua");
    atomic_write_with_backup(&module_path, module.as_bytes())?;

    let entry = config_dir.join("hyprland.lua");
    if entry.is_file() {
        let original = fs::read_to_string(&entry)?;
        if !original.contains("require(\"hyprland-settings\")")
            && !original.contains("require('hyprland-settings')")
        {
            backup_file(&entry)?;
            let mut updated = original;
            updated
                .push_str("\n-- Managed by hyprland-settings.\nrequire(\"hyprland-settings\")\n");
            atomic_write(&entry, updated.as_bytes())?;
        }
    } else {
        atomic_write(&entry, b"-- Hyprland Lua entrypoint managed by hyprland-settings.\nrequire(\"hyprland-settings\")\n")?;
    }

    let idle_path = config_dir.join("hypridle.conf");
    atomic_write_with_backup(&idle_path, generate_hypridle(s).as_bytes())?;
    let _ = Command::new("pkill")
        .args(["-x", "hypridle"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    if command_exists("hypridle") {
        let _ = Command::new("hypridle")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }

    let wallpaper = apply_wallpaper(s, &config_dir);
    apply_appearance(s)?;
    hyprctl_checked(&["reload"])?;
    let errors = hyprctl_checked(&["configerrors"])?;
    if !errors.is_empty() {
        return Err(io::Error::other(errors));
    }
    wallpaper.map(|status| format!("Hyprland reloaded · {status}"))
}

fn apply_wallpaper(s: &Settings, config_dir: &Path) -> io::Result<&'static str> {
    let paper_path = config_dir.join("hyprpaper.conf");
    let path = s.wallpaper.trim();
    if path.is_empty() {
        let original = match fs::read_to_string(&paper_path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
            Err(error) => return Err(error),
        };
        // Preserve existing wallpaper blocks and make the managed setting last.
        let mut paper = original
            .lines()
            .filter(|line| {
                !line
                    .split_once('=')
                    .is_some_and(|(key, _)| key.trim() == "splash")
            })
            .collect::<Vec<_>>()
            .join("\n");
        if !paper.is_empty() {
            paper.push('\n');
        }
        paper.push_str(&format!("splash = {}\n", s.splash_quotes));
        atomic_write_with_backup(&paper_path, paper.as_bytes())?;
        return Ok("Splash preference saved");
    }

    let paper = format!(
        "splash = {}\nwallpaper {{\n    monitor =\n    path = {}\n    fit_mode = cover\n}}\n",
        s.splash_quotes,
        escape_conf(path)
    );
    atomic_write_with_backup(&paper_path, paper.as_bytes())?;
    let target = format!(", {path}, cover");
    let result = hyprctl_checked(&["hyprpaper", "wallpaper", &target])?;
    if result.is_empty() || result == "ok" {
        Ok("Wallpaper sent to Hyprpaper")
    } else {
        Err(io::Error::other(result))
    }
}

fn generate_hypridle(s: &Settings) -> String {
    let mut config = String::from("general {\n    lock_cmd = pidof hyprlock || hyprlock\n    inhibit_sleep = 3\n    before_sleep_cmd = loginctl lock-session\n    after_sleep_cmd = hyprctl dispatch dpms on\n}\n\n");
    if s.lock_timeout > 0 {
        config.push_str(&format!(
            "listener {{\n    timeout = {}\n    on-timeout = loginctl lock-session\n}}\n\n",
            s.lock_timeout
        ));
        config.push_str(&format!("listener {{\n    timeout = {}\n    on-timeout = hyprctl dispatch dpms off\n    on-resume = hyprctl dispatch dpms on\n}}\n", s.lock_timeout.saturating_add(300)));
    }
    config
}

fn update_preferred_app_binds(path: &Path, s: &Settings) -> io::Result<[bool; 3]> {
    if !path.is_file() {
        return Ok([true; 3]);
    }
    let original = fs::read_to_string(path)?;
    let mut changed = false;
    let mut missing = [true; 3];
    let specs = [
        ("RETURN", s.terminal.as_str()),
        ("SPACE", s.launcher.as_str()),
        ("E", s.file_manager.as_str()),
    ];
    let mut lines = Vec::new();
    for line in original.lines() {
        let trimmed = line.trim_start();
        let mut updated = false;
        for (index, (key, command)) in specs.iter().enumerate() {
            let prefix = format!("hl.bind(mod .. \" + {key}\"");
            if trimmed.starts_with(&prefix) {
                let indent = &line[..line.len() - trimmed.len()];
                lines.push(format!(
                    "{indent}hl.bind(mod .. \" + {key}\", hl.dsp.exec_cmd(\"{}\"))",
                    lua_escape(command)
                ));
                missing[index] = false;
                updated = true;
                changed = true;
                break;
            }
        }
        if !updated {
            lines.push(line.to_string());
        }
    }
    if changed {
        backup_file(path)?;
        let mut content = lines.join("\n");
        if original.ends_with('\n') {
            content.push('\n');
        }
        atomic_write(path, content.as_bytes())?;
    }
    Ok(missing)
}

fn generate_lua(s: &Settings, missing_binds: [bool; 3]) -> String {
    let gtk_theme = s.gtk_theme.replace('\\', "\\\\").replace('"', "\\\"");
    let icon_theme = s.icon_theme.replace('\\', "\\\\").replace('"', "\\\"");
    let cursor = s.cursor_theme.replace('\\', "\\\\").replace('"', "\\\"");
    let layout = match s.layout.as_str() {
        "master" => "master",
        "scrolling" => "scrolling",
        "monocle" => "monocle",
        _ => "dwindle",
    };
    let mut lua = format!(
        r#"-- Generated by hyprland-settings. Changes will be replaced on save.
hl.config({{
  general = {{ gaps_in = {}, gaps_out = {}, border_size = {}, layout = "{}",
    col = {{ active_border = "rgba({}ee)", inactive_border = "rgba({}aa)" }} }},
  decoration = {{ rounding = {}, blur = {{ enabled = {} }} }},
  animations = {{ enabled = {} }},
  input = {{ kb_layout = "{}", sensitivity = {:.2}, touchpad = {{ natural_scroll = {} }} }},
  misc = {{ disable_hyprland_logo = true, disable_splash_rendering = {} }},
}})

hl.env("GTK_THEME", "{}")
hl.env("XCURSOR_THEME", "{}")

hl.on("hyprland.start", function()
  hl.exec_cmd("gsettings set org.gnome.desktop.interface gtk-theme '{}'")
  hl.exec_cmd("gsettings set org.gnome.desktop.interface icon-theme '{}'")
  hl.exec_cmd("gsettings set org.gnome.desktop.interface cursor-theme '{}'")
  hl.exec_cmd("gsettings set org.gnome.desktop.interface text-scaling-factor {:.2}")
  hl.exec_cmd("gsettings set org.gnome.desktop.interface high-contrast '{}'")
"#,
        s.inner_gaps,
        s.outer_gaps,
        s.border_size,
        layout,
        normalize_color(&s.active_border),
        normalize_color(&s.inactive_border),
        s.rounding,
        lua_bool(s.blur),
        lua_bool(s.animations),
        lua_escape(&s.keyboard_layout),
        s.mouse_sensitivity as f32 / 100.0,
        lua_bool(s.natural_scroll),
        lua_bool(!s.splash_quotes),
        gtk_theme,
        cursor,
        gtk_theme,
        icon_theme,
        cursor,
        s.text_scale as f32 / 100.0,
        lua_bool(s.high_contrast)
    );
    let mut monitor_rules = String::new();
    for option in TOUCHPAD_OPTIONS {
        if let Some(&value) = s.touchpad.get(option.key) {
            let value = if option.max == 1 {
                (value != 0).to_string()
            } else {
                (f64::from(value) / 100.0).to_string()
            };
            monitor_rules.push_str(&format!(
                "hl.config({{ [\"input.touchpad.{}\"] = {value} }})\n",
                option.key
            ));
        }
    }
    for monitor in &s.monitors {
        monitor_rules.push_str(&monitor_lua(monitor));
        monitor_rules.push('\n');
    }
    if let Some(start) = lua.find("hl.on(\"hyprland.start\"") {
        lua.insert_str(start, &monitor_rules);
    }
    for (needed, key, command) in [
        (missing_binds[0], "RETURN", s.terminal.as_str()),
        (missing_binds[1], "SPACE", s.launcher.as_str()),
        (missing_binds[2], "E", s.file_manager.as_str()),
    ] {
        if needed {
            lua.push_str(&format!(
                "hl.bind(\"SUPER + {key}\", hl.dsp.exec_cmd(\"{}\"))\n",
                lua_escape(command)
            ));
        }
    }
    for app in &s.startup_apps {
        if !app.trim().is_empty() && !app.chars().any(|c| matches!(c, '\n' | '\r')) {
            lua.push_str(&format!("  hl.exec_cmd(\"{}\")\n", lua_escape(app)));
        }
    }
    lua.push_str("end)\n");
    window_controls::append_lua(&mut lua, &s.shortcuts, &s.window_rules);
    lua
}

fn apply_appearance(s: &Settings) -> io::Result<()> {
    for version in ["gtk-3.0", "gtk-4.0"] {
        let path = env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home_dir().join(".config"))
            .join(version)
            .join("settings.ini");
        let mut text = fs::read_to_string(&path).unwrap_or_default();
        set_ini_key(&mut text, "Settings", "gtk-theme-name", &s.gtk_theme);
        set_ini_key(&mut text, "Settings", "gtk-icon-theme-name", &s.icon_theme);
        set_ini_key(&mut text, "Settings", "gtk-font-name", &s.font_name);
        set_ini_key(
            &mut text,
            "Settings",
            "gtk-cursor-theme-name",
            &s.cursor_theme,
        );
        set_ini_key(&mut text, "Settings", "gtk-cursor-theme-size", "24");
        set_ini_key(
            &mut text,
            "Settings",
            "gtk-application-prefer-dark-theme",
            "1",
        );
        atomic_write_with_backup(&path, text.as_bytes())?;
    }

    let config_home = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home_dir().join(".config"));
    for version in ["qt5ct", "qt6ct"] {
        let path = config_home.join(version).join(format!("{version}.conf"));
        let mut text = fs::read_to_string(&path).unwrap_or_default();
        set_ini_key(&mut text, "Appearance", "icon_theme", &s.icon_theme);
        set_ini_key(&mut text, "Appearance", "style", "kvantum");
        atomic_write_with_backup(&path, text.as_bytes())?;
    }

    let kvantum = config_home.join("Kvantum/kvantum.kvconfig");
    let mut kvantum_text = fs::read_to_string(&kvantum).unwrap_or_default();
    set_ini_key(
        &mut kvantum_text,
        "General",
        "theme",
        &format!("catppuccin-{}-blue", s.flavor.to_lowercase()),
    );
    atomic_write_with_backup(&kvantum, kvantum_text.as_bytes())?;

    let settings = [
        (
            "org.gnome.desktop.interface",
            "gtk-theme",
            s.gtk_theme.as_str(),
        ),
        (
            "org.gnome.desktop.interface",
            "icon-theme",
            s.icon_theme.as_str(),
        ),
        (
            "org.gnome.desktop.interface",
            "cursor-theme",
            s.cursor_theme.as_str(),
        ),
        (
            "org.gnome.desktop.interface",
            "font-name",
            s.font_name.as_str(),
        ),
    ];
    for (schema, key, value) in settings {
        let _ = Command::new("gsettings")
            .args(["set", schema, key, value])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    let _ = Command::new("gsettings")
        .args([
            "set",
            "org.gnome.desktop.interface",
            "text-scaling-factor",
            &format!("{:.2}", s.text_scale as f32 / 100.0),
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    let _ = Command::new("gsettings")
        .args([
            "set",
            "org.gnome.desktop.interface",
            "high-contrast",
            if s.high_contrast { "true" } else { "false" },
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    Ok(())
}

fn set_ini_key(text: &mut String, section: &str, key: &str, value: &str) {
    let header = format!("[{section}]");
    if let Some(start) = text.lines().position(|line| line.trim() == header) {
        let mut lines = text.lines().map(str::to_string).collect::<Vec<_>>();
        let end = lines[start + 1..]
            .iter()
            .position(|line| line.trim_start().starts_with('['))
            .map(|offset| start + 1 + offset)
            .unwrap_or(lines.len());
        if let Some(index) = (start + 1..end).find(|index| {
            lines[*index]
                .split_once('=')
                .is_some_and(|(name, _)| name.trim() == key)
        }) {
            lines[index] = format!("{key}={value}");
        } else {
            lines.insert(end, format!("{key}={value}"));
        }
        *text = lines.join("\n") + "\n";
    } else {
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&format!("\n{header}\n{key}={value}\n"));
    }
}

fn atomic_write(path: &Path, contents: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("hyprland-settings.tmp");
    fs::write(&tmp, contents)?;
    fs::rename(tmp, path)
}

fn atomic_write_with_backup(path: &Path, contents: &[u8]) -> io::Result<()> {
    if path.is_file() && fs::read(path)? != contents {
        backup_file(path)?;
    }
    atomic_write(path, contents)
}

fn backup_file(path: &Path) -> io::Result<()> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let dest = state_dir().join(format!(
        "{stamp}-{}",
        path.file_name().unwrap_or_default().to_string_lossy()
    ));
    fs::create_dir_all(dest.parent().unwrap())?;
    fs::copy(path, dest)?;
    Ok(())
}

fn wallpaper_files() -> Vec<PathBuf> {
    let mut roots = vec![
        home_dir().join("Pictures"),
        home_dir().join("Pictures/Wallpapers"),
        PathBuf::from("/usr/share/backgrounds"),
    ];
    roots.sort();
    roots.dedup();
    let mut out = Vec::new();
    for root in roots {
        collect_images(&root, 0, &mut out);
    }
    out.sort();
    out.dedup();
    out
}

fn collect_images(dir: &Path, depth: u8, out: &mut Vec<PathBuf>) {
    if depth > 3 || out.len() >= 1000 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_images(&path, depth + 1, out);
        } else if path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
            matches!(
                e.to_ascii_lowercase().as_str(),
                "png" | "jpg" | "jpeg" | "webp" | "avif" | "bmp"
            )
        }) {
            out.push(path);
        }
    }
}

fn monitor_summary(monitors: &[MonitorInfo]) -> String {
    if monitors.is_empty() {
        return "No connected outputs (run inside Hyprland)".into();
    }
    monitors
        .iter()
        .map(|m| {
            let (width, height) = mode_dimensions(&m.profile.mode);
            format!(
                "{} · {}×{} · {} · {}x{}",
                monitor_title(m),
                width,
                height,
                m.profile.mode,
                m.profile.x,
                m.profile.y
            )
        })
        .collect::<Vec<_>>()
        .join("  |  ")
}

fn read_monitors() -> Vec<MonitorInfo> {
    let Ok(output) = Command::new("hyprctl").args(["-j", "monitors"]).output() else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(&output.stdout) else {
        return Vec::new();
    };
    let Some(entries) = value.as_array() else {
        return Vec::new();
    };
    entries
        .iter()
        .filter_map(|entry| {
            let name = entry.get("name")?.as_str()?.to_string();
            let width = entry
                .get("width")
                .and_then(|v| v.as_u64())
                .unwrap_or_default() as u32;
            let height = entry
                .get("height")
                .and_then(|v| v.as_u64())
                .unwrap_or_default();
            let refresh = entry
                .get("refreshRate")
                .and_then(|v| v.as_f64())
                .unwrap_or_default();
            let refresh = format!("{refresh:.2}")
                .trim_end_matches('0')
                .trim_end_matches('.')
                .to_string();
            let current_mode = format!("{width}x{height}@{refresh}");
            let x = entry.get("x").and_then(|v| v.as_i64()).unwrap_or_default() as i32;
            let y = entry.get("y").and_then(|v| v.as_i64()).unwrap_or_default() as i32;
            let scale = entry.get("scale").and_then(|v| v.as_f64()).unwrap_or(1.0);
            let mut modes = entry
                .get("availableModes")
                .and_then(|v| v.as_array())
                .into_iter()
                .flatten()
                .filter_map(|v| v.as_str())
                .map(clean_mode)
                .filter(|v| !v.is_empty())
                .collect::<Vec<_>>();
            if !modes.contains(&current_mode) {
                modes.insert(0, current_mode.clone());
            }
            modes.dedup();
            Some(MonitorInfo {
                profile: MonitorProfile {
                    name,
                    mode: current_mode,
                    x,
                    y,
                    scale,
                },
                description: entry
                    .get("description")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string(),
                modes,
                pixel_width: width,
            })
        })
        .collect()
}

fn clean_mode(mode: &str) -> String {
    mode.trim()
        .strip_suffix("Hz")
        .unwrap_or(mode.trim())
        .to_string()
}

fn mode_dimensions(mode: &str) -> (u32, u32) {
    let resolution = mode.split('@').next().unwrap_or(mode);
    let Some((width, height)) = resolution.split_once('x') else {
        return (0, 0);
    };
    (
        width.parse().unwrap_or_default(),
        height.parse().unwrap_or_default(),
    )
}

fn supported_scales(width: u32, height: u32) -> Vec<f64> {
    let candidates = [0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0, 2.25, 2.5, 2.75, 3.0];
    if width == 0 || height == 0 {
        return candidates.to_vec();
    }
    let scales = candidates
        .into_iter()
        .filter(|scale| {
            let logical_width = width as f64 / scale;
            let logical_height = height as f64 / scale;
            (logical_width - logical_width.round()).abs() < 0.001
                && (logical_height - logical_height.round()).abs() < 0.001
        })
        .collect::<Vec<_>>();
    if scales.is_empty() {
        vec![1.0]
    } else {
        scales
    }
}

fn monitor_title(monitor: &MonitorInfo) -> String {
    if monitor.description.is_empty() {
        monitor.profile.name.clone()
    } else {
        let description = monitor
            .description
            .split(" (")
            .next()
            .unwrap_or(&monitor.description);
        format!("{description} ({})", monitor.profile.name)
    }
}

fn monitor_placement(index: usize, monitors: &[MonitorInfo]) -> String {
    let Some(monitor) = monitors.get(index) else {
        return "Unavailable".into();
    };
    let mut order = (0..monitors.len()).collect::<Vec<_>>();
    order.sort_by_key(|i| monitors[*i].profile.x);
    let rank = order.iter().position(|i| *i == index).unwrap_or(0);
    if rank == 0 {
        format!("Leftmost · {}x{}", monitor.profile.x, monitor.profile.y)
    } else {
        format!(
            "Right of {} · {}x{}",
            monitors[order[rank - 1]].profile.name,
            monitor.profile.x,
            monitor.profile.y
        )
    }
}

fn monitor_lua(profile: &MonitorProfile) -> String {
    format!(
        "hl.monitor({{ output = \"{}\", mode = \"{}\", position = \"{}x{}\", scale = {:.2} }})",
        lua_escape(&profile.name),
        lua_escape(&profile.mode),
        profile.x,
        profile.y,
        profile.scale
    )
}

fn hyprctl_checked(args: &[&str]) -> io::Result<String> {
    let output = Command::new("hyprctl").args(args).output()?;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    let stderr = String::from_utf8_lossy(&output.stderr);
    if !output.status.success()
        || !stderr.trim().is_empty()
        || stdout
            .lines()
            .any(|line| line.to_ascii_lowercase().starts_with("error"))
    {
        let details = if stderr.trim().is_empty() {
            stdout.as_str()
        } else {
            stderr.trim()
        };
        Err(io::Error::other(
            if details.is_empty() {
                "Hyprland command failed"
            } else {
                details
            }
            .to_owned(),
        ))
    } else {
        Ok(stdout)
    }
}

fn apply_monitor(profile: &MonitorProfile) -> io::Result<()> {
    let result = hyprctl_checked(&["eval", &monitor_lua(profile)])?;
    if result == "ok" {
        Ok(())
    } else {
        Err(io::Error::other(result))
    }
}

fn brightness_summary() -> String {
    let current = read_command("brightnessctl", &["g"], "brightnessctl unavailable");
    let max = read_command("brightnessctl", &["m"], "");
    if let (Ok(current), Ok(max)) = (current.parse::<u64>(), max.parse::<u64>()) {
        if max > 0 {
            return format!("{}%", current.saturating_mul(100) / max);
        }
    }
    current
}

fn read_network() -> NetworkSnapshot {
    let mut snap = NetworkSnapshot::default();
    snap.wifi_on = read_command("nmcli", &["radio", "wifi"], "disabled").trim() == "enabled";
    snap.networking_on = read_command("nmcli", &["networking"], "disabled").trim() == "enabled";
    let devices = command_lines(
        "nmcli",
        &[
            "-t",
            "--escape",
            "no",
            "-f",
            "DEVICE,TYPE,STATE,CONNECTION",
            "device",
        ],
    );
    for line in devices {
        let f = line.splitn(4, ':').collect::<Vec<_>>();
        if f.len() == 4 {
            snap.devices.push(NetworkDeviceInfo {
                name: f[0].into(),
                kind: f[1].into(),
                state: f[2].into(),
                connection: f[3].into(),
            });
        }
    }
    let wifi = command_lines(
        "nmcli",
        &[
            "-t",
            "--escape",
            "no",
            "-f",
            "IN-USE,SSID,SECURITY,SIGNAL",
            "device",
            "wifi",
            "list",
        ],
    );
    let mut seen = std::collections::HashSet::new();
    for line in wifi {
        let f = line.splitn(4, ':').collect::<Vec<_>>();
        if f.len() == 4 && !f[1].is_empty() && seen.insert(f[1].to_string()) {
            snap.wifi.push(WifiEntry {
                active: f[0] == "*",
                ssid: f[1].into(),
                security: f[2].into(),
                signal: f[3].into(),
            });
        }
    }
    let profiles = command_lines(
        "nmcli",
        &[
            "-t",
            "--escape",
            "no",
            "-f",
            "NAME,TYPE,DEVICE,AUTOCONNECT",
            "connection",
            "show",
        ],
    );
    for line in profiles {
        let f = line.splitn(4, ':').collect::<Vec<_>>();
        if f.len() == 4 {
            snap.profiles.push(NetworkProfileInfo {
                name: f[0].into(),
                kind: f[1].into(),
                device: f[2].into(),
                autoconnect: f[3] == "yes",
            });
        }
    }
    snap
}

fn read_bluetooth() -> BluetoothSnapshot {
    let mut snap = BluetoothSnapshot::default();
    let controller = Command::new("bluetoothctl").arg("show").output();
    let info = match controller {
        Ok(out) => {
            let lines = String::from_utf8_lossy(&out.stdout)
                .lines()
                .map(str::to_string)
                .collect::<Vec<_>>();
            snap.available = out.status.success()
                && lines
                    .iter()
                    .any(|line| line.trim_start().starts_with("Controller "));
            if !snap.available {
                snap.error = command_message(&out.stdout, &out.stderr, out.status.code());
                if snap.error.is_empty() {
                    snap.error = "no controller".into();
                }
            }
            lines
        }
        Err(error) => {
            snap.error = format!("bluetoothctl unavailable: {error}");
            Vec::new()
        }
    };
    snap.powered = snap.available && info.iter().any(|line| line.trim() == "Powered: yes");
    let paired = command_lines("bluetoothctl", &["paired-devices"]);
    let connected = command_lines("bluetoothctl", &["devices", "Connected"]);
    let listed = command_lines("bluetoothctl", &["devices"]);
    let mut seen = std::collections::HashSet::new();
    for line in listed {
        let mut parts = line.splitn(3, ' ');
        if parts.next() != Some("Device") {
            continue;
        }
        let Some(mac) = parts.next() else {
            continue;
        };
        let name = parts.next().unwrap_or("Unknown device").to_string();
        if !seen.insert(mac.to_string()) {
            continue;
        }
        let device_info = command_lines("bluetoothctl", &["info", mac]);
        snap.devices.push(BluetoothDeviceInfo {
            mac: mac.into(),
            name,
            paired: paired.iter().any(|s| s.contains(mac)),
            connected: connected.iter().any(|s| s.contains(mac)),
            trusted: device_info.iter().any(|line| line.trim() == "Trusted: yes"),
        });
    }
    snap
}

fn forward_output<R: Read + Send + 'static>(mut stream: R, sender: mpsc::Sender<String>) {
    let mut buffer = [0_u8; 512];
    loop {
        match stream.read(&mut buffer) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                if sender
                    .send(String::from_utf8_lossy(&buffer[..n]).into_owned())
                    .is_err()
                {
                    break;
                }
            }
        }
    }
}

fn command_lines(command: &str, args: &[&str]) -> Vec<String> {
    let Ok(out) = Command::new(command).args(args).output() else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::to_string)
        .collect()
}

fn command_message(stdout: &[u8], stderr: &[u8], code: Option<i32>) -> String {
    let message = if !stderr.is_empty() {
        String::from_utf8_lossy(stderr)
    } else {
        String::from_utf8_lossy(stdout)
    };
    let message = message.trim().replace('\n', " · ");
    if message.is_empty() {
        format!(
            "no response (exit status {})",
            code.map_or("unknown".into(), |n| n.to_string())
        )
    } else {
        message
    }
}

fn read_command(command: &str, args: &[&str], fallback: &str) -> String {
    let Ok(out) = Command::new(command).args(args).output() else {
        return fallback.into();
    };
    if !out.status.success() {
        return fallback.into();
    }
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .replace('\n', " · ")
}

fn command_exists(name: &str) -> bool {
    env::var_os("PATH")
        .unwrap_or_default()
        .to_string_lossy()
        .split(':')
        .any(|p| Path::new(p).join(name).is_file())
}

fn adjust_volume(delta: i8) {
    let arg = if delta > 0 { "5%+" } else { "5%-" };
    let _ = Command::new("wpctl")
        .args(["set-volume", "-l", "1", "@DEFAULT_AUDIO_SINK@", arg])
        .status();
}

fn toggle_mute() {
    let _ = Command::new("wpctl")
        .args(["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"])
        .status();
}

fn adjust_brightness(delta: i8) {
    let arg = if delta > 0 { "5%+" } else { "5%-" };
    let _ = Command::new("brightnessctl")
        .args(["-e4", "-n2", "set", arg])
        .status();
}

fn suspend_tui_run(command: &str) -> io::Result<()> {
    disable_raw_mode()?;
    execute!(io::stdout(), LeaveAlternateScreen)?;
    let status = Command::new(command)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status();
    enable_raw_mode()?;
    execute!(io::stdout(), EnterAlternateScreen)?;
    status.map(|_| ())
}

fn on_off(value: bool) -> String {
    if value {
        "On".into()
    } else {
        "Off".into()
    }
}

fn cycle(value: &mut String, options: &[&str], delta: i8) {
    let current = options.iter().position(|v| *v == value).unwrap_or(0) as i32;
    let len = options.len() as i32;
    *value = options[(current + delta as i32).rem_euclid(len) as usize].to_string();
}

fn cycle_color(value: &mut String, delta: i8) {
    let palette = ["cba6f7", "89b4fa", "f38ba8", "a6e3a1", "f9e2af", "94e2d5"];
    cycle(value, &palette, delta);
}

fn normalize_color(value: &str) -> String {
    let clean = value.trim().trim_start_matches('#');
    if clean.len() == 6 && clean.chars().all(|c| c.is_ascii_hexdigit()) {
        clean.to_ascii_lowercase()
    } else {
        "cba6f7".into()
    }
}

fn lua_bool(value: bool) -> &'static str {
    if value {
        "true"
    } else {
        "false"
    }
}

fn lua_escape(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "")
        .replace('\r', "")
}

fn escape_conf(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('\n', "")
        .replace('\r', "")
}
