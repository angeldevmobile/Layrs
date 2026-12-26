use std::time::{Duration, Instant};

use layrs_style::{Decl, Length, Value};
use taffy::prelude::*;

use crate::tree::{Command, Extra, Kind, Node, NodeId, Place, ROOT, next_id};
use crate::Ui;

const EDGE: f32 = 4.0;
const TIP_DELAY: Duration = Duration::from_millis(500);

#[derive(Default)]
pub(crate) struct Tip {
    owner: Option<NodeId>,
    due: Option<Instant>,
    shown: Option<(NodeId, NodeId)>,
}

fn px(length: Length) -> Option<f32> {
    match length {
        Length::Px(v) | Length::Rem(v) => Some(v),
        _ => None,
    }
}

fn decl(pairs: &[(&str, Value)]) -> Decl {
    let entries: Vec<_> = pairs.iter().map(|(k, v)| (k.to_string(), v.clone())).collect();
    Decl::parse(&entries).expect("tooltip style is valid")
}

impl Ui {
    pub(crate) fn set_extra(&mut self, id: NodeId, f: impl FnOnce(&mut Extra)) {
        if let Some(node) = self.node_mut(id) {
            f(node.extra.get_or_insert_with(Default::default));
        }
    }

    fn open_floats(&self) -> impl Iterator<Item = (NodeId, &Node)> {
        let children = self.node(ROOT).map_or(&[][..], |root| &root.children);
        children.iter().rev().filter_map(|c| Some((*c, self.node(*c)?))).filter(|(_, n)| {
            matches!(n.kind, Kind::Layer | Kind::Float) && !n.style.hidden && n.leaving.is_none()
        })
    }

    pub fn top(&self) -> Option<NodeId> {
        self.open_floats().next().map(|(id, _)| id)
    }

    pub(crate) fn dismiss_floats(&mut self) {
        let mut closed = Vec::new();
        for (id, node) in self.open_floats() {
            let hit = |id: NodeId| self.hovered.contains(&id);
            if node.kind == Kind::Layer || hit(id) || node.anchor.is_some_and(|a| a != ROOT && hit(a)) {
                break;
            }
            closed.push(id);
        }
        self.events.extend(closed.into_iter().map(crate::Event::Dismiss));
    }

    pub(crate) fn float_origin(&self, node: &Node, w: f32, h: f32) -> (f32, f32) {
        let place = node.extra.as_ref().map_or_else(Place::default, |e| e.place);
        let Some(anchor) = node.anchor.and_then(|a| self.node(a)).map(|n| n.rect) else { return (0.0, 0.0) };
        let (width, height) = self.size;
        let below = height - EDGE - (anchor.y + anchor.h + place.gap);
        let above = anchor.y - place.gap - EDGE;
        let up = if place.above { h <= above || above >= below } else { h > below && above > below };
        let y = if up { anchor.y - place.gap - h } else { anchor.y + anchor.h + place.gap };
        let x = anchor.x + (anchor.w - w) * place.align;
        let inside = |v: f32, size: f32, room: f32| v.min(room - EDGE - size).max(EDGE).round();
        (inside(x, w, width), inside(y, h, height))
    }

    pub(crate) fn fit_floats(&mut self) -> bool {
        let floats: Vec<NodeId> = self.node(ROOT).unwrap().children.iter().copied().filter(|c| {
            self.node(*c).is_some_and(|n| matches!(n.kind, Kind::Float | Kind::Tip) && !n.style.hidden)
        }).collect();
        let mut changed = false;
        for id in floats {
            let node = self.node(id).unwrap();
            let Some(anchor) = node.anchor.and_then(|a| self.node(a)).map(|n| n.rect) else { continue };
            let place = node.extra.as_ref().map_or_else(Place::default, |e| e.place);
            let (width, height) = self.size;
            let room = (height - anchor.y - anchor.h).max(anchor.y) - place.gap - EDGE;
            let max_w = px(node.style.max_w).unwrap_or(f32::MAX).min(width - 2.0 * EDGE).max(0.0);
            let max_h = px(node.style.max_h).unwrap_or(f32::MAX).min(room).max(0.0);
            let own = px(node.style.min_w);
            let min_w = if place.match_width { Some(own.unwrap_or(0.0).max(anchor.w)) } else { own }.map(|w| w.min(max_w));
            let layout_node = node.layout_node;
            let old = self.taffy.style(layout_node).expect("taffy style");
            let mut style = old.clone();
            style.max_size = Size { width: length(max_w), height: length(max_h) };
            if let Some(w) = min_w {
                style.min_size.width = length(w);
            }
            if style != *old {
                self.taffy.set_style(layout_node, style).expect("taffy style");
                changed = true;
            }
        }
        changed
    }

    fn tip_text(&self, id: NodeId) -> Option<&str> {
        self.node(id)?.extra.as_ref()?.tip.as_deref()
    }

    fn tip_owner(&self) -> Option<NodeId> {
        if self.grab.is_some() || self.press_target.is_some() {
            return self.tip.owner;
        }
        let with_tip = |id: &NodeId| self.tip_text(*id).is_some();
        let focused = self.focused().filter(|id| self.node(*id).is_some_and(|n| n.state.focus_visible && n.kind != Kind::Input));
        self.hovered.iter().rev().copied().find(with_tip).or_else(|| focused.filter(with_tip))
    }

    pub(crate) fn mute_tip(&mut self) {
        self.close_tip();
        self.tip.due = None;
        self.tip.owner = self.hovered.iter().rev().copied().find(|id| self.tip_text(*id).is_some());
    }

    fn close_tip(&mut self) {
        if let Some((float, _)) = self.tip.shown.take() {
            self.apply(Command::Remove { id: float });
        }
    }

    pub(crate) fn set_tip(&mut self, id: NodeId, text: Option<String>) {
        self.set_extra(id, |e| e.tip = text.clone());
        if self.tip.owner == Some(id)
            && let Some((_, label)) = self.tip.shown
        {
            match text {
                Some(text) => self.apply(Command::SetText { id: label, text }),
                None => self.close_tip(),
            }
        }
    }

    pub fn tick(&mut self, now: Instant) -> Option<Instant> {
        let owner = self.tip_owner();
        if owner != self.tip.owner {
            self.close_tip();
            self.tip.owner = owner;
            self.tip.due = owner.map(|_| now + TIP_DELAY);
        }
        if self.tip.due.is_none_or(|due| due > now) {
            return self.tip.due;
        }
        self.tip.due = None;
        let owner = self.tip.owner?;
        let text = self.tip_text(owner)?.to_string();
        let (float, label) = (next_id(), next_id());
        let hidden = Value::Map(vec![("opacity".into(), 0.0.into())]);
        let style = decl(&[
            ("bg", "text".into()),
            ("radius", 6.0.into()),
            ("px", 8.0.into()),
            ("py", 5.0.into()),
            ("max_w", 280.0.into()),
            ("shadow", "md".into()),
            ("enter", hidden),
        ]);
        let create = |id, parent, kind, decl, text| Command::Create { id, parent: Some(parent), index: None, kind, decl, text, clickable: false };
        self.apply(create(float, owner, Kind::Tip, style, None));
        self.apply(Command::SetPlace { id: float, place: Place { align: 0.5, gap: 6.0, ..Default::default() } });
        self.apply(create(label, float, Kind::Text, decl(&[("color", "background".into()), ("size", "sm".into())]), Some(text)));
        self.tip.shown = Some((float, label));
        None
    }
}
