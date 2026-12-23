use crate::color::{Color, ColorRef};
use crate::decl::Props;
use crate::parse::{
    Align, Direction, Display, Easing, Justify, Length, Radius, ScrollbarShow, Shadow, TextAlign, Timing, Track,
};
use crate::responsive::Responsive;
use crate::theme::Theme;

#[derive(Clone, Copy, Debug)]
pub struct Ctx<'a> {
    pub theme: &'a Theme,
    pub dark: bool,
    pub width: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edge {
    pub width: f32,
    pub dashed: bool,
    pub color: Color,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Resolved {
    pub display: Display,
    pub direction: Direction,
    pub w: Length,
    pub h: Length,
    pub min_w: Length,
    pub min_h: Length,
    pub max_w: Length,
    pub max_h: Length,
    pub padding: [Length; 4],
    pub margin: [Length; 4],
    pub gap: [Length; 2],
    pub grow: f32,
    pub shrink: f32,
    pub basis: Length,
    pub align: Option<Align>,
    pub justify: Option<Justify>,
    pub align_self: Option<Align>,
    pub wrap: bool,
    pub cols: Vec<Track>,
    pub rows: Vec<Track>,
    pub col_span: u16,
    pub row_span: u16,
    pub hidden: bool,
    pub bg: Color,
    pub color: Color,
    pub borders: [Edge; 4],
    pub radius: [f32; 4],
    pub shadow: Shadow,
    pub opacity: f32,
    pub scale: f32,
    pub translate: [f32; 2],
    pub clip: bool,
    pub transition: f32,
    pub easing: Easing,
    pub text: TextProps,
    pub placeholder: Color,
    pub selection: Color,
    pub caret: Color,
    pub scrollbar: ScrollbarStyle,
    pub stroke: f32,
    pub ring: Edge,
    pub ring_offset: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollbarStyle {
    pub show: ScrollbarShow,
    pub color: Color,
    pub size: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextProps {
    pub size: f32,
    pub weight: f32,
    pub italic: bool,
    pub family: String,
    pub align: TextAlign,
    pub truncate: bool,
    pub line_height: f32,
}

impl Resolved {
    pub fn new(props: &Props, ctx: Ctx) -> Resolved {
        let t = ctx.theme;
        macro_rules! pick {
            ($field:ident, $default:expr) => {
                pick(&props.$field, ctx).cloned().unwrap_or($default)
            };
        }
        let px = |l: Length| match l {
            Length::Rem(r) => Length::Px(r * t.rem),
            other => other,
        };
        let len = |r: &Option<Responsive<Length>>, d: Length| px(pick(r, ctx).copied().unwrap_or(d));
        let zero = Length::Px(0.0);
        let color = |c: Option<&ColorRef>, d: Color| c.map(|c| resolve_color(c, ctx)).unwrap_or(d);
        let edge = |b: &Option<Responsive<crate::parse::Border>>| match pick(b, ctx) {
            Some(b) => Edge { width: b.width, dashed: b.dashed, color: resolve_color(&b.color, ctx) },
            None => Edge { width: 0.0, dashed: false, color: Color::TRANSPARENT },
        };
        let radius = match pick!(radius, Radius::Corners([0.0; 4])) {
            Radius::Corners(c) => c,
            Radius::Full => [f32::MAX; 4],
            Radius::Theme => [t.radius; 4],
        };
        let mono = pick!(mono, false);
        let family = match pick(&props.font, ctx) {
            Some(f) => f.clone(),
            None if mono => t.mono_font.clone(),
            None => t.font.clone(),
        };
        let text_color = t.color("text", ctx.dark).unwrap_or(Color::BLACK);
        let fg = color(pick(&props.color, ctx), text_color);
        Resolved {
            display: pick!(display, Display::Flex),
            direction: pick!(direction, Direction::Column),
            w: len(&props.w, Length::Auto),
            h: len(&props.h, Length::Auto),
            min_w: len(&props.min_w, Length::Auto),
            min_h: len(&props.min_h, Length::Auto),
            max_w: len(&props.max_w, Length::Auto),
            max_h: len(&props.max_h, Length::Auto),
            padding: [&props.pt, &props.pr, &props.pb, &props.pl].map(|s| len(s, zero)),
            margin: [&props.mt, &props.mr, &props.mb, &props.ml].map(|s| len(s, zero)),
            gap: [len(&props.gap_x, zero), len(&props.gap_y, zero)],
            grow: pick!(grow, 0.0),
            shrink: pick!(shrink, 1.0),
            basis: len(&props.basis, Length::Auto),
            align: pick(&props.align, ctx).copied(),
            justify: pick(&props.justify, ctx).copied(),
            align_self: pick(&props.align_self, ctx).copied(),
            wrap: pick!(wrap, false),
            cols: pick!(cols, Vec::new()),
            rows: pick!(rows, Vec::new()),
            col_span: pick!(col_span, 1),
            row_span: pick!(row_span, 1),
            hidden: pick!(hidden, false),
            bg: color(pick(&props.bg, ctx), Color::TRANSPARENT),
            color: fg,
            placeholder: color(pick(&props.placeholder_color, ctx), resolve_color(&t.placeholder_color, ctx)),
            selection: color(pick(&props.selection_color, ctx), resolve_color(&t.selection_color, ctx)),
            caret: color(pick(&props.caret_color, ctx), fg),
            scrollbar: ScrollbarStyle {
                show: pick!(scrollbar, t.scrollbar.show),
                color: color(pick(&props.scrollbar_color, ctx), resolve_color(&t.scrollbar.color, ctx)),
                size: pick!(scrollbar_size, t.scrollbar.size),
            },
            stroke: pick!(stroke, 2.0),
            ring: edge(&props.ring),
            ring_offset: pick!(ring_offset, t.focus_ring_offset),
            borders: [&props.border_t, &props.border_r, &props.border_b, &props.border_l].map(edge),
            radius,
            shadow: pick!(shadow, Shadow::None),
            opacity: pick!(opacity, 1.0),
            scale: pick!(scale, 1.0),
            translate: [pick!(translate_x, 0.0), pick!(translate_y, 0.0)],
            clip: pick!(clip, false),
            transition: match pick!(transition, Timing::Ms(0.0)) {
                Timing::Ms(ms) => ms,
                Timing::Theme => t.transition,
            },
            easing: pick!(easing, t.easing),
            text: TextProps {
                size: pick!(size, 16.0),
                weight: pick!(weight, 400.0),
                italic: pick!(italic, false),
                family,
                align: pick!(text_align, TextAlign::Start),
                truncate: pick!(truncate, false),
                line_height: pick!(line_height, 1.3),
            },
        }
    }
}

fn pick<'a, T>(r: &'a Option<Responsive<T>>, ctx: Ctx) -> Option<&'a T> {
    r.as_ref()?.pick(ctx.theme, ctx.width)
}

pub fn resolve_color(c: &ColorRef, ctx: Ctx) -> Color {
    match c {
        ColorRef::Rgba(c) => *c,
        ColorRef::Token(name, alpha) => {
            ctx.theme.color(name, ctx.dark).unwrap_or(Color::MISSING).with_alpha(*alpha)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decl::Decl;
    use crate::value::Value;

    #[test]
    fn responsive_values_follow_window_width() {
        let theme = Theme::default();
        let p = Value::Map(vec![("base".into(), 8.0.into()), ("md".into(), 16.0.into())]);
        let decl = Decl::parse(&[("p".into(), p)]).unwrap();
        let at = |width| Resolved::new(&decl.base, Ctx { theme: &theme, dark: false, width }).padding[0];
        assert_eq!(at(500.0), Length::Px(8.0));
        assert_eq!(at(800.0), Length::Px(16.0));
    }

    #[test]
    fn tokens_follow_dark_mode() {
        let theme = Theme::default();
        let decl = Decl::parse(&[("bg".into(), "surface".into())]).unwrap();
        let bg = |dark| Resolved::new(&decl.base, Ctx { theme: &theme, dark, width: 800.0 }).bg;
        assert_ne!(bg(false), bg(true));
    }

    #[test]
    fn custom_colors_apply_to_both_modes_unless_overridden() {
        let mut theme = Theme::default();
        let patch = Value::Map(vec![
            ("dark".into(), Value::Map(vec![("surface".into(), "#111111".into())])),
            ("colors".into(), Value::Map(vec![("primary".into(), "#7c3aed".into()), ("surface".into(), "#fafafa".into())])),
        ]);
        theme.apply(&patch).unwrap();
        assert_eq!(theme.color("primary", true), Color::hex("#7c3aed"));
        assert_eq!(theme.color("surface", true), Color::hex("#111111"));
    }
}
