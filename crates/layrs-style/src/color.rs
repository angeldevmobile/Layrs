#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const TRANSPARENT: Color = Color::rgba(0.0, 0.0, 0.0, 0.0);
    pub const WHITE: Color = Color::rgba(1.0, 1.0, 1.0, 1.0);
    pub const BLACK: Color = Color::rgba(0.0, 0.0, 0.0, 1.0);
    pub const MISSING: Color = Color::rgba(1.0, 0.0, 1.0, 1.0);

    pub const fn rgba(r: f32, g: f32, b: f32, a: f32) -> Self {
        Color { r, g, b, a }
    }

    pub fn hex(s: &str) -> Option<Self> {
        let s = s.strip_prefix('#')?;
        let digit = |i: usize| u8::from_str_radix(&s[i..i + 1], 16).ok().map(|d| d * 17);
        let byte = |i: usize| u8::from_str_radix(s.get(i..i + 2)?, 16).ok();
        let [r, g, b, a] = match s.len() {
            3 => [digit(0)?, digit(1)?, digit(2)?, 255],
            4 => [digit(0)?, digit(1)?, digit(2)?, digit(3)?],
            6 => [byte(0)?, byte(2)?, byte(4)?, 255],
            8 => [byte(0)?, byte(2)?, byte(4)?, byte(6)?],
            _ => return None,
        };
        Some(Self::from_rgba8(r, g, b, a))
    }

    pub fn from_rgba8(r: u8, g: u8, b: u8, a: u8) -> Self {
        Color::rgba(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a as f32 / 255.0)
    }

    pub fn to_rgba8(self) -> [u8; 4] {
        [self.r, self.g, self.b, self.a].map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8)
    }

    pub fn with_alpha(self, factor: f32) -> Self {
        Color { a: self.a * factor, ..self }
    }

    pub fn mix(self, to: Color, t: f32) -> Self {
        let a = self.a + (to.a - self.a) * t;
        if a <= 0.0 {
            return Color { a: 0.0, ..to };
        }
        let channel = |x: f32, y: f32| (x * self.a + (y * to.a - x * self.a) * t) / a;
        Color::rgba(channel(self.r, to.r), channel(self.g, to.g), channel(self.b, to.b), a)
    }

    pub fn lerp(self, to: Color, t: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * t;
        Color::rgba(mix(self.r, to.r), mix(self.g, to.g), mix(self.b, to.b), mix(self.a, to.a))
    }
}

const HUES: &[(&str, f32, f32)] = &[
    ("slate", 257.0, 0.040),
    ("gray", 264.0, 0.025),
    ("zinc", 286.0, 0.014),
    ("neutral", 0.0, 0.0),
    ("stone", 56.0, 0.012),
    ("red", 25.0, 0.22),
    ("orange", 50.0, 0.19),
    ("amber", 75.0, 0.17),
    ("yellow", 95.0, 0.17),
    ("lime", 130.0, 0.20),
    ("green", 150.0, 0.19),
    ("emerald", 163.0, 0.16),
    ("teal", 185.0, 0.13),
    ("cyan", 210.0, 0.14),
    ("sky", 235.0, 0.15),
    ("blue", 262.0, 0.20),
    ("indigo", 277.0, 0.20),
    ("violet", 293.0, 0.22),
    ("purple", 305.0, 0.23),
    ("fuchsia", 322.0, 0.25),
    ("pink", 354.0, 0.20),
    ("rose", 12.0, 0.22),
];

const STEPS: &[(u16, f32, f32)] = &[
    (50, 0.975, 0.07),
    (100, 0.940, 0.17),
    (200, 0.885, 0.33),
    (300, 0.810, 0.56),
    (400, 0.710, 0.83),
    (500, 0.630, 1.00),
    (600, 0.555, 1.00),
    (700, 0.480, 0.89),
    (800, 0.410, 0.72),
    (900, 0.355, 0.56),
    (950, 0.260, 0.39),
];

pub fn palette(name: &str, step: u16) -> Option<Color> {
    let &(_, hue, chroma) = HUES.iter().find(|(n, ..)| *n == name)?;
    let &(_, lightness, factor) = STEPS.iter().find(|(s, ..)| *s == step)?;
    Some(oklch(lightness, chroma * factor, hue))
}

pub fn oklch(l: f32, c: f32, hue: f32) -> Color {
    let (mut lo, mut hi) = (0.0, c);
    if let Some(color) = oklch_in_gamut(l, c, hue) {
        return color;
    }
    for _ in 0..24 {
        let mid = (lo + hi) / 2.0;
        if oklch_in_gamut(l, mid, hue).is_some() {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    oklch_in_gamut(l, lo, hue).unwrap_or(Color::BLACK)
}

fn oklch_in_gamut(l: f32, c: f32, hue: f32) -> Option<Color> {
    let h = hue.to_radians();
    let (a, b) = (c * h.cos(), c * h.sin());
    let l_ = (l + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
    let m_ = (l - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
    let s_ = (l - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    let lin = [
        4.076_741_7 * l_ - 3.307_711_6 * m_ + 0.230_969_94 * s_,
        -1.268_438 * l_ + 2.609_757_4 * m_ - 0.341_319_38 * s_,
        -0.004_196_086_3 * l_ - 0.703_418_6 * m_ + 1.707_614_7 * s_,
    ];
    if lin.iter().any(|v| !(-1e-4..=1.0001).contains(v)) {
        return None;
    }
    let [r, g, b] = lin.map(|v| {
        let v = v.clamp(0.0, 1.0);
        if v <= 0.003_130_8 { 12.92 * v } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
    });
    Some(Color::rgba(r, g, b, 1.0))
}

#[derive(Clone, Debug, PartialEq)]
pub enum ColorRef {
    Rgba(Color),
    Token(String, f32),
}

impl ColorRef {
    pub fn parse(s: &str) -> Result<Self, String> {
        let s = s.trim();
        let (base, alpha) = match s.rsplit_once('/') {
            Some((base, pct)) => {
                let pct: f32 = pct
                    .trim()
                    .parse()
                    .map_err(|_| format!("invalid opacity in color '{s}'"))?;
                (base.trim(), pct / 100.0)
            }
            None => (s, 1.0),
        };
        if base.is_empty() {
            return Err(format!("empty color in '{s}'"));
        }
        if base.starts_with('#') {
            return Color::hex(base)
                .map(|c| ColorRef::Rgba(c.with_alpha(alpha)))
                .ok_or_else(|| format!("invalid hex color '{base}'"));
        }
        let named = match base {
            "transparent" => Some(Color::TRANSPARENT),
            "white" => Some(Color::WHITE),
            "black" => Some(Color::BLACK),
            _ => None,
        };
        if let Some(c) = named {
            return Ok(ColorRef::Rgba(c.with_alpha(alpha)));
        }
        if let Some((name, step)) = base.rsplit_once('-')
            && let Ok(step) = step.parse::<u16>()
            && HUES.iter().any(|(n, ..)| *n == name)
        {
            return palette(name, step)
                .map(|c| ColorRef::Rgba(c.with_alpha(alpha)))
                .ok_or_else(|| format!("unknown palette color '{base}'"));
        }
        Ok(ColorRef::Token(base.to_string(), alpha))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hex_palette_and_tokens() {
        assert_eq!(Color::hex("#fff"), Some(Color::WHITE));
        assert_eq!(Color::hex("#00000000"), Some(Color::TRANSPARENT));
        assert!(matches!(ColorRef::parse("blue-500"), Ok(ColorRef::Rgba(_))));
        assert_eq!(ColorRef::parse("primary/40"), Ok(ColorRef::Token("primary".into(), 0.4)));
        assert!(ColorRef::parse("blue-555").is_err());
        assert!(ColorRef::parse("#12").is_err());
    }

    #[test]
    fn palette_is_ordered_by_lightness() {
        let light = palette("blue", 100).unwrap();
        let dark = palette("blue", 900).unwrap();
        assert!(light.r + light.g + light.b > dark.r + dark.g + dark.b);
    }
}
