use crate::color::ColorRef;
use crate::value::Value;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Length {
    Px(f32),
    Pct(f32),
    Rem(f32),
    Auto,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Row,
    Column,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Display {
    Flex,
    Grid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Start,
    Center,
    End,
    Stretch,
    Baseline,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Justify {
    Start,
    Center,
    End,
    Between,
    Around,
    Evenly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextAlign {
    Start,
    Center,
    End,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Timing {
    Ms(f32),
    Theme,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Easing {
    Linear,
    Ease,
    EaseIn,
    EaseOut,
    EaseInOut,
}

impl Easing {
    pub fn apply(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        let (x1, y1, x2, y2) = match self {
            Easing::Linear => return t,
            Easing::Ease => (0.25, 0.1, 0.25, 1.0),
            Easing::EaseIn => (0.42, 0.0, 1.0, 1.0),
            Easing::EaseOut => (0.0, 0.0, 0.58, 1.0),
            Easing::EaseInOut => (0.42, 0.0, 0.58, 1.0),
        };
        let bezier = |s: f32, p1: f32, p2: f32| 3.0 * (1.0 - s) * (1.0 - s) * s * p1 + 3.0 * (1.0 - s) * s * s * p2 + s * s * s;
        let (mut lo, mut hi) = (0.0, 1.0);
        for _ in 0..24 {
            let mid = (lo + hi) / 2.0;
            if bezier(mid, x1, x2) < t {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        bezier((lo + hi) / 2.0, y1, y2)
    }
}

impl Shadow {
    pub fn params(self) -> [f32; 3] {
        match self {
            Shadow::None => [0.0, 0.0, 0.0],
            Shadow::Sm => [1.0, 2.0, 0.10],
            Shadow::Md => [3.0, 6.0, 0.14],
            Shadow::Lg => [8.0, 14.0, 0.16],
            Shadow::Xl => [16.0, 24.0, 0.20],
        }
    }
}

pub fn timing(v: &Value, key: &str) -> Result<Timing, String> {
    let ms = match v {
        Value::Num(n) => *n as f32,
        Value::Str(s) if s == "theme" => return Ok(Timing::Theme),
        Value::Str(s) => {
            let parsed = match s.strip_suffix("ms") {
                Some(n) => n.trim().parse::<f32>().ok(),
                None => s.strip_suffix('s').and_then(|n| n.trim().parse::<f32>().ok()).map(|n| n * 1000.0),
            };
            parsed.ok_or_else(|| format!("'{key}' espera milisegundos (120, \"120ms\", \"0.2s\" o \"theme\"), no '{s}'"))?
        }
        _ => return Err(format!("'{key}' espera un número de milisegundos, recibió {}", v.type_name())),
    };
    if ms.is_finite() && ms >= 0.0 { Ok(Timing::Ms(ms)) } else { Err(format!("'{key}' no puede ser negativo")) }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollbarShow {
    Hover,
    Always,
    Never,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shadow {
    None,
    Sm,
    Md,
    Lg,
    Xl,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Track {
    Fr(f32),
    Px(f32),
    Auto,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Border {
    pub width: f32,
    pub dashed: bool,
    pub color: ColorRef,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Radius {
    Corners([f32; 4]),
    Full,
    Theme,
}

pub fn expect_map<'a>(v: &'a Value, key: &str) -> Result<&'a [(String, Value)], String> {
    v.as_map().ok_or_else(|| format!("'{key}' espera un dict, recibió {}", v.type_name()))
}

pub fn expect_num(v: &Value, key: &str) -> Result<f32, String> {
    match v {
        Value::Num(n) => Ok(*n as f32),
        _ => Err(format!("'{key}' espera un número, recibió {}", v.type_name())),
    }
}

pub fn expect_str<'a>(v: &'a Value, key: &str) -> Result<&'a str, String> {
    match v {
        Value::Str(s) => Ok(s),
        _ => Err(format!("'{key}' espera un texto, recibió {}", v.type_name())),
    }
}

pub fn boolean(v: &Value, key: &str) -> Result<bool, String> {
    match v {
        Value::Bool(b) => Ok(*b),
        _ => Err(format!("'{key}' espera True o False, recibió {}", v.type_name())),
    }
}

pub fn number_or_bool(v: &Value, key: &str) -> Result<f32, String> {
    match v {
        Value::Bool(b) => Ok(if *b { 1.0 } else { 0.0 }),
        _ => expect_num(v, key),
    }
}

fn number_with_suffix(s: &str, suffix: &str) -> Option<f32> {
    s.strip_suffix(suffix)?.trim().parse().ok()
}

pub fn length(v: &Value, key: &str) -> Result<Length, String> {
    let s = match v {
        Value::Num(n) => return Ok(Length::Px(*n as f32)),
        Value::Str(s) => s.trim(),
        _ => return Err(format!("'{key}' espera un número o texto, recibió {}", v.type_name())),
    };
    match s {
        "fill" => return Ok(Length::Pct(100.0)),
        "auto" => return Ok(Length::Auto),
        _ => {}
    }
    if let Some(n) = number_with_suffix(s, "%") {
        return Ok(Length::Pct(n));
    }
    if let Some(n) = number_with_suffix(s, "rem") {
        return Ok(Length::Rem(n));
    }
    if let Some(n) = number_with_suffix(s, "px").or_else(|| s.parse().ok()) {
        return Ok(Length::Px(n));
    }
    Err(format!("'{key}': '{s}' no es una medida válida (usa 16, \"50%\", \"2rem\", \"fill\" o \"auto\")"))
}

pub fn color(v: &Value, key: &str) -> Result<ColorRef, String> {
    ColorRef::parse(expect_str(v, key)?).map_err(|e| format!("'{key}': {e}"))
}

pub fn border(v: &Value, key: &str) -> Result<Border, String> {
    let s = match v {
        Value::Num(n) => {
            return Ok(Border { width: *n as f32, dashed: false, color: ColorRef::Token("subtle".into(), 1.0) });
        }
        _ => expect_str(v, key)?,
    };
    let mut b = Border { width: 1.0, dashed: false, color: ColorRef::Token("subtle".into(), 1.0) };
    for part in s.split_whitespace() {
        match part {
            "solid" => b.dashed = false,
            "dashed" => b.dashed = true,
            "none" => b.width = 0.0,
            _ => match part.trim_end_matches("px").parse::<f32>() {
                Ok(w) => b.width = w,
                Err(_) => b.color = ColorRef::parse(part).map_err(|e| format!("'{key}': {e}"))?,
            },
        }
    }
    Ok(b)
}

pub fn radius(v: &Value, key: &str) -> Result<Radius, String> {
    match v {
        Value::Num(n) => Ok(Radius::Corners([*n as f32; 4])),
        Value::Str(s) if s == "full" => Ok(Radius::Full),
        Value::Str(s) if s == "theme" => Ok(Radius::Theme),
        Value::List(items) if items.len() == 4 => {
            let mut c = [0.0; 4];
            for (slot, item) in c.iter_mut().zip(items) {
                *slot = expect_num(item, key)?;
            }
            Ok(Radius::Corners(c))
        }
        _ => Err(format!("'{key}' espera un número, \"full\" o 4 valores (sup-izq, sup-der, inf-der, inf-izq)")),
    }
}

pub fn tracks(v: &Value, key: &str) -> Result<Vec<Track>, String> {
    let one = |v: &Value| -> Result<Track, String> {
        match v {
            Value::Num(n) => Ok(Track::Px(*n as f32)),
            Value::Str(s) if s == "auto" => Ok(Track::Auto),
            Value::Str(s) => number_with_suffix(s, "fr")
                .map(Track::Fr)
                .or_else(|| number_with_suffix(s, "px").or_else(|| s.parse().ok()).map(Track::Px))
                .ok_or_else(|| format!("'{key}': pista de grid inválida '{s}'")),
            _ => Err(format!("'{key}': pista de grid inválida ({})", v.type_name())),
        }
    };
    match v {
        Value::Num(n) if *n >= 1.0 => Ok(vec![Track::Fr(1.0); *n as usize]),
        Value::Str(s) => s.split_whitespace().map(|p| one(&Value::Str(p.into()))).collect(),
        Value::List(items) => items.iter().map(one).collect(),
        _ => Err(format!("'{key}' espera un número de columnas o una lista de pistas")),
    }
}

pub fn font_size(v: &Value, key: &str) -> Result<f32, String> {
    let named = match v {
        Value::Num(n) => return Ok(*n as f32),
        Value::Str(s) => s.as_str(),
        _ => return Err(format!("'{key}' espera un número o un tamaño (xs, sm, base, lg, xl, 2xl...)")),
    };
    Ok(match named {
        "xs" => 12.0,
        "sm" => 14.0,
        "base" => 16.0,
        "lg" => 18.0,
        "xl" => 20.0,
        "2xl" => 24.0,
        "3xl" => 30.0,
        "4xl" => 36.0,
        "5xl" => 48.0,
        _ => return Err(format!("'{key}': tamaño desconocido '{named}'")),
    })
}

pub fn font_weight(v: &Value, key: &str) -> Result<f32, String> {
    let named = match v {
        Value::Num(n) => return Ok(*n as f32),
        Value::Str(s) => s.as_str(),
        _ => return Err(format!("'{key}' espera un número o un peso (light, normal, bold...)")),
    };
    Ok(match named {
        "thin" => 100.0,
        "light" => 300.0,
        "normal" => 400.0,
        "medium" => 500.0,
        "semibold" => 600.0,
        "bold" => 700.0,
        "black" => 900.0,
        _ => return Err(format!("'{key}': peso desconocido '{named}'")),
    })
}

macro_rules! keyword_parser {
    ($name:ident, $ty:ty, $($word:literal => $variant:expr),+ $(,)?) => {
        pub fn $name(v: &Value, key: &str) -> Result<$ty, String> {
            match expect_str(v, key)? {
                $($word => Ok($variant),)+
                other => Err(format!(
                    "'{key}': '{other}' no es válido (opciones: {})",
                    [$($word),+].join(", ")
                )),
            }
        }
    };
}

keyword_parser!(direction, Direction, "row" => Direction::Row, "column" => Direction::Column);
keyword_parser!(align, Align,
    "start" => Align::Start, "center" => Align::Center, "end" => Align::End,
    "stretch" => Align::Stretch, "baseline" => Align::Baseline);
keyword_parser!(justify, Justify,
    "start" => Justify::Start, "center" => Justify::Center, "end" => Justify::End,
    "between" => Justify::Between, "around" => Justify::Around, "evenly" => Justify::Evenly);
keyword_parser!(text_align, TextAlign,
    "start" => TextAlign::Start, "left" => TextAlign::Start, "center" => TextAlign::Center,
    "end" => TextAlign::End, "right" => TextAlign::End);
keyword_parser!(scrollbar_show, ScrollbarShow,
    "hover" => ScrollbarShow::Hover, "always" => ScrollbarShow::Always, "never" => ScrollbarShow::Never);
keyword_parser!(easing, Easing,
    "linear" => Easing::Linear, "ease" => Easing::Ease, "ease-in" => Easing::EaseIn,
    "ease-out" => Easing::EaseOut, "ease-in-out" => Easing::EaseInOut);
keyword_parser!(shadow, Shadow,
    "none" => Shadow::None, "sm" => Shadow::Sm, "md" => Shadow::Md, "lg" => Shadow::Lg, "xl" => Shadow::Xl);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_timings() {
        assert_eq!(timing(&Value::Num(120.0), "transition"), Ok(Timing::Ms(120.0)));
        assert_eq!(timing(&"200ms".into(), "transition"), Ok(Timing::Ms(200.0)));
        assert_eq!(timing(&"0.5s".into(), "transition"), Ok(Timing::Ms(500.0)));
        assert_eq!(timing(&"theme".into(), "transition"), Ok(Timing::Theme));
        assert!(timing(&"rápido".into(), "transition").is_err());
        assert!(timing(&Value::Num(-1.0), "transition").is_err());
    }

    #[test]
    fn parses_lengths() {
        assert_eq!(length(&Value::Num(12.0), "w"), Ok(Length::Px(12.0)));
        assert_eq!(length(&"100%".into(), "w"), Ok(Length::Pct(100.0)));
        assert_eq!(length(&"2rem".into(), "w"), Ok(Length::Rem(2.0)));
        assert_eq!(length(&"fill".into(), "w"), Ok(Length::Pct(100.0)));
        assert!(length(&"ancho".into(), "w").is_err());
    }

    #[test]
    fn parses_borders() {
        let b = border(&"2 dashed danger".into(), "border").unwrap();
        assert_eq!(b, Border { width: 2.0, dashed: true, color: ColorRef::Token("danger".into(), 1.0) });
        let b = border(&"1 primary/50".into(), "border").unwrap();
        assert_eq!(b.color, ColorRef::Token("primary".into(), 0.5));
    }

    #[test]
    fn parses_tracks() {
        assert_eq!(tracks(&Value::Num(3.0), "cols").unwrap().len(), 3);
        assert_eq!(tracks(&"200 1fr auto".into(), "cols").unwrap(), vec![Track::Px(200.0), Track::Fr(1.0), Track::Auto]);
    }
}
