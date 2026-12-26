use std::time::{Duration, Instant};

use layrs_style::{Color, Decl, Easing, Edge, Props, Resolved};

use crate::resize::{self, Spacing};
use crate::tree::{Kind, Node, NodeId};
use crate::Ui;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Visual {
    pub bg: Color,
    pub color: Color,
    pub borders: [Edge; 4],
    pub radius: [f32; 4],
    pub opacity: f32,
    pub scale: f32,
    pub translate: [f32; 2],
    pub shadow: [f32; 3],
    pub stroke: f32,
    pub ring: Edge,
    pub ring_offset: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leaving {
    Hide,
    Remove,
}

#[derive(Clone, Copy, Debug)]
pub struct Transition {
    from: Visual,
    to: Visual,
    start: Instant,
    duration: Duration,
    easing: Easing,
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    if a == b { a } else { a + (b - a) * t }
}

impl Visual {
    pub fn of(s: &Resolved) -> Visual {
        Visual {
            bg: s.bg,
            color: s.color,
            borders: s.borders,
            radius: s.radius,
            opacity: s.opacity,
            scale: s.scale,
            translate: s.translate,
            shadow: s.shadow.params(),
            stroke: s.stroke,
            ring: s.ring,
            ring_offset: s.ring_offset,
        }
    }

    fn mix(&self, to: &Visual, t: f32) -> Visual {
        let edge = |a: Edge, b: Edge| Edge { width: lerp(a.width, b.width, t), dashed: b.dashed, color: a.color.mix(b.color, t) };
        Visual {
            bg: self.bg.mix(to.bg, t),
            color: self.color.mix(to.color, t),
            borders: std::array::from_fn(|i| edge(self.borders[i], to.borders[i])),
            radius: std::array::from_fn(|i| lerp(self.radius[i], to.radius[i], t)),
            opacity: lerp(self.opacity, to.opacity, t),
            scale: lerp(self.scale, to.scale, t),
            translate: std::array::from_fn(|i| lerp(self.translate[i], to.translate[i], t)),
            shadow: std::array::from_fn(|i| lerp(self.shadow[i], to.shadow[i], t)),
            stroke: lerp(self.stroke, to.stroke, t),
            ring: edge(self.ring, to.ring),
            ring_offset: lerp(self.ring_offset, to.ring_offset, t),
        }
    }
}

impl Transition {
    fn progress(&self, now: Instant) -> Option<f32> {
        let elapsed = now.saturating_duration_since(self.start);
        (elapsed < self.duration).then(|| self.easing.apply(elapsed.as_secs_f32() / self.duration.as_secs_f32()))
    }
}

impl Node {
    pub fn visual(&self, now: Instant) -> Visual {
        match self.transition.as_ref().and_then(|t| Some((t, t.progress(now)?))) {
            Some((t, p)) => t.from.mix(&t.to, p),
            None => Visual::of(&self.style),
        }
    }

    pub fn animating(&self, now: Instant) -> bool {
        self.transition.as_ref().is_some_and(|t| t.progress(now).is_some())
    }

    pub fn painted(&self) -> bool {
        !self.style.hidden || self.leaving.is_some()
    }

    pub fn resizing(&self) -> bool {
        self.resize.is_some()
    }

    pub(crate) fn kept_in_layout(&self) -> bool {
        self.resize.is_some_and(|r| r.keep)
    }
}

impl Ui {
    fn layer(&self, id: NodeId, layer: fn(&Decl) -> &Option<Box<Props>>) -> Option<(Visual, [Option<f32>; 2])> {
        let node = self.node(id)?;
        let mut props = self.effective(node);
        props.merge(layer(&node.decl).as_ref()?);
        props.hidden = None;
        let sizes = resize::fixed(layer(&node.decl).as_ref()?, &self.theme, self.size.0);
        Some((Visual::of(&Resolved::new(&props, self.ctx())), sizes))
    }

    pub(crate) fn presence_ms(&self, id: NodeId) -> f32 {
        let ms = self.node(id).map_or(0.0, |n| n.style.transition);
        if ms > 0.0 { ms } else { self.theme.transition }
    }

    fn animate(&mut self, id: NodeId, from: Visual, to: Visual, ms: f32, now: Instant) -> bool {
        let Some(node) = self.node_mut(id) else { return false };
        node.transition = (ms > 0.0 && from != to).then(|| Transition {
            from,
            to,
            start: now,
            duration: Duration::from_secs_f32(ms / 1000.0),
            easing: node.style.easing,
        });
        let running = node.transition.is_some();
        if running && !self.animations.contains(&id) {
            self.animations.push(id);
        }
        running
    }

    fn current_size(&self, id: NodeId) -> [Option<f32>; 2] {
        self.node(id).map_or([None, None], |n| [Some(n.rect.w), Some(n.rect.h)])
    }

    fn exit(&mut self, id: NodeId, before: Visual, now: Instant) -> bool {
        let Some((exit, sizes)) = self.layer(id, |d| &d.exit) else { return false };
        let ms = self.presence_ms(id);
        let mut running = self.animate(id, before, exit, ms, now);
        if sizes != [None, None] {
            let rect = self.current_size(id);
            let from = std::array::from_fn(|i| sizes[i].and(rect[i]));
            let to = std::array::from_fn(|i| sizes[i].unwrap_or_default());
            self.start_resize(id, from, Some(to), None, true, now);
            running |= self.node(id).is_some_and(|n| n.resize.is_some());
        }
        running
    }

    pub(crate) fn start_transition(&mut self, id: NodeId, before: Visual, was: (bool, Spacing, bool), now: Instant) {
        let (was_hidden, spacing, layout_changed) = was;
        let Some(node) = self.node(id) else { return };
        let target = Visual::of(&node.style);
        match (was_hidden, node.style.hidden) {
            (false, false) => {
                let ms = node.style.transition;
                let laid_out = node.rect.w > 0.0 || node.rect.h > 0.0;
                self.animate(id, before, target, ms, now);
                if layout_changed && ms > 0.0 && laid_out {
                    let from = self.current_size(id);
                    self.node_mut(id).unwrap().resize = None;
                    self.start_resize(id, from, None, Some(spacing), false, now);
                }
            }
            (false, true) => {
                if self.exit(id, before, now) {
                    self.node_mut(id).unwrap().leaving = Some(Leaving::Hide);
                }
                self.sync_layout_style(id, now);
            }
            (true, false) => {
                let node = self.node_mut(id).unwrap();
                let ghost = node.leaving.take().is_some();
                let kept = node.resize.take().is_some_and(|r| r.keep);
                if ghost {
                    let ms = self.presence_ms(id);
                    self.animate(id, before, target, ms, now);
                    if kept {
                        let from = self.current_size(id);
                        self.start_resize(id, from, None, None, false, now);
                    }
                } else {
                    self.enter(id, now);
                }
                self.sync_layout_style(id, now);
            }
            (true, true) => self.sync_layout_style(id, now),
        }
    }

    pub(crate) fn enter(&mut self, id: NodeId, now: Instant) {
        if self.node(id).is_none_or(|n| n.style.hidden) {
            return;
        }
        let Some((from, sizes)) = self.layer(id, |d| &d.enter) else { return };
        let to = Visual::of(&self.node(id).unwrap().style);
        let ms = self.presence_ms(id);
        self.animate(id, from, to, ms, now);
        self.start_resize(id, sizes, None, None, false, now);
    }

    pub(crate) fn leave(&mut self, id: NodeId, now: Instant) -> bool {
        let Some(node) = self.node(id) else { return false };
        let in_list = node.parent.and_then(|p| self.node(p)).is_some_and(|p| p.list.is_some());
        if !node.painted() || node.leaving == Some(Leaving::Remove) || in_list {
            return false;
        }
        let before = node.visual(now);
        if !self.exit(id, before, now) {
            return false;
        }
        let node = self.node_mut(id).unwrap();
        node.leaving = Some(Leaving::Remove);
        node.style.hidden = true;
        self.sync_layout_style(id, now);
        if let Some(focused) = self.focused()
            && self.is_inside(focused, id)
        {
            self.forget_focus(focused);
        }
        true
    }

    fn is_inside(&self, mut node: NodeId, ancestor: NodeId) -> bool {
        loop {
            if node == ancestor {
                return true;
            }
            match self.node(node).and_then(|n| n.parent) {
                Some(parent) => node = parent,
                None => return false,
            }
        }
    }

    pub fn animating(&mut self, now: Instant) -> bool {
        let before = self.animations.len();
        let ids = std::mem::take(&mut self.animations);
        let mut alive = Vec::with_capacity(ids.len());
        for id in ids {
            if self.finish(id, now) {
                alive.push(id);
            }
        }
        alive.extend(std::mem::take(&mut self.animations));
        alive.dedup();
        self.animations = alive;
        !self.animations.is_empty() || self.animations.len() < before || self.spinning()
    }

    pub fn spinning(&self) -> bool {
        self.nodes.iter().flatten().any(|n| matches!(n.kind, Kind::Spinner | Kind::Sweep) && n.rect.w > 0.0 && self.shown(n))
    }

    pub fn next_picture_frame(&self, now: Instant) -> Option<Instant> {
        let moving = self.nodes.iter().flatten().filter(|n| n.picture.as_ref().is_some_and(|p| p.timeline.is_some()));
        moving.filter(|n| self.in_view(n)).filter_map(|n| n.playing(now)?.1).min()
    }

    fn in_view(&self, node: &Node) -> bool {
        let r = node.rect;
        let mut at = node.parent;
        while let Some(n) = at.and_then(|p| self.node(p)) {
            let clips = n.scroller.is_some() || n.parent.is_none();
            let v = n.rect;
            if clips && (r.x >= v.x + v.w || r.y >= v.y + v.h || r.x + r.w <= v.x || r.y + r.h <= v.y) {
                return false;
            }
            at = n.parent;
        }
        self.shown(node)
    }

    fn shown(&self, node: &Node) -> bool {
        let mut at = Some(node);
        while let Some(n) = at {
            if !n.painted() {
                return false;
            }
            at = n.parent.and_then(|p| self.node(p));
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn premultiplied_mix_keeps_hue_when_fading_in() {
        let red = Color::rgba(1.0, 0.0, 0.0, 1.0);
        let mid = Color::TRANSPARENT.mix(red, 0.5);
        assert_eq!((mid.r, mid.g, mid.a), (1.0, 0.0, 0.5));
    }

    #[test]
    fn easings_start_and_end_in_place() {
        for e in [Easing::Linear, Easing::Ease, Easing::EaseIn, Easing::EaseOut, Easing::EaseInOut] {
            assert!(e.apply(0.0).abs() < 1e-3 && (e.apply(1.0) - 1.0).abs() < 1e-3);
        }
        assert!(Easing::EaseOut.apply(0.5) > 0.5 && Easing::EaseIn.apply(0.5) < 0.5);
    }
}
