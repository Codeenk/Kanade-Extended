# Installation Guide

## Requirements (Arch / CachyOS)

**Required packages:**
```sh
sudo pacman -S --needed niri rust base-devel pkgconf wayland libxkbcommon fontconfig freetype2 expat vulkan-icd-loader libpulse pam
```

**Optional packages for full Control Center features** (Wi-Fi, Bluetooth, clipboard, power profiles, night light, GPU Vulkan):
```sh
sudo pacman -S --needed pipewire wl-clipboard networkmanager bluez upower power-profiles-daemon wlsunset matugen awww vulkan-radeon
sudo systemctl enable --now bluetooth.service upower.service power-profiles-daemon.service
```

---

## Option 1: Installer Script

```sh
git clone https://github.com/Codeenk/Kanade-Extended.git
cd Kanade-Extended
./scripts/install.sh --optional
```

Flags:
- `--shell-only`: skips installing `niri`, `pipewire`, `wl-clipboard`, and `networkmanager` (useful on an already-configured Niri desktop).
- `--optional`: installs and enables `bluez`, `upower`, `power-profiles-daemon`, `wlsunset`, `matugen`, and `awww`.

The script backs up any existing `~/.config/niri/config.kdl` to `config.kdl.bak.<timestamp>` and never overwrites it.

---

## Option 2: Manual Build & Systemd Setup

```sh
cargo install --locked --root "$HOME/.cargo" --path .
mkdir -p ~/.config/systemd/user
cp dist/kanade.service ~/.config/systemd/user/
systemctl --user daemon-reload
systemctl --user enable --now kanade.service
```

> **Note:** Do not add `spawn-at-startup "kanade"` to `~/.config/niri/config.kdl` when `kanade.service` is enabled, or two instances will race.

---

## Disable Conflicting Notification Daemons

Kanade owns `org.freedesktop.Notifications` on the session D-Bus. Disable any competing daemon before starting `kanade.service`:

```sh
systemctl --user disable --now mako.service dunst.service swaync.service 2>/dev/null || true
```

Verify with:
```sh
~/.cargo/bin/kanade doctor
```
Look for `ok   module notifications: org.freedesktop.Notifications held by Kanade`.

---

## Uninstall

```sh
./scripts/uninstall.sh
```
This stops/disables `kanade.service` and removes `~/.cargo/bin/kanade` while leaving `~/.config/kanade` and `~/.config/niri` intact.
