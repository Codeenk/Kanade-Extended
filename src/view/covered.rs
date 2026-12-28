//! Whether a fullscreen window covers the Island, and when it shows over one.

use std::collections::{BTreeSet, HashMap};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use kanade_runtime::service::Service;
use kanade_runtime::{Monitor, MutexExt};

use crate::island::activity::{Activity, Id, Lifetime, Priority};
use crate::sources::fullscreen;

// Dedicated wake signal so a finished 6s ongoing-alert flash redraws only the Island view once.
struct FlashWake;

impl Service for FlashWake {
    fn new() -> Self {
        Self
    }

    fn listen() {}
}

// How long a newly-posted persistent Ongoing/Actionable alert (e.g. Low Battery, Reminder,
// Recording start) flashes over a fullscreen window before hiding cleanly.
pub(super) const ONGOING_ALERT_FLASH: Duration = Duration::from_secs(6);

// the monitors whose Island shows over a fullscreen window, or morphs back to hide there again
static RAISED: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

// tracks per-monitor flash deadlines for persistent Ongoing/Actionable alerts
static FLASH: Mutex<Option<FlashTracker>> = Mutex::new(None);

#[derive(Debug, Default)]
struct FlashTracker {
    // keyed by monitor -> (activity id, priority) -> flash deadline (None if already shown before fullscreen)
    seen: HashMap<String, HashMap<(Id, Priority), Option<Instant>>>,
}

impl FlashTracker {
    /*
     * Decides whether `primary` should raise the Island over a fullscreen window.
     * Returns `(wanted, wake_after)` where `wake_after` schedules a one-shot hide when an ongoing
     * alert flash expires.
     */
    fn evaluate(
        &mut self,
        monitor: &str,
        primary: Option<&Activity>,
        covered: bool,
        floats: bool,
        now: Instant,
    ) -> (bool, Option<Duration>) {
        let entry = self.seen.entry(monitor.to_owned()).or_default();

        let Some(activity) = primary else {
            entry.clear();
            return (false, None);
        };

        let priority = activity.priority();
        let key = (activity.id().clone(), priority);
        // Prune keys that are no longer primary so re-posting/re-escalating triggers a fresh flash.
        entry.retain(|existing, _| existing == &key);

        let is_transient = matches!(activity.lifetime(), Lifetime::Transient(_));

        match priority {
            // Feedback OSD (volume, brightness, keyboard backlight, mode, layout)
            Priority::Feedback => (covered && is_transient && !floats, None),
            // Critical alerts (critical battery, session countdown, ringing timer): always show while active
            Priority::Critical => (covered, None),
            // Actionable & Ongoing alerts (low battery, reminders, recording, failed/saved notices)
            Priority::Actionable | Priority::Ongoing => {
                if is_transient {
                    return (covered, None);
                }

                if !covered {
                    // Seen while uncovered: mark already shown so entering fullscreen later won't re-flash it.
                    entry.insert(key, None);
                    return (false, None);
                }

                match entry.get(&key).copied() {
                    Some(Some(deadline)) => {
                        if now < deadline {
                            (true, None)
                        } else {
                            (false, None)
                        }
                    }
                    Some(None) => (false, None),
                    None => {
                        let deadline = now + ONGOING_ALERT_FLASH;
                        entry.insert(key, Some(deadline));
                        (true, Some(ONGOING_ALERT_FLASH))
                    }
                }
            }
            // Background media, workspace glance, and passive activities stay hidden over fullscreen.
            Priority::Media | Priority::Glance | Priority::Passive => (false, None),
        }
    }
}

/*
 * Returns whether the Island should reveal over a fullscreen window for `primary` (OSD, battery
 * low/critical, reminders, session countdowns, transient alerts). Schedules a single one-shot
 * wakeup when a persistent alert flash finishes so the Island hides with zero idle polling.
 */
pub(super) fn alert_wanted(
    monitor: &str,
    primary: Option<&Activity>,
    covered: bool,
    floats: bool,
    now: Instant,
) -> bool {
    let (wanted, wake_after) = {
        let mut guard = FLASH.locked();
        let tracker = guard.get_or_insert_with(FlashTracker::default);
        tracker.evaluate(monitor, primary, covered, floats, now)
    };

    if let Some(delay) = wake_after {
        // Subscribe this window so the one-shot write below wakes it to hide after the flash.
        drop(FlashWake::read());
        thread::spawn(move || {
            thread::sleep(delay);
            drop(FlashWake::write());
        });
    } else if wanted
        && matches!(
            primary.map(Activity::priority),
            Some(Priority::Ongoing | Priority::Actionable)
        )
    {
        drop(FlashWake::read());
    }

    wanted
}

/*
 * whether a fullscreen window covers the Top layer on `monitor`, where the Dock and Banners sit and
 * the Island unless raised; none in niri's overview, which draws the Top layer over every window
 */
pub fn covered(monitor: &Monitor, overview: impl FnOnce() -> bool) -> bool {
    // the Island read only under a fullscreen window, so a view that need not never redraws for it
    fullscreen::covers(monitor) && !overview()
}

/*
 * whether the Island shows over a fullscreen window: from when it is wanted, until the morph back
 * comes to rest, so it hides there whole rather than cut off mid-morph
 */
pub(super) fn raise(monitor: &str, wanted: bool, settled: bool) -> bool {
    let mut raised = RAISED.locked();

    if wanted {
        raised.insert(monitor.to_owned());
        true
    } else if settled {
        raised.remove(monitor);
        false
    } else {
        raised.contains(monitor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::island::activity::{Interrupt, Kind, Scope};

    fn make(kind: Kind, key: &str, priority: Priority, lifetime: Lifetime) -> Activity {
        Activity::new(Id::new(kind, key), priority, lifetime, Scope::Global, Interrupt::None)
            .expect("valid activity")
    }

    #[test]
    fn feedback_transient_raises_over_fullscreen_unless_floated() {
        let mut tracker = FlashTracker::default();
        let vol = make(
            Kind::Volume,
            "osd",
            Priority::Feedback,
            Lifetime::Transient(Duration::from_secs(2)),
        );
        let t0 = Instant::now();

        assert_eq!(tracker.evaluate("eDP-1", Some(&vol), true, false, t0), (true, None));
        assert_eq!(tracker.evaluate("eDP-1", Some(&vol), true, true, t0), (false, None));
        assert_eq!(tracker.evaluate("eDP-1", Some(&vol), false, false, t0), (false, None));
    }

    #[test]
    fn transient_alerts_raise_over_fullscreen() {
        let mut tracker = FlashTracker::default();
        let rec = make(
            Kind::Recording,
            "saved",
            Priority::Actionable,
            Lifetime::Transient(Duration::from_secs(4)),
        );
        let t0 = Instant::now();

        assert_eq!(tracker.evaluate("eDP-1", Some(&rec), true, false, t0), (true, None));
    }

    #[test]
    fn critical_persistent_stays_raised_until_resolved() {
        let mut tracker = FlashTracker::default();
        let crit = make(Kind::Battery, "bat", Priority::Critical, Lifetime::Persistent);
        let t0 = Instant::now();

        assert_eq!(tracker.evaluate("eDP-1", Some(&crit), true, false, t0), (true, None));
        assert_eq!(
            tracker.evaluate("eDP-1", Some(&crit), true, false, t0 + Duration::from_secs(120)),
            (true, None)
        );
    }

    #[test]
    fn ongoing_persistent_flashes_once_then_hides_and_escalates_on_critical() {
        let mut tracker = FlashTracker::default();
        let low = make(Kind::Battery, "bat", Priority::Ongoing, Lifetime::Persistent);
        let crit = make(Kind::Battery, "bat", Priority::Critical, Lifetime::Persistent);
        let t0 = Instant::now();

        // First seen while fullscreen -> flashes for ONGOING_ALERT_FLASH
        assert_eq!(
            tracker.evaluate("eDP-1", Some(&low), true, false, t0),
            (true, Some(ONGOING_ALERT_FLASH))
        );
        // Still within flash window -> stays raised without spawning another timer
        assert_eq!(
            tracker.evaluate("eDP-1", Some(&low), true, false, t0 + Duration::from_secs(2)),
            (true, None)
        );
        // Flash expired -> hides cleanly
        assert_eq!(
            tracker.evaluate("eDP-1", Some(&low), true, false, t0 + ONGOING_ALERT_FLASH),
            (false, None)
        );
        // Escalates to critical -> raises immediately and stays up
        assert_eq!(
            tracker.evaluate("eDP-1", Some(&crit), true, false, t0 + Duration::from_secs(10)),
            (true, None)
        );
    }

    #[test]
    fn ongoing_seen_before_fullscreen_does_not_reflash_when_entering_fullscreen() {
        let mut tracker = FlashTracker::default();
        let low = make(Kind::Battery, "bat", Priority::Ongoing, Lifetime::Persistent);
        let t0 = Instant::now();

        assert_eq!(tracker.evaluate("eDP-1", Some(&low), false, false, t0), (false, None));
        assert_eq!(
            tracker.evaluate("eDP-1", Some(&low), true, false, t0 + Duration::from_secs(5)),
            (false, None)
        );
    }

    #[test]
    fn media_glance_and_passive_never_raise_over_fullscreen() {
        let mut tracker = FlashTracker::default();
        let t0 = Instant::now();
        for (kind, prio) in [
            (Kind::Media, Priority::Media),
            (Kind::Workspace, Priority::Glance),
            (Kind::Network, Priority::Passive),
        ] {
            let act = make(kind, "k", prio, Lifetime::Persistent);
            assert_eq!(tracker.evaluate("eDP-1", Some(&act), true, false, t0), (false, None));
        }
    }

    #[test]
    fn raise_holds_until_settled_after_alert_ends() {
        assert!(raise("test-mon", true, true));
        assert!(raise("test-mon", false, false));
        assert!(!raise("test-mon", false, true));
    }
}
