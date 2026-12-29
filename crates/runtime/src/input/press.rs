//! The press a control shows: the one under the pointer dips a little and springs back on release,
//! drawn only, so its hit area never moves from under the pointer.

use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::graphics::Area;

// off under reduced motion, where no control moves
static DIPS: AtomicBool = AtomicBool::new(true);

pub fn dip_presses(on: bool) {
    DIPS.store(on, Ordering::Relaxed);
}

const DOWN: Duration = Duration::from_millis(80);
const UP: Duration = Duration::from_millis(140);

// a tap shorter than the way down still shows this much of it
const SEEN: f32 = 0.6;

// taller than this is a panel rather than a control, and a panel never dips
const TALLEST: f32 = 160.0;

// how far each way a control draws in, and the most that takes of a small one
const INSET: f32 = 3.0;
const MOST: f32 = 0.08;

#[derive(Clone, Copy)]
pub struct Press {
    // the target's own size, and where its middle is in the window
    size: (f32, f32),
    middle: (f32, f32),
    since: Instant,
    from: f32,
    down: bool,
}

impl Press {
    pub fn new(area: Area, middle: (f32, f32), now: Instant) -> Option<Self> {
        (area.height <= TALLEST && DIPS.load(Ordering::Relaxed)).then_some(Self {
            size: (area.width, area.height),
            middle,
            since: now,
            from: 0.0,
            down: true,
        })
    }

    pub fn release(&mut self, now: Instant) {
        if self.down {
            self.from = self.amount(now).max(SEEN);
            self.since = now;
            self.down = false;
        }
    }

    // 0 at rest to 1 all the way in
    pub fn amount(&self, now: Instant) -> f32 {
        let way = if self.down { DOWN } else { UP };
        let passed = now.saturating_duration_since(self.since);
        let part = (passed.as_secs_f32() / way.as_secs_f32()).min(1.0);
        let eased = 1.0 - (1.0 - part) * (1.0 - part);

        if self.down {
            self.from + (1.0 - self.from) * eased
        } else {
            self.from * (1.0 - eased)
        }
    }

    pub fn moving(&self, now: Instant) -> bool {
        let way = if self.down { DOWN } else { UP };

        now.saturating_duration_since(self.since) < way
    }

    // the scale the rectangle of this size, its middle there, draws at, if it is the one pressed
    pub fn scale_of(&self, area: Area, middle: (f32, f32), now: Instant) -> Option<f32> {
        let close = |a: f32, b: f32| (a - b).abs() < 0.5;
        let same = close(area.width, self.size.0)
            && close(area.height, self.size.1)
            && close(middle.0, self.middle.0)
            && close(middle.1, self.middle.1);
        let dip = (2.0 * INSET / area.width.max(area.height).max(1.0)).min(MOST);

        same.then(|| 1.0 - dip * self.amount(now))
    }
}

thread_local! {
    // the press of the window being drawn, and the scale from its space to the buffer's
    static DRAWING: Cell<Option<(Press, f32)>> = const { Cell::new(None) };
}

pub fn draw(press: Option<(Press, f32)>) {
    DRAWING.set(press);
}

pub fn drawing() -> Option<(Press, f32)> {
    DRAWING.get()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn a_control_dips_and_comes_back_and_a_panel_does_not() {
        let now = Instant::now();
        let button = Area::new(0.0, 0.0, 100.0, 40.0);
        let mut press = Press::new(button, (50.0, 20.0), now).unwrap();

        assert!(press.scale_of(button, (50.0, 20.0), now + DOWN).unwrap() < 1.0);
        // another of the same size elsewhere stays still
        assert_eq!(press.scale_of(button, (50.0, 80.0), now + DOWN), None);

        press.release(now + ms(1));
        assert!(press.amount(now + ms(20)) > 0.3, "a quick tap still shows");
        assert_eq!(press.amount(now + ms(1) + UP), 0.0);
        assert!(!press.moving(now + ms(1) + UP));

        assert!(Press::new(Area::new(0.0, 0.0, 400.0, 500.0), (0.0, 0.0), now).is_none());
    }
}
