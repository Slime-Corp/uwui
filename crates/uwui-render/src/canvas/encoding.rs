//! How the canvas writes its items' colors for the shader, which mixes them as they come.

use uwui::color::Color;

/// `color`'s linear numbers, its alpha kept from 0 to 1.
pub(super) fn straight(color: Color) -> [f32; 4] {
    let [r, g, b, alpha] = color.to_linear();
    [r, g, b, alpha.clamp(0.0, 1.0)]
}

/// The largest finite number of a target of floats, of 16 bits each.
const MOST_IN_FLOATS: f32 = 65_504.0;

/// `color`, straight and linear, as the shader lays it over the target: encoded as sRGB, then
/// multiplied by its alpha. That is the one way that the canvas mixes colors, as design tools and
/// browsers do, so that an interface looks the same whatever its target holds. A target of numbers
/// from 0 to 1 alone, `bounded`, shows a component beyond as the nearest; one of floats goes on along
/// the curve, to what it can hold. A component that is no number is 0.
pub(super) fn encoded(color: [f32; 4], bounded: bool) -> [f32; 4] {
    let [r, g, b, alpha] = color;
    let (least, most) = if bounded {
        (0.0, 1.0)
    } else {
        (-MOST_IN_FLOATS, MOST_IN_FLOATS)
    };
    let [r, g, b] = [r, g, b].map(|component| {
        if component.is_nan() {
            0.0
        } else {
            component.clamp(least, most)
        }
    });
    let mut encoded = Color::linear(r, g, b).to_srgb();
    if !bounded {
        // SDR white is 1 to the bit there: the curve rounds it to the number before, which a driver
        // may cut to the 16-bit float below. 8 bits round it to the same byte either way.
        for (encoded, linear) in encoded.iter_mut().zip([r, g, b]) {
            if linear == 1.0 {
                *encoded = 1.0;
            }
        }
    }
    let [r, g, b, _] = encoded;
    [r * alpha, g * alpha, b * alpha, alpha]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn white_and_black_are_exact_in_floats_and_a_color_is_encoded_before_its_alpha() {
        assert_eq!(encoded([1.0, 0.0, 1.0, 0.5], false), [0.5, 0.0, 0.5, 0.5]);
        let [red, ..] = encoded([0.25, 0.0, 0.0, 0.5], false);
        assert!((red - 0.5 * 0.537_099).abs() < 1e-5, "{red}");
    }

    #[test]
    fn a_target_holds_what_it_can_of_a_color_beyond_it() {
        let beyond = [-1.0, 4.0, f32::NAN, 1.0];
        let [red, green, blue, _] = encoded(beyond, true);
        assert!(red == 0.0 && (green - 1.0).abs() < 1e-6 && blue == 0.0);
        let [red, green, blue, _] = encoded(beyond, false);
        assert!(red < -0.999 && green > 1.8 && blue == 0.0);
        let [endless, ..] = encoded([f32::INFINITY, 0.0, 0.0, 1.0], false);
        assert!(endless.is_finite() && endless > 100.0, "{endless}");
    }
}
