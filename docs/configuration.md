# Configuration Guide

Kanade-Extended reads TOML configuration from `~/.config/kanade/config.toml` (and live-reloads changes on save).

## Recommended Config (Vega 8 / Low-VRAM & Flush Notch)

```toml
clock = "24h"
reduced_motion = false

[shell]
mode = "separate"

[appearance]
tone = "dark"
finish = "tinted-solid" # Pitch pure black (#000000); low VRAM & locked 60 Hz
motion = "smooth"

[island]
edge = "top"
align = "center"
autohide = false
reserve = true          # Reserves 28 px exclusive_zone in Niri for the resting notch
wheel = true
device_events = true

[rest]
clock = true
battery = true

[privacy]
indicators = true

[dock]
edge = "bottom"
align = "center"
autohide = true
reserve = false
magnification = "classic"
size = "medium"

[launcher]
actions = true
commands = true
style = "island"

[wallpaper]
moving = false          # Keep off on low-VRAM iGPUs

[modules]
dictation = false
idle = false
screen-time = false
```

## Key Tuning Notes

- **Notch Height & `exclusive_zone`**: The resting notch height (`28.0 px`) and `exclusive_zone` (`28 px`) are matched in `src/island/geometry.rs` (`REST.height`) and `src/view/mod.rs` (`reserved()`). Keep `[island] reserve = true` and `[island] autohide = false` for Niri to push tiled windows cleanly below the notch.
- **Hover-Intent Delay**: Configured via `HOVER_DELAY` (`150 ms`) in `src/island/service.rs`, with a `350 ms` post-collapse cooldown (`hover_cooldown_until`).
- **Low-VRAM / 60 Hz Performance**: `finish = "tinted-solid"` (pure `#000000`) and `finish = "paper"` avoid live compositor backdrop passes, keeping animations smooth at 60 Hz on 1 GB shared VRAM iGPUs like AMD Radeon Vega 8.
