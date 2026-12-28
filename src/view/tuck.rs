//! Under a fullscreen window the Island springs down into a small clock that stays, and back out as
//! it is wanted: the pointer on it, an alert or the OSD, an open Surface, or the window leaving
//! fullscreen. The spring is the Island's own motion, so it snaps under reduced motion.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use kanade_runtime::MutexExt;

use crate::config;
use crate::island::geometry::{self, Shape};
use crate::island::motion::{Mode, Spring};

// the small clock, and as wide a strip about it takes the pointer as the resting notch
pub(super) const CLOCK: Shape = Shape {
    width: 84.0,
    height: 20.0,
    radius: 10.0,
};
pub(super) const REACH: Shape = Shape {
    width: geometry::REST.width,
    ..CLOCK
};

// how strongly the small clock shows over what plays under it
pub(super) const DIM: f32 = 0.65;

// a touch brings the Island out, and only resting on it this much longer opens what a hover opens
pub(super) const WAKE: Duration = Duration::from_millis(350);

const TUCK: Duration = Duration::from_millis(420);
const UNTUCK: Duration = Duration::from_millis(340);

// by output, 0 out to 100 tucked
static TUCKS: LazyLock<Mutex<HashMap<String, Spring<1>>>> = LazyLock::new(Mutex::default);

/*
 * how far tucked the Island on `monitor` is now, 0 out to 1 the small clock, and whether it still
 * moves; `tucked` is where it heads. A bounce passes either end a little
 */
pub(super) fn step(
    monitor: &str,
    tucked: bool,
    motion: Mode,
    damping: f32,
    animation_speed: u32,
    now: Instant,
) -> (f32, bool) {
    let mut tucks = TUCKS.locked();
    let spring = tucks
        .entry(monitor.to_owned())
        .or_insert_with(|| Spring::new([0.0], motion));

    // a reload may have changed the motion: taken from where it stands
    if spring.mode() != motion {
        *spring = Spring::new(spring.at(now), motion);
    }

    let (target, response) = if tucked { (100.0, TUCK) } else { (0.0, UNTUCK) };

    if spring.target() != [target] {
        spring.damp(damping);
        spring.to(
            [target],
            config::scale_animation(response, animation_speed),
            now,
        );
    }

    (
        spring.at(now)[0] / 100.0,
        spring.mode() == Mode::Spring && !spring.settled(now),
    )
}

// whether the Island on `monitor` is tucked, or on its way there
pub(super) fn tucked(monitor: &str) -> bool {
    TUCKS
        .locked()
        .get(monitor)
        .is_some_and(|spring| spring.target() == [100.0])
}

// the body `tuck` of the way from `shape` to the small clock
pub(super) fn shape(shape: Shape, tuck: f32) -> Shape {
    let to = |from: f32, to: f32| (from + (to - from) * tuck).max(1.0);

    Shape {
        width: to(shape.width, CLOCK.width),
        height: to(shape.height, CLOCK.height),
        radius: to(shape.radius, CLOCK.radius),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(monitor: &str, tucked: bool, motion: Mode, now: Instant) -> (f32, bool) {
        step(monitor, tucked, motion, 1.0, 100, now)
    }

    // coming back from fullscreen popped, as the hidden window had no way back to draw
    #[test]
    fn it_springs_into_the_clock_and_back_without_snapping() {
        let now = Instant::now();
        let later = now + Duration::from_secs(5);
        let monitor = "tuck-spring";

        assert_eq!(at(monitor, false, Mode::Spring, now), (0.0, false));
        assert!(!tucked(monitor));

        let (start, moving) = at(monitor, true, Mode::Spring, now);
        assert!(start < 0.05 && moving && tucked(monitor));
        assert_eq!(at(monitor, true, Mode::Spring, later), (1.0, false));

        let (start, moving) = at(monitor, false, Mode::Spring, later);
        assert!(start > 0.95 && moving && !tucked(monitor));
        let end = later + Duration::from_secs(5);
        assert_eq!(at(monitor, false, Mode::Spring, end), (0.0, false));
    }

    #[test]
    fn reduced_motion_snaps() {
        let now = Instant::now();

        assert_eq!(at("tuck-reduced", true, Mode::Reduced, now), (1.0, false));
    }
}
