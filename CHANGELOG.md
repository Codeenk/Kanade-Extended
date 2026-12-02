# Changelog

All notable changes in **Kanade-Extended** over upstream [`0x1d1e/kanade`](https://github.com/0x1d1e/kanade).

## [Unreleased]

### Added
- **Power Controls Row in Control Center** (`src/surfaces/controls/mod.rs`, `src/surfaces/controls/focus.rs`):
  - Added a 5-button Power Controls row (**Lock**, **Suspend**, **Log out**, **Reboot**, **Power off**) directly below the power-profile segmented bar, wired to `sources::session` (Kanade's PAM locker and logind/session backend).
  - Added a 4-second `"Confirm?"` critical-accent two-click confirmation guard for destructive actions (**Log out**, **Reboot**, **Power off**).
- **Embedded Notification Viewer in Control Center** (`src/surfaces/controls/mod.rs`, `src/island/geometry.rs`, `src/modules/catalog.rs`):
  - Added an inline notification history section below a subtle divider with active count badge, **Clear all** button, newest-first compact rows (app tile, app name, relative timestamp, summary, ellipsized body preview, and `×` dismiss), `200 px` capped scrollable viewport, and a slim `"No notifications"` empty state.
  - Added dynamic Control Center height fitting (`controls::fit()` / `CONTROLS_EXPANDED`) while keeping `exclusive_zone` locked at `28 px`.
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
