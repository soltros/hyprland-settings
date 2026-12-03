# Hyprland Settings

Hyprland Settings is a keyboard-driven system settings center built with Ratatui. It takes inspiration from the breadth and organization of Cinnamon Settings while using Hyprland Lua, XDG settings, and Linux service tools as its backends.

The app includes controls for window layout and decoration, Catppuccin flavors, GTK themes, fonts and icons, wallpaper selection, keyboard and touchpad preferences, PipeWire volume, brightness, preferred applications, startup commands, text scaling, high contrast, idle lock time, and the Quickshell TV mode toggle. Displays provides live output placement, supported resolution/refresh modes, and scale controls. NetworkManager and CUPS status remain read-only; the TUI can open `nmtui` and `bluetoothctl`.

## Run

```sh
hyprland-settings
```

Use arrow keys to navigate. Left and right change values; Enter edits text or opens a tool; `w` opens the wallpaper picker; `Ctrl+S` writes preferences and applies supported changes; `?` opens help.

In **Displays**, left and right immediately move an output in the desktop arrangement, cycle its supported resolution/refresh modes, or adjust its scale. `Ctrl+S` saves monitor profiles and writes persistent `hl.monitor(...)` rules for future logins.

Wallpaper images are discovered in `~/Pictures`, `~/Pictures/Wallpapers`, and `/usr/share/backgrounds`. Saving writes the wallpaper to `~/.config/hypr/hyprpaper.conf` and attempts to update the running Hyprpaper instance.

Preferences live in `~/.config/hyprland-settings/settings.json`. Generated Hyprland Lua is kept in `~/.config/hypr/hyprland-settings.lua`. The application adds a `require("hyprland-settings")` line to `~/.config/hypr/hyprland.lua` when that entrypoint exists. Existing files are backed up under `~/.local/state/hyprland-settings/backups` before the application changes them.

Some settings require their usual system tools. The TUI reports when one is not installed. NetworkManager, BlueZ, CUPS, PipeWire, and brightnessctl remain system services and packages; the application does not replace or reconfigure them wholesale.

## Build

```sh
cargo build --release
```

## License

GPL-3.0-only. See [LICENSE](LICENSE).
