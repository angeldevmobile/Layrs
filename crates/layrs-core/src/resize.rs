use std::time::{Duration, Instant};

use layrs_style::{Direction, Easing, Length, Props, Resolved};
use taffy::prelude::*;

use crate::anim::Leaving;
use crate::tree::NodeId;
use crate::{Ui, layout};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spacing {
    padding: [Length; 4],
    margin: [Length; 4],
    gap: [Length; 2],
}

#[derive(Clone, Copy, Debug)]
pub struct Resize {
    from: [Option<f32>; 2],
    to: [f32; 2],
    measured: bool,
    spacing: Option<Spacing>,
    start: Instant,
    duration: Duration,
    easing: Easing,
    pub(crate) keep: bool,
}

fn px(l: Length) -> f32 {
    match l {
        Length::Px(v) | Length::Rem(v) => v,
        _ => 0.0,
    }
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn mix(a: Length, b: Length, t: f32) -> Length {
    match (a, b) {
        (Length::Px(x), Length::Px(y)) => Length::Px(lerp(x, y, t)),
        (Length::Rem(x), Length::Rem(y)) => Length::Rem(lerp(x, y, t)),
        _ => b,
    }
}

impl Spacing {
    pub fn of(s: &Resolved) -> Spacing {
        Spacing { padding: s.padding, margin: s.margin, gap: s.gap }
    }
}

pub fn fixed(props: &Props, theme: &layrs_style::Theme, width: f32) -> [Option<f32>; 2] {
    let px = |l: &Option<layrs_style::Responsive<Length>>| match l.as_ref().and_then(|r| r.pick(theme, width)) {
        Some(Length::Px(v)) => Some(*v),
        _ => None,
    };
    [px(&props.w), px(&props.h)]
}

impl Resize {
    fn progress(&self, now: Instant) -> f32 {
        if !self.measured {
            return 0.0;
        }
        let elapsed = now.saturating_duration_since(self.start).as_secs_f32();
        self.easing.apply(elapsed / self.duration.as_secs_f32().max(1e-6))
    }

    pub fn done(&self, now: Instant) -> bool {
        self.measured && now.saturating_duration_since(self.start) >= self.duration
    }

    fn size(&self, now: Instant) -> [Option<f32>; 2] {
        let p = self.progress(now);
        std::array::from_fn(|i| self.from[i].map(|f| lerp(f, self.to[i], p)))
    }
}

impl Ui {
    pub(crate) fn start_resize(&mut self, id: NodeId, from: [Option<f32>; 2], to: Option<[f32; 2]>, spacing: Option<Spacing>, keep: bool, now: Instant) {
        let ms = self.presence_ms(id);
        let Some(node) = self.node_mut(id) else { return };
        if from == [None, None] || ms <= 0.0 {
            return;
        }
        node.resize = Some(Resize {
            from,
            to: to.unwrap_or_default(),
            measured: to.is_some(),
            spacing,
            start: now,
            duration: Duration::from_secs_f32(ms / 1000.0),
            easing: node.style.easing,
            keep,
        });
        if !self.animations.contains(&id) {
            self.animations.push(id);
        }
        self.sync_layout_style(id, now);
    }

    pub(crate) fn sync_layout_style(&mut self, id: NodeId, now: Instant) {
        let Some(node) = self.node(id) else { return };
        let parent = node.parent.and_then(|p| self.node(p));
        let main_axis = parent.map(|p| match p.style.direction {
            Direction::Row => 0,
            Direction::Column => 1,
        });
        let parent_gap = |axis: usize| parent.map_or(0.0, |p| px(p.style.gap[axis]));
        let style = match &node.resize {
            None => layout::taffy_style(node.kind, &node.style, node.natural()),
            Some(r) => {
                let mut s = node.style.clone();
                if r.keep {
                    s.hidden = false;
                }
                if let Some(from) = r.spacing.filter(|_| r.measured) {
                    let p = r.progress(now);
                    s.padding = std::array::from_fn(|i| mix(from.padding[i], s.padding[i], p));
                    s.margin = std::array::from_fn(|i| mix(from.margin[i], s.margin[i], p));
                    s.gap = std::array::from_fn(|i| mix(from.gap[i], s.gap[i], p));
                }
                let mut style = layout::taffy_style(node.kind, &s, node.natural());
                if r.measured {
                    for (axis, value) in r.size(now).into_iter().enumerate() {
                        let Some(v) = value else { continue };
                        let edges = if axis == 0 { [3, 1] } else { [0, 2] };
                        let inner: f32 = edges.iter().map(|&e| px(s.padding[e]) + s.borders[e].width).sum();
                        if v < inner && inner > 0.0 {
                            let k = v / inner;
                            let [a, b] = edges.map(|e| (px(s.padding[e]) * k, s.borders[e].width * k));
                            let (pad, border) = (&mut style.padding, &mut style.border);
                            if axis == 0 {
                                (pad.left, border.left) = (LengthPercentage::length(a.0), LengthPercentage::length(a.1));
                                (pad.right, border.right) = (LengthPercentage::length(b.0), LengthPercentage::length(b.1));
                            } else {
                                (pad.top, border.top) = (LengthPercentage::length(a.0), LengthPercentage::length(a.1));
                                (pad.bottom, border.bottom) = (LengthPercentage::length(b.0), LengthPercentage::length(b.1));
                            }
                        }
                        let span = r.from[axis].unwrap_or(0.0).max(r.to[axis]);
                        let collapsing = r.from[axis].unwrap_or(0.0).min(r.to[axis]) <= 0.0 && span > 0.0;
                        if collapsing && main_axis == Some(axis) {
                            let pull = -parent_gap(axis) * (1.0 - v / span);
                            let margin = &mut style.margin;
                            let end = if axis == 0 { &mut margin.right } else { &mut margin.bottom };
                            *end = LengthPercentageAuto::length(px(if axis == 0 { s.margin[1] } else { s.margin[2] }) + pull);
                        }
                        if axis == 0 {
                            style.size.width = Dimension::length(v);
                            style.min_size.width = LengthPercentageAuto::length(0.0);
                            style.max_size.width = LengthPercentageAuto::auto();
                        } else {
                            style.size.height = Dimension::length(v);
                            style.min_size.height = LengthPercentageAuto::length(0.0);
                            style.max_size.height = LengthPercentageAuto::auto();
                        }
                        if main_axis == Some(axis) {
                            style.flex_grow = 0.0;
                            style.flex_shrink = 0.0;
                            style.flex_basis = Dimension::auto();
                        }
                    }
                }
                style
            }
        };
        let layout_node = node.layout_node;
        self.taffy.set_style(layout_node, style).expect("taffy style");
        self.layout_dirty = true;
    }

    pub(crate) fn step_resizes(&mut self, now: Instant) {
        let ids: Vec<NodeId> =
            self.animations.iter().copied().filter(|id| self.node(*id).is_some_and(|n| n.resize.is_some())).collect();
        for id in ids {
            self.sync_layout_style(id, now);
        }
    }

    pub(crate) fn measure_resizes(&mut self, now: Instant) -> bool {
        let mut changed = false;
        for id in self.animations.clone() {
            let Some(node) = self.node_mut(id) else { continue };
            let rect = node.rect;
            let Some(r) = node.resize.as_mut().filter(|r| !r.measured) else { continue };
            r.to = [rect.w, rect.h];
            for axis in 0..2 {
                if r.from[axis].is_some_and(|f| (f - r.to[axis]).abs() < 0.5) {
                    r.from[axis] = None;
                }
            }
            if r.from == [None, None] && r.spacing.is_none_or(|s| s == Spacing::of(&node.style)) {
                node.resize = None;
                self.sync_layout_style(id, now);
                continue;
            }
            r.measured = true;
            r.start = now;
            self.sync_layout_style(id, now);
            changed = true;
        }
        changed
    }

    pub(crate) fn finish(&mut self, id: NodeId, now: Instant) -> bool {
        let Some(node) = self.node_mut(id) else { return false };
        if node.resize.is_some_and(|r| r.done(now)) {
            node.resize = None;
            self.sync_layout_style(id, now);
        }
        let node = self.node_mut(id).unwrap();
        if node.resize.is_some() || node.animating(now) {
            if node.resize.is_some() {
                self.layout_dirty = true;
            }
            return true;
        }
        node.transition = None;
        if node.leaving.take() == Some(Leaving::Remove) {
            self.remove_now(id);
        }
        false
    }
}
