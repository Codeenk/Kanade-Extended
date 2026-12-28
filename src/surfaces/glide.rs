/*!
 * The one way a list scrolls. A Surface keeps where its list is meant to be, and this keeps where
 * it shows: it glides there after a wheel step or a key, follows a finger as far as the finger
 * moves, coasts on after a flick and springs back past an end
 */

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::Instant;

use kanade_runtime::{MutexExt, PIXELS_PER_LINE, Scroll, request_frame};

use crate::config;
use crate::island::motion::Mode;

// the time constants, in seconds, of a wheel step's glide, a flick's coast and the spring back
const GLIDE: f32 = 0.07;
const COAST: f32 = 0.3;
const BOUNCE: f32 = 0.11;

// how much of a finger's move past an end shows, and how far past it can be pulled
const RESIST: f32 = 0.35;
const PULL: f32 = 64.0;

// a finger's moves this recent, in seconds, say how fast a flick was
const RECENT: f32 = 0.1;

// this long undrawn, a list at its top is a new visit and starts there
const FORGOTTEN: f32 = 0.25;

#[derive(Debug, Clone, Default)]
struct State {
    goal: f32,

    // how far behind the goal the list showed at `since`, closing with `tau`
    lag: f32,
    tau: f32,
    since: Option<Instant>,

    // how far past an end it showed at `since`, springing back unless a finger holds it
    over: f32,
    held: bool,

    // the finger's recent moves, for the speed of a flick
    moves: Vec<(Instant, f32)>,
}

impl State {
    fn elapsed(&self, now: Instant) -> f32 {
        self.since
            .map_or(f32::MAX, |since| now.duration_since(since).as_secs_f32())
    }

    fn lag(&self, now: Instant) -> f32 {
        if self.tau <= 0.0 {
            return 0.0;
        }

        self.lag * (-self.elapsed(now) / self.tau).exp()
    }

    fn over(&self, now: Instant) -> f32 {
        if self.held {
            self.over
        } else {
            self.over * (-self.elapsed(now) / BOUNCE).exp()
        }
    }

    // from where it shows now, on to `goal`
    fn head(&mut self, goal: f32, tau: f32, now: Instant) {
        let shown = self.goal - self.lag(now);
        let over = self.over(now);

        self.lag = goal - shown;
        self.goal = goal;
        self.tau = tau;
        self.over = over;
        self.since = Some(now);
    }

    // where it shows, and whether it has yet to arrive
    fn show(&mut self, goal: f32, now: Instant) -> (f32, bool) {
        if goal == 0.0 && !self.held && self.elapsed(now) > FORGOTTEN && self.goal != 0.0 {
            *self = State::default();
        }

        if goal != self.goal {
            self.head(goal, GLIDE, now);
        }

        let lag = self.lag(now);
        let over = self.over(now);
        let moving = lag.abs() > 0.5 || (!self.held && over.abs() > 0.5);

        if !moving {
            self.lag = 0.0;

            if !self.held {
                self.over = 0.0;
            }
        }

        (self.goal - self.lag(now) + self.over(now), moving)
    }

    // the goal a scroll leaves a list at, `most` the farthest it goes
    fn scroll(
        &mut self,
        offset: f32,
        most: f32,
        step: f32,
        scroll: Scroll,
        still: bool,
        now: Instant,
    ) -> f32 {
        let offset = offset.clamp(0.0, most);

        if !scroll.finger || still {
            let step = if scroll.finger { PIXELS_PER_LINE } else { step };
            let goal = (offset + scroll.y * step).clamp(0.0, most);

            self.held = false;
            self.moves.clear();
            self.head(goal, if still { 0.0 } else { GLIDE }, now);

            return goal;
        }

        let by = scroll.y * PIXELS_PER_LINE;
        let pulled = if self.held { self.over } else { 0.0 };
        // past an end, the finger first takes back what it pulled
        let wanted = offset + pulled / RESIST + by;
        let goal = wanted.clamp(0.0, most);

        self.head(goal, 0.0, now);
        self.lag = 0.0;
        self.over = ((wanted - goal) * RESIST).clamp(-PULL, PULL);
        self.held = true;
        self.moves
            .retain(|(at, _)| now.duration_since(*at).as_secs_f32() < RECENT);
        self.moves.push((now, by));

        goal
    }

    // the finger left: the goal the flick coasts to
    fn release(&mut self, offset: f32, most: f32, now: Instant) -> f32 {
        let offset = offset.clamp(0.0, most);

        if !self.held {
            return offset;
        }

        self.over = self.over(now);
        self.since = Some(now);
        self.held = false;
        self.moves
            .retain(|(at, _)| now.duration_since(*at).as_secs_f32() < RECENT);

        let moved: f32 = self.moves.iter().map(|(_, by)| by).sum();
        let speed = moved / RECENT;
        let wanted = offset + speed * COAST;
        let goal = wanted.clamp(0.0, most);

        self.moves.clear();
        self.head(goal, COAST, now);

        // a flick into an end carries a little past it
        if wanted != goal && self.over == 0.0 {
            self.over = ((wanted - goal) * 0.08).clamp(-PULL / 2.0, PULL / 2.0);
        }

        goal
    }
}

static LISTS: LazyLock<Mutex<HashMap<&'static str, State>>> = LazyLock::new(Mutex::default);

fn with<T>(list: &'static str, f: impl FnOnce(&mut State) -> T) -> T {
    f(LISTS.locked().entry(list).or_default())
}

// where `list` shows while it is meant to be at `goal`; read in the view
pub fn shown(list: &'static str, goal: f32) -> f32 {
    let (at, moving) = with(list, |state| state.show(goal, Instant::now()));

    if moving {
        request_frame();
    }

    at
}

/*
 * where a scroll leaves `list`, to keep as its offset: a wheel moves it `step` a line, a finger as
 * far as the finger moved, and none is the finger leaving the touchpad, which lets a flick coast
 */
pub fn moved(list: &'static str, offset: f32, most: f32, step: f32, scroll: Option<Scroll>) -> f32 {
    let still = config::get().island.motion == Mode::Reduced;
    let now = Instant::now();

    with(list, |state| match scroll {
        Some(scroll) => state.scroll(offset, most, step, scroll, still, now),
        None => state.release(offset, most, now),
    })
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn finger(lines: f32) -> Scroll {
        Scroll {
            y: lines,
            finger: true,
            ..Scroll::default()
        }
    }

    #[test]
    fn a_finger_moves_it_as_far_as_it_moves_and_no_farther_than_the_end() {
        let mut list = State::default();
        let now = Instant::now();

        assert_eq!(list.scroll(0.0, 100.0, 40.0, finger(2.0), false, now), 30.0);
        assert_eq!(list.show(30.0, now).0, 30.0);
        assert_eq!(
            list.scroll(30.0, 100.0, 40.0, finger(20.0), false, now),
            100.0
        );
        assert!(list.show(100.0, now).0 > 100.0);
    }

    #[test]
    fn a_flick_coasts_within_the_ends_and_comes_to_rest() {
        let mut list = State::default();
        let now = Instant::now();
        let offset = list.scroll(0.0, 1000.0, 40.0, finger(2.0), false, now);
        let goal = list.release(offset, 1000.0, now);

        assert!(goal > offset && goal <= 1000.0);
        assert!(list.show(goal, now).1);
        assert_eq!(list.show(goal, now + Duration::from_secs(4)), (goal, false));
    }

    #[test]
    fn past_an_end_it_springs_back() {
        let mut list = State::default();
        let now = Instant::now();
        let offset = list.scroll(0.0, 100.0, 40.0, finger(-4.0), false, now);

        assert_eq!(offset, 0.0);
        assert!(list.show(0.0, now).0 < 0.0);

        list.release(offset, 100.0, now);

        assert_eq!(list.show(0.0, now + Duration::from_secs(2)), (0.0, false));
    }

    #[test]
    fn with_reduced_motion_it_only_jumps() {
        let mut list = State::default();
        let now = Instant::now();
        let goal = list.scroll(0.0, 100.0, 40.0, finger(2.0), true, now);

        assert_eq!(list.show(goal, now), (goal, false));
        assert_eq!(list.release(goal, 100.0, now), goal);
    }
}
