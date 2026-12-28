//! A pane: what the Island's body, the Dock and the Banners are drawn on, as the finish says. The
//! solid finishes fill the body's outline, one rounded rect or two united, with the fill a hair
//! lighter at the top, a top light edge and a rim. Blur is the tinted solid, translucent, over what
//! the compositor blurs behind it (ADR 0057).

mod blob;
mod blur;
mod body;
mod shader;

pub use self::blob::{Dot, blob};
pub use self::blur::{FILL as BLUR_FILL, behind as blurred, blurs};
pub use self::body::{Body, Join};
pub use self::shader::{shader, shadow_shader};

use kanade_runtime::{Color, Rectangle};

use crate::theme;

// a body's size and shape
#[derive(Debug, Clone, PartialEq)]
pub struct Pane {
    pub width: f32,
    pub height: f32,
    pub radius: f32,
    pub flat_top: bool,

    // the top corners curve out into the edge the pane hangs from, this far on each side
    pub ear: f32,

    // a light along the bottom rim in this color, none for none
    pub glow: Option<Color>,

    // how far a light has swept across the pane, nothing at 0 and at 1
    pub sweep: f32,

    /*
     * the pane as two rects united, as the Island with the Dock (ADR 0031), by their places in a
     * pane `width` and `height` big; the shader then cuts the fill to the outline, as no rounded
     * rect clips it. None for one rounded rect
     */
    pub united: Option<Body>,
}

// how strong the light along the bottom rim is
const GLOW: f32 = 0.6;

// the shader's values, by row
const GLOW_ROW: usize = 1;
const SWEEP_ROW: usize = 2;
const BODY_ROW: usize = 1;
const FILL_ROW: usize = 4;
const LIT_ROW: usize = 5;
const EDGE_ROW: usize = 6;
const RIM_ROW: usize = 7;

/*
 * the pane as big as the body and drawn from its top left corner under the content; the shader
 * cuts it to the body's outline. As many layers whatever else is drawn, so the targets of the
 * content over it keep their place mid-press or mid-drag
 */
pub fn layer(pane: Pane) -> Rectangle {
    let mut values = vec![[0.0; 4]; RIM_ROW + 1];

    let flat_top = if pane.flat_top { 1.0 } else { 0.0 };
    values[0] = [pane.radius, flat_top, pane.ear, 0.0];
    if let Some(glow) = pane.glow {
        values[GLOW_ROW] = rgba(glow);
        values[GLOW_ROW][3] = GLOW;
    }
    values[SWEEP_ROW] = [pane.sweep, 0.0, 0.0, 0.0];

    if let Some(body) = pane.united
        && let Some(join) = body.join
    {
        let clamp =
            |width: f32, height: f32, radius: f32| radius.min(width / 2.0).min(height / 2.0);

        values[0] = [clamp(body.width, body.height, body.radius), flat_top, 0.0, 1.0];
        values[BODY_ROW] = [body.x, body.y, body.width, body.height];
        values[BODY_ROW + 1] = [join.x, join.y, join.width, join.height];
        values[BODY_ROW + 2] = [
            clamp(join.width, join.height, join.radius),
            join.blend,
            0.0,
            0.0,
        ];
    }

    let surface = theme::island().surface;

    // Blur's panes are the tinted solid's, translucent over what the compositor blurs behind them
    let mut fill = rgba(surface);

    if blur::translucent() {
        fill[3] *= blur::FILL;
    }

    values[FILL_ROW] = fill;
    values[LIT_ROW] = rgba(theme::tint::lit(surface));
    values[EDGE_ROW] = rgba(theme::pane_edge());
    values[RIM_ROW] = rgba(theme::pane_rim());

    // the ears lie beside the body, so the pane is that much wider than it
    Rectangle::new()
        .width(pane.width + 2.0 * pane.ear)
        .height(pane.height)
        .shader(shader().clone())
        .shader_values(values)
}

/*
 * the body's own fill, translucent over the blur as the pane is: what a Satellite standing apart
 * is filled with, so a dot and the body are one pane (ADR 0101)
 */
pub fn body_fill() -> Color {
    let surface = theme::island().surface;

    if blur::translucent() {
        theme::faded(surface, blur::FILL)
    } else {
        surface
    }
}

fn rgba(color: Color) -> [f32; 4] {
    [
        f32::from(color.red()) / 255.0,
        f32::from(color.green()) / 255.0,
        f32::from(color.blue()) / 255.0,
        f32::from(color.alpha()) / 255.0,
    ]
}
