use layrs_style::{Align, Direction, Display, Justify, Length, Resolved, Track};
use taffy::prelude::*;
use taffy::{GridTemplateComponent, Overflow, Point};

use crate::tree::Kind;

fn dim(l: Length) -> Dimension {
    match l {
        Length::Px(v) | Length::Rem(v) => Dimension::length(v),
        Length::Pct(v) => Dimension::percent(v / 100.0),
        Length::Auto => Dimension::auto(),
    }
}

fn lpa(l: Length) -> LengthPercentageAuto {
    match l {
        Length::Px(v) | Length::Rem(v) => LengthPercentageAuto::length(v),
        Length::Pct(v) => LengthPercentageAuto::percent(v / 100.0),
        Length::Auto => LengthPercentageAuto::auto(),
    }
}

fn lp(l: Length) -> LengthPercentage {
    match l {
        Length::Px(v) | Length::Rem(v) => LengthPercentage::length(v),
        Length::Pct(v) => LengthPercentage::percent(v / 100.0),
        Length::Auto => LengthPercentage::length(0.0),
    }
}

fn align_items(a: Align) -> AlignItems {
    match a {
        Align::Start => AlignItems::FLEX_START,
        Align::Center => AlignItems::CENTER,
        Align::End => AlignItems::FLEX_END,
        Align::Stretch => AlignItems::STRETCH,
        Align::Baseline => AlignItems::BASELINE,
    }
}

fn justify_content(j: Justify) -> JustifyContent {
    match j {
        Justify::Start => JustifyContent::FLEX_START,
        Justify::Center => JustifyContent::CENTER,
        Justify::End => JustifyContent::FLEX_END,
        Justify::Between => JustifyContent::SPACE_BETWEEN,
        Justify::Around => JustifyContent::SPACE_AROUND,
        Justify::Evenly => JustifyContent::SPACE_EVENLY,
    }
}

fn track(t: &Track) -> GridTemplateComponent<String> {
    match *t {
        Track::Fr(v) => GridTemplateComponent::Single(minmax(length(0.0), fr(v))),
        Track::Px(v) => GridTemplateComponent::Single(length(v)),
        Track::Auto => GridTemplateComponent::Single(auto()),
    }
}

pub fn taffy_style(kind: Kind, s: &Resolved) -> Style {
    let [top, right, bottom, left] = s.padding;
    let [mt, mr, mb, ml] = s.margin;
    let [bt, br, bb, bl] = s.borders.map(|e| LengthPercentage::length(e.width));
    let overflow = match (kind, s.clip) {
        (Kind::Scroll | Kind::List, _) => Overflow::Scroll,
        (_, true) => Overflow::Clip,
        (_, false) => Overflow::Visible,
    };
    Style {
        display: match (s.hidden, s.display) {
            (true, _) => taffy::Display::None,
            (false, Display::Flex) => taffy::Display::Flex,
            (false, Display::Grid) => taffy::Display::Grid,
        },
        flex_direction: match s.direction {
            Direction::Row => FlexDirection::Row,
            Direction::Column => FlexDirection::Column,
        },
        flex_wrap: if s.wrap { FlexWrap::Wrap } else { FlexWrap::NoWrap },
        size: Size { width: dim(s.w), height: dim(s.h) },
        min_size: Size { width: lpa(s.min_w), height: lpa(s.min_h) },
        max_size: Size { width: lpa(s.max_w), height: lpa(s.max_h) },
        padding: taffy::Rect { left: lp(left), right: lp(right), top: lp(top), bottom: lp(bottom) },
        margin: taffy::Rect { left: lpa(ml), right: lpa(mr), top: lpa(mt), bottom: lpa(mb) },
        border: taffy::Rect { left: bl, right: br, top: bt, bottom: bb },
        gap: Size { width: lp(s.gap[0]), height: lp(s.gap[1]) },
        flex_grow: s.grow,
        flex_shrink: s.shrink,
        flex_basis: dim(s.basis),
        align_items: s.align.map(align_items).unwrap_or(AlignItems::NORMAL),
        align_self: s.align_self.map(align_items),
        justify_content: s.justify.map(justify_content).unwrap_or(JustifyContent::NORMAL),
        grid_template_columns: s.cols.iter().map(track).collect(),
        grid_template_rows: s.rows.iter().map(track).collect(),
        grid_column: Line { start: span(s.col_span), end: auto() },
        grid_row: Line { start: span(s.row_span), end: auto() },
        overflow: Point { x: overflow, y: overflow },
        scrollbar_width: 0.0,
        position: if kind == Kind::Layer { Position::Absolute } else { Position::Relative },
        inset: if kind == Kind::Layer { taffy::Rect::zero() } else { taffy::Rect::auto() },
        ..Default::default()
    }
}
