//! The Controls Surface: tiles for Wi-Fi, Bluetooth, caffeine, Do Not Disturb, the night light,
//! Focus and, where the battery supports it, its charge limit, as `controls.tiles` orders and sizes
//! them, the speaker's volume and the screen's brightness as levels, and the power profile.
//! Each is one press or one drag, never a menu: it is not a settings app. What the machine does not
//! have, or whose daemon is not running, keeps its place, faded, says so, and does nothing. Its
//! header names the apps the privacy cluster stands for, and ends a PipeWire screen cast with Stop sharing.
//!
//! The Wi-Fi and Bluetooth switches' tiles each open a sub-surface in its place, their knobs still
//! switching them: the networks in range, to join or leave, and the password a secured one asks
//! for; or the Bluetooth devices, to pair, connect, disconnect or forget. The speaker's
//! level ends in a chevron to the Audio sub-surface: the devices to play on and record from, the
//! microphone's level and mute, and each app's level. A sub-surface goes back a level by its chevron or Escape. Every target
//! is a key away, a ring on the one the arrows reach (`focus`). The pencil in the header arranges
//! the tiles (`arrange`): move, resize, hide or bring back, saved by Done.

use std::cmp::Reverse;
use std::collections::BTreeSet;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

use crate::sources::brightness::Brightness;
use crate::sources::media::{self, Control};
use crate::sources::playback::Playback;
use crate::sources::pulse::Audio;
use kanade_runtime::service::{self, Service};
use kanade_runtime::ui::{Role, Semantics};
use kanade_runtime::{
    Center, Color, Column, Cursor, End, Key, Padding, Parent, Rectangle, Row, Scroll, SpaceBetween,
    Stack, Start, Text, Widget, children, request_frame,
};

use self::focus::{Act, At, Focus, Subsurface, power_leaves};
use super::slider::Slider;
use super::{Outline, store};
use crate::clock;
use crate::cluster;
use crate::config::{self, NightMode};
use crate::icon::Icon;
use crate::island::activity::{Ending, Leave, Uplink};
use crate::island::geometry;
use crate::island::presentation::{Presentation, Surface};
use crate::island::service::IslandService;
use crate::later::Later;
use crate::modules;
use crate::sources::audio::{self as sound, Direction, Mixer, Switching};
use crate::sources::battery::{BatteryLevel, Remaining};
use crate::sources::bluetooth::{self as bluez, Adapter, Prompt, Request};
use crate::sources::caffeine;
use crate::sources::charge_limit::{self, ChargeLimit};
use crate::sources::focus as quiet;
use crate::sources::network::{Connectivity, set_wifi};
use crate::sources::night_light::{self, Shade};
use crate::sources::niri::Target;
use crate::sources::notifications::{self, Daemon, Notification, Notifications, Urgency, timed};
use crate::sources::power::{self, Profile, Profiles};
use crate::sources::privacy::{self, Privacy};
use crate::sources::session;
use crate::sources::system::Radio;
use crate::sources::wifi::{self as wireless, Failure, Join, Link, Networks, Security};
use crate::theme::space::{INSET, TARGET};
use crate::theme::{self, DISABLED, radius};
use crate::tiles::{self, Placed, Tile};
use crate::view::{self, bar, rise};

mod arrange;
mod audio;
mod bluetooth;
mod focus;
pub(super) mod list;
mod wifi;

// the content's width, which every row fills
const WIDTH: f32 = geometry::CONTROLS.width - 2.0 * INSET;

const HEADER: f32 = 26.0;
const GAP: f32 = 8.0;

// the Stop sharing pill
const STOP: f32 = 96.0;

// shared Bento card geometry
const CARD_RADIUS: f32 = 18.0;
const PILL_RADIUS: f32 = 15.0;
const RADIO_H: f32 = 52.0;

// a switch / quick toggle
const SWITCH: f32 = 48.0;
const SWITCH_GAP: f32 = 8.0;
const KNOB: f32 = 34.0;
const KNOB_INSET: f32 = (RADIO_H - KNOB) / 2.0;

// room around the knob for the ring, which would not show on a filled knob
const HALO: f32 = 4.0;

const ICON_GAP: f32 = 10.0;
const LEVEL_GAP: f32 = 10.0;

// room for "100"
const NUMBER: f32 = 30.0;

// embedded media card
const MEDIA_IDLE_H: f32 = 44.0;
const MEDIA_PLAYING_H: f32 = 90.0;

// unified sliders + profiles Bento card
const CARD_PAD: f32 = 12.0;
const CARD_INNER: f32 = WIDTH - 2.0 * CARD_PAD;

// the power profiles' track, their segments a target high inside it
const TRACK: f32 = 30.0;
const TRACK_INSET: f32 = 3.0;
const TRACK_SEG_H: f32 = TRACK - 2.0 * TRACK_INSET;
const SYSTEM_CARD_H: f32 = 2.0 * CARD_PAD + 2.0 * TARGET + 1.0 + TRACK + 3.0 * LEVEL_GAP;

// the power controls row
const POWER_HEIGHT: f32 = 46.0;
const POWER_GAP: f32 = 6.0;
const CONFIRM_TIMEOUT: Duration = Duration::from_secs(4);

// the embedded notification viewer
const NOTIF_HEADER_H: f32 = 24.0;
const NOTIF_EMPTY_H: f32 = 46.0;
const NOTIF_ROW_H: f32 = 74.0;
const NOTIF_ROW_GAP: f32 = 6.0;
const NOTIF_LIST_MAX: f32 = 228.0;
const NOTIF_WHEEL: f32 = 36.0;

static ARMED_POWER: Mutex<Option<(Ending, Instant)>> = Mutex::new(None);

fn hairline() -> Color {
    theme::faded(theme::island().on_surface, 0.08)
}

fn active_hairline(accent: Color) -> Color {
    theme::faded(accent, 0.30)
}

fn tinted_card(accent: Color, strength: f32) -> Color {
    theme::over(
        theme::faded(accent, strength),
        theme::island().surface_container,
    )
}

fn contrast_ink(bg: Color) -> Color {
    let roles = theme::island();
    if theme::contrast(bg, roles.on_primary) >= theme::contrast(bg, roles.on_surface) {
        roles.on_primary
    } else {
        roles.on_surface
    }
}

/*
 * the top level, or the sub-surface entered from it. `visit`, `held` and `dnd` are the view's own
 * read of IslandService, so this never reads it again; `dnd` is none while the notifications Module
 * is off, since nothing heeds it then. `open` says the Surface is open rather than fading out, so
 * only then does the ring show
 */
pub fn surface(
    monitor: &str,
    open: bool,
    visit: u64,
    held: bool,
    dnd: Option<bool>,
    now: Instant,
) -> Rectangle {
    if open && modules::on("media") {
        media::watch();
    }

    let shape = geometry::CONTROLS_EXPANDED;
    let focus = Focus::read().of(visit, held);

    let grid = targets(&focus);
    let focus = settled(focus, &grid);
    let ring = open.then(|| focus.ring(&grid)).flatten();

    let content = match &focus.sub {
        None => Column::new(children![
            rise(0, header(monitor, ring.as_ref())),
            rise(1, primary_radios(ring.as_ref())),
            rise(2, quick_toggles(monitor, dnd, ring.as_ref())),
            rise(3, embedded_media(ring.as_ref(), now)),
            rise(4, system_card(ring.as_ref())),
            rise(5, power_controls(ring.as_ref(), now)),
            rise(6, embedded_notifications(focus.notif_offset, ring.as_ref()))
        ])
        .width(WIDTH)
        .gap(GAP),
        Some(Subsurface::Wifi) => wifi::networks(
            Connectivity::read().wifi,
            &Networks::read(),
            &Join::read(),
            focus.offset,
            ring.as_ref(),
        ),
        Some(Subsurface::Password { ssid, secret }) => {
            wifi::password(ssid, secret, Join::read().failed(ssid))
        }
        Some(Subsurface::Bluetooth) => {
            let prompt = Prompt::read();

            // a PIN is typed, so no ring shows on its row
            let ring = match *prompt {
                Prompt::Pin { .. } => None,
                _ => ring.as_ref(),
            };

            bluetooth::devices(
                &Adapter::read(),
                &Request::read(),
                &prompt,
                focus.offset,
                ring,
            )
        }
        Some(Subsurface::Audio) => {
            audio::sound(&mixer(), *Switching::read(), focus.offset, ring.as_ref())
        }
        Some(Subsurface::Arrange { draft, chosen }) => arrange::view(draft, *chosen, ring.as_ref()),
    };

    let body_height = if focus.sub.is_some() {
        geometry::CONTROLS.height
    } else {
        shape.height
    };

    Rectangle::new()
        .width(shape.width)
        .height(body_height)
        .padding(INSET)
        .align_child(Start, Start)
        .child(content)
}

// every target of `focus`'s level, read now
fn targets(focus: &Focus) -> Vec<Vec<(At, f32)>> {
    let has_media = modules::on("media") && Playback::read().shown.is_some();
    let has_lock = modules::on("lock");
    let has_notifs = modules::on("notifications")
        && *Daemon::read() == Daemon::Running
        && !Notifications::read().list().is_empty();
    focus.grid(
        rows(focus.sub.as_ref()),
        sharing().is_some(),
        has_media,
        has_lock,
        has_notifs,
    )
}

/*
 * the sessions of the casts the header can stop, none while it does not name casts or no PipeWire
 * one runs; a wlr-screencopy cast, like a recording or Kanade's own capture, cannot be stopped
 */
fn sharing() -> Option<BTreeSet<u64>> {
    let named = modules::on("privacy") && cluster::on();

    named
        .then(|| Privacy::read().sessions.clone())
        .filter(|sessions| !sessions.is_empty())
}

/*
 * whether a tile has a place now: Focus needs its Module, the charge limit a battery that supports
 * it. The rest keep their place, faded, when they cannot act
 */
#[allow(dead_code)]
fn visible(tile: Tile) -> bool {
    match tile {
        Tile::Focus => modules::on("focus"),
        Tile::ChargeLimit => charge_limit().is_some(),
        Tile::PowerProfile => modules::on("power"),
        _ => true,
    }
}

// the tiles that show, in the rows `controls.tiles` packs them into
#[allow(dead_code)]
fn layout() -> Vec<Vec<Placed>> {
    let list: Vec<Placed> = config::get()
        .tiles
        .iter()
        .copied()
        .filter(|placed| visible(placed.tile))
        .collect();

    tiles::rows(&list)
}

// the targets of the symmetrical top-level tiles: Row 1 (50/50 Wi-Fi + Bluetooth), Row 2 (4 quick toggles)
fn tile_rows() -> Vec<Vec<(At, f32)>> {
    let radio_w = (WIDTH - SWITCH_GAP) / 2.0;
    let wifi_knob = (KNOB_INSET + KNOB / 2.0) / WIDTH;
    let wifi_body = ((KNOB_INSET + KNOB + radio_w) / 2.0) / WIDTH;
    let bt_left = radio_w + SWITCH_GAP;
    let bt_knob = (bt_left + KNOB_INSET + KNOB / 2.0) / WIDTH;
    let bt_body = (bt_left + (KNOB_INSET + KNOB + radio_w) / 2.0) / WIDTH;

    vec![
        vec![
            (At::WifiSwitch, wifi_knob),
            (At::Wifi, wifi_body),
            (At::BluetoothSwitch, bt_knob),
            (At::Bluetooth, bt_body),
        ],
        vec![
            (At::Caffeine, 0.125),
            (At::Dnd, 0.375),
            (At::NightLight, 0.625),
            (At::Capture, 0.875),
        ],
    ]
}

// what the ring is on for a tile that is one target
#[allow(dead_code)]
fn target(tile: Tile) -> At {
    match tile {
        Tile::Wifi => At::Wifi,
        Tile::Bluetooth => At::Bluetooth,
        Tile::Caffeine => At::Caffeine,
        Tile::Dnd => At::Dnd,
        Tile::NightLight => At::NightLight,
        Tile::Focus => At::Focus,
        Tile::ChargeLimit => At::ChargeLimit,
        Tile::PowerProfile => At::PowerProfile,
    }
}

// the icon a tile has, on the Surface and in its arrangement
fn icon(tile: Tile) -> Icon {
    match tile {
        Tile::Wifi => Icon::Wifi,
        Tile::Bluetooth => Icon::Bluetooth,
        Tile::Caffeine => Icon::Cup,
        Tile::Dnd => Icon::Moon,
        Tile::NightLight => Icon::Sunset,
        Tile::Focus => Icon::Focus,
        Tile::ChargeLimit => Icon::BatteryLimit,
        Tile::PowerProfile => Icon::Bolt,
    }
}

// the targets a listing sub-surface lists under its header, or the tiles', read now
fn rows(sub: Option<&Subsurface>) -> Vec<Vec<(At, f32)>> {
    match sub {
        None => tile_rows(),
        Some(Subsurface::Wifi) => wifi::rows(Connectivity::read().wifi, &Networks::read()),
        Some(Subsurface::Bluetooth) => bluetooth::rows(&Adapter::read(), &Prompt::read()),
        Some(Subsurface::Audio) => audio::rows(&mixer()),
        Some(Subsurface::Arrange { draft, chosen }) => arrange::rows(draft, *chosen),
        _ => Vec::new(),
    }
}

// the devices and apps, none while `audio` is off, as nothing follows them then
fn mixer() -> Mixer {
    if modules::on("audio") {
        Mixer::read().clone()
    } else {
        Mixer::default()
    }
}

fn header(monitor: &str, ring: Option<&At>) -> Row {
    let config = config::on(monitor);
    let has_sharing = modules::on("privacy") && cluster::on() && sharing().is_some();
    let date_fmt = if has_sharing {
        "%a, %-d %b"
    } else {
        "%A, %-d %b"
    };
    let time_and_date = Row::new(children![
        Text::new(clock::now(config.clock))
            .tabular()
            .size(17.0)
            .color(theme::island().on_surface)
            .weight(theme::text::SEMIBOLD),
        Text::new("·")
            .size(theme::text::LABEL)
            .color(theme::faded(theme::island().on_surface_variant, 0.55)),
        Text::new(clock::today().format(date_fmt).to_string())
            .size(theme::text::LABEL)
            .color(theme::island().on_surface_variant)
            .weight(theme::text::MEDIUM)
    ])
    .gap(6.0)
    .align(Center);

    let mut header: Vec<Box<dyn Widget>> = vec![Box::new(time_and_date)];

    // the dots only mark a capture, so the apps behind them are named here
    if modules::on("privacy") && cluster::on() {
        header.extend(capturing(&Privacy::read(), ring == Some(&At::Stop)));
    }

    if let Some(pill) = header_battery_pill() {
        if header.len() == 1 {
            header.push(Box::new(Rectangle::new().width(Parent).height(HEADER)));
        }
        header.push(Box::new(pill));
    }

    // the pencil at the end, over the room the capture or the battery leaves
    if header.len() == 1 {
        header.push(Box::new(Rectangle::new().width(Parent).height(HEADER)));
    }

    header.push(Box::new(pencil(ring == Some(&At::Edit))));

    Row::new(header)
        .width(WIDTH)
        .height(HEADER)
        .gap(8.0)
        .align(Center)
}

fn header_battery_pill() -> Option<Rectangle> {
    if !modules::on("battery") {
        return None;
    }

    let level = *BatteryLevel::read();
    let percent = level.percent?;
    let remaining = Remaining::read().said();
    let tone = if level.charging {
        theme::island().primary
    } else {
        theme::island().on_surface_variant
    };

    let mut items: Vec<Box<dyn Widget>> = Vec::new();
    if level.charging {
        items.push(Box::new(Icon::Bolt.on(12.0, tone)));
    }
    items.push(Box::new(crate::view::status::battery_icon(16.0, percent, tone)));

    let label = match remaining {
        Some(said) => format!("{percent}% · {said}"),
        None => format!("{percent}%"),
    };
    items.push(Box::new(
        Text::new(label)
            .tabular()
            .size(11.5)
            .color(theme::island().on_surface_variant)
            .weight(theme::text::MEDIUM),
    ));

    let content_row = Row::new(items).gap(4.0).align(Center);
    let content_w = match Widget::width(&content_row) {
        kanade_runtime::Size::Fixed(w) => w,
        _ => 72.0,
    };

    Some(
        Rectangle::new()
            .width(content_w + 17.0)
            .height(24.0)
            .radius(12.0)
            .fill(theme::island().surface_container)
            .border(1.0, hairline())
            .padding(Padding {
                top: 0.0,
                right: 9.0,
                bottom: 0.0,
                left: 8.0,
            })
            .align_child(Center, Center)
            .child(content_row),
    )
}

// arranges the tiles
fn pencil(ring: bool) -> Rectangle {
    Rectangle::new()
        .width(HEADER)
        .height(HEADER)
        .radius(HEADER / 2.0)
        .fill(theme::island().surface_container)
        .border(1.0, hairline())
        .align_child(Center, Center)
        .border_if(ring)
        .cursor(Cursor::Pointer)
        .semantics(|| Semantics::new(Role::Button, "edit"))
        .on_click(super::on_left(|| {
            click(Act::Press(At::Edit));
        }))
        .child(Icon::Sliders.on(13.0, theme::island().on_surface))
}

/*
 * the cluster's glyphs, then the apps using a microphone or camera and what the screen casts
 * capture; niri cannot say who casts, so a cast is a window's or a screen's and no app's. At the
 * end Stop sharing, only while a PipeWire cast runs, `ring` saying the ring is on it
 */
fn capturing(privacy: &Privacy, ring: bool) -> Option<Box<dyn Widget>> {
    if !privacy.any() {
        return None;
    }

    let mut row = cluster::glyphs(privacy);
    let apps = privacy
        .sensors
        .iter()
        .flat_map(|sensors| sensors.apps.clone());
    let paused = if privacy.paused { " (paused)" } else { "" };
    let casts = privacy.casts.iter().filter_map(|target| match target {
        Target::Screen => Some(format!("Screen cast{paused}")),
        Target::Window => Some(format!("Window cast{paused}")),
        Target::Unknown => None,
    });
    let named: Vec<String> = apps.chain(casts).collect();

    if !named.is_empty() {
        row.push(Box::new(
            Text::new(named.join(", "))
                .size(theme::text::LABEL_SMALL)
                .color(theme::island().on_surface_variant)
                .weight(theme::text::MEDIUM)
                .elide(),
        ));
    }

    if sharing().is_some() {
        row.push(Box::new(Rectangle::new().width(Parent).height(HEADER)));
        row.push(Box::new(stop(ring)));
    }

    Some(Box::new(Row::new(row).width(Parent).gap(6.0).align(Center)))
}

// the pill that stops the PipeWire casts
fn stop(ring: bool) -> Rectangle {
    Rectangle::new()
        .width(STOP)
        .height(HEADER)
        .radius(HEADER / 2.0)
        .fill(theme::island().surface_container_high)
        .align_child(Center, Center)
        .border_if(ring)
        .cursor(Cursor::Pointer)
        .semantics(|| Semantics::new(Role::Button, "stop"))
        .on_click(super::on_left(|| {
            click(Act::Press(At::Stop));
        }))
        .child(
            Text::new("Stop sharing")
                .size(theme::text::LABEL_SMALL)
                .color(theme::island().on_surface)
                .weight(theme::text::SEMIBOLD),
        )
}

/*
 * Row 1: equal 50/50 Wi-Fi (left) and Bluetooth (right) pills with chevron sub-surface navigation.
 */
fn primary_radios(ring: Option<&At>) -> Row {
    let width = (WIDTH - SWITCH_GAP) / 2.0;
    let on = |at: At| ring == Some(&at);

    let wifi_tile = switch(
        self::wifi(&Connectivity::read()),
        width,
        on(At::WifiSwitch),
        on(At::Wifi),
        Some(At::Wifi),
    );
    let bt_tile = switch(
        self::bluetooth(&Adapter::read()),
        width,
        on(At::BluetoothSwitch),
        on(At::Bluetooth),
        Some(At::Bluetooth),
    );

    Row::new(children![wifi_tile, bt_tile])
        .width(WIDTH)
        .gap(SWITCH_GAP)
}

/*
 * Row 2: full-width 4-column quick-toggle strip (Caffeine, Do Not Disturb, Night Light, Capture).
 */
fn quick_toggles(monitor: &str, dnd: Option<bool>, ring: Option<&At>) -> Row {
    let width = (WIDTH - 3.0 * SWITCH_GAP) / 4.0;
    let on = |at: At| ring == Some(&at);

    let caff = compact_toggle(
        self::caffeine(modules::on("caffeine").then(|| caffeine::newest().is_some())),
        "Caffeine",
        width,
        on(At::Caffeine),
    );
    let dnd_btn = compact_toggle(
        self::dnd(dnd),
        "DND",
        width,
        on(At::Dnd),
    );
    let night = compact_toggle(
        self::night_light(),
        "Night",
        width,
        on(At::NightLight),
    );
    let cap = capture_toggle(monitor, width, on(At::Capture));

    Row::new(children![caff, dnd_btn, night, cap])
        .width(WIDTH)
        .gap(SWITCH_GAP)
}

fn compact_toggle(item: Switch, short: &'static str, width: f32, ring: bool) -> Rectangle {
    let (fill, ink, edge) = if item.on {
        let p = theme::island().primary;
        (p, contrast_ink(p), active_hairline(p))
    } else {
        (
            theme::island().surface_container,
            theme::island().on_surface_variant,
            hairline(),
        )
    };

    let tile = Rectangle::new()
        .width(width)
        .height(SWITCH)
        .radius(PILL_RADIUS)
        .continuous()
        .fill(fill)
        .border(1.0, edge)
        .align_child(Center, Center)
        .border_if(ring)
        .semantics(|| {
            toggle(
                Role::Toggle,
                item.name,
                &item.status,
                item.on,
                item.press.is_none(),
            )
        })
        .child(
            Column::new(children![
                item.icon.on(17.0, ink),
                Text::new(short)
                    .size(11.5)
                    .color(ink)
                    .weight(theme::text::MEDIUM)
            ])
            .gap(3.0)
            .align(Center),
        );

    match item.press {
        None => tile.opacity(DISABLED),
        Some(press) => tile
            .cursor(Cursor::Pointer)
            .on_click(super::on_left(move || click_switch(press.clone()))),
    }
}

fn capture_toggle(monitor: &str, width: f32, ring: bool) -> Rectangle {
    let monitor = monitor.to_owned();
    let available = modules::on("capture");
    let tile = Rectangle::new()
        .width(width)
        .height(SWITCH)
        .radius(PILL_RADIUS)
        .continuous()
        .fill(theme::island().surface_container)
        .border(1.0, hairline())
        .align_child(Center, Center)
        .border_if(ring)
        .semantics(|| Semantics::new(Role::Button, "capture").disabled(!available))
        .child(
            Column::new(children![
                Icon::Capture.on(17.0, theme::island().on_surface_variant),
                Text::new("Capture")
                    .size(11.5)
                    .color(theme::island().on_surface_variant)
                    .weight(theme::text::MEDIUM)
            ])
            .gap(3.0)
            .align(Center),
        );

    if !available {
        return tile.opacity(DISABLED);
    }

    tile.cursor(Cursor::Pointer)
        .on_click(super::on_left(move || {
            hide();
            crate::view::open(&monitor, Surface::Capture, false);
        }))
}

fn format_duration(duration: Duration) -> String {
    let total = duration.as_secs();
    let hours = total / 3600;
    let mins = (total % 3600) / 60;
    let secs = total % 60;
    if hours > 0 {
        format!("{hours}:{mins:02}:{secs:02}")
    } else {
        format!("{mins}:{secs:02}")
    }
}

fn sleek_progress_bar(width: f32, fraction: f32, accent: Color) -> Stack {
    let height = 5.0;
    let filled = (width * fraction.clamp(0.0, 1.0)).max(if fraction > 0.0 { 5.0 } else { 0.0 });

    let track = Rectangle::new()
        .width(width)
        .height(height)
        .radius(height / 2.0)
        .fill(theme::faded(theme::island().on_surface, 0.14));

    let mut layers = children![track];
    if filled > 0.0 {
        layers.push(Box::new(
            Rectangle::new()
                .width(filled)
                .height(height)
                .radius(height / 2.0)
                .fill(accent),
        ));
    }

    Stack::new(layers).width(width).height(height)
}

/*
 * Row 3: Dynamic accent-tinted Bento Media Card wired to Kanade's MPRIS Playback state.
 */
fn embedded_media(ring: Option<&At>, now: Instant) -> Rectangle {
    let playback = if modules::on("media") {
        Playback::read().clone()
    } else {
        Playback::default()
    };

    let Some(deck) = playback.shown.as_ref() else {
        return Rectangle::new()
            .width(WIDTH)
            .height(MEDIA_IDLE_H)
            .radius(CARD_RADIUS)
            .continuous()
            .fill(theme::island().surface_container)
            .border(1.0, hairline())
            .padding(Padding {
                top: 0.0,
                right: 14.0,
                bottom: 0.0,
                left: 10.0,
            })
            .align_child(Start, Center)
            .child(
                Row::new(children![
                    Rectangle::new()
                        .width(28.0)
                        .height(28.0)
                        .radius(9.0)
                        .continuous()
                        .fill(theme::island().surface_container_high)
                        .border(1.0, hairline())
                        .align_child(Center, Center)
                        .child(Icon::Music.on(14.0, theme::island().on_surface_variant)),
                    Text::new("No media playing")
                        .size(theme::text::LABEL_SMALL)
                        .color(theme::island().on_surface_variant)
                        .weight(theme::text::MEDIUM)
                ])
                .gap(10.0)
                .align(Center),
            );
    };

    if !deck.track.settled(now) || !deck.accent.settled(now) {
        request_frame();
    }

    let track = deck.track.target();
    let accent = deck.accent.at(now);
    let inner_w = WIDTH - 2.0 * CARD_PAD;
    let art_side = 46.0;
    let transport_w = 28.0 + 34.0 + 28.0 + 10.0;
    let text_w = (inner_w - art_side - 10.0 - 10.0 - transport_w).max(80.0);

    let title_text = if track.title.is_empty() {
        "Unknown track"
    } else {
        track.title.as_str()
    };

    let mut meta_lines = children![
        Text::new(title_text)
            .size(theme::text::LABEL)
            .color(theme::island().on_surface)
            .weight(theme::text::SEMIBOLD)
            .elide()
    ];

    let artist_text = if track.artist.is_empty() {
        "Playing"
    } else {
        track.artist.as_str()
    };
    meta_lines.push(Box::new(
        Row::new(children![
            Text::new(artist_text)
                .size(theme::text::LABEL_SMALL)
                .color(theme::island().on_surface_variant)
                .weight(theme::text::MEDIUM)
                .elide(),
            crate::view::media::state(track.playing, accent, now)
        ])
        .width(text_w)
        .justify(SpaceBetween)
        .gap(6.0)
        .align(Center),
    ));

    let prev = media_btn(
        Icon::Previous,
        28.0,
        None,
        deck.can_previous.then(|| Control::Previous(deck.name.clone())),
        ring == Some(&At::MediaPrev),
    );
    let play = media_btn(
        if track.playing { Icon::Pause } else { Icon::Play },
        34.0,
        Some(accent),
        if track.playing {
            deck.can_pause.then(|| Control::Pause(deck.name.clone()))
        } else {
            deck.can_play.then(|| Control::Play(deck.name.clone()))
        },
        ring == Some(&At::MediaPlay),
    );
    let next = media_btn(
        Icon::Next,
        28.0,
        None,
        deck.can_next.then(|| Control::Next(deck.name.clone())),
        ring == Some(&At::MediaNext),
    );

    let art_frame = Stack::new(children![
        crate::view::media::art(track, art_side, 11.0),
        Rectangle::new()
            .width(art_side)
            .height(art_side)
            .radius(11.0)
            .continuous()
            .border(1.0, hairline())
    ])
    .width(art_side)
    .height(art_side);

    let top_row = Row::new(children![
        art_frame,
        Column::new(meta_lines).width(text_w).gap(3.0),
        Row::new(children![prev, play, next]).gap(5.0).align(Center),
    ])
    .width(inner_w)
    .gap(10.0)
    .align(Center);

    let fraction = deck.timeline.fraction(now);
    let has_length = !deck.timeline.length.is_zero();
    let time_col_w = 34.0;
    let bar_w = if has_length {
        (inner_w - 2.0 * time_col_w - 16.0).max(80.0)
    } else {
        inner_w
    };
    let bar_widget = sleek_progress_bar(bar_w, fraction, accent);
    let seek_x_offset = if has_length { time_col_w + 8.0 } else { 0.0 };

    let timeline_row: Box<dyn Widget> = if has_length {
        let played = format_duration(deck.timeline.position(now));
        let total = format_duration(deck.timeline.length);
        Box::new(
            Row::new(children![
                Rectangle::new()
                    .width(time_col_w)
                    .height(14.0)
                    .align_child(Start, Center)
                    .child(
                        Text::new(played)
                            .tabular()
                            .size(10.5)
                            .color(theme::island().on_surface_variant)
                            .weight(theme::text::MEDIUM),
                    ),
                bar_widget,
                Rectangle::new()
                    .width(time_col_w)
                    .height(14.0)
                    .align_child(End, Center)
                    .child(
                        Text::new(total)
                            .tabular()
                            .size(10.5)
                            .color(theme::island().on_surface_variant)
                            .weight(theme::text::MEDIUM),
                    ),
            ])
            .width(inner_w)
            .height(14.0)
            .gap(8.0)
            .align(Center),
        )
    } else {
        Box::new(bar_widget)
    };

    let progress = if deck.can_seek && has_length {
        let name = deck.name.clone();
        let length = deck.timeline.length;
        Rectangle::new()
            .width(inner_w)
            .height(14.0)
            .align_child(Start, Center)
            .cursor(Cursor::Pointer)
            .on_drag(move |point| {
                crate::view::claim();
                hide();
                let frac = ((point.x - seek_x_offset) / bar_w).clamp(0.0, 1.0);
                media::seek(name.clone(), length.mul_f64(f64::from(frac)));
            })
            .child(timeline_row)
    } else {
        Rectangle::new()
            .width(inner_w)
            .height(14.0)
            .align_child(Start, Center)
            .child(timeline_row)
    };

    Rectangle::new()
        .width(WIDTH)
        .height(MEDIA_PLAYING_H)
        .radius(CARD_RADIUS)
        .continuous()
        .fill(tinted_card(accent, 0.14))
        .border(1.0, active_hairline(accent))
        .padding(Padding {
            top: 10.0,
            right: CARD_PAD,
            bottom: 10.0,
            left: CARD_PAD,
        })
        .child(
            Column::new(children![top_row, progress])
                .width(inner_w)
                .gap(8.0),
        )
}

fn media_btn(
    glyph: Icon,
    side: f32,
    fill: Option<Color>,
    control: Option<Control>,
    ring: bool,
) -> Rectangle {
    let ink = match fill {
        Some(bg) => contrast_ink(bg),
        None => theme::island().on_surface,
    };

    let (btn_fill, btn_border) = match fill {
        Some(bg) => (bg, active_hairline(bg)),
        None => (theme::faded(theme::island().on_surface, 0.08), hairline()),
    };

    let btn = Rectangle::new()
        .width(side)
        .height(side)
        .radius(side / 2.0)
        .fill(btn_fill)
        .border(1.0, btn_border)
        .align_child(Center, Center)
        .border_if(ring)
        .child(glyph.on(14.0, ink));

    match control {
        Some(ctrl) => btn
            .cursor(Cursor::Pointer)
            .on_click(super::on_left(move || {
                hide();
                media::control(ctrl.clone());
            })),
        None => btn.opacity(DISABLED),
    }
}

// one switch, as the Surface draws it
#[derive(Debug, Clone, PartialEq)]
struct Switch {
    icon: Icon,
    name: &'static str,

    // what it is on, or that it is off or unavailable
    status: String,

    on: bool,

    // none while unavailable
    press: Option<Press>,
}

// what pressing a switch asks for, decided when drawn so a press does what it showed
#[derive(Debug, Clone, PartialEq)]
enum Press {
    Wifi(bool),
    Bluetooth { adapter: String, on: bool },
    Caffeine(bool),
    Dnd(bool),
    NightLight(bool),
    ChargeLimit(bool),
    Profile(Profile),
    Focus,
}

fn wifi(connectivity: &Connectivity) -> Switch {
    let joined = match &connectivity.uplink {
        Some(Uplink::Wifi(ssid)) => ssid.clone(),
        _ => String::from("Not connected"),
    };

    radio(
        icon(Tile::Wifi),
        "Wi-Fi",
        connectivity.wifi,
        joined,
        Press::Wifi,
    )
}

// the connected device by name, or the first and how many more
fn bluetooth(adapter: &Adapter) -> Switch {
    let connected: Vec<&str> = adapter
        .devices
        .iter()
        .filter(|device| device.connected)
        .map(|device| device.name.as_str())
        .collect();

    let status = if connected.is_empty() {
        String::from("On")
    } else if let [only] = connected[..] {
        only.to_owned()
    } else {
        format!("{} +{}", connected[0], connected.len() - 1)
    };

    let path = adapter.path.clone();

    radio(
        icon(Tile::Bluetooth),
        "Bluetooth",
        adapter.radio,
        status,
        |on| Press::Bluetooth { adapter: path, on },
    )
}

// `status` says what an On radio is on; `press` asks for it on or off
fn radio(
    icon: Icon,
    name: &'static str,
    radio: Radio,
    status: String,
    press: impl FnOnce(bool) -> Press,
) -> Switch {
    let (status, on) = match radio {
        Radio::Missing => (String::from("Unavailable"), false),
        Radio::Off => (String::from("Off"), false),
        Radio::On => (status, true),
    };

    Switch {
        icon,
        name,
        status,
        on,
        press: (radio != Radio::Missing).then(|| press(!on)),
    }
}

// `on` is none while `caffeine` is off, which leaves it unavailable
fn caffeine(on: Option<bool>) -> Switch {
    let status = match on {
        None => "Unavailable",
        Some(true) => "On",
        Some(false) => "Off",
    };

    Switch {
        icon: icon(Tile::Caffeine),
        name: "Caffeine",
        status: String::from(status),
        on: on == Some(true),
        press: on.map(|on| Press::Caffeine(!on)),
    }
}

fn dnd(on: Option<bool>) -> Switch {
    // a timed one says when it ends
    let status = match on {
        None => String::from("Unavailable"),
        Some(true) => timed::ends()
            .and_then(timed::label)
            .map_or_else(|| String::from("On"), |at| format!("Until {at}")),
        Some(false) => String::from("Off"),
    };

    Switch {
        icon: icon(Tile::Dnd),
        name: "Do Not Disturb",
        status,
        on: on == Some(true),
        press: on.map(|on| Press::Dnd(!on)),
    }
}

/*
 * on while `night-light.mode` is not off, saying when, or why wlsunset is not running; unavailable
 * while its Module is off or wlsunset is not installed
 */
fn night_light() -> Switch {
    let shade = modules::on("night-light").then(|| Shade::read().clone());
    let night = config::get().night_light;
    let on = night.mode != NightMode::Off;

    let status = match &shade {
        None => String::from("Unavailable"),
        Some(shade) if shade.missing => format!("Needs {}", night_light::WLSUNSET),
        Some(Shade {
            failed: Some(why), ..
        }) if on => why.clone(),
        Some(_) => match (night.mode, night.sunset, night.sunrise) {
            (NightMode::Off, ..) => String::from("Off"),
            (NightMode::On, ..) => String::from("On"),
            (NightMode::Schedule, Some(sunset), Some(sunrise)) => format!("{sunset} to {sunrise}"),
            (NightMode::Schedule, ..) => String::from("Sunset to sunrise"),
        },
    };

    Switch {
        icon: icon(Tile::NightLight),
        name: "Night Light",
        status,
        on: on && shade.is_some(),
        press: shade
            .filter(|shade| !shade.missing)
            .map(|_| Press::NightLight(!on)),
    }
}

// on while Focus holds what it turned on
#[allow(dead_code)]
fn focus() -> Switch {
    let on = quiet::Quiet::read().on;

    Switch {
        icon: icon(Tile::Focus),
        name: "Focus",
        status: String::from(if on { "On" } else { "Off" }),
        on,
        press: Some(Press::Focus),
    }
}

// a switch as a round button, filled while on, faded and not pressable while unavailable
#[allow(dead_code)]
fn round(item: Switch, ring: bool) -> Rectangle {
    let (fill, ink) = if item.on {
        (theme::island().primary, theme::island().on_primary)
    } else {
        (
            theme::island().surface_container,
            theme::island().on_surface_variant,
        )
    };

    let round = Rectangle::new()
        .width(SWITCH)
        .height(SWITCH)
        .radius(SWITCH / 2.0)
        .fill(fill)
        .align_child(Center, Center)
        .border_if(ring)
        .child(item.icon.on(18.0, ink));

    let round = round.semantics(|| {
        toggle(
            Role::Toggle,
            item.name,
            &item.status,
            item.on,
            item.press.is_none(),
        )
    });

    match item.press {
        None => round.opacity(DISABLED),
        Some(press) => round
            .cursor(Cursor::Pointer)
            .on_click(super::on_left(move || click_switch(press.clone()))),
    }
}

// a switch's node: named for the switch, its status being what a network or a device is called
fn toggle(role: Role, name: &'static str, status: &str, on: bool, disabled: bool) -> Semantics {
    let id = match name {
        "Wi-Fi" => "wifi",
        "Bluetooth" => "bluetooth",
        "Caffeine" => "caffeine",
        "Do Not Disturb" => "dnd",
        "Night Light" => "night-light",
        "Focus" => "focus",
        "Power Profile" => "power-profile",
        "Limit Charge" => "limit-charge",
        _ => "switch",
    };

    let node = Semantics::new(role, id)
        .label(name)
        .content(status)
        .disabled(disabled);

    if role == Role::Toggle {
        node.checked(on)
    } else {
        node
    }
}

/*
 * the active power profile, on while it is not Balanced; pressing it asks for the next one the
 * machine has, as `kanade power-profile cycle` does (ADR 0084). Not pressable without the daemon
 */
fn power_profile() -> Switch {
    let profiles = Profiles::read().clone();

    let next = profiles.active.and_then(|active| {
        let at = profiles.available.iter().position(|each| *each == active)?;

        Some(profiles.available[(at + 1) % profiles.available.len()])
    });

    Switch {
        icon: icon(Tile::PowerProfile),
        name: "Power Profile",
        status: profiles
            .active
            .map_or("Unavailable", Profile::label)
            .to_owned(),
        on: profiles
            .active
            .is_some_and(|active| active != Profile::Balanced),
        press: next
            .filter(|next| Some(*next) != profiles.active)
            .map(Press::Profile),
    }
}

/*
 * on while UPower stops charging short of full, saying where, or that UPower is being asked, or why
 * it refused; none, so not drawn, while the battery cannot limit its charge or its Module is off
 */
fn charge_limit() -> Option<Switch> {
    let limit = modules::on("battery")
        .then(|| ChargeLimit::read().clone())
        .filter(|limit| limit.supported)?;

    let status = match (&limit.asked, limit.enabled, limit.end) {
        (Some((_, None)), ..) => String::from("Asking"),
        (Some((_, Some(Err(why)))), ..) => why.clone(),
        (_, true, Some(end)) => format!("Stops at {end}%"),
        (_, true, None) => String::from("On"),
        (_, false, _) => String::from("Off"),
    };

    Some(Switch {
        icon: icon(Tile::ChargeLimit),
        name: "Limit Charge",
        status,
        on: limit.enabled,
        press: Some(Press::ChargeLimit(!limit.enabled)),
    })
}

/*
 * its knob filled while on, then its name and status. Pressing it switches it, or with `opens` only
 * its knob does, and the rest of it, a chevron at its end, presses `opens`, its sub-surface.
 * `knob_ring` and `ring` say the ring is on the knob or the whole of it
 */
fn switch(item: Switch, width: f32, knob_ring: bool, ring: bool, opens: Option<At>) -> Rectangle {
    let (fill, ink) = if item.on {
        (theme::island().primary, theme::island().on_primary)
    } else {
        (
            theme::island().surface_container_high,
            theme::island().on_surface_variant,
        )
    };

    let knob = Rectangle::new()
        .width(KNOB)
        .height(KNOB)
        .radius(KNOB / 2.0)
        .fill(fill)
        .align_child(Center, Center)
        .child(item.icon.on(18.0, ink));

    let knob = Rectangle::new()
        .width(KNOB + 2.0 * HALO)
        .height(KNOB + 2.0 * HALO)
        .radius(KNOB / 2.0 + HALO)
        .align_child(Center, Center)
        .border_if(knob_ring)
        .child(knob);

    let right = 16.0;
    let chevron = if opens.is_some() {
        16.0 + ICON_GAP - HALO
    } else {
        0.0
    };
    // off is quiet all through: a dim glyph, a dim name, a body with no lift; on is lit
    let name = if item.on {
        theme::island().on_surface
    } else {
        theme::island().on_surface_variant
    };

    let words = Column::new(children![
        Text::new(item.name)
            .size(theme::text::LABEL)
            .color(name)
            .weight(theme::text::SEMIBOLD)
            .elide(),
        Text::new(&item.status)
            .size(theme::text::LABEL_SMALL)
            .color(theme::island().on_surface_variant)
            .weight(theme::text::MEDIUM)
            .elide(),
    ])
    .width(width - KNOB_INSET - KNOB - ICON_GAP - right - chevron)
    .gap(2.0);

    let on = item.on;
    let press = item.press;

    let knob = match (&press, &opens) {
        (Some(press), Some(_)) => {
            let press = press.clone();

            knob.cursor(Cursor::Pointer)
                .semantics(|| Semantics::new(Role::Toggle, "toggle").checked(on))
                .on_click(super::on_left(move || {
                    click_switch(press.clone());
                }))
        }
        _ => knob,
    };

    let mut parts = children![knob, words];

    if opens.is_some() {
        parts.push(Box::new(
            Icon::Forward.on(16.0, theme::island().on_surface_variant),
        ));
    }

    let switch = Rectangle::new()
        .width(width)
        .height(RADIO_H)
        .radius(CARD_RADIUS)
        .continuous()
        .fill(if item.on {
            tinted_card(theme::island().primary, 0.18)
        } else {
            theme::island().surface_container
        })
        .border(
            1.0,
            if item.on {
                active_hairline(theme::island().primary)
            } else {
                hairline()
            },
        )
        .padding(Padding {
            top: 0.0,
            right,
            bottom: 0.0,
            left: KNOB_INSET - HALO,
        })
        .align_child(Start, Center)
        .border_if(ring)
        .semantics(|| {
            // one that opens its list is a button, and its toggle is the knob inside it
            let role = if opens.is_some() {
                Role::Button
            } else {
                Role::Toggle
            };

            toggle(role, item.name, &item.status, on, press.is_none())
        })
        .child(Row::new(parts).gap(ICON_GAP - HALO).align(Center));

    match (press, opens) {
        (None, _) => switch.opacity(DISABLED),
        (Some(_), Some(opens)) => {
            switch
                .cursor(Cursor::Pointer)
                .on_click(super::on_left(move || {
                    click(Act::Press(opens.clone()));
                }))
        }
        (Some(press), None) => switch
            .cursor(Cursor::Pointer)
            .on_click(super::on_left(move || {
                click_switch(press.clone());
            })),
    }
}

// a switch clicked: the ring hides, as for any click
fn click_switch(press: Press) {
    hide();
    run(press);
}

fn run(press: Press) {
    match press {
        Press::Wifi(on) => set_wifi(on),
        Press::Bluetooth { adapter, on } => bluez::power(adapter, on),
        Press::Caffeine(on) => caffeine::request(
            if on {
                caffeine::Request::On(None)
            } else {
                caffeine::Request::Off
            },
            Later::detached(),
        ),
        Press::Dnd(on) => notifications::set_dnd(on, Instant::now()),
        Press::NightLight(on) => night_light::switch(on),
        Press::Focus => quiet::toggle(),
        // refused at once only when it is no longer supported, which the switch then stops showing
        Press::ChargeLimit(on) => {
            let _ = charge_limit::ask(on, None);
        }
        Press::Profile(profile) => power::set(profile),
    }
}

/*
 * the speaker, its icon pressed to mute and its chevron to open the Audio sub-surface, then the
 * screen; with `audio` or `brightness` off its Service is never read, and its row is faded and empty
 */
fn levels(ring: Option<&At>) -> Column {
    let speaker = modules::on("audio").then(|| {
        let audio = Audio::read();

        (audio.volume(), audio.muted())
    });

    let screen = modules::on("brightness")
        .then(|| {
            let brightness = Brightness::read();

            brightness.present().then(|| brightness.percent())
        })
        .flatten();

    let icon = Rectangle::new()
        .width(TARGET)
        .height(TARGET)
        .align_child(Center, Center);

    let volume = match speaker {
        Some((volume, muted)) => {
            let icon = icon
                .cursor(Cursor::Pointer)
                .semantics(|| Semantics::new(Role::Toggle, "mute").checked(muted))
                .on_click(super::on_left(|| {
                    Audio::toggle_mute();
                }))
                .child(if muted {
                    Icon::SpeakerMuted.draw(20.0)
                } else {
                    Icon::Speaker(volume).draw(20.0)
                });

            let tone = if muted {
                theme::island().on_surface_variant
            } else {
                theme::island().on_surface
            };

            level(
                icon,
                Some(Slider::Speaker),
                Some(volume),
                tone,
                ring == Some(&At::Speaker),
                chevron(ring == Some(&At::Audio), true),
            )
        }
        None => level(
            icon.child(Icon::Speaker(0).draw(20.0)),
            None,
            None,
            theme::island().on_surface,
            ring == Some(&At::Speaker),
            chevron(ring == Some(&At::Audio), false),
        ),
    };

    let sun = Rectangle::new()
        .width(TARGET)
        .height(TARGET)
        .align_child(Center, Center)
        .child(Icon::Sun.draw(20.0));

    // a desktop monitor has no backlight to set
    let brightness = level(
        sun,
        screen.map(|_| Slider::Brightness),
        screen,
        theme::island().on_surface,
        ring == Some(&At::Brightness),
        Rectangle::new().width(TARGET).height(TARGET),
    );

    Column::new(children![volume, brightness]).gap(LEVEL_GAP)
}

// unified sliders + power-profile Bento card
fn system_card(ring: Option<&At>) -> Rectangle {
    Rectangle::new()
        .width(WIDTH)
        .height(SYSTEM_CARD_H)
        .radius(CARD_RADIUS)
        .continuous()
        .fill(theme::island().surface_container)
        .border(1.0, hairline())
        .padding(CARD_PAD)
        .align_child(Start, Center)
        .child(
            Column::new(children![
                levels(ring),
                Rectangle::new()
                    .width(CARD_INNER)
                    .height(1.0)
                    .fill(hairline()),
                profiles(ring),
            ])
            .width(CARD_INNER)
            .gap(LEVEL_GAP),
        )
}

// opens the Audio sub-surface, faded and not pressable while `audio` is off
fn chevron(ring: bool, on: bool) -> Rectangle {
    let chevron = Rectangle::new()
        .width(TARGET)
        .height(TARGET)
        .radius(TARGET / 2.0)
        .fill(theme::island().surface_container_high)
        .border(1.0, hairline())
        .align_child(Center, Center)
        .border_if(ring)
        .semantics(|| Semantics::new(Role::Button, "sound").disabled(!on))
        .child(Icon::Forward.on(14.0, theme::island().on_surface_variant));

    if !on {
        return chevron.opacity(DISABLED);
    }

    chevron.cursor(Cursor::Pointer).on_click(super::on_left(|| {
        click(Act::Press(At::Audio));
    }))
}

/*
 * its icon, its bar, its number, then `end`, a chevron or the room one takes; the wheel on the
 * row before `end` moves it, as Left and Right do with the ring on it. None to set leaves that faded
 * and empty
 */
fn level(
    icon: Rectangle,
    slider: Option<Slider>,
    percent: Option<u8>,
    tone: Color,
    ring: bool,
    end: Rectangle,
) -> Row {
    let width = CARD_INNER - TARGET - NUMBER - 3.0 * ICON_GAP - TARGET;
    let fraction = f32::from(percent.unwrap_or(0)) / 100.0;

    let bar = match slider {
        Some(slider) => slider.bar_ringed(width, fraction, tone, ring),
        None => Rectangle::new()
            .width(width)
            .height(TARGET)
            .align_child(Start, Center)
            .child(bar(width, 0.0, tone)),
    };

    let number = Rectangle::new()
        .width(NUMBER)
        .height(TARGET)
        .align_child(End, Center)
        .child(
            Text::new(percent.map_or_else(String::new, |percent| percent.to_string()))
                .tabular()
                .size(theme::text::LABEL_SMALL)
                .color(theme::island().on_surface_variant)
                .weight(theme::text::SEMIBOLD),
        );

    let level = Rectangle::new()
        .width(CARD_INNER - ICON_GAP - TARGET)
        .height(TARGET)
        .radius(TARGET / 2.0)
        .align_child(Start, Center)
        .border_if(ring)
        .child(
            Row::new(children![icon, bar, number])
                .gap(ICON_GAP)
                .align(Center),
        );

    let level = match slider {
        Some(slider) => level.on_scroll(move |Scroll { y, .. }| slider.wheel(y)),
        None => level.opacity(DISABLED),
    };

    Row::new(children![level, end])
        .width(CARD_INNER)
        .gap(ICON_GAP)
        .align(Center)
}

/*
 * the bolt, then every profile, the active one filled. One the machine lacks is faded in its place,
 * and with no daemon running so is the whole row
 */
fn profiles(ring: Option<&At>) -> Rectangle {
    let profiles = Profiles::read().clone();

    let width = CARD_INNER - TARGET - ICON_GAP;
    let segment = (width - 2.0 * TRACK_INSET) / Profile::ALL.len() as f32;

    let segments = Profile::ALL
        .into_iter()
        .map(|profile| {
            Box::new(self::segment(
                profile,
                segment,
                profiles.active == Some(profile),
                profiles.available.contains(&profile),
                ring == Some(&At::Profile(profile)),
            )) as Box<dyn Widget>
        })
        .collect();

    let track = Rectangle::new()
        .width(width)
        .height(TRACK)
        .radius(TRACK / 2.0)
        .fill(theme::island().surface_container_high)
        .border(1.0, hairline())
        .padding(TRACK_INSET)
        .align_child(Start, Center)
        .child(Row::new(segments));

    let bolt = Rectangle::new()
        .width(TARGET)
        .height(TARGET)
        .align_child(Center, Center)
        .child(Icon::Bolt.draw(19.0));

    let row = Rectangle::new()
        .width(CARD_INNER)
        .height(TRACK)
        .align_child(Start, Center)
        .child(Row::new(children![bolt, track]).gap(ICON_GAP).align(Center));

    if profiles.available.is_empty() {
        row.opacity(DISABLED)
    } else {
        row
    }
}

fn segment(profile: Profile, width: f32, active: bool, available: bool, ring: bool) -> Rectangle {
    let p = theme::island().primary;
    let segment = Rectangle::new()
        .width(width)
        .height(TRACK_SEG_H)
        .radius(TRACK_SEG_H / 2.0)
        .align_child(Center, Center)
        .border_if(ring)
        .semantics(|| {
            Semantics::new(Role::Button, "profile")
                .label(profile.label())
                .selected(active)
                .disabled(!available)
        })
        .child(
            Text::new(profile.label())
                .size(11.5)
                .color(if active {
                    contrast_ink(p)
                } else {
                    theme::island().on_surface_variant
                })
                .weight(theme::text::SEMIBOLD),
        );

    // filled like a switch that is on
    if active {
        segment.fill(p)
    } else if available {
        segment
            .cursor(Cursor::Pointer)
            .on_click(super::on_left(move || {
                click(Act::Press(At::Profile(profile)));
            }))
    } else {
        segment.opacity(DISABLED)
    }
}

fn armed_ending(now: Instant) -> Option<Ending> {
    let mut armed = ARMED_POWER.lock().unwrap_or_else(|e| e.into_inner());
    match *armed {
        Some((end, since)) if now.duration_since(since) < CONFIRM_TIMEOUT => Some(end),
        Some(_) => {
            *armed = None;
            None
        }
        None => None,
    }
}

fn clear_armed() {
    if let Ok(mut armed) = ARMED_POWER.lock() {
        *armed = None;
    }
}

fn power_controls(ring: Option<&At>, now: Instant) -> Row {
    let armed = armed_ending(now);
    if armed.is_some() {
        request_frame();
    }

    let items = power_leaves(modules::on("lock"));
    let btn_width = (WIDTH - POWER_GAP * (items.len().saturating_sub(1)) as f32) / items.len() as f32;

    let buttons = items
        .into_iter()
        .map(|leave| {
            let confirming = matches!(leave, Leave::Ending(end) if armed == Some(end));
            Box::new(power_button(
                leave,
                btn_width,
                confirming,
                ring == Some(&At::Power(leave)),
            )) as Box<dyn Widget>
        })
        .collect();

    Row::new(buttons).width(WIDTH).gap(POWER_GAP)
}

fn power_button(leave: Leave, width: f32, confirming: bool, ring: bool) -> Rectangle {
    let (icon, default_label, semantic_name) = match leave {
        Leave::Lock => (Icon::Lock, "Lock", "lock"),
        Leave::Sleep | Leave::Ending(Ending::Suspend) => (Icon::Moon, "Suspend", "suspend"),
        Leave::Ending(Ending::LogOut) => (Icon::LogOut, "Log out", "log out"),
        Leave::Ending(Ending::Restart) => (Icon::Restart, "Reboot", "reboot"),
        Leave::Ending(Ending::PowerOff) => (Icon::Power, "Power off", "power off"),
        Leave::Ending(Ending::Hibernate) => (Icon::Moon, "Hibernate", "hibernate"),
    };
    let label = if confirming { "Confirm?" } else { default_label };
    let (fill, ink, edge) = if confirming {
        let crit = theme::signals().critical;
        (crit, contrast_ink(crit), active_hairline(crit))
    } else {
        (
            theme::island().surface_container,
            theme::island().on_surface_variant,
            hairline(),
        )
    };

    Rectangle::new()
        .width(width)
        .height(POWER_HEIGHT)
        .radius(PILL_RADIUS)
        .continuous()
        .fill(fill)
        .border(1.0, edge)
        .align_child(Center, Center)
        .border_if(ring)
        .cursor(Cursor::Pointer)
        .semantics(|| Semantics::new(Role::Button, semantic_name).label(label))
        .on_click(super::on_left(move || {
            click(Act::Press(At::Power(leave)));
        }))
        .child(
            Column::new(children![
                icon.on(16.0, ink),
                Text::new(label)
                    .size(11.5)
                    .color(ink)
                    .weight(theme::text::MEDIUM)
            ])
            .gap(3.0)
            .align(Center),
        )
}

fn relative_time(received: SystemTime, now: SystemTime) -> String {
    let secs = now
        .duration_since(received)
        .unwrap_or_default()
        .as_secs();
    if secs < 60 {
        String::from("just now")
    } else if secs < 3600 {
        format!("{}m ago", secs / 60)
    } else if secs < 86_400 {
        format!("{}h ago", secs / 3600)
    } else {
        format!("{}d ago", secs / 86_400)
    }
}

fn notif_items() -> Vec<Notification> {
    if !modules::on("notifications") || *Daemon::read() != Daemon::Running {
        return Vec::new();
    }
    let mut items = Notifications::read().list().to_vec();
    items.sort_by_key(|n| (Reverse(n.received), Reverse(n.id)));
    items
}

fn notif_list_height(count: usize) -> f32 {
    if count == 0 {
        NOTIF_EMPTY_H
    } else {
        let content_h = count as f32 * NOTIF_ROW_H + count.saturating_sub(1) as f32 * NOTIF_ROW_GAP;
        content_h.min(NOTIF_LIST_MAX)
    }
}

fn embedded_notifications(notif_offset: f32, ring: Option<&At>) -> Column {
    let items = notif_items();
    let count = items.len();
    let primary = theme::island().primary;

    let mut left_header = children![
        Icon::Bell.on(
            14.0,
            if count > 0 {
                primary
            } else {
                theme::island().on_surface_variant
            },
        ),
        Text::new("Notifications")
            .size(theme::text::LABEL)
            .color(theme::island().on_surface)
            .weight(theme::text::SEMIBOLD)
    ];
    if count > 0 {
        let digits = count.to_string();
        left_header.push(Box::new(
            Rectangle::new()
                .width(14.0 + 6.5 * digits.len() as f32)
                .height(18.0)
                .radius(9.0)
                .fill(theme::faded(primary, 0.22))
                .border(1.0, active_hairline(primary))
                .align_child(Center, Center)
                .child(
                    Text::new(digits)
                        .tabular()
                        .size(11.0)
                        .color(primary)
                        .weight(theme::text::SEMIBOLD),
                ),
        ));
    }

    let mut header_children: Vec<Box<dyn Widget>> = vec![Box::new(
        Row::new(left_header).gap(6.0).align(Center),
    )];

    if count > 0 {
        let clear_label = Text::new("Clear all")
            .size(11.5)
            .color(theme::island().on_surface)
            .weight(theme::text::MEDIUM);
        let clear_w = match clear_label.width() {
            kanade_runtime::Size::Fixed(w) => w + 22.0,
            _ => 68.0,
        };
        header_children.push(Box::new(
            Rectangle::new()
                .width(clear_w)
                .height(NOTIF_HEADER_H)
                .radius(NOTIF_HEADER_H / 2.0)
                .fill(theme::island().surface_container)
                .border(1.0, hairline())
                .align_child(Center, Center)
                .border_if(ring == Some(&At::ClearNotifs))
                .cursor(Cursor::Pointer)
                .semantics(|| Semantics::new(Role::Button, "clear all notifications"))
                .on_click(super::on_left(|| {
                    click(Act::Press(At::ClearNotifs));
                }))
                .child(clear_label),
        ));
    }

    let header = Row::new(header_children)
        .width(WIDTH)
        .height(NOTIF_HEADER_H)
        .justify(SpaceBetween)
        .align(Center);

    let list_widget: Box<dyn Widget> = if count == 0 {
        Box::new(
            Rectangle::new()
                .width(WIDTH)
                .height(NOTIF_EMPTY_H)
                .radius(CARD_RADIUS)
                .continuous()
                .fill(theme::island().surface_container)
                .border(1.0, hairline())
                .align_child(Center, Center)
                .child(
                    Row::new(children![
                        Icon::Bell.on(15.0, theme::island().on_surface_variant),
                        Text::new("No notifications")
                            .size(theme::text::LABEL_SMALL)
                            .color(theme::island().on_surface_variant)
                            .weight(theme::text::MEDIUM)
                    ])
                    .gap(8.0)
                    .align(Center),
                ),
        )
    } else {
        let now_sys = SystemTime::now();
        let content_h =
            count as f32 * NOTIF_ROW_H + count.saturating_sub(1) as f32 * NOTIF_ROW_GAP;
        let viewport_h = content_h.min(NOTIF_LIST_MAX);
        let most = (content_h - viewport_h).max(0.0);
        let clamped_offset = notif_offset.clamp(0.0, most);

        let rows: Vec<Box<dyn Widget>> = items
            .iter()
            .map(|n| Box::new(notif_row(n, now_sys)) as Box<dyn Widget>)
            .collect();

        let viewport = Rectangle::new()
            .width(WIDTH)
            .height(viewport_h)
            .clip()
            .align_child(Start, Start)
            .on_scroll(move |Scroll { y, .. }| scroll_notifs(y, most))
            .child(
                Rectangle::new()
                    .width(WIDTH)
                    .height(content_h)
                    .align_child(Start, Start)
                    .translate(0.0, -clamped_offset)
                    .child(Column::new(rows).width(WIDTH).gap(NOTIF_ROW_GAP)),
            );

        let mut layers = children![viewport];
        if most > 0.0 {
            let bar_len = (viewport_h * viewport_h / content_h).max(24.0);
            let bar_y = (viewport_h - bar_len) * clamped_offset / most;
            layers.push(Box::new(
                Rectangle::new()
                    .width(3.0)
                    .height(bar_len)
                    .radius(radius::HAIRLINE)
                    .fill(theme::faded(theme::island().on_surface_variant, 0.45))
                    .translate(WIDTH - 4.0, bar_y),
            ));
        }

        Box::new(Stack::new(layers).width(WIDTH).height(viewport_h))
    };

    Column::new(children![header, list_widget])
        .width(WIDTH)
        .gap(GAP)
}

fn notif_row(n: &Notification, now_sys: SystemTime) -> Rectangle {
    let id = n.id;
    let critical = n.urgency == Urgency::Critical;
    let toast = notifications::toast(n);
    let app = if toast.app.is_empty() {
        "Notification"
    } else {
        toast.app.as_str()
    };
    let time = relative_time(n.received, now_sys);
    let summary = if toast.summary.is_empty() {
        app
    } else {
        toast.summary.as_str()
    };

    let tile_side = 36.0;
    let dismiss_side = 24.0;
    let text_w = WIDTH - 24.0 - tile_side - 10.0 - dismiss_side - 8.0;

    let mut meta_left: Vec<Box<dyn Widget>> = Vec::new();
    if critical {
        let urgent_txt = Text::new("Urgent")
            .size(10.0)
            .color(theme::signals().critical)
            .weight(theme::text::SEMIBOLD);
        let urgent_w = match urgent_txt.width() {
            kanade_runtime::Size::Fixed(w) => w + 12.0,
            _ => 48.0,
        };
        meta_left.push(Box::new(
            Rectangle::new()
                .width(urgent_w)
                .height(15.0)
                .radius(7.5)
                .fill(theme::faded(theme::signals().critical, 0.22))
                .align_child(Center, Center)
                .child(urgent_txt),
        ));
    }
    meta_left.push(Box::new(
        Text::new(app)
            .size(11.5)
            .color(theme::island().on_surface_variant)
            .weight(theme::text::MEDIUM)
            .elide(),
    ));

    let mut lines = children![
        Row::new(children![
            Row::new(meta_left).gap(6.0).align(Center),
            Text::new(time)
                .tabular()
                .size(11.0)
                .color(theme::faded(theme::island().on_surface_variant, 0.85))
                .weight(theme::text::MEDIUM)
        ])
        .width(text_w)
        .gap(8.0)
        .justify(SpaceBetween)
        .align(Center),
        Text::new(summary)
            .size(theme::text::LABEL)
            .color(theme::island().on_surface)
            .weight(theme::text::SEMIBOLD)
            .elide()
    ];

    let body_preview: String = toast
        .body
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if !body_preview.is_empty() {
        lines.push(Box::new(
            Text::new(body_preview)
                .size(11.5)
                .color(theme::island().on_surface_variant)
                .weight(theme::text::MEDIUM)
                .wrap()
                .max_lines(2)
                .elide(),
        ));
    }

    let tile_frame = Stack::new(children![
        view::toast_tile(&toast, tile_side, 10.0, &theme::island()),
        Rectangle::new()
            .width(tile_side)
            .height(tile_side)
            .radius(10.0)
            .continuous()
            .border(1.0, hairline())
    ])
    .width(tile_side)
    .height(tile_side);

    let dismiss_btn = Rectangle::new()
        .width(dismiss_side)
        .height(dismiss_side)
        .radius(dismiss_side / 2.0)
        .fill(theme::island().surface_container_high)
        .border(1.0, hairline())
        .align_child(Center, Center)
        .cursor(Cursor::Pointer)
        .semantics(|| Semantics::new(Role::Button, "dismiss notification"))
        .on_click(super::on_left(move || {
            Notifications::dismiss(id);
        }))
        .child(Icon::Dismiss.on(13.0, theme::island().on_surface_variant));

    let (card_fill, card_edge) = if critical {
        let crit = theme::signals().critical;
        (tinted_card(crit, 0.12), active_hairline(crit))
    } else {
        (theme::island().surface_container, hairline())
    };

    Rectangle::new()
        .width(WIDTH)
        .height(NOTIF_ROW_H)
        .radius(16.0)
        .continuous()
        .fill(card_fill)
        .border(1.0, card_edge)
        .padding(Padding {
            top: 9.0,
            right: 12.0,
            bottom: 9.0,
            left: 12.0,
        })
        .align_child(Start, Center)
        .cursor(Cursor::Pointer)
        .on_click(super::on_left(move || {
            Notifications::click(id);
        }))
        .child(
            Row::new(children![
                tile_frame,
                Column::new(lines).width(text_w).gap(2.0),
                dismiss_btn
            ])
            .width(WIDTH - 24.0)
            .gap(9.0)
            .align(Center),
        )
}

fn scroll_notifs(lines: f32, most: f32) {
    let visit = IslandService::read().visit();
    let mut focus = Focus::read().of(visit, false).hidden();
    focus.notif_offset = (focus.notif_offset.clamp(0.0, most) + lines * NOTIF_WHEEL).clamp(0.0, most);
    set(focus);
}

/*
 * a key while this island shows the Surface; false for one it does not use, which the window's own
 * keys then get, like Escape at the top level, which closes the island. The first key only shows
 * the ring where it is. A key it uses keeps a held island open for another hold
 */
pub fn key(monitor: &str, key: Key) -> bool {
    let (visit, held) = {
        let island = IslandService::read();

        if island.presentation(monitor) != Presentation::Expanded(Surface::Controls) {
            return false;
        }

        (island.visit(), island.held(monitor))
    };

    let focus = Focus::read().of(visit, held);
    let grid = targets(&focus);

    // read apart, as typing writes it
    let pin = matches!(*Prompt::read(), Prompt::Pin { .. });

    /*
     * a PIN is typed, not ringed, as a password is: Enter pairs, so a PIN typed under a ring that
     * shows on the row's first target is never answered by cancelling the pairing. Cancel is the
     * prompt's own pill, under the pointer
     */
    if focus.sub == Some(Subsurface::Bluetooth) && pin && typed_pin(key) {
        IslandService::write().attend(monitor, Instant::now());

        return true;
    }

    let focus = settled(focus, &grid);
    let Some((focus, act)) = focus.step(key, &grid) else {
        return false;
    };

    let focus = match act {
        Some(act) => self::act(focus, act, visit, Some(monitor)),
        None => focus,
    };

    set(focus);

    IslandService::write().attend(monitor, Instant::now());

    true
}

/*
 * a key the Pin prompt takes: a letter typed, the last erased, or Enter to pair with what it holds.
 * Whether it did, so one it does not take falls through to the ring
 */
fn typed_pin(key: Key) -> bool {
    match key {
        Key::Character(letter) => bluez::type_pin(Some(letter)),
        Key::Backspace => bluez::type_pin(None),
        Key::Enter => bluez::confirm(),
        _ => return false,
    }

    true
}

/*
 * opens the Surface on the Wi-Fi networks, as pressing the tile does, for a radio the machine has.
 * The same for Bluetooth. Nothing opens when Controls is withheld
 */
// whether Controls opened on the Wi-Fi list; not with no Wi-Fi device
pub fn open_wifi(monitor: &str) -> bool {
    Connectivity::read().wifi != Radio::Missing
        && open_into(monitor, Subsurface::Wifi, wireless::watch)
}

// whether Controls opened on the Bluetooth list; not with no adapter
pub fn open_bluetooth(monitor: &str) -> bool {
    Adapter::read().radio != Radio::Missing
        && open_into(monitor, Subsurface::Bluetooth, bluez::watch)
}

fn open_into(monitor: &str, sub: Subsurface, watch: fn(u64)) -> bool {
    let Some(visit) = opened(&mut IslandService::write(), monitor, Instant::now()) else {
        return false;
    };

    watch(visit);

    // read apart from the write in `set`
    let focus = Focus::read().of(visit, true).enter(sub);

    set(focus);

    true
}

// opens Controls on `monitor`, the visit it starts; none when it is withheld, which opens nowhere
fn opened(island: &mut IslandService, monitor: &str, now: Instant) -> Option<u64> {
    let before = island.visit();

    island.open(monitor, Surface::Controls, now);

    (island.visit() != before).then(|| island.visit())
}

// a target clicked: the ring hides, since the pointer is what moves now
fn click(act: Act) {
    let visit = hide();
    let focus = Focus::read().of(visit, false);

    set(self::act(focus, act, visit, None));
}

// hides the ring, giving the visit it hid in
fn hide() -> u64 {
    let visit = IslandService::read().visit();

    let focus = Focus::read().of(visit, false).hidden();

    set(focus);

    visit
}

/*
 * a listing sub-surface's rows scrolled by `pixels`, down further down, from where they show. The
 * ring hides, since the pointer is what moves now and the ring would hold the list on its row
 */
fn scroll(pixels: f32) {
    let visit = IslandService::read().visit();
    let focus = Focus::read().of(visit, false);
    let grid = targets(&focus);
    let mut focus = settled(focus, &grid);

    let most = list::ROOMY.most(grid.len().saturating_sub(1));

    focus = focus.hidden();
    focus.offset = (focus.offset + pixels).clamp(0.0, most);

    set(focus);
}

/*
 * `focus` scrolled to where its rows show, the ringed one whole, so a key or the wheel moves on
 * from what is seen. The rows are `grid`'s after the header
 */
fn settled(mut focus: Focus, grid: &[Vec<(At, f32)>]) -> Focus {
    if !focus.listing() {
        return focus;
    }

    let count = grid.len().saturating_sub(1);
    let ringed = focus.row(grid).and_then(|row| row.checked_sub(1));

    focus.offset = list::ROOMY.scrolled(focus.offset, count, ringed);
    focus
}

// what a key or click asks for done, giving where that leaves the focus
fn act(focus: Focus, act: Act, visit: u64, monitor: Option<&str>) -> Focus {
    match act {
        Act::Press(at) => press(focus, at, visit, monitor),
        Act::Adjust(at, lines) => {
            let slider = match at {
                At::Speaker => Some(Slider::Speaker),
                At::Brightness => Some(Slider::Brightness),
                At::MicrophoneLevel => Some(Slider::Microphone),
                At::Stream(node) => Some(Slider::Stream(node)),
                _ => None,
            };

            if let Some(slider) = slider {
                slider.wheel(lines);
            }

            focus
        }
        Act::Join => join(focus),
    }
}

/*
 * what pressing `at` does, read now, so the keyboard does what a click on the same target would.
 * What is unavailable does nothing
 */
fn press(focus: Focus, at: At, visit: u64, monitor: Option<&str>) -> Focus {
    let switched = match at {
        At::Stop => {
            if let Some(sessions) = sharing() {
                privacy::stop_sharing(&sessions);
            }

            None
        }
        At::WifiSwitch => self::wifi(&Connectivity::read()).press,
        At::BluetoothSwitch => self::bluetooth(&Adapter::read()).press,
        At::Caffeine => {
            caffeine(modules::on("caffeine").then(|| caffeine::newest().is_some())).press
        }
        At::Dnd => {
            let on = modules::on("notifications").then(|| IslandService::read().dnd());

            dnd(on).press
        }
        At::NightLight => night_light().press,
        At::ChargeLimit => charge_limit().and_then(|limit| limit.press),
        At::PowerProfile => power_profile().press,
        At::Focus => modules::on("focus").then_some(Press::Focus),
        At::Capture => {
            if modules::on("capture")
                && let Some(monitor) = monitor
            {
                crate::view::open(monitor, Surface::Capture, false);
            }
            return focus;
        }
        At::MediaPrev => {
            if let Some(deck) = Playback::read().shown.as_ref()
                && deck.can_previous
            {
                media::control(Control::Previous(deck.name.clone()));
            }
            return focus;
        }
        At::MediaPlay => {
            if let Some(deck) = Playback::read().shown.as_ref() {
                let ctrl = if deck.track.target().playing {
                    deck.can_pause.then(|| Control::Pause(deck.name.clone()))
                } else {
                    deck.can_play.then(|| Control::Play(deck.name.clone()))
                };
                if let Some(ctrl) = ctrl {
                    media::control(ctrl);
                }
            }
            return focus;
        }
        At::MediaNext => {
            if let Some(deck) = Playback::read().shown.as_ref()
                && deck.can_next
            {
                media::control(Control::Next(deck.name.clone()));
            }
            return focus;
        }
        At::Edit => return focus.arrange(config::get().tiles.clone()),
        At::Pick(_)
        | At::Earlier
        | At::Later
        | At::Resize(_)
        | At::Remove
        | At::Add(_)
        | At::Done => return arrange::press(focus, at),
        At::Wifi => {
            if Connectivity::read().wifi == Radio::Missing {
                return focus;
            }

            wireless::watch(visit);

            return focus.enter(Subsurface::Wifi);
        }
        At::Bluetooth => {
            if Adapter::read().radio == Radio::Missing {
                return focus;
            }

            bluez::watch(visit);

            return focus.enter(Subsurface::Bluetooth);
        }
        At::Speaker => {
            if modules::on("audio") {
                Audio::toggle_mute();
            }

            None
        }
        At::Audio => {
            if !modules::on("audio") {
                return focus;
            }

            return focus.enter(Subsurface::Audio);
        }
        At::MicrophoneLevel => {
            if modules::on("audio") {
                Audio::toggle_microphone_mute();
            }

            None
        }
        At::Output(node) => {
            default(&mixer().outputs, node, Direction::Output);
            None
        }
        At::Input(node) => {
            default(&mixer().inputs, node, Direction::Input);
            None
        }
        At::Stream(node) => {
            if let Some(stream) = mixer().streams.iter().find(|stream| stream.node == node) {
                sound::ask_muted(node, !stream.level.muted);
            }

            None
        }
        At::Route(node) => {
            let mixer = mixer();

            if let Some(stream) = mixer.streams.iter().find(|stream| stream.node == node) {
                sound::ask_route(node, audio::next_route(stream, &mixer.outputs));
            }

            None
        }
        At::Brightness => None,
        At::Profile(profile) => {
            let profiles = Profiles::read().clone();

            if profiles.active != Some(profile) && profiles.available.contains(&profile) {
                power::set(profile);
            }

            None
        }
        At::Power(leave) => {
            let now = Instant::now();
            match leave {
                Leave::Lock | Leave::Sleep => {
                    clear_armed();
                    let _ = session::request(leave);
                }
                Leave::Ending(end) => {
                    if armed_ending(now) == Some(end) {
                        clear_armed();
                        let _ = session::execute_immediate(end);
                    } else {
                        if let Ok(mut armed) = ARMED_POWER.lock() {
                            *armed = Some((end, now));
                        }
                        request_frame();
                    }
                }
            }
            return focus;
        }
        At::ClearNotifs => {
            Notifications::clear();
            let mut focus = focus;
            focus.notif_offset = 0.0;
            return focus;
        }
        At::Back => return focus.out(),
        At::Radio if focus.sub == Some(Subsurface::Bluetooth) => {
            self::bluetooth(&Adapter::read()).press
        }
        At::Radio => {
            let radio = Connectivity::read().wifi;

            (radio != Radio::Missing).then_some(Press::Wifi(radio != Radio::On))
        }
        At::Network(ssid) => return network(focus, &ssid),
        At::Device(path) => {
            device(&path);
            None
        }
        At::Forget(path) => {
            forget(&path);
            None
        }
        At::Confirm => {
            bluez::confirm();
            None
        }
        At::Cancel => {
            bluez::cancel();
            None
        }
    };

    if let Some(press) = switched {
        run(press);
    }

    focus
}

/*
 * a network pressed: the joined one is left, a secured one not yet joined, or whose password was
 * wrong, asks for its password first, and any other is joined. One joining or that this cannot
 * join does nothing
 */
fn network(focus: Focus, ssid: &str) -> Focus {
    let networks = Networks::read().clone();
    let join = Join::read().clone();

    let Some(network) = networks.list.iter().find(|network| network.ssid == ssid) else {
        return focus;
    };

    let joining = network.link == Link::Joining || join.joining(ssid);
    let asks = network.profile.is_none() || join.failed(ssid) == Some(Failure::WrongPassword);

    if network.link == Link::Joined {
        wireless::disconnect(&networks);
    } else if joining || network.security == Security::Unsupported {
    } else if network.security.password() && asks {
        return focus.into_password(ssid);
    } else {
        wireless::join(&networks, network, None);
    }

    focus
}

// a device of `devices` made the default of `direction`, unless it is already or is gone
fn default(devices: &[sound::Device], node: sound::Node, direction: Direction) {
    if let Some(device) = devices
        .iter()
        .find(|device| device.node == node && !device.default)
    {
        sound::ask_default(device, direction);
    }
}

/*
 * a device pressed: a connected one is disconnected, a paired one connected, and one nearby paired,
 * then connected. One gone does nothing, as does any while something is being done to a device
 */
fn device(path: &str) {
    let Some(device) = Adapter::read()
        .devices
        .iter()
        .find(|device| device.path == path)
        .cloned()
    else {
        return;
    };

    if device.connected {
        bluez::disconnect(path);
    } else if device.paired {
        bluez::connect(path);
    } else {
        bluez::pair(path);
    }
}

// a paired device forgotten, unless something is being done to a device
fn forget(path: &str) {
    let adapter = Adapter::read().clone();

    if adapter
        .devices
        .iter()
        .any(|device| device.path == path && device.paired)
    {
        bluez::forget(&adapter.path, path);
    }
}

// joins with the password typed, back to the networks, where the join says how it goes
fn join(focus: Focus) -> Focus {
    let Some(Subsurface::Password { ssid, secret }) = &focus.sub else {
        return focus;
    };

    let networks = Networks::read().clone();

    if let Some(network) = networks.list.iter().find(|network| network.ssid == *ssid) {
        wireless::join(&networks, network, Some(secret.clone()));
    }

    focus.out()
}

// out of a sub-surface, its daemon stops being read for it
fn set(focus: Focus) {
    if !matches!(
        focus.sub,
        Some(Subsurface::Wifi | Subsurface::Password { .. })
    ) {
        wireless::unwatch();
    }

    if focus.sub != Some(Subsurface::Bluetooth) {
        bluez::unwatch();
    }

    store(focus);
}

// clears any Wi-Fi password draft or armed power confirmation once Controls closes or the session locks
pub fn follow() {
    fit();
    let close_password =
        IslandService::read().surface() != Some(Surface::Controls) || crate::lock::holds();
    if !close_password {
        return;
    }

    clear_armed();
    let mut focus = Focus::write();
    if matches!(focus.sub, Some(Subsurface::Password { .. })) {
        *focus = Focus::default();
        drop(focus);
        wireless::unwatch();
    } else {
        focus.quiet();
    }
}

pub fn fit() {
    let _ordered = super::fitting();
    let sub = {
        let visit = IslandService::read().visit();
        Focus::read().of(visit, false).sub
    };
    let height = if sub.is_some() {
        geometry::CONTROLS.height
    } else {
        let has_media = modules::on("media") && Playback::read().shown.is_some();
        let media_h = if has_media {
            MEDIA_PLAYING_H
        } else {
            MEDIA_IDLE_H
        };
        let notif_h = notif_list_height(notif_items().len());
        2.0 * INSET
            + HEADER
            + RADIO_H
            + SWITCH
            + media_h
            + SYSTEM_CARD_H
            + POWER_HEIGHT
            + NOTIF_HEADER_H
            + notif_h
            + 7.0 * GAP
    };
    super::ask(Surface::Controls, height, None);
}

pub fn start() {
    service::watch::<Notifications>(fit);
    service::watch::<Daemon>(fit);
    service::watch::<Playback>(fit);
    fit();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::island::presentation::Input;

    #[test]
    fn password_subsurface_clears_when_controls_closes_or_lock_holds() {
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "surfaces::controls::tests::password_subsurface_clears_child",
                "--nocapture",
            ])
            .env("KANADE_TEST_CONTROLS_PASSWORD", "1")
            .status()
            .unwrap();
        assert!(status.success());
    }

    #[test]
    fn password_subsurface_clears_child() {
        if std::env::var_os("KANADE_TEST_CONTROLS_PASSWORD").is_none() {
            return;
        }

        let now = Instant::now();
        {
            let mut island = IslandService::write();
            island.set_niri(Some(String::from("eDP-1")), false, now);
            island.open("eDP-1", Surface::Controls, now);
        }

        let visit = IslandService::read().visit();
        let mut focus = Focus::read().of(visit, true).into_password("corp-wifi");
        if let Some(Subsurface::Password { secret, .. }) = &mut focus.sub {
            secret.push('s');
            secret.push('3');
        }
        *Focus::write() = focus;

        follow();
        assert!(matches!(
            Focus::read().sub,
            Some(Subsurface::Password { .. })
        ));

        // Closing Controls clears the Wi-Fi password subsurface immediately.
        IslandService::write().input("eDP-1", Input::Collapse, now);
        follow();
        assert_eq!(Focus::read().sub, None);

        // Locking the session clears the Wi-Fi password even while Controls is open.
        IslandService::write().open("eDP-1", Surface::Controls, now);
        let visit = IslandService::read().visit();
        let mut focus = Focus::read().of(visit, true).into_password("corp-wifi");
        if let Some(Subsurface::Password { secret, .. }) = &mut focus.sub {
            secret.push('p');
            secret.push('w');
        }
        *Focus::write() = focus;

        crate::lock::pending_fixture();
        assert!(crate::lock::holds());
        follow();
        assert_eq!(Focus::read().sub, None);
    }
}
