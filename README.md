# Kanade-Extended

**A flush MacBook-style dropping notch, unified Control Center, and native Rust + Vulkan shell for Niri on Arch / CachyOS.**

> **Kanade-Extended** is an opinionated fork of [`0x1d1e/kanade`](https://github.com/0x1d1e/kanade) (built on a Wayland/Vulkan runtime derived from [`MystiaFin/amane`](https://github.com/MystiaFin/amane)), tailored for a clean top-edge dropping notch, fixed Niri exclusive space, and an all-in-one Control Center with embedded media playback.

---

## What Kanade-Extended Changes vs Upstream

- **Flush Top-Edge Dropping Notch**: Anchors at `y = 0` (`margin_top = 0`) with square top corners (`0 px`), smooth bottom corners (`14 px` resting / `24 px` expanded), no bright top border stroke, and a slim `28 px` collapsed height.
- **Fixed Niri `exclusive_zone` (`28 px`)**: Locks `kanade-reserve` to the `28 px` collapsed notch height so Niri automatically tiles and maximizes windows below the notch—never blocking browser tabs or headerbars, and never causing windows to reflow when the Control Center drops down over them.
- **Symmetrical Unified Control Center**:
  - **Row 1 (50/50)**: Equal-width **Wi-Fi** and **Bluetooth** pills with toggle knobs and sub-surface navigation.
  - **Row 2 (4-Column Strip)**: Evenly distributed **Caffeine**, **Do Not Disturb**, **Night Light**, and **Capture** toggles (with the redundant Power Profile tile removed).
  - **Row 3 (Embedded Media Controls)**: Compact MPRIS player card with album art, ellipsized title/artist, Previous / Play-Pause / Next buttons, and an accent-tinted seekable progress bar (collapses to a single-line `No media playing` row when idle).
  - **Rows 4–6**: Full-width Volume slider (with Audio mixer sub-surface), Brightness slider, and `Power Saver | Balanced | Performance` segmented bar.
  - **Row 7 (Power Controls)**: Full-width 5-button row (**Lock**, **Suspend**, **Log out**, **Reboot**, **Power off**) wired to Kanade's native `Session` service, with 4-second `"Confirm?"` two-click safety on destructive actions.
  - **Row 8 (Embedded Notification Viewer)**: Inline scrollable notification history (`200 px` max height, newest first) with app icon/name, summary, ellipsized body preview, relative timestamp, per-notification `×` dismiss, **Clear all** action, and a compact `"No notifications"` empty state.
- **Unified Hover & Click Behavior**: Hovering (`150 ms` hover-intent delay) or clicking the resting notch directly expands the unified **Controls** surface; clicking outside or pressing `Escape` retracts cleanly with a `350 ms` cooldown so pointer-leave never re-triggers it.
- **Pitch Pure Black Finish**: `finish = "tinted-solid"` renders a pure `#000000` notch and Control Center surface with neutral dark-charcoal inner cards (`#141416`).
- **Lean Rust + Vulkan Footprint**: Draws only when content changes (`~85–95 MiB` RSS) with zero QML/JS runtime overhead.

---

## Demo & Screenshots

<p align="center">
  <img src="assets/demo.gif" alt="Kanade-Extended Demo" width="100%" />
</p>

<p align="center">
  <a href="assets/demo.mp4">Watch full 1080p60 MP4</a>
</p>

| Resting Flush Notch (`28 px` Reserved) | Expanded Unified Control Center |
| :---: | :---: |
| ![Resting Notch](assets/screenshots/resting-notch.png) | ![Control Center](assets/screenshots/control-center.png) |

---

## Quick Start (Arch / CachyOS + Niri)

### 1. Automated Install
```sh
git clone https://github.com/Codeenk/Kanade-Extended.git
cd Kanade-Extended
./scripts/install.sh --optional
```
- Pass `--shell-only` if you already have Niri, PipeWire, and NetworkManager configured.
- The installer checks for conflicting notification daemons (`mako`, `dunst`, `swaync`), builds `kanade` with `cargo install --locked`, enables `kanade.service`, and backs up `~/.config/niri/config.kdl` before touching anything.

### 2. Manual Build
```sh
sudo pacman -S --needed niri rust base-devel pkgconf wayland libxkbcommon fontconfig freetype2 expat vulkan-icd-loader libpulse pam pipewire wl-clipboard networkmanager bluez upower power-profiles-daemon wlsunset
cargo install --locked --root "$HOME/.cargo" --path .
mkdir -p ~/.config/systemd/user
cp dist/kanade.service ~/.config/systemd/user/
systemctl --user daemon-reload && systemctl --user enable --now kanade.service
```

### 3. Verify Environment
```sh
~/.cargo/bin/kanade doctor
```

---

## Hardware & Low-VRAM Notes (AMD Radeon Vega 8 / iGPU)

For integrated GPUs with 1 GB shared VRAM or 60 Hz laptops:
- Use `finish = "tinted-solid"` (default in this fork, pitch-black `#000000`) or `finish = "paper"` instead of live compositor blur (`finish = "blur"`).
- Keep `[wallpaper] moving = false` so animated GIF/APNG wallpaper decoding is disabled.
- Idle rendering draws only when state changes (once per minute for the clock), keeping GPU and CPU usage near zero.

---

## Documentation

- [Installation Guide](docs/installation.md) — dependencies, installer flags, conflicting notification daemons, uninstall steps
- [Configuration Guide](docs/configuration.md) — `config.toml` options, notch height / `exclusive_zone`, hover delay, low-VRAM tuning
- [Niri Setup Guide](docs/niri-setup.md) — `config.kdl` layer rules, IPC keybindings, and `exclusive_zone` window behavior
- [Changelog](CHANGELOG.md) — full list of changes over upstream Kanade

---

## Credits & License

- **Upstream Shell**: [`0x1d1e/kanade`](https://github.com/0x1d1e/kanade)
- **Wayland/Vulkan Runtime Base**: [`MystiaFin/amane`](https://github.com/MystiaFin/amane)
- **License**: [Apache License 2.0](LICENSE) — see [NOTICE](NOTICE) and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
