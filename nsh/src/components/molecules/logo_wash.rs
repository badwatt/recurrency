//! The ambient colour a card takes from its logo: the image itself, blurred
//! and enlarged behind the content, dimmed so the text stays readable. It is
//! the native copy of the frontend's logo wash, down to its numbers.

use nsh_base::theme;
use nsh_core::prelude::*;

/// The image's own opacity, blur, saturation and scale. The frontend sets
/// `opacity:0.28` under a `0.75` veil; on this surface that reads almost flat,
/// so the wash is drawn closer to what the frontend actually looks like — the
/// brand colour across the card, fading from the logo's corner.
const OPACITY: f32 = 0.72;
const BLUR: f32 = 52.0;
const SATURATION: f32 = 1.7;
const SCALE: f32 = 1.35;
/// The card-coloured veil over it, as an element opacity.
const VEIL: f32 = 0.55;

/// The wash for `logo`, filling the card it is placed in. A card without one
/// keeps its plain background. Cards must be `relative` (and clip) for it to
/// cover them.
pub fn logo_wash(logo: Option<String>) -> AnyElement {
    let Some(url) = logo.filter(|url| !url.trim().is_empty()) else {
        return view().h(px(0.0)).into_element();
    };
    view()
        .absolute()
        .inset_0()
        .child(
            image(url)
                .w_full()
                .h_full()
                .object_fit(ResizeMode::Cover)
                .blur(px(BLUR))
                .saturate(SATURATION)
                .scale(SCALE)
                .opacity(OPACITY),
        )
        .child(
            view()
                .absolute()
                .inset_0()
                .bg(move || theme().card)
                .opacity(VEIL),
        )
        .into_element()
}
