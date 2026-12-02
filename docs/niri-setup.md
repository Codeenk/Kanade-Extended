# Niri Setup Guide

## How `exclusive_zone` Works with Tiled Windows

When `[island] reserve = true` is set in `~/.config/kanade/config.toml`, Kanade spawns a `1 x 28 px` top-anchored `kanade-reserve` layer-shell surface (`Zone::Reserve`) that calls `zwlr_layer_surface_v1::set_exclusive_zone(28)`.

- Niri automatically reserves the top `28 px` of your `1920x1080` output, sizing tiled and maximized windows to `1052 px` tall so headerbars and browser tabs never sit underneath the resting notch.
- Because `exclusive_zone` stays locked to `28 px` even when the Control Center expands downward (`358 px` tall) or notification banners appear, windows never jump or reflow.
- No hardcoded `struts` in `config.kdl` are needed—if you stop `kanade.service`, Niri immediately reclaims the `28 px`.

---

## Recommended Niri Layer Rules

Add to `~/.config/niri/config.kdl` (or your included `rules.kdl`):

```kdl
// Optional: show awww wallpaper inside Niri's workspace overview
layer-rule {
    match namespace="^awww-daemon"
    place-within-backdrop true
}

// Only needed if you switch appearance.finish = "blur"
layer-rule {
    match namespace="^kanade(-dock(-menu)?|-banners|-launcher)?$"
    background-effect {
        xray false
    }
}
```

---

## Recommended Niri Keybindings

Add inside the `binds { ... }` block of `~/.config/niri/config.kdl`:

```kdl
binds {
    // Launcher (Spotlight-style search, calculator, unit conversions, commands)
    Mod+Space               hotkey-overlay-title="Island: Launcher" { spawn "kanade" "launcher" "toggle"; }

    // Control Center & Surfaces
    Mod+Alt+C               hotkey-overlay-title="Island: Controls" { spawn "kanade" "controls" "toggle"; }
    Mod+Alt+N               hotkey-overlay-title="Island: Notifications" { spawn "kanade" "notifications" "toggle"; }
    Mod+Alt+M               hotkey-overlay-title="Island: Media" { spawn "kanade" "media" "toggle"; }
    Mod+Alt+V               hotkey-overlay-title="Island: Clipboard" { spawn "kanade" "clipboard" "toggle"; }
    Mod+Alt+Escape          hotkey-overlay-title="Island: Collapse" { spawn "kanade" "island" "collapse"; }

    // Screenshots & Screen Lock
    Print                   hotkey-overlay-title="Screenshot: Area" { spawn "kanade" "capture" "screenshot" "area"; }
    Mod+Alt+L               hotkey-overlay-title="Lock Screen" { spawn "kanade" "lock"; }
}
```

> **Note:** Ensure `~/.cargo/bin` is in your `PATH`, or use the full `/home/<user>/.cargo/bin/kanade` path in `spawn`.
