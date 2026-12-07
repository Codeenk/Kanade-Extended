# Kanade-Extended

**A flush MacBook-style dropping notch, unified Control Center, and native Rust + Vulkan shell for Niri on Arch / CachyOS.**

> **Kanade-Extended** is an opinionated fork of [`0x1d1e/kanade`](https://github.com/0x1d1e/kanade) (built on a Wayland/Vulkan runtime derived from [`MystiaFin/amane`](https://github.com/MystiaFin/amane)), tailored for a clean top-edge dropping notch, fixed Niri exclusive space, and an all-in-one Control Center with embedded media playback.

---

## What Kanade-Extended Changes vs Upstream

- **Flush Top-Edge Dropping Notch**: Anchors at `y = 0` (`margin_top = 0`) with square top corners (`0 px`), smooth bottom corners (`14 px` resting / `24 px` expanded), no bright top border stroke, and a slim `28 px` collapsed height.
- **Fixed Niri `exclusive_zone` (`28 px`)**: Locks `kanade-reserve` to the `28 px` collapsed notch height so Niri automatically tiles and maximizes windows below the notch—never blocking browser tabs or headerbars, and never causing windows to reflow when the Control Center drops down over them.
- **Minimal Collapsed Media Notch**: While audio/media plays or pauses, the collapsed `28 px` notch keeps displaying the live clock, battery indicator, and compact animated equalizer strips (`media::state`)—omitting truncated track titles and album art since full media controls appear immediately on hover.
- **OLED Bento Unified Control Center**:
  - **Live Header**: Displays tabular clock, weekday, and date on the left, paired with a compact battery status pill and circular tile-customize button on the right.
  - **Row 1 (50/50 Connectivity Cards)**: Continuous squircle **Wi-Fi** and **Bluetooth** cards with `1 px` hairline rims, accent-tinted active fills, toggle knobs, and sub-surface chevrons.
  - **Row 2 (4-Column Quick Toggles)**: Evenly distributed continuous squircle **Caffeine**, **Do Not Disturb**, **Night Light**, and **Capture** toggles.
  - **Row 3 (Ambient Accent Media Card)**: Dynamic album-art color-tinted MPRIS player card with `46 px` squircle art, live visualizer bars, contrast-aware accent Play/Pause button, Previous / Next controls, and an interactive timeline bar with timestamps (collapses to a compact `No media playing` row when idle).
  - **Row 4 (Unified System Card)**: Grouped Bento card containing interactive **Volume** (with Audio mixer sub-surface) and **Brightness** sliders above a `Power Saver | Balanced | Performance` segmented bar.
  - **Row 5 (Power Controls)**: Full-width 5-button row (**Lock**, **Suspend**, **Log out**, **Reboot**, **Power off**) wired to Kanade's native `Session` service, with 4-second `"Confirm?"` critical-accent two-click safety on destructive actions.
  - **Row 6 (Embedded Notification Viewer)**: Inline scrollable notification history (`228 px` max height, newest first) featuring an accent count pill, **Clear all** button, continuous squircle cards with `1 px` hairline rims, `Urgent` badges for critical alerts, 2-line wrapped body previews, relative timestamps (`just now`, `m ago`), and circular `×` dismiss buttons (collapsing to a centered `"No notifications"` card when empty).
- **Unified Hover & Click Behavior**: Hovering (`150 ms` hover-intent delay) or clicking the resting notch directly expands the unified **Controls** surface; clicking outside or pressing `Escape` retracts cleanly with a `350 ms` cooldown so pointer-leave never re-triggers it.
- **Pitch Pure Black Finish**: `finish = "tinted-solid"` renders a pure `#000000` notch and Control Center surface with neutral dark-charcoal Bento cards (`#141416`) and subtle `1 px` hairline borders.
- **Lean Rust + Vulkan Footprint**: Draws only when content changes (`~95–120 MiB` RSS) with zero QML/JS runtime overhead.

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
