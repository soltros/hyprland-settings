# Hyprland Settings

Hyprland Settings is a keyboard-driven system settings center built with Ratatui. It takes inspiration from the breadth and organization of Cinnamon Settings while using Hyprland Lua, XDG settings, and Linux service tools as its backends.

The app includes controls for Dwindle, Master, Scrolling, and Monocle window layouts and decoration, Catppuccin flavors, GTK themes, fonts and icons, wallpaper selection, keyboard and touchpad preferences, PipeWire volume, brightness, preferred applications, startup commands, text scaling, high contrast, idle lock time, and the Quickshell TV mode toggle. Monocle fills the unreserved workspace with tiled windows stacked as a deck; use Hyprland's `layoutmsg cyclenext` and `layoutmsg cycleprev` dispatchers to change the visible window. Displays provides live output placement, supported resolution/refresh modes, and scale controls. Network provides Wi-Fi scanning and connection, networking and radio toggles, wired interface connection, saved profile activation/rename/autoconnect/removal, and OpenVPN or WireGuard profile import. Bluetooth provides adapter power, scanning, pairing, connecting, disconnecting, trusting, and forgetting devices. Both sections operate through NetworkManager and BlueZ commands inside the Settings TUI; they do not launch `nmtui` or `bluetoothctl` interactive interfaces.

## Run

```sh
hyprland-settings
```

To start directly in a section, use `hyprland-settings --section network` or `hyprland-settings --section bluetooth`. The Quickshell bar uses these options for its network and Bluetooth indicators.

Use arrow keys to navigate. Left and right change values; Enter edits text or performs the selected network/device action; `w` opens the wallpaper picker; `Ctrl+S` writes preferences and applies supported changes; `?` opens help. In Network, select **Refresh network list** to rescan and refresh state. Press `e` on a saved profile to rename it, `a` to toggle autoconnect, and Delete to remove it. Enter on **Import VPN profile** prompts for an OpenVPN `.ovpn` or WireGuard `wg-quick` `.conf` path; the app detects the format and imports it into NetworkManager. In Bluetooth, select **Scan for devices**, then Enter to pair or connect, `t` to trust, and Delete to forget a device. Pairing opens an in-app prompt where you can approve/reject confirmation codes or enter a PIN; Esc cancels pairing.

In **Displays**, left and right immediately move an output in the desktop arrangement, cycle its supported resolution/refresh modes, or adjust its scale. `Ctrl+S` saves monitor profiles and writes persistent `hl.monitor(...)` rules for future logins.

Wallpaper images are discovered in `~/Pictures`, `~/Pictures/Wallpapers`, and `/usr/share/backgrounds`. Saving writes the wallpaper to `~/.config/hypr/hyprpaper.conf` and attempts to update the running Hyprpaper instance.

Preferences live in `~/.config/hyprland-settings/settings.json`. Generated Hyprland Lua is kept in `~/.config/hypr/hyprland-settings.lua`. The application adds a `require("hyprland-settings")` line to `~/.config/hypr/hyprland.lua` when that entrypoint exists. Existing files are backed up under `~/.local/state/hyprland-settings/backups` before the application changes them.

Some settings require their usual system tools. The TUI reports when one is not installed. Network actions require NetworkManager (`nmcli`). OpenVPN import requires the NetworkManager OpenVPN plugin; WireGuard import uses NetworkManager's native WireGuard support. Bluetooth actions require BlueZ (`bluetoothctl`) and a running Bluetooth service. CUPS, PipeWire, and brightnessctl remain system services and packages; the application does not replace or reconfigure them wholesale.

## Build

```sh
cargo build --release
```

## License

GPL-3.0-only. See [LICENSE](LICENSE).

In Displays, use **bar scale** to resize the Mocha Quickshell bar on a specific output in 5% steps. Press Ctrl+S to apply it. This requires the Mocha bar with per-output scale support. The adjacent **scale** control adjusts the whole display.
