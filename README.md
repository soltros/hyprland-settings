# Hyprland Settings

Hyprland Settings is a keyboard- and mouse-driven settings center for Hyprland, built with [Ratatui](https://ratatui.rs/) and inspired by Cinnamon Settings. It is designed to work with your own Hyprland Lua configuration, whichever theme or bar you use. It writes the settings it manages to a separate Lua module that your Hyprland config loads.

The app is especially designed for [Mocha Hyperland](https://github.com/soltros/mocha_hyperland). Mocha adds a Quickshell panel that reads the app's preferences live, and the **Updates** section makes it easy to pull current Mocha desktop configs from GitHub. The panel, widgets, TV mode, and Mocha updater require the matching Mocha configuration. General Hyprland and system controls are available independently of that integration.

## Run

```sh
hyprland-settings
hyprland-settings --section panel
```

Click a category to switch sections and click a setting to activate it. You can also use **Tab** and **Shift+Tab** to switch sections, **↑ / ↓** to select a setting, **← / →** to change values, and **Enter** to edit a field or run its action. Press **Ctrl+S** to save and apply desktop preferences, **?** for help, and **q** to quit. Actions such as connecting to Wi-Fi, adjusting volume, or confirming an administrator change take effect when you run them.

## Desktop and input

| Section | Features |
| --- | --- |
| Appearance | Browse for a wallpaper or enter a path, check which wallpaper Hyprpaper is drawing on each output, and set splash quotes for Hyprland and Hyprpaper. Choose a Catppuccin flavor, GTK theme, icon theme, cursor theme, and interface font. Splash changes take effect by the next login. |
| Windows | Choose Dwindle, Master, Scrolling, or Monocle. Set inner and outer gaps, border width and colors, window corner radius, animations, and blur. In Monocle, use Hyprland's cycle actions to switch between stacked windows. |
| Workspaces | See how Hyprland's dynamic workspaces are organized and adjust the gaps shared with Windows. |
| Displays | See connected monitors and preview placement, resolution, refresh rate, and fractional scale. Press **Enter** to keep a preview, **Esc** to revert, or wait 15 seconds for automatic rollback. **Ctrl+S** saves the accepted layout. With Mocha, this section also exposes per-monitor bar scale and the TV gaming mode action. |
| Keyboard | Set the XKB layout, including a comma-separated list of layouts. |
| Mouse & Touchpad | Set pointer sensitivity, natural scrolling, tap-to-click, tap-and-drag, disable-while-typing, and touchpad scroll speed. |
| Shortcuts | Search active bindings by key, description, or action. Create, edit, or delete app-managed shortcuts and check for conflicts with active Hyprland bindings. Actions include launching a command, switching workspaces, moving a window to a workspace, toggling fullscreen or floating, and closing a window. |
| Window Rules | Pick a running app and give new windows a floating or fullscreen rule, a target workspace, or a combination. |
| Preferred Apps | Set commands for the terminal, file manager, and application launcher shortcuts. |
| Startup Apps | Edit the commands Hyprland runs at session startup. |
| Accessibility | Adjust GTK text scaling and high contrast. |
| Privacy | Set the Hypridle lock timeout. Use zero to disable automatic locking. |

## System and connectivity

| Section | Features |
| --- | --- |
| Sound | Adjust or mute the default PipeWire output. |
| Power | Adjust screen brightness, select a power profile such as Balanced or Power Saver, toggle battery-aware profile behavior when supported, and set the idle lock timeout. |
| Network | Scan for and connect to Wi-Fi, toggle networking or the Wi-Fi radio, connect wired devices, and manage saved profiles. Activate, rename, delete, or toggle autoconnect on a saved profile. Import OpenVPN or WireGuard profiles. |
| Bluetooth | Scan for devices, toggle adapter power, pair with PIN or confirmation prompts, connect or disconnect, trust, and forget devices. |
| Printers | View printer status reported by CUPS. |
| System | Edit the hostname, time zone, and automatic time synchronization through systemd. Administrative actions show a confirmation and then use the system's Polkit authentication prompt. |

Each section uses its installed backend. Network needs NetworkManager and OpenVPN import also needs its OpenVPN plugin. Bluetooth uses BlueZ, Sound uses PipeWire's `wpctl`, Power uses `brightnessctl` and Power Profiles Daemon, and printer status uses CUPS. Hyprpaper and Hypridle back the wallpaper and lock controls.

## Mocha Hyperland integration

- **Quickshell** controls 12- or 24-hour time, date and seconds visibility, Do Not Disturb, notification duration and target display, and TV mode. TV mode can switch the display setup and launch Steam Big Picture. It can also be disabled independently of its bar button.
- **Quickshell Widgets** enables or disables workspaces, active window title, clock, TV mode, media, tray, network, Bluetooth, CPU and memory, battery, volume, and optional app menu/session, clipboard/QR, weather, VPN, Tailscale, and more. Set the weather city in **Quickshell → Weather location**.
- The system tray can show icons inline, group them into a click-to-open drawer, or be hidden. The existing **System tray** widget toggle can also disable it completely.
- **Panels** supports multiple independent panels. Create empty panels, clone an existing layout, enable or disable each panel, choose its display and edge, set length and thickness, and select always visible, auto-hide, or intellihide behavior. Add and remove widgets per panel, arrange them across left, center, and right zones with **← / →**, and reorder across zone boundaries with **u / d**. Put Workspaces in the center zone to keep the dynamically sized workspace dots centered on the bar. **Ctrl+S** saves panel profiles and applies them to the running Mocha bar.
- **Global workspace and title scope** lets a single enabled panel show workspaces from every output and the globally focused window title, even while focus is on another monitor. These options can be switched back to output-local behavior.

### Optional Quickshell widgets

Enable a widget under **Quickshell Widgets**, add it to one or more panels under **Panels**, and press **Ctrl+S** to apply. Uptime, root disk usage, and screen brightness are also available.

| Widget | What it does |
| --- | --- |
| Power profile | Shows the current Power Profiles Daemon mode. Click to open Power settings. |
| Microphone | Shows the default PipeWire source and its mute state. Click to toggle mute. |
| VPN | Lists imported NetworkManager VPN and WireGuard profiles and connects or disconnects them from the popup. |
| Keyboard layout | Shows the active layout on Hyprland's main keyboard. Click to cycle when multiple layouts are configured. |
| Notification history | Shows an unread count and opens up to 50 recent notifications from the current Quickshell session, including those received during Do Not Disturb. Open the popup to mark them as read or choose **Clear** to empty the list. |
| Idle inhibitor | Keeps the Wayland session awake for 15, 30, 60, or 120 minutes. The bar shows time remaining, and you can turn it off early. |
| System updates | Opens your configured terminal to update Arch packages with Pacman and then update installed Flatpaks. Shows a pending Arch package count when `checkupdates` from pacman-contrib is available. |
| Tailscale | Shows the connection state. Left-click opens `tailscale status \| grep -v offline` and right-click opens `tailscale status` in your configured terminal. |
| Applications and session menu | Searches installed desktop applications independently of fuzzel and provides lock, suspend, logout, and confirmed shutdown actions. Open it from the bar or with `Ctrl+Super+Space` in Mocha. |
| Clipboard and QR tools | Records text clipboard history with cliphist, copies selected entries, and can display QR codes for entries. |
| Weather | Shows a compact Open-Meteo forecast card with current conditions and a two-day glimpse. Configure its city in **Quickshell → Weather location**. |

The VPN widget lists saved NetworkManager VPN and WireGuard profiles and connects or disconnects them directly. The Tailscale widget adds file send and receive actions while keeping its status clicks. System updates runs Pacman first and then updates installed Flatpaks. Clipboard tools use cliphist, wl-clipboard, and qrencode; the installer includes these packages.

### Keep Mocha current

Open **Updates**, choose **Check for Mocha updates**, then select **Install Mocha configuration** and confirm with **y**. The updater fetches the checked commit from Mocha's GitHub `main` branch and validates the Hyprland Lua before installing. It requires an existing Mocha installation and a published commit containing the update assets.

Each update writes the current managed Hyprland module and Quickshell components to a timestamped `.tar.gz`, then cleanly installs the checked repository versions. Local edits to managed files are replaced; personal settings, wallpaper, and system packages stay in place. The updater reapplies your saved terminal, launcher, and file manager preferences to the `Super+Enter`, `Super+Space`, and `Super+E` bindings after installing the upstream Hyprland config. Use **Revert last Mocha update** to restore the archive if there is an issue. A failed Hyprland reload automatically restores the prior files. Archives are stored under `$XDG_STATE_HOME/hyprland-settings/mocha-updates/backups`, normally `~/.local/state/hyprland-settings/mocha-updates/backups`.

## Profiles and configuration files

Use **Profiles** to export preferences to a new JSON file or import one for review. Exports include desktop and panel preferences, monitor settings, shortcuts, window rules, and startup commands. Wallpaper files, network credentials, and system-level settings are managed separately. Import profiles from trusted sources, then press **Ctrl+S** to apply. If the connected display layout differs, the imported layout goes through the display preview before saving.

The paths below use the default XDG locations.

| Path | Purpose |
| --- | --- |
| `~/.config/hyprland-settings/settings.json` | App preferences, including layout and widget choices read by the Mocha bar. |
| `~/.config/hypr/hyprland-settings.lua` | Generated compositor settings. The app adds `require("hyprland-settings")` to the standard `hyprland.lua` entrypoint. |
| `~/.config/hypr/hyprpaper.conf` | The selected wallpaper and Hyprpaper splash preference. |
| `~/.config/hypr/hypridle.conf` | Generated idle and lock settings. |
| `~/.local/state/hyprland-settings/backups` | Backups of settings and configuration files the app edits. |

Run the compositor controls from a Hyprland session with Lua configuration support. If you launch Hyprland with a custom entrypoint, load the generated module from that configuration. The wallpaper picker searches `~/Pictures`, `~/Pictures/Wallpapers`, and `/usr/share/backgrounds`.

## Build from source

```sh
cargo build --release --locked
./target/release/hyprland-settings
```

## License

GPL-3.0-only. See [LICENSE](LICENSE).
