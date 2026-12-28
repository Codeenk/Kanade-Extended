# Changelog

All notable changes in **Kanade-Extended** over upstream [`0x1d1e/kanade`](https://github.com/0x1d1e/kanade).

## [Unreleased]

### Latest
- Full screen shrinks the notch to a small clock instead of hiding it, with curved ears at every size and an album-colour glow.
- Control Center rebuilt with flat cards and tall volume and brightness sliders; the accent follows the wallpaper by default (`appearance.accent`).
- One scroller for every list: finger tracking, flicks, bounce and edge fade.
- Notifications stack by app in the Control Center, with inline reply, swipe to dismiss and large pictures.
- Music bars are analysed in-process; `cava` is no longer used. The release binary went from 49 MB to 33 MB.
- Fixed: volume above 100% showed as 100%; no volume pop-up beside a critical alert; clicks on rows moved into a scrolled list.
- Removed: rearranging Control Center tiles.

The entries below describe earlier stages of the fork; parts were replaced by the above.

### Added
- **OLED Bento Control Center Redesign & Live Header Clock** (`src/surfaces/controls/mod.rs`, `src/view/status.rs`, `src/island/geometry.rs`):
  - Replaced the static `"Controls"` header with a live tabular clock, weekday, and date (`WallClock`-driven) on the top left and a compact battery status pill + framed edit button on the top right.
  - Adopted continuous squircle cards (`CARD_RADIUS = 18.0`, `PILL_RADIUS = 15.0`) with subtle `1 px` hairline rims across connectivity tiles, quick toggles, power controls, and notification cards.
  - Wrapped Volume, Brightness, and the `Power Saver | Balanced | Performance` segmented bar into a unified System Card (`system_card`) and softened slider trough borders (`0.16` alpha).
  - Enhanced the Embedded Media card (`MEDIA_PLAYING_H = 90.0`) with dynamic album-art ambient tinting, contrast-aware Play/Pause styling, live visualizer bars, and a sleek timeline bar with elapsed/total timestamps.
- **Minimal Collapsed Media Notch** (`src/view/media.rs`, `src/view/rest.rs`, `src/view/forms.rs`, `src/view/shape.rs`, `src/view/mod.rs`):
  - Updated `media_compact` and `compact_media_width` to render Clock + Battery + Animated Equalizer Strips without track titles or album art in the collapsed `28 px` notch.
- **Power Controls Row in Control Center** (`src/surfaces/controls/mod.rs`, `src/surfaces/controls/focus.rs`):
  - Added a 5-button Power Controls row (**Lock**, **Suspend**, **Log out**, **Reboot**, **Power off**) directly below the System Card, wired to `sources::session` (Kanade's PAM locker and logind/session backend).
  - Added a 4-second `"Confirm?"` critical-accent two-click confirmation guard for destructive actions (**Log out**, **Reboot**, **Power off**).
- **Embedded Notification Viewer in Control Center** (`src/surfaces/controls/mod.rs`, `src/island/geometry.rs`, `src/modules/catalog.rs`):
  - Added an inline notification history section featuring an accent count badge, **Clear all** pill, newest-first `74 px` squircle cards (hairline-framed app tile, app name, `Urgent` chip for critical notifications, relative timestamp, summary, 2-line wrapped body preview, and circular `×` dismiss), `228 px` capped scrollable viewport, and a centered `"No notifications"` empty card.
  - Added dynamic Control Center height fitting (`controls::fit()` / `CONTROLS_EXPANDED`) up to `756 px` while keeping `exclusive_zone` locked at `28 px`.
- **Embedded MPRIS Media Controls in Control Center** (`src/surfaces/controls/mod.rs`, `src/surfaces/controls/focus.rs`, `src/sources/media.rs`):
  - Displays album art, ellipsized title/artist, Previous / Play-Pause / Next transport buttons, and an accent-tinted seekable progress bar when a player is active, or a compact `No media playing` row when idle.
  - Updated `media::watching()` to stay active for both `Surface::Media` and `Surface::Controls`.
- **4-Column Quick-Toggle Strip** (`src/surfaces/controls/mod.rs`):
  - Added `At::Capture` to open `Surface::Capture` directly alongside Caffeine, Do Not Disturb, and Night Light.
- **Post-Collapse Hover Cooldown** (`src/island/service.rs`):
  - Added a `350 ms` `hover_cooldown_until` after `Input::Collapse` / `Input::Preempt` so retracting via Escape or clicking outside does not immediately re-trigger hover-open while the pointer leaves.
- **Flat-Top Notch Shader Support** (`src/pane.wgsl`, `src/pane/mod.rs`):
  - Added `flat_top: bool` on `pane::Pane` (`values[0].y`) to render square top corners, rounded bottom corners, and suppress the top light edge and top-edge rim stroke at `y = 0`.
- **Packaging & Docs**:
  - Added `scripts/install.sh`, `scripts/uninstall.sh`, `docs/installation.md`, `docs/configuration.md`, `docs/niri-setup.md`, and `assets/screenshots/.gitkeep`.

### Changed
- **Flush Top-Edge Dropping Notch** (`src/island/geometry.rs`, `src/view/mod.rs`):
  - Set `TOP = 0.0` so the Island anchors flush to `y = 0`.
  - Slimmed `REST`, `COMPACT`, and `SPLIT` heights to `28.0 px` (`radius: 14.0 px`) and `CONTROLS` to `440 x 358 px` (`radius: 24.0 px`).
- **Fixed Niri `exclusive_zone`** (`src/view/mod.rs`):
  - Locked `reserved()` for top-edge Islands to `geometry::REST.height` (`28.0 px`) so tiled windows stay below the resting notch without reflowing when Controls or banners expand.
- **Symmetrical Control Center Layout** (`src/surfaces/controls/mod.rs`):
  - Replaced dynamic wrapping rows with a fixed 50/50 Wi-Fi & Bluetooth top row and a balanced 4-column quick-toggle row; removed the redundant `Power Profile` tile.
- **Unified Hover & Click Routing** (`src/island/presentation.rs`, `src/island/service.rs`):
  - Hovering (`HOVER_DELAY = 150 ms`) or clicking the Island in Rest, Compact, or Split directly opens `Surface::Controls` instead of a Peek strip or separate Media/Tray surface.
- **Pitch Pure Black `TintedSolid` Surface** (`src/appearance/matugen.rs`):
  - Overrode `Finish::TintedSolid` surface roles to pure `#000000` with neutral dark charcoal inner containers (`rgb(20, 20, 22)` / `rgb(34, 34, 38)`).
