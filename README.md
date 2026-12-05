# Hyprland Settings

Hyprland Settings is a keyboard-driven system settings center built with Ratatui. It takes inspiration from the breadth and organization of Cinnamon Settings while using Hyprland Lua, XDG settings, and Linux service tools as its backends.

The app includes controls for Dwindle, Master, Scrolling, and Monocle window layouts and decoration, Catppuccin flavors, GTK themes, fonts and icons, wallpaper selection, keyboard and touchpad preferences, PipeWire volume, brightness, preferred applications, startup commands, text scaling, high contrast, idle lock time, and the Quickshell TV mode toggle. Monocle fills the unreserved workspace with tiled windows stacked as a deck; use Hyprland's `layoutmsg cyclenext` and `layoutmsg cycleprev` dispatchers to change the visible window. Displays provides live output placement, supported resolution/refresh modes, and scale controls. Network provides Wi-Fi scanning and connection, networking and radio toggles, wired interface connection, saved profile activation/rename/autoconnect/removal, and OpenVPN or WireGuard profile import. Bluetooth provides adapter power, scanning, pairing, connecting, disconnecting, trusting, and forgetting devices. Both sections operate through NetworkManager and BlueZ commands inside the Settings TUI; they do not launch `nmtui` or `bluetoothctl` interactive interfaces.

## Run

```sh
hyprland-settings
```

To start directly in a section, use `hyprland-settings --section network` or `hyprland-settings --section bluetooth`. The Quickshell bar uses these options for its network and Bluetooth indicators.

Use arrow keys to navigate. Left and right change values; Enter edits text or performs the selected network/device action; `w` opens the wallpaper picker; `Ctrl+S` writes preferences and applies supported changes; `?` opens help. In Network, select **Refresh network list** to rescan and refresh state. Press `e` on a saved profile to rename it, `a` to toggle autoconnect, and Delete to remove it. Enter on **Import VPN profile** prompts for an OpenVPN `.ovpn` or WireGuard `wg-quick` `.conf` path; the app detects the format and imports it into NetworkManager. In Bluetooth, select **Scan for devices**, then Enter to pair or connect, `t` to trust, and Delete to forget a device. Pairing opens an in-app prompt where you can approve/reject confirmation codes or enter a PIN; Esc cancels pairing.

In **Displays**, left and right preview output placement, resolution, refresh rate, or scale for 15 seconds. Press Enter to keep the preview or Esc to restore the previous layout. Ctrl+S saves the accepted layout for future logins.

In **Shortcuts**, press Enter on **Search shortcuts** to filter the live bindings by key, description, or action. Enter on **Add shortcut** accepts a chord and action such as `Super + F8 = exec kitty`. Also available are `workspace N`, `move N`, `fullscreen`, `float`, and `close`. You can edit or delete shortcuts created in the app. Existing Hyprland bindings are listed for reference.

In **Window Rules**, select a running app and enter `float`, `fullscreen`, or `workspace N`. You can combine a mode and a workspace with a comma. Clear the field to remove the rule. Rules apply when the app opens a new window.

In **Quickshell**, change clock format, notification preferences, or TV mode. **Quickshell Widgets** shows or hides individual widgets, including optional uptime, root disk usage, and brightness. In **Panel**, use left/right to move a widget between the left, center, and right zones and `u`/`d` to reorder it within a zone. Panel also controls per-monitor position and scale, bar styling, and spacing. Ctrl+S applies your changes.

In **Appearance**, **Wallpaper status** reports the active wallpaper per output. **Show splash quotes** configures both Hyprland and Hyprpaper for the next session.

Wallpaper images are discovered in `~/Pictures`, `~/Pictures/Wallpapers`, and `/usr/share/backgrounds`. Saving writes the wallpaper to `~/.config/hypr/hyprpaper.conf` and attempts to update the running Hyprpaper instance.

Preferences live in `~/.config/hyprland-settings/settings.json`. Generated Hyprland Lua is kept in `~/.config/hypr/hyprland-settings.lua`. The application adds a `require("hyprland-settings")` line to `~/.config/hypr/hyprland.lua` when that entrypoint exists. Existing files are backed up under `~/.local/state/hyprland-settings/backups` before the application changes them.

Some settings require their usual system tools. The TUI reports when one is not installed. Network actions require NetworkManager (`nmcli`). OpenVPN import requires the NetworkManager OpenVPN plugin; WireGuard import uses NetworkManager's native WireGuard support. Bluetooth actions require BlueZ (`bluetoothctl`) and a running Bluetooth service. CUPS, PipeWire, and brightnessctl remain system services and packages; the application does not replace or reconfigure them wholesale.

In **Profiles**, export the current app preferences to a new JSON file or import a profile from a trusted source. An export includes pending edits, shortcuts, startup commands, monitor preferences, and Quickshell preferences. An import loads preferences into the app for review. Press Ctrl+S to apply them. If connected display settings differ, the app previews the imported layout before saving. Desktop images, system settings, and credentials are managed separately.

In **Panel**, **Top corner radius** and **Bottom corner radius** round the two edges independently. Set either to 0 for square corners on that edge.

In **Power**, pick a profile reported by Power Profiles Daemon (install `power-profiles-daemon` if the backend is missing). The battery-aware toggle is available when supported by the daemon. In **System**, edit the hostname, time zone, or automatic time synchronization with systemd. These controls apply after you confirm the individual action and authorize it with Polkit. The app uses the desktop authentication agent when available, with pkexec's terminal prompt as a fallback.

In **Updates**, check Mocha's GitHub main branch, select **Install Mocha configuration**, and confirm with `y`. The first update backs up and replaces the managed Hyprland module and Quickshell components. Later updates merge nonconflicting edits and stop on conflicts. The app checks the selected commit and validates the Hyprland config before installing. Preferences, wallpapers, and system packages stay in place. Backups are under `$XDG_STATE_HOME/hyprland-settings/mocha-updates/backups` (normally `~/.local/state/hyprland-settings/mocha-updates/backups`).

## Build

```sh
cargo build --release
```

## License

GPL-3.0-only. See [LICENSE](LICENSE).
