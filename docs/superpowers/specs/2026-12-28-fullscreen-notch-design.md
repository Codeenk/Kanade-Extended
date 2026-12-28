# Full-screen notch: design

**Why:** under a fullscreen window the notch is switched off in one frame, loses its input region, and no time is visible.

**Chosen (user):** a small clock stays. Rejected: hide completely until the pointer touches the edge (video stays clear, but no time at a glance).

## Behaviour
- Entering fullscreen, the notch springs down into a small clock (84 x 20, flush to the edge, contents dimmed). Leaving, it springs back.
- The pointer on the small clock or the edge beside it (150 px wide) brings the full notch out; resting there opens Controls.
- The OSD, alerts and an open Surface show the full notch, as before.
- The small clock draws no media, so `cava` stops in fullscreen. It redraws once a minute.
- Unchanged cava bars are not republished every frame.
- Top and bottom edges, unmerged Island only. Side edges and a merged Dock keep hiding as before.

## Later phases
Ears and album glow; stronger Control Center cascade; release profile and measurements. Banners unchanged.

## Open risk
A visible overlay over fullscreen video may stop the compositor scanning the video out directly. Unmeasured.
