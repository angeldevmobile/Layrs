use layrs_style::{Decl, Value};

use crate::tree::Kind;

fn map(pairs: &[(&str, Value)]) -> Vec<(String, Value)> {
    pairs.iter().map(|(k, v)| (k.to_string(), v.clone())).collect()
}

pub fn for_kind(kind: Kind) -> Decl {
    let entries = match kind {
        Kind::Box | Kind::Text | Kind::Scroll | Kind::List | Kind::Icon | Kind::Spinner => return Decl::default(),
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

pub fn root() -> Decl {
    Decl::parse(&map(&[("bg", "background".into())])).expect("root style is valid")
}
