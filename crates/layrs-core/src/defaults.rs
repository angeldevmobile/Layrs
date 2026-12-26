use layrs_style::{ColorRef, Decl, Responsive, Value};

use crate::tree::Kind;

fn map(pairs: &[(&str, Value)]) -> Vec<(String, Value)> {
    pairs.iter().map(|(k, v)| (k.to_string(), v.clone())).collect()
}

pub fn for_kind(kind: Kind) -> Decl {
    let entries = match kind {
        Kind::Box | Kind::Text | Kind::Scroll | Kind::List | Kind::Icon | Kind::Image | Kind::Spinner | Kind::Layer | Kind::Float | Kind::Tip | Kind::Sweep | Kind::Canvas | Kind::Dial => return Decl::default(),
        Kind::Button => map(&[
            ("bg", "primary".into()),
            ("color", "on-primary".into()),
            ("radius", "theme".into()),
            ("px", 16.0.into()),
            ("h", 36.0.into()),
            ("weight", "medium".into()),
            ("text_align", "center".into()),
            ("shrink", 0.0.into()),
            ("transition", "theme".into()),
            ("hover", Value::Map(map(&[("bg", "primary/85".into())]))),
            ("pressed", Value::Map(map(&[("bg", "primary/70".into())]))),
            ("disabled", Value::Map(map(&[("opacity", 0.45.into())]))),
        ]),
        Kind::Input => map(&[
            ("bg", "surface".into()),
            ("color", "text".into()),
            ("border", "1 subtle".into()),
            ("radius", "theme".into()),
            ("px", 10.0.into()),
            ("h", 36.0.into()),
            ("transition", "theme".into()),
            ("hover", Value::Map(map(&[("border", "1 muted".into())]))),
            ("focus", Value::Map(map(&[("border", "1 primary".into())]))),
            ("disabled", Value::Map(map(&[("opacity", 0.5.into())]))),
        ]),
    };
    Decl::parse(&entries).expect("default styles are valid")
}

pub fn with_defaults(kind: Kind, decl: &Decl) -> Decl {
    let mut full = for_kind(kind);
    full.merge(decl);
    if kind == Kind::Button
        && let Some(bg) = &decl.base.bg
    {
        for (layer, own, strength) in [(&mut full.hover, &decl.hover, 0.85), (&mut full.pressed, &decl.pressed, 0.7)] {
            if own.as_ref().is_none_or(|p| p.bg.is_none()) {
                layer.get_or_insert_with(Box::default).bg = Some(fade(bg, strength));
            }
        }
    }
    full
}

fn fade(bg: &Responsive<ColorRef>, strength: f32) -> Responsive<ColorRef> {
    let one = |c: &ColorRef| match c {
        ColorRef::Token(name, alpha) => ColorRef::Token(name.clone(), alpha * strength),
        ColorRef::Rgba(color) => ColorRef::Rgba(color.with_alpha(color.a * strength)),
    };
    match bg {
        Responsive::One(c) => Responsive::One(one(c)),
        Responsive::By(entries) => Responsive::By(entries.iter().map(|(k, c)| (k.clone(), one(c))).collect()),
    }
}

pub fn root() -> Decl {
    Decl::parse(&map(&[("bg", "background".into())])).expect("root style is valid")
}
