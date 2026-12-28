# Full-screen notch, phase 1: plan

> Executed natively in this session (superpowers:executing-plans).

**Spec:** ../specs/2026-12-28-fullscreen-notch-design.md
**Constraints:** no new dependency; test state rules only, not geometry (AGENTS.md); no new test failures over the 44 present at 1e20d3f.
**Review focus:** muted-but-playing audio must not restart cava in a loop; returning from fullscreen must spring, not snap; reduced motion snaps; overview must not tuck; an alert while tucked must show the full notch.

- [ ] Task 1: `src/sources/cava.rs` — `fn republish(old: Option<[u8; BARS]>, new: [u8; BARS], since: Duration) -> bool`: true on a change, or after 500 ms unchanged (so a visible view still asks and `LAPSE` 1.5 s holds). Test first; `read` skips the write when false.
- [ ] Task 2: `src/view/tuck.rs` — `pub fn step(monitor: &str, tucked: bool, mode: Mode, damping: f32, speed: u32, now: Instant) -> (f32, bool)` (how tucked 0..1, moving). Test first: starts at 0, reaches 1, returns without snapping.
- [ ] Task 3: `src/view/mod.rs` `island()` — lerp the shape to the small clock, fade forms out and the clock in, skip building the form when tucked, stay visible when tucked. Update ADR 0021 note.
- [ ] Task 4: install, restart `kanade.service`, verify live.
