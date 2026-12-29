# Kanade-Extended

**A notch for Niri: clock, Control Center and notifications in one shape at the top of your screen. Native Rust and Vulkan; the notch uses no QML or JavaScript.**

Kanade-Extended is an opinionated fork of [`0x1d1e/kanade`](https://github.com/0x1d1e/kanade), whose Wayland/Vulkan runtime comes from [`MystiaFin/amane`](https://github.com/MystiaFin/amane). It targets Arch / CachyOS with Niri.

<p align="center">
  <a href="assets/demo.mp4"><img src="assets/demo.gif" width="440" alt="The notch opening into the Control Center and changing accent colours"></a>
  <br>
  <a href="assets/demo.mp4">Watch the full one-minute demo</a>
</p>

---

## What it does

- **A real notch.** It sits flush at the top, curves into the screen edge, and keeps a 28 px strip reserved so windows never hide under it.
- **Full screen.** It shrinks to a small clock instead of vanishing. Touch beside the clock to bring it back.
- **Control Center.** Wi-Fi, Bluetooth, media with album art, tall volume and brightness sliders, quick toggles, power profiles and session buttons.
- **Notifications.** Stacked by app, with action buttons, inline reply, swipe to dismiss and large picture previews.
- **Volume and brightness pop-ups** that grow out of the notch.
- **Smooth lists.** They follow your finger, coast after a flick and bounce at the ends.
- **Your colours.** The accent follows your wallpaper, or set black and white, or any colour.
- **Music bars** read from your speaker output by Kanade itself. No `cava` needed.

Also from upstream: launcher, clipboard, calendar, weather, timer, screenshots and recording, tray, lock screen and more.

---

## Screenshots

<table>
  <tr>
    <td align="center" valign="top" width="50%"><img src="assets/screenshots/control-center.png" width="400" alt="Control Center"><br>Control Center</td>
    <td align="center" valign="top" width="50%"><img src="assets/screenshots/notifications.png" width="400" alt="Notifications in the Control Center"><br>Notifications</td>
  </tr>
  <tr>
    <td align="center" valign="top"><img src="assets/screenshots/sound.png" width="400" alt="Sound screen"><br>Sound</td>
    <td align="center" valign="top"><img src="assets/screenshots/wifi.png" width="400" alt="Wi-Fi screen"><br>Wi-Fi</td>
  </tr>
  <tr>
    <td align="center"><img src="assets/screenshots/resting-notch.png" width="260" alt="Resting notch"><br>Resting</td>
    <td align="center"><img src="assets/screenshots/fullscreen-clock.png" width="260" alt="Small clock over a full-screen window"><br>Full screen</td>
  </tr>
</table>

---

## Install (Arch / CachyOS + Niri)

### 1. Get the code

```sh
git clone https://github.com/Codeenk/Kanade-Extended.git
cd Kanade-Extended
```

### 2. Run the installer

```sh
./scripts/install.sh --optional
```

It installs the packages, builds `kanade` into `~/.cargo/bin` and starts `kanade.service`. The first release build takes about 10 minutes on a 4-core laptop.

- `--shell-only`: you already have Niri, PipeWire and NetworkManager.
- `--optional`: also Bluetooth, battery, power profiles, night light and wallpaper colours.
- It stops `mako`, `dunst` or `swaync`, because only one notification daemon can run.
- It backs up your Niri config and leaves the original untouched.

You also need the Vulkan driver for your GPU: `vulkan-radeon`, `vulkan-intel` or `nvidia-utils`.

### 3. Add the keys

In the `binds { }` block of `~/.config/niri/config.kdl`, replace any binds that already use these keys:

```kdl
Mod+Space    { spawn-sh "~/.cargo/bin/kanade launcher toggle"; }
Mod+Alt+C    { spawn-sh "~/.cargo/bin/kanade controls toggle"; }
Mod+Alt+N    { spawn-sh "~/.cargo/bin/kanade notifications toggle"; }
Mod+Alt+M    { spawn-sh "~/.cargo/bin/kanade media toggle"; }

XF86AudioRaiseVolume allow-when-locked=true { spawn-sh "wpctl set-volume -l 1.0 @DEFAULT_AUDIO_SINK@ 5%+; ~/.cargo/bin/kanade osd volume"; }
XF86AudioLowerVolume allow-when-locked=true { spawn-sh "wpctl set-volume @DEFAULT_AUDIO_SINK@ 5%-; ~/.cargo/bin/kanade osd volume"; }
```

The `osd volume` part shows the slider even when the volume is already at its limit. More binds are in the [Niri setup guide](docs/niri-setup.md).

### 4. Check it

```sh
~/.cargo/bin/kanade doctor
```

### Update or remove

```sh
git pull && cargo install --locked --root "$HOME/.cargo" --path . --force && systemctl --user restart kanade.service
```

```sh
./scripts/uninstall.sh
```

---

## Colours

```sh
kanade config set appearance.accent system      # follow the wallpaper (default)
kanade config set appearance.accent mono        # black and white
kanade config set appearance.accent '#7aa2f7'   # your own
```

Wallpaper colours need `matugen` and `awww`. Without them a built-in palette is used.

---

## Resource use

Measured on one machine (Ryzen with Vega 8 graphics, 1920×1080, 60 Hz). Yours will differ.

| | |
|---|---|
| App size | 33 MB |
| Memory, resting | about 85–90 MB, of which about 24 MB is private |
| Graphics memory | about 40 MB at start, 55–70 MB after use |
| CPU, resting | about 16 ms in 30 seconds |

It redraws only when something changes. Animations and scrolling use more CPU while they move.

---

## Documentation

- [Installation guide](docs/installation.md)
- [Configuration](docs/configuration.md)
- [Niri setup](docs/niri-setup.md)
- [Changelog](CHANGELOG.md)

## Credits and license

- Upstream shell: [`0x1d1e/kanade`](https://github.com/0x1d1e/kanade)
- Runtime base: [`MystiaFin/amane`](https://github.com/MystiaFin/amane)
- [Apache License 2.0](LICENSE). See [NOTICE](NOTICE) and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
