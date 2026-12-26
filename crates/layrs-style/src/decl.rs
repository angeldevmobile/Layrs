use crate::color::ColorRef;
use crate::parse::{
    self as p, Align, Border, Direction, Display, Easing, Justify, Length, Radius, ScrollbarShow, Shadow, TextAlign, Timing, Track,
};
use crate::responsive::Responsive;
use crate::value::Value;

macro_rules! props {
    ($($field:ident: $ty:ty),* $(,)?) => {
        #[derive(Clone, Debug, Default, PartialEq)]
        pub struct Props {
            $(pub $field: Option<Responsive<$ty>>,)*
        }

        impl Props {
            pub fn merge(&mut self, over: &Props) {
                $(if over.$field.is_some() {
                    self.$field = over.$field.clone();
                })*
            }

            pub fn responsive(&self) -> bool {
                false $(|| matches!(self.$field, Some(Responsive::By(_))))*
            }
        }
    };
}

props! {
    display: Display,
    direction: Direction,
    w: Length, h: Length,
    min_w: Length, min_h: Length,
    max_w: Length, max_h: Length,
    pt: Length, pr: Length, pb: Length, pl: Length,
    mt: Length, mr: Length, mb: Length, ml: Length,
    gap_x: Length, gap_y: Length,
    grow: f32, shrink: f32, basis: Length,
    align: Align, justify: Justify, align_self: Align,
    wrap: bool,
    cols: Vec<Track>, rows: Vec<Track>,
    col_span: u16, row_span: u16,
    hidden: bool,
    bg: ColorRef, color: ColorRef,
    border_t: Border, border_r: Border, border_b: Border, border_l: Border,
    radius: Radius,
    shadow: Shadow,
    opacity: f32,
    scale: f32,
    translate_x: f32,
    translate_y: f32,
    clip: bool,
    transition: Timing,
    easing: Easing,
    size: f32,
    weight: f32,
    mono: bool,
    italic: bool,
    font: String,
    text_align: TextAlign,
    truncate: bool,
    line_height: f32,
    placeholder_color: ColorRef,
    selection_color: ColorRef,
    caret_color: ColorRef,
    scrollbar: ScrollbarShow,
    scrollbar_color: ColorRef,
    scrollbar_size: f32,
    stroke: f32,
    ring: Border,
    ring_offset: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Decl {
    pub base: Props,
    pub hover: Option<Box<Props>>,
    pub pressed: Option<Box<Props>>,
    pub focus: Option<Box<Props>>,
    pub focus_visible: Option<Box<Props>>,
    pub disabled: Option<Box<Props>>,
    pub active: Option<Box<Props>>,
    pub drop: Option<Box<Props>>,
    pub enter: Option<Box<Props>>,
    pub exit: Option<Box<Props>>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Interaction {
    pub hovered: bool,
    pub pressed: bool,
    pub focused: bool,
    pub focus_visible: bool,
    pub disabled: bool,
    pub active: bool,
    pub dropping: bool,
}

const STATES: &[&str] = &["hover", "pressed", "focus", "focus_visible", "disabled", "active", "drop", "enter", "exit"];

impl Decl {
    pub fn parse(entries: &[(String, Value)]) -> Result<Decl, String> {
        let mut decl = Decl::default();
        for (key, value) in entries {
            let slot = match key.as_str() {
                "hover" => &mut decl.hover,
                "pressed" => &mut decl.pressed,
                "focus" => &mut decl.focus,
                "focus_visible" => &mut decl.focus_visible,
                "disabled" => &mut decl.disabled,
                "active" => &mut decl.active,
                "drop" => &mut decl.drop,
                "enter" => &mut decl.enter,
                "exit" => &mut decl.exit,
                _ => continue,
            };
            let map = p::expect_map(value, key)?;
            let mut props = slot.take().unwrap_or_default();
            props.merge(&Props::parse(map, Some(key))?);
            *slot = Some(props);
        }
        let plain: Vec<_> = entries.iter().filter(|(k, _)| !STATES.contains(&k.as_str())).cloned().collect();
        decl.base = Props::parse(&plain, None)?;
        Ok(decl)
    }

    pub fn merge(&mut self, over: &Decl) {
        self.base.merge(&over.base);
        for (mine, theirs) in [
            (&mut self.hover, &over.hover),
            (&mut self.pressed, &over.pressed),
            (&mut self.focus, &over.focus),
            (&mut self.focus_visible, &over.focus_visible),
            (&mut self.disabled, &over.disabled),
            (&mut self.active, &over.active),
            (&mut self.drop, &over.drop),
            (&mut self.enter, &over.enter),
            (&mut self.exit, &over.exit),
        ] {
            if let Some(theirs) = theirs {
                mine.get_or_insert_with(Box::default).merge(theirs);
            }
        }
    }

    pub fn responsive(&self) -> bool {
        let layers = [&self.hover, &self.pressed, &self.focus, &self.focus_visible, &self.disabled, &self.active, &self.drop, &self.enter, &self.exit];
        self.base.responsive() || layers.into_iter().flatten().any(|p| p.responsive())
    }

    pub fn color_tokens(&self) -> Vec<&str> {
        fn all<T>(r: &Option<Responsive<T>>) -> Vec<&T> {
            match r {
                None => Vec::new(),
                Some(Responsive::One(v)) => vec![v],
                Some(Responsive::By(entries)) => entries.iter().map(|(_, v)| v).collect(),
            }
        }
        let mut names = Vec::new();
        let layers = [&self.hover, &self.pressed, &self.focus, &self.focus_visible, &self.disabled, &self.active, &self.drop, &self.enter, &self.exit];
        for props in std::iter::once(&self.base).chain(layers.into_iter().flatten().map(|b| &**b)) {
            let colors = [&props.bg, &props.color, &props.placeholder_color, &props.selection_color, &props.caret_color, &props.scrollbar_color];
            let borders = [&props.border_t, &props.border_r, &props.border_b, &props.border_l, &props.ring];
            let refs = colors.into_iter().flat_map(all).chain(borders.into_iter().flat_map(all).map(|b| &b.color));
            for c in refs {
                if let ColorRef::Token(name, _) = c
                    && !names.contains(&name.as_str())
                {
                    names.push(name.as_str());
                }
            }
        }
        names
    }

    pub fn has_state(&self, state: &str) -> bool {
        match state {
            "hover" => self.hover.is_some(),
            "pressed" => self.pressed.is_some(),
            "focus" => self.focus.is_some(),
            "focus_visible" => self.focus_visible.is_some(),
            "disabled" => self.disabled.is_some(),
            "active" => self.active.is_some(),
            "drop" => self.drop.is_some(),
            "enter" => self.enter.is_some(),
            "exit" => self.exit.is_some(),
            _ => false,
        }
    }

    pub fn effective(&self, st: Interaction) -> Props {
        let mut props = self.base.clone();
        let layers = [
            (st.hovered && !st.disabled, &self.hover),
            (st.active, &self.active),
            (st.focused, &self.focus),
            (st.focus_visible, &self.focus_visible),
            (st.pressed && !st.disabled, &self.pressed),
            (st.dropping && !st.disabled, &self.drop),
            (st.disabled, &self.disabled),
        ];
        for (on, layer) in layers {
            if on && let Some(layer) = layer {
                props.merge(layer);
            }
        }
        props
    }
}

fn specificity(key: &str) -> u8 {
    match key {
        "p" | "m" | "gap" | "border" | "fill" => 0,
        "px" | "py" | "mx" | "my" | "center" => 1,
        _ => 2,
    }
}

impl Props {
    pub fn parse(entries: &[(String, Value)], state: Option<&str>) -> Result<Props, String> {
        let mut ordered: Vec<&(String, Value)> = entries.iter().collect();
        ordered.sort_by_key(|(k, _)| specificity(k));
        let mut props = Props::default();
        for (key, value) in ordered {
            props.set(key, value).map_err(|e| match state {
                Some(s) => format!("in {s}: {e}"),
                None => e,
            })?;
        }
        Ok(props)
    }

    fn set(&mut self, key: &str, v: &Value) -> Result<(), String> {
        macro_rules! r {
            ($parser:expr) => {
                Some(Responsive::parse(v, key, $parser)?)
            };
        }
        let len = |v: &Value, k: &str| p::length(v, k);
        match key {
            "display" => self.display = r!(|v, k| match p::expect_str(v, k)? {
                "flex" => Ok(Display::Flex),
                "grid" => Ok(Display::Grid),
                other => Err(format!("'{k}': '{other}' is not valid (flex or grid)")),
            }),
            "direction" => self.direction = r!(p::direction),
            "w" => self.w = r!(len),
            "h" => self.h = r!(len),
            "min_w" => self.min_w = r!(len),
            "min_h" => self.min_h = r!(len),
            "max_w" => self.max_w = r!(len),
            "max_h" => self.max_h = r!(len),
            "fill" => {
                let full: Option<Responsive<Length>> =
                    r!(|v, k| Ok(if p::boolean(v, k)? { Length::Pct(100.0) } else { Length::Auto }));
                self.w = full.clone();
                self.h = full;
            }
            "p" => {
                let x = r!(len);
                (self.pt, self.pr, self.pb, self.pl) = (x.clone(), x.clone(), x.clone(), x);
            }
            "px" => {
                let x = r!(len);
                (self.pl, self.pr) = (x.clone(), x);
            }
            "py" => {
                let x = r!(len);
                (self.pt, self.pb) = (x.clone(), x);
            }
            "pt" => self.pt = r!(len),
            "pr" => self.pr = r!(len),
            "pb" => self.pb = r!(len),
            "pl" => self.pl = r!(len),
            "m" => {
                let x = r!(len);
                (self.mt, self.mr, self.mb, self.ml) = (x.clone(), x.clone(), x.clone(), x);
            }
            "mx" => {
                let x = r!(len);
                (self.ml, self.mr) = (x.clone(), x);
            }
            "my" => {
                let x = r!(len);
                (self.mt, self.mb) = (x.clone(), x);
            }
            "mt" => self.mt = r!(len),
            "mr" => self.mr = r!(len),
            "mb" => self.mb = r!(len),
            "ml" => self.ml = r!(len),
            "gap" => {
                let x = r!(len);
                (self.gap_x, self.gap_y) = (x.clone(), x);
            }
            "gap_x" => self.gap_x = r!(len),
            "gap_y" => self.gap_y = r!(len),
            "grow" => self.grow = r!(p::number_or_bool),
            "shrink" => self.shrink = r!(p::number_or_bool),
            "basis" => self.basis = r!(len),
            "align" => self.align = r!(p::align),
            "justify" => self.justify = r!(p::justify),
            "align_self" => self.align_self = r!(p::align),
            "center" => {
                let on = Responsive::parse(v, key, p::boolean)?;
                self.align = Some(map(&on, |b| if *b { Align::Center } else { Align::Stretch }));
                self.justify = Some(map(&on, |b| if *b { Justify::Center } else { Justify::Start }));
            }
            "wrap" => self.wrap = r!(p::boolean),
            "cols" => self.cols = r!(p::tracks),
            "rows" => self.rows = r!(p::tracks),
            "col_span" => self.col_span = r!(|v, k| p::expect_num(v, k).map(|n| n.max(1.0) as u16)),
            "row_span" => self.row_span = r!(|v, k| p::expect_num(v, k).map(|n| n.max(1.0) as u16)),
            "hidden" => self.hidden = r!(p::boolean),
            "visible" => self.hidden = r!(|v, k| p::boolean(v, k).map(|b| !b)),
            "hide_below" => {
                let bp = p::expect_str(v, key)?.to_string();
                self.hidden = Some(Responsive::By(vec![("base".into(), true), (bp, false)]));
            }
            "hide_above" => {
                let bp = p::expect_str(v, key)?.to_string();
                self.hidden = Some(Responsive::By(vec![("base".into(), false), (bp, true)]));
            }
            "bg" => self.bg = r!(p::color),
            "color" => self.color = r!(p::color),
            "border" => {
                let b = r!(p::border);
                (self.border_t, self.border_r, self.border_b, self.border_l) = (b.clone(), b.clone(), b.clone(), b);
            }
            "border_t" => self.border_t = r!(p::border),
            "border_r" => self.border_r = r!(p::border),
            "border_b" => self.border_b = r!(p::border),
            "border_l" => self.border_l = r!(p::border),
            "radius" => self.radius = r!(p::radius),
            "shadow" => self.shadow = r!(p::shadow),
            "opacity" => self.opacity = r!(p::expect_num),
            "scale" => self.scale = r!(p::expect_num),
            "translate_x" => self.translate_x = r!(p::expect_num),
            "translate_y" => self.translate_y = r!(p::expect_num),
            "clip" => self.clip = r!(p::boolean),
            "transition" => self.transition = r!(p::timing),
            "easing" => self.easing = r!(p::easing),
            "size" => self.size = r!(p::font_size),
            "weight" => self.weight = r!(p::font_weight),
            "mono" => self.mono = r!(p::boolean),
            "italic" => self.italic = r!(p::boolean),
            "font" => self.font = r!(|v, k| p::expect_str(v, k).map(str::to_string)),
            "text_align" => self.text_align = r!(p::text_align),
            "truncate" => self.truncate = r!(p::boolean),
            "line_height" => self.line_height = r!(p::expect_num),
            "placeholder_color" => self.placeholder_color = r!(p::color),
            "selection_color" => self.selection_color = r!(p::color),
            "caret_color" => self.caret_color = r!(p::color),
            "scrollbar" => self.scrollbar = r!(p::scrollbar_show),
            "scrollbar_color" => self.scrollbar_color = r!(p::color),
            "scrollbar_size" => self.scrollbar_size = r!(p::expect_num),
            "stroke" => self.stroke = r!(p::expect_num),
            "ring" => self.ring = r!(p::border),
            "ring_offset" => self.ring_offset = r!(p::expect_num),
            _ => return Err(format!("unknown style property '{key}'")),
        }
        Ok(())
    }
}

fn map<A, B>(r: &Responsive<A>, f: impl Fn(&A) -> B) -> Responsive<B> {
    match r {
        Responsive::One(a) => Responsive::One(f(a)),
        Responsive::By(entries) => Responsive::By(entries.iter().map(|(k, a)| (k.clone(), f(a))).collect()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries(pairs: &[(&str, Value)]) -> Vec<(String, Value)> {
        pairs.iter().map(|(k, v)| (k.to_string(), v.clone())).collect()
    }

    #[test]
    fn specific_sides_win_over_shorthands() {
        let d = Decl::parse(&entries(&[("px", 24.0.into()), ("p", 16.0.into())])).unwrap();
        assert_eq!(d.base.pl, Some(Responsive::One(Length::Px(24.0))));
        assert_eq!(d.base.pt, Some(Responsive::One(Length::Px(16.0))));
    }

    #[test]
    fn state_layers_apply_in_order() {
        let hover = Value::Map(entries(&[("bg", "primary/85".into())]));
        let d = Decl::parse(&entries(&[("bg", "primary".into()), ("hover", hover)])).unwrap();
        let p = d.effective(Interaction { hovered: true, ..Default::default() });
        assert_eq!(p.bg, Some(Responsive::One(ColorRef::Token("primary".into(), 0.85))));
        let p = d.effective(Interaction { hovered: true, disabled: true, ..Default::default() });
        assert_eq!(p.bg, Some(Responsive::One(ColorRef::Token("primary".into(), 1.0))));
    }

    #[test]
    fn active_wins_over_hover() {
        let hover = Value::Map(vec![("color".into(), "text".into())]);
        let active = Value::Map(vec![("color".into(), "primary".into())]);
        let d = Decl::parse(&entries(&[("hover", hover), ("active", active)])).unwrap();
        let p = d.effective(Interaction { hovered: true, active: true, ..Default::default() });
        assert_eq!(p.color, Some(Responsive::One(ColorRef::Token("primary".into(), 1.0))));
    }

    #[test]
    fn unknown_props_are_errors() {
        let err = Decl::parse(&entries(&[("colour", "red-500".into())])).unwrap_err();
        assert!(err.contains("colour"));
    }
}
