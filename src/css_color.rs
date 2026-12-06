//! Pure, side-effect-free CSS color parser supporting `#hex`, `rgb()`/`rgba()`,
//! `color-mix(in srgb, ...)`, and `transparent`.

/// 8-bit RGBA color value used by theme tokens and the native renderer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RgbaColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl RgbaColor {
    /// Opaque RGB color constructor.
    #[must_use]
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    /// Translucent RGBA color constructor.
    #[must_use]
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }
}

/// Parses a CSS color string (`#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa`, `rgb(...)`, `rgba(...)`,
/// `color-mix(in srgb, ...)`, `transparent`).
#[must_use]
pub fn parse_css_color(input: &str) -> Option<RgbaColor> {
    let trimmed = input.trim();
    if trimmed.eq_ignore_ascii_case("transparent") {
        return Some(RgbaColor::rgba(0, 0, 0, 0));
    }

    if let Some(hex) = trimmed.strip_prefix('#') {
        return parse_hex_color(hex);
    }

    let lower = trimmed.to_ascii_lowercase();
    if let Some(inner) = lower
        .strip_prefix("rgba(")
        .and_then(|s| s.strip_suffix(')'))
        .or_else(|| lower.strip_prefix("rgb(").and_then(|s| s.strip_suffix(')')))
    {
        return parse_rgb_function(inner);
    }

    if let Some(inner) = lower
        .strip_prefix("color-mix(")
        .and_then(|s| s.strip_suffix(')'))
    {
        return parse_color_mix(inner);
    }

    None
}

fn split_top_level_commas(input: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (idx, ch) in input.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                parts.push(input[start..idx].trim());
                start = idx + 1;
            }
            _ => {}
        }
    }
    parts.push(input[start..].trim());
    parts
}

fn parse_color_mix_stop(stop: &str) -> Option<(RgbaColor, Option<f32>)> {
    let tokens: Vec<&str> = stop.split_whitespace().collect();
    if tokens.is_empty() {
        return None;
    }

    let parse_pct = |s: &str| -> Option<f32> {
        let val = s.strip_suffix('%')?.trim().parse::<f32>().ok()?;
        (val.is_finite() && (0.0..=100.0).contains(&val)).then_some(val)
    };

    if tokens.len() >= 2 {
        if let Some(pct) = tokens.last().and_then(|t| parse_pct(t)) {
            let color_expr = stop.trim_end_matches(tokens.last()?).trim();
            return parse_css_color(color_expr).map(|c| (c, Some(pct)));
        }
        if let Some(pct) = tokens.first().and_then(|t| parse_pct(t)) {
            let color_expr = stop.trim_start_matches(tokens.first()?).trim();
            return parse_css_color(color_expr).map(|c| (c, Some(pct)));
        }
    }

    parse_css_color(stop).map(|c| (c, None))
}

fn parse_color_mix(inner: &str) -> Option<RgbaColor> {
    let args = split_top_level_commas(inner);
    if args.len() != 3 {
        return None;
    }

    let mut space_tokens = args.first()?.split_whitespace();
    if !matches!(
        (
            space_tokens.next(),
            space_tokens.next(),
            space_tokens.next()
        ),
        (Some("in"), Some("srgb"), None)
    ) {
        return None;
    }

    let (c1, p1) = parse_color_mix_stop(args.get(1)?)?;
    let (c2, p2) = parse_color_mix_stop(args.get(2)?)?;

    let (raw_w1, raw_w2) = match (p1, p2) {
        (Some(a), Some(b)) => (a, b),
        (Some(a), None) => (a, 100.0 - a),
        (None, Some(b)) => (100.0 - b, b),
        (None, None) => (50.0, 50.0),
    };

    let sum = raw_w1 + raw_w2;
    if sum <= 0.0 {
        return None;
    }
    let alpha_mult = (sum / 100.0).clamp(0.0, 1.0);
    let w1 = raw_w1 / sum;
    let w2 = raw_w2 / sum;

    let a1 = f32::from(c1.a) / 255.0;
    let a2 = f32::from(c2.a) / 255.0;
    let mixed_alpha = (a1 * w1 + a2 * w2) * alpha_mult;
    if mixed_alpha <= 0.0 {
        return Some(RgbaColor::rgba(0, 0, 0, 0));
    }

    let premul_sum_a = a1 * w1 + a2 * w2;
    let r = (f32::from(c1.r) * a1 * w1 + f32::from(c2.r) * a2 * w2) / premul_sum_a;
    let g = (f32::from(c1.g) * a1 * w1 + f32::from(c2.g) * a2 * w2) / premul_sum_a;
    let b = (f32::from(c1.b) * a1 * w1 + f32::from(c2.b) * a2 * w2) / premul_sum_a;

    Some(RgbaColor::rgba(
        round_f32_clamped_u8(r),
        round_f32_clamped_u8(g),
        round_f32_clamped_u8(b),
        round_unit_to_u8(mixed_alpha),
    ))
}

fn parse_hex_color(hex: &str) -> Option<RgbaColor> {
    let bytes = hex.as_bytes();
    let digit = |b: u8| -> Option<u8> {
        match b {
            b'0'..=b'9' => Some(b - b'0'),
            b'a'..=b'f' => Some(b - b'a' + 10),
            b'A'..=b'F' => Some(b - b'A' + 10),
            _ => None,
        }
    };
    let pair = |hi: u8, lo: u8| -> Option<u8> { Some((digit(hi)? << 4) | digit(lo)?) };
    let dup = |nib: u8| -> Option<u8> {
        let d = digit(nib)?;
        Some((d << 4) | d)
    };

    match bytes {
        [r, g, b] => Some(RgbaColor::rgb(dup(*r)?, dup(*g)?, dup(*b)?)),
        [r, g, b, a] => Some(RgbaColor::rgba(dup(*r)?, dup(*g)?, dup(*b)?, dup(*a)?)),
        [r1, r2, g1, g2, b1, b2] => Some(RgbaColor::rgb(
            pair(*r1, *r2)?,
            pair(*g1, *g2)?,
            pair(*b1, *b2)?,
        )),
        [r1, r2, g1, g2, b1, b2, a1, a2] => Some(RgbaColor::rgba(
            pair(*r1, *r2)?,
            pair(*g1, *g2)?,
            pair(*b1, *b2)?,
            pair(*a1, *a2)?,
        )),
        _ => None,
    }
}

fn parse_rgb_function(inner: &str) -> Option<RgbaColor> {
    let (rgb_part, slash_alpha) = match inner.split_once('/') {
        Some((lhs, rhs)) => (lhs.trim(), Some(rhs.trim())),
        None => (inner.trim(), None),
    };

    let channels: Vec<&str> = if rgb_part.contains(',') {
        rgb_part.split(',').map(str::trim).collect()
    } else {
        rgb_part.split_whitespace().collect()
    };

    if channels.len() < 3 || channels.len() > 4 {
        return None;
    }

    let r = parse_channel_u8(channels.first()?)?;
    let g = parse_channel_u8(channels.get(1)?)?;
    let b = parse_channel_u8(channels.get(2)?)?;

    let alpha_raw = slash_alpha.or_else(|| channels.get(3).copied());
    let a = match alpha_raw {
        Some(raw) => parse_alpha_u8(raw)?,
        None => 255,
    };

    Some(RgbaColor::rgba(r, g, b, a))
}

fn parse_channel_u8(raw: &str) -> Option<u8> {
    let trimmed = raw.trim();
    if let Some(pct_str) = trimmed.strip_suffix('%') {
        let pct = pct_str.trim().parse::<f32>().ok()?;
        if !pct.is_finite() {
            return None;
        }
        return Some(round_unit_to_u8(pct.clamp(0.0, 100.0) / 100.0));
    }

    let val = trimmed.parse::<f32>().ok()?;
    if !val.is_finite() {
        return None;
    }
    Some(round_f32_clamped_u8(val))
}

fn parse_alpha_u8(raw: &str) -> Option<u8> {
    let trimmed = raw.trim();
    if let Some(pct_str) = trimmed.strip_suffix('%') {
        let pct = pct_str.trim().parse::<f32>().ok()?;
        if !pct.is_finite() {
            return None;
        }
        return Some(round_unit_to_u8(pct.clamp(0.0, 100.0) / 100.0));
    }

    let val = trimmed.parse::<f32>().ok()?;
    if !val.is_finite() {
        return None;
    }
    Some(round_unit_to_u8(val.clamp(0.0, 1.0)))
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn round_unit_to_u8(unit: f32) -> u8 {
    (unit * 255.0).round().clamp(0.0, 255.0) as u8
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn round_f32_clamped_u8(val: f32) -> u8 {
    val.round().clamp(0.0, 255.0) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hex_rgb_and_color_mix_variants() {
        assert_eq!(parse_css_color("#fff"), Some(RgbaColor::rgb(255, 255, 255)));
        assert_eq!(parse_css_color("#0c0c0e"), Some(RgbaColor::rgb(12, 12, 14)));
        assert_eq!(
            parse_css_color("#11223380"),
            Some(RgbaColor::rgba(0x11, 0x22, 0x33, 0x80))
        );
        assert_eq!(
            parse_css_color("rgb(255 255 255 / 10%)"),
            Some(RgbaColor::rgba(255, 255, 255, 26))
        );
        assert_eq!(
            parse_css_color("rgba(239, 68, 68, 0.5)"),
            Some(RgbaColor::rgba(239, 68, 68, 128))
        );
        assert_eq!(
            parse_css_color("color-mix(in srgb, #cba6f7 16%, transparent)"),
            Some(RgbaColor::rgba(0xcb, 0xa6, 0xf7, 41))
        );
        assert_eq!(
            parse_css_color("transparent"),
            Some(RgbaColor::rgba(0, 0, 0, 0))
        );
        assert_eq!(parse_css_color("url(https://evil.test)"), None);
        assert_eq!(
            parse_css_color("color-mix(in  srgb, #fff 50%, #000)"),
            Some(RgbaColor::rgb(128, 128, 128))
        );
        assert_eq!(
            parse_css_color("color-mix(in srgb-linear, #fff 50%, #000)"),
            None
        );
        assert_eq!(parse_css_color("color-mix(in oklab, #fff 50%, #000)"), None);
    }
}
