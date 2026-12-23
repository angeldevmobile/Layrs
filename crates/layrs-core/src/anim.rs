use std::time::{Duration, Instant};

use layrs_style::{Color, Easing, Edge, Resolved};

use crate::tree::{Node, NodeId};
use crate::Ui;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Visual {
    pub bg: Color,
    pub color: Color,
    pub borders: [Edge; 4],
    pub radius: [f32; 4],
    pub opacity: f32,
    pub scale: f32,
    pub shadow: [f32; 3],
    pub stroke: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Transition {
    from: Visual,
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
        let target = Visual::of(&self.style);
        match self.transition.as_ref().and_then(|t| Some((t, t.progress(now)?))) {
            Some((t, p)) => t.from.mix(&target, p),
            None => target,
        }
    }

    pub fn animating(&self, now: Instant) -> bool {
        self.transition.as_ref().is_some_and(|t| t.progress(now).is_some())
    }
}

impl Ui {
    pub(crate) fn start_transition(&mut self, id: NodeId, before: Visual, now: Instant) {
        let Some(node) = self.node_mut(id) else { return };
        let ms = node.style.transition;
        node.transition = (ms > 0.0 && before != Visual::of(&node.style)).then(|| Transition {
            from: before,
            start: now,
            duration: Duration::from_secs_f32(ms / 1000.0),
            easing: node.style.easing,
        });
        if node.transition.is_some() && !self.animations.contains(&id) {
            self.animations.push(id);
        }
    }

    pub fn animating(&mut self, now: Instant) -> bool {
        let before = self.animations.len();
        let nodes = &mut self.nodes;
        self.animations.retain(|id| match nodes.get_mut(*id as usize).and_then(Option::as_mut) {
            Some(node) if node.animating(now) => true,
            Some(node) => {
                node.transition = None;
                false
            }
            None => false,
        });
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
