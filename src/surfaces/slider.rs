//! A level a Surface sets by a press, a drag along its bar, or the wheel: the speaker's volume on
//! Media and Controls, and the screen's brightness, the microphone's volume and an app's on
//! Controls.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::sources::brightness::Brightness;
use crate::sources::pulse::Audio;
use kanade_runtime::ui::{Role, Semantics};
use kanade_runtime::{
    Center, Cursor, End, Padding, Rectangle, Row, Scroll, Stack, Start, Text, children,
};
use kanade_runtime::{MutexExt, Widget, service::Service};

use crate::modules;
use crate::sources::audio::{self, Mixer, Node};
use crate::surfaces::Outline;
use crate::theme;

// percent per wheel line
const WHEEL: f32 = 5.0;

// a wide slider's room at each end, and its number's
const WIDE_INSET: f32 = 14.0;
const WIDE_NUMBER: f32 = 30.0;

// how long an asked level stands for the device's own
const ASKED_FOR: Duration = Duration::from_millis(300);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slider {
    Speaker,
    Brightness,
    Microphone,

    // an app playing or recording sound
    Stream(Node),
}

impl Slider {
    // the Module without which nothing reads or sets its device
    fn module(self) -> &'static str {
        match self {
            Slider::Speaker | Slider::Microphone | Slider::Stream(_) => "audio",
            Slider::Brightness => "brightness",
        }
    }

    // 0 to 100, as the device last reported it; past 100 for an app amplified
    pub fn percent(self) -> u8 {
        match self {
            Slider::Speaker => Audio::read().volume(),
            Slider::Brightness => Brightness::read().percent(),
            Slider::Microphone => Audio::read().microphone_volume(),
            Slider::Stream(node) => Mixer::read()
                .streams
                .iter()
                .find(|stream| stream.node == node)
                .map_or(0, |stream| stream.level.volume),
        }
    }

    /*
     * the level as a thick pill `width` wide, filled from the left and pressed or dragged along to
     * set it, with what it is named at its start and its number at its end
     */
    pub fn wide(
        self,
        width: f32,
        height: f32,
        percent: u8,
        muted: bool,
        label: Option<(&str, Option<&str>)>,
    ) -> Rectangle {
        let fraction = if muted {
            0.0
        } else {
            (f32::from(percent) / 100.0).min(1.0)
        };
        let roles = theme::island();
        let filled = width * fraction;
        let radius = (height / 2.0).min(TALL_RADIUS);

        let mut layers = children![Rectangle::new().width(width).height(height)];

        if filled > 0.0 {
            layers.push(Box::new(
                Rectangle::new()
                    .width(filled.max(radius))
                    .height(height)
                    .radius(radius.min(filled.max(radius) / 2.0))
                    .fill(theme::lit(roles)),
            ));
        }

        let inner = width - 2.0 * WIDE_INSET;
        let mut words: Vec<Box<dyn Widget>> = Vec::new();

        if let Some((name, detail)) = label {
            words.push(Box::new(
                Text::new(name)
                    .size(theme::text::LABEL)
                    .color(roles.on_surface)
                    .weight(theme::text::SEMIBOLD),
            ));

            if let Some(detail) = detail {
                words.push(Box::new(
                    Text::new(detail)
                        .size(theme::text::LABEL_SMALL)
                        .color(theme::faded(roles.on_surface, 0.72))
                        .weight(theme::text::MEDIUM)
                        .elide(),
                ));
            }
        }

        layers.push(Box::new(
            Rectangle::new()
                .width(width)
                .height(height)
                .padding(Padding {
                    top: 0.0,
                    right: WIDE_INSET,
                    bottom: 0.0,
                    left: WIDE_INSET,
                })
                .align_child(Start, Center)
                .child(
                    Row::new(children![
                        Rectangle::new()
                            .width(inner - WIDE_NUMBER)
                            .height(height)
                            .clip()
                            .align_child(Start, Center)
                            .child(Row::new(words).gap(6.0).align(Center)),
                        Rectangle::new()
                            .width(WIDE_NUMBER)
                            .height(height)
                            .align_child(End, Center)
                            .child(
                                Text::new(percent.to_string())
                                    .tabular()
                                    .size(theme::text::LABEL)
                                    .color(roles.on_surface)
                                    .weight(theme::text::SEMIBOLD),
                            ),
                    ])
                    .align(Center),
                ),
        ));

        Rectangle::new()
            .width(width)
            .height(height)
            .radius(radius)
            .continuous()
            .fill(roles.surface_container)
            .clip()
            .align_child(Start, Start)
            .cursor(Cursor::Pointer)
            .semantics(|| Semantics::new(Role::Slider, self.name()).level(fraction))
            .on_drag(move |point| {
                crate::view::claim();
                self.set((point.x / width * 100.0).round().clamp(0.0, 100.0) as u8);
            })
            .child(Stack::new(layers).width(width).height(height))
    }

    /*
     * the same level as a tall tile, filled from the bottom and pressed or dragged up and down, its
     * number at the foot; `ringed` draws the keyboard's ring
     */
    pub fn tall(self, width: f32, height: f32, percent: u8, muted: bool, ring: bool) -> Rectangle {
        let fraction = if muted {
            0.0
        } else {
            (f32::from(percent) / 100.0).min(1.0)
        };

        column(width, height, fraction, Some(percent))
            .border_if(ring)
            .cursor(Cursor::Pointer)
            .semantics(|| Semantics::new(Role::Slider, self.name()).level(fraction))
            .on_scroll(move |Scroll { y, .. }| self.wheel(y))
            .on_drag(move |point| {
                crate::view::claim();
                self.set(((1.0 - point.y / height) * 100.0).round().clamp(0.0, 100.0) as u8);
            })
    }

    fn name(self) -> &'static str {
        match self {
            Slider::Speaker => "volume",
            Slider::Brightness => "brightness",
            Slider::Microphone => "microphone",
            Slider::Stream(_) => "stream",
        }
    }

    // down is lower
    pub fn wheel(self, lines: f32) {
        if !modules::on(self.module()) {
            return;
        }

        let mut asked = ASKED.locked();
        let now = Instant::now();

        let (from, carry) = match asked.as_ref() {
            Some(asked) if asked.slider == self && now.duration_since(asked.at) < ASKED_FOR => {
                (asked.percent, asked.carry)
            }
            _ => (self.percent(), 0.0),
        };

        let steps = carry - lines * WHEEL;
        let whole = steps.trunc();
        let percent = (f32::from(from) + whole).clamp(0.0, f32::from(from.max(100))) as u8;

        *asked = Some(Asked {
            slider: self,
            percent,
            at: now,
            carry: steps - whole,
        });
        drop(asked);

        if percent != from {
            self.send(percent);
        }
    }

    fn set(self, percent: u8) {
        if !modules::on(self.module()) {
            return;
        }

        let mut asked = ASKED.locked();
        if let Some(asked) = asked.as_mut()
            && asked.slider == self
            && asked.percent == percent
        {
            asked.at = Instant::now();
            return;
        }

        *asked = Some(Asked {
            slider: self,
            percent,
            at: Instant::now(),
            carry: 0.0,
        });
        drop(asked);

        self.send(percent);
    }

    fn send(self, percent: u8) {
        match self {
            Slider::Speaker => Audio::set_volume(percent),
            Slider::Brightness => Brightness::set(percent),
            Slider::Microphone => Audio::set_microphone_volume(percent),
            Slider::Stream(node) => audio::ask_volume(node, percent),
        }
    }
}

// the corner of a tall slider
const TALL_RADIUS: f32 = 20.0;

// a tall slider's tile: the fill from the bottom and the number on it, none when nothing is set
pub fn column(width: f32, height: f32, fraction: f32, percent: Option<u8>) -> Rectangle {
    let roles = theme::island();
    let filled = height * fraction;

    let mut layers = children![Rectangle::new().width(width).height(height)];

    if filled > 0.0 {
        layers.push(Box::new(
            Rectangle::new()
                .width(width)
                .height(filled)
                .radius(TALL_RADIUS.min(filled / 2.0))
                .fill(theme::lit(roles))
                .translate(0.0, height - filled),
        ));
    }

    if let Some(percent) = percent {
        layers.push(Box::new(
            Rectangle::new()
                .width(width)
                .height(28.0)
                .align_child(Center, Center)
                .translate(0.0, height - 30.0)
                .child(
                    Text::new(percent.to_string())
                        .tabular()
                        .size(theme::text::LABEL)
                        .color(roles.on_surface)
                        .weight(theme::text::SEMIBOLD),
                ),
        ));
    }

    Rectangle::new()
        .width(width)
        .height(height)
        .radius(TALL_RADIUS)
        .continuous()
        .fill(roles.surface_container)
        .clip()
        .align_child(Start, Start)
        .child(Stack::new(layers).width(width).height(height))
}

/*
 * the level last asked for and when, since a device reports it only after a moment: a wheel spun
 * faster than that steps on from what it asked, not from the old level. And the part of a line
 * too small to move a percent, which a touchpad scrolls in, kept for the next one
 */
struct Asked {
    slider: Slider,
    percent: u8,
    at: Instant,
    carry: f32,
}

static ASKED: Mutex<Option<Asked>> = Mutex::new(None);
