use std::time::{Duration, Instant};

use layrs_style::{Color, Decl, Easing, Edge, Props, Resolved};

use crate::tree::{Node, NodeId};
use crate::{Ui, layout};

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
}

impl Ui {
    fn layer_visual(&self, id: NodeId, layer: fn(&Decl) -> &Option<Props>) -> Option<Visual> {
        let node = self.node(id)?;
        let mut props = node.decl.effective(node.state);
        props.merge(layer(&node.decl).as_ref()?);
        props.hidden = None;
        Some(Visual::of(&Resolved::new(&props, self.ctx())))
    }

    fn presence_ms(&self, id: NodeId) -> f32 {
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

    pub(crate) fn start_transition(&mut self, id: NodeId, before: Visual, was_hidden: bool, now: Instant) {
        let Some(node) = self.node(id) else { return };
        let target = Visual::of(&node.style);
        match (was_hidden, node.style.hidden) {
            (false, false) => {
                let ms = node.style.transition;
                self.animate(id, before, target, ms, now);
            }
            (false, true) => {
                let Some(exit) = self.layer_visual(id, |d| &d.exit) else { return };
                let ms = self.presence_ms(id);
                if self.animate(id, before, exit, ms, now) {
                    self.node_mut(id).unwrap().leaving = Some(Leaving::Hide);
                }
            }
            (true, false) => {
                let ghost = self.node_mut(id).unwrap().leaving.take().is_some();
                let from = if ghost { Some(before) } else { self.layer_visual(id, |d| &d.enter) };
                match from {
                    Some(from) => {
                        let ms = self.presence_ms(id);
                        self.animate(id, from, target, ms, now);
                    }
                    None => self.node_mut(id).unwrap().transition = None,
                }
            }
            (true, true) => {}
        }
    }

    pub(crate) fn enter(&mut self, id: NodeId, now: Instant) {
        if self.node(id).is_some_and(|n| !n.style.hidden)
            && let Some(from) = self.layer_visual(id, |d| &d.enter)
        {
            let to = Visual::of(&self.node(id).unwrap().style);
            let ms = self.presence_ms(id);
            self.animate(id, from, to, ms, now);
        }
    }

    pub(crate) fn leave(&mut self, id: NodeId, now: Instant) -> bool {
        let Some(node) = self.node(id) else { return false };
        let in_list = node.parent.and_then(|p| self.node(p)).is_some_and(|p| p.list.is_some());
        if !node.painted() || node.leaving == Some(Leaving::Remove) || in_list {
            return false;
        }
        let before = node.visual(now);
        let Some(exit) = self.layer_visual(id, |d| &d.exit) else { return false };
        let ms = self.presence_ms(id);
        if !self.animate(id, before, exit, ms, now) {
            return false;
        }
        let node = self.node_mut(id).unwrap();
        node.leaving = Some(Leaving::Remove);
        node.style.hidden = true;
        let (kind, layout_node) = (node.kind, node.layout_node);
        let style = layout::taffy_style(kind, &node.style);
        self.taffy.set_style(layout_node, style).expect("taffy style");
        self.layout_dirty = true;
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
        let mut removed = Vec::new();
        let nodes = &mut self.nodes;
        self.animations.retain(|id| match nodes.get_mut(*id as usize).and_then(Option::as_mut) {
            Some(node) if node.animating(now) => true,
            Some(node) => {
                node.transition = None;
                if node.leaving.take() == Some(Leaving::Remove) {
                    removed.push(*id);
                }
                false
            }
            None => false,
        });
        for id in removed {
            self.remove_now(id);
        }
        !self.animations.is_empty() || self.animations.len() < before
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
