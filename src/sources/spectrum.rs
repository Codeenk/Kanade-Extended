//! The audio-reactive visualizer (`media.visualizer = "audio"`, ADR 0056): the bars of what the
//! default sink plays, from the sink's monitor over libpulse, which PipeWire serves. It is drawn,
//! not heard, and kept nowhere. The monitor's stream is linked from an `Audio/Sink` node, so the
//! privacy indicator, which counts a stream linked from a microphone or camera, never lights for it
//! (`privacy.rs`).
//!
//! It listens only on demand. The visualizer asks (`want`) each time it draws; once the last ask
//! is older than `LAPSE` the stream is closed, so it stops when the media is paused, the
//! visualizer is not on screen or the setting changed, and a still island draws no frame. Its
//! thread starts on the first ask. Without a sound server the view falls back to the synthetic
//! bars, and the server is tried again after `RETRY`.

use std::f32::consts::TAU;
use std::sync::{Condvar, Mutex, Once};
use std::time::{Duration, Instant};

use kanade_runtime::{MutexExt, service::Service};
use libpulse_binding::context::{Context, FlagSet, State};
use libpulse_binding::def::BufferAttr;
use libpulse_binding::mainloop::standard::Mainloop;
use libpulse_binding::sample::{Format, Spec};
use libpulse_binding::stream::{self, PeekResult, Stream};
use libpulse_binding::time::MicroSeconds;

use crate::supervise;

// how many bars it gives, so how many the visualizer draws
pub const BARS: usize = 4;

// each bar at most this
pub const PEAK: u8 = 100;

// how long without an ask before the stream closes: a frame draws every 33 ms while bars move
const LAPSE: Duration = Duration::from_millis(1500);

// how long a sound server that could not be heard is left alone before the next ask tries again
const RETRY: Duration = Duration::from_secs(30);

// mono samples a second, enough for every band below
const RATE: u32 = 16_000;

// samples a frame of bars is read from, 32 ms of them, so about 30 frames a second
const WINDOW: usize = 512;

// the frequencies each bar listens at, bass to treble
const BANDS: [[f32; 3]; BARS] = [
    [62.5, 125.0, 187.5],
    [312.5, 500.0, 812.5],
    [1250.0, 1875.0, 2500.0],
    [3500.0, 5000.0, 6500.0],
];

// the quietest a full bar is taken to be, so near silence stays flat
const FLOOR: f32 = 0.02;

// unchanged bars are published again after this, well inside `LAPSE`
const HEARTBEAT: Duration = Duration::from_millis(500);

/*
 * whether `new` is worth publishing over `old`, published `since` ago. Unchanged ones, as silence
 * gives, redraw nothing but now and then: a view that shows them asks for cava again as it draws,
 * and one never redrawn would let the stream close and reopen for good
 */
fn republish(old: Option<[u8; BARS]>, new: [u8; BARS], since: Duration) -> bool {
    old != Some(new) || since >= HEARTBEAT
}

// turns windows of samples into bars, holding what one window leaves for the next
struct Analyser {
    // the loudest heard lately, which a full bar stands for, so quiet music still moves
    peak: f32,

    bars: [f32; BARS],
}

impl Default for Analyser {
    fn default() -> Self {
        Analyser {
            peak: FLOOR,
            bars: [0.0; BARS],
        }
    }
}

impl Analyser {
    fn frame(&mut self, samples: &[i16; WINDOW]) -> [u8; BARS] {
        let loud = BANDS.map(|band| {
            band.into_iter()
                .map(|frequency| level(samples, frequency))
                .fold(0.0, f32::max)
        });
        let now = loud.into_iter().fold(0.0, f32::max);
        self.peak = (self.peak * 0.995).max(now).max(FLOOR);

        std::array::from_fn(|at| {
            // up at once, down gently
            self.bars[at] = (loud[at] / self.peak).max(self.bars[at] * 0.75);
            (self.bars[at] * f32::from(PEAK)).round().min(f32::from(PEAK)) as u8
        })
    }
}

// how loud `samples` are at `frequency`, 1 a full-scale sine: Goertzel under a Hann window
fn level(samples: &[i16; WINDOW], frequency: f32) -> f32 {
    let step = TAU * frequency / RATE as f32;
    let coefficient = 2.0 * step.cos();
    let (mut last, mut before) = (0.0_f32, 0.0_f32);

    for (at, &sample) in samples.iter().enumerate() {
        let hann = 0.5 - 0.5 * (TAU * at as f32 / WINDOW as f32).cos();
        let value = f32::from(sample) / 32768.0 * hann + coefficient * last - before;
        before = last;
        last = value;
    }

    let power = last * last + before * before - coefficient * last * before;

    power.max(0.0).sqrt() * 4.0 / WINDOW as f32
}

// the latest bars, as far as cava gave them
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Spectrum {
    // none while cava gives nothing, so the view draws the synthetic bars
    pub bars: Option<[u8; BARS]>,
}

impl Service for Spectrum {
    fn new() -> Self {
        Spectrum::default()
    }

    fn listen() {}
}

#[derive(Default)]
struct Demand {
    // when the visualizer last drew and asked
    asked: Option<Instant>,

    // the worker listens, so an ask need not wake it
    running: bool,

    // the sound server could not be heard, until then asks are not tried
    unavailable: Option<Instant>,
}

static DEMAND: Mutex<Demand> = Mutex::new(Demand {
    asked: None,
    running: false,
    unavailable: None,
});
static ASKED: Condvar = Condvar::new();
static STARTED: Once = Once::new();

/*
 * the visualizer draws and wants bars: starts its thread the first time, then wakes it if
 * it is not listening. Call it from the view; it never waits on the sound
 */
pub fn want() {
    // a view under test draws the bars it is given and hears nothing
    if cfg!(test) {
        return;
    }

    STARTED.call_once(|| supervise::spawn("spectrum", follow));

    let now = Instant::now();
    let mut demand = DEMAND.locked();

    demand.asked = Some(now);

    if !demand.running && !holds_off(&demand, now) {
        ASKED.notify_one();
    }
}

// the sound could not be heard lately, so asks leave it be until `RETRY` has passed
fn holds_off(demand: &Demand, now: Instant) -> bool {
    demand.unavailable.is_some_and(|until| now < until)
}

// the bars to draw, none while there are none
pub fn bars() -> Option<[u8; BARS]> {
    Spectrum::read().bars
}

// whether the last ask is recent
fn wanted(demand: &Demand) -> bool {
    demand.asked.is_some_and(|asked| asked.elapsed() < LAPSE)
}

// whether it should listen now and does not
fn startable(demand: &Demand) -> bool {
    wanted(demand) && !demand.running && !holds_off(demand, Instant::now())
}

/*
 * the thread's body, for good: waits for an ask, listens while they keep coming, then waits
 * again. It lives as long as Kanade
 */
fn follow() {
    loop {
        {
            let mut demand = ASKED
                .wait_while(DEMAND.locked(), |demand| !startable(demand))
                .unwrap_or_else(std::sync::PoisonError::into_inner);

            demand.running = true;
        }

        let outcome = listen();

        {
            let mut demand = DEMAND.locked();

            demand.running = false;

            if let Err(why) = &outcome {
                // said once per try, which is once per `RETRY` at most
                eprintln!("kanade: visualizer: {why}, drawing the synthetic bars");
                demand.unavailable = Some(Instant::now() + RETRY);
            }
        }

        let mut spectrum = Spectrum::write();

        spectrum.bars = None;
        spectrum.quiet();
    }
}

// reads the default sink's monitor until the asks lapse, or says why it cannot
fn listen() -> Result<(), &'static str> {
    // made first so dropped last: the context and stream use it until they are gone
    let mut mainloop = Mainloop::new().ok_or("no PulseAudio main loop")?;
    let mut context =
        Context::new(&mainloop, "kanade visualizer").ok_or("no PulseAudio context")?;
    context
        .connect(None, FlagSet::NOAUTOSPAWN, None)
        .map_err(|_| "no sound server")?;

    let mut stream: Option<Stream> = None;
    let mut analyser = Analyser::default();
    let mut samples = [0_i16; WINDOW];
    let mut filled = 0;
    let mut shown = None;
    let mut published = Instant::now();
    let opened = Instant::now();

    while wanted(&DEMAND.locked()) {
        // never blocks long, so a lapse is seen with no sound coming
        mainloop
            .prepare(Some(MicroSeconds(100_000)))
            .and_then(|()| mainloop.poll())
            .and_then(|_| mainloop.dispatch())
            .map_err(|_| "the sound server's loop failed")?;

        match context.get_state() {
            State::Ready => {}
            State::Failed | State::Terminated => return Err("lost the sound server"),
            _ if opened.elapsed() > RETRY => return Err("the sound server does not answer"),
            _ => continue,
        }

        let Some(stream) = stream.as_mut() else {
            stream = Some(record(&mut context)?);
            continue;
        };

        match stream.get_state() {
            stream::State::Failed | stream::State::Terminated => {
                return Err("cannot listen to the default sink");
            }
            stream::State::Ready => {}
            _ => continue,
        }

        loop {
            match stream.peek().map_err(|_| "cannot read the sound")? {
                PeekResult::Empty => break,
                PeekResult::Hole(_) => {}
                PeekResult::Data(data) => {
                    for pair in data.as_chunks::<2>().0 {
                        samples[filled] = i16::from_ne_bytes(*pair);
                        filled += 1;

                        if filled < WINDOW {
                            continue;
                        }

                        filled = 0;
                        let bars = analyser.frame(&samples);

                        if republish(shown, bars, published.elapsed()) {
                            Spectrum::write().bars = Some(bars);
                            shown = Some(bars);
                            published = Instant::now();
                        }
                    }
                }
            }

            stream.discard().map_err(|_| "cannot read the sound")?;
        }
    }

    Ok(())
}

// a stream off the default sink's monitor, a window's worth of samples at a time
fn record(context: &mut Context) -> Result<Stream, &'static str> {
    let spec = Spec {
        format: Format::S16NE,
        channels: 1,
        rate: RATE,
    };
    let mut stream =
        Stream::new(context, "visualizer", &spec, None).ok_or("no PulseAudio stream")?;
    let attr = BufferAttr {
        maxlength: u32::MAX,
        tlength: u32::MAX,
        prebuf: u32::MAX,
        minreq: u32::MAX,
        fragsize: (WINDOW * 2) as u32,
    };

    stream
        .connect_record(
            Some("@DEFAULT_MONITOR@"),
            Some(&attr),
            stream::FlagSet::ADJUST_LATENCY,
        )
        .map_err(|_| "cannot listen to the default sink")?;

    Ok(stream)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(frequency: f32) -> [i16; WINDOW] {
        std::array::from_fn(|at| {
            ((TAU * frequency * at as f32 / RATE as f32).sin() * 16_000.0) as i16
        })
    }

    // 30 identical lines a second redrew the island for nothing, but a view never redrawn stops
    // asking and ends cava, so unchanged bars are still published now and then
    #[test]
    fn unchanged_bars_are_republished_only_often_enough_to_keep_the_listening_asked_for() {
        let bars = [1, 2, 3, 4];
        let ms = Duration::from_millis;

        assert!(republish(None, bars, ms(0)));
        assert!(republish(Some([0; BARS]), bars, ms(33)));
        assert!(!republish(Some(bars), bars, ms(33)));
        assert!(republish(Some(bars), bars, ms(500)));
        assert!(HEARTBEAT < LAPSE);
    }

    #[test]
    fn a_tone_lights_its_own_bar_most() {
        for (bar, frequency) in [125.0, 500.0, 1875.0, 5000.0].into_iter().enumerate() {
            let bars = Analyser::default().frame(&sine(frequency));

            assert_eq!(bars[bar], PEAK, "{frequency} Hz gave {bars:?}");
            for (other, &height) in bars.iter().enumerate() {
                assert!(other == bar || height < 25, "{frequency} Hz gave {bars:?}");
            }
        }
    }

    // dropping the main loop before the context using it crashed the shell as music stopped
    #[test]
    #[ignore = "needs a running sound server: cargo test -- --ignored"]
    fn it_listens_and_closes_again_without_crashing() {
        for _ in 0..3 {
            DEMAND.locked().asked = Some(Instant::now());
            assert_eq!(listen(), Ok(()));
            assert!(Spectrum::read().bars.is_some());
        }
    }

    #[test]
    fn silence_is_flat_and_a_bar_falls_gently_into_it() {
        let mut analyser = Analyser::default();
        assert_eq!(analyser.frame(&[0; WINDOW]), [0; BARS]);

        analyser.frame(&sine(125.0));
        assert_eq!(analyser.frame(&[0; WINDOW])[0], 75);

        for _ in 0..30 {
            analyser.frame(&[0; WINDOW]);
        }
        assert_eq!(analyser.frame(&[0; WINDOW]), [0; BARS]);
    }
}
