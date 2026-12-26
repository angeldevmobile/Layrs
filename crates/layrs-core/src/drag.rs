use crate::tree::{Event, NodeId, Rect};
use crate::Ui;

const REACH: f32 = 4.0;

pub(crate) struct Carry {
    source: NodeId,
    rect: Rect,
    start: (f32, f32),
    active: bool,
    over: Option<NodeId>,
}

impl Ui {
    pub(crate) fn start_drag(&mut self) {
        let source = self.hovered.iter().rev().copied().find(|id| {
            self.node(*id).is_some_and(|n| !n.state.disabled && n.extra.as_ref().is_some_and(|e| e.source.is_some()))
        });
        if let (Some(source), Some(start)) = (source, self.pointer) {
            let rect = self.node(source).unwrap().rect;
            self.carry = Some(Carry { source, rect, start, active: false, over: None });
        }
    }

    pub fn ghost(&self) -> Option<(NodeId, (f32, f32))> {
        let carry = self.carry.as_ref().filter(|c| c.active)?;
        let (node, at) = (self.node(carry.source)?, self.pointer?);
        let r = node.rect;
        Some((carry.source, (carry.rect.x - r.x + at.0 - carry.start.0, carry.rect.y - r.y + at.1 - carry.start.1)))
    }

    pub(crate) fn drag_moved(&mut self, x: f32, y: f32) -> bool {
        let Some(carry) = &self.carry else { return false };
        let (source, start, active) = (carry.source, carry.start, carry.active);
        if self.node(source).is_none() {
            self.cancel_drag();
            self.carry = None;
            return false;
        }
        if !active {
            if (x - start.0).abs().max((y - start.1).abs()) < REACH {
                return false;
            }
            if let Some(pressed) = self.press_target.take() {
                self.set_pressed(pressed, false);
            }
            self.clear_mark();
            self.carry.as_mut().unwrap().active = true;
        }
        self.paint_dirty = true;
        let group = |id: NodeId, target: bool| {
            let extra = self.node(id).filter(|n| !n.state.disabled)?.extra.as_ref()?;
            if target { extra.target.clone() } else { extra.source.clone() }
        };
        let wanted = group(source, false);
        let over = self.hit_path(x, y).into_iter().rev().find(|id| *id != source && wanted.is_some() && group(*id, true) == wanted);
        self.set_over(over);
        true
    }

    fn set_over(&mut self, over: Option<NodeId>) {
        let Some(carry) = self.carry.as_mut() else { return };
        let old = std::mem::replace(&mut carry.over, over);
        if old != over {
            self.set_dropping(old, false);
            self.set_dropping(over, true);
        }
    }

    fn set_dropping(&mut self, id: Option<NodeId>, on: bool) {
        if let Some(id) = id
            && let Some(node) = self.node_mut(id)
        {
            node.state.dropping = on;
            if node.decl.drop.is_some() {
                self.restyle(id);
            }
        }
    }

    pub(crate) fn drop_here(&mut self) -> bool {
        let Some(carry) = self.carry.as_ref() else { return false };
        let (active, over, source) = (carry.active, carry.over, carry.source);
        self.set_over(None);
        self.carry = None;
        if !active {
            return false;
        }
        self.paint_dirty = true;
        if let Some(over) = over.filter(|id| self.node(*id).is_some()) {
            self.events.push(Event::Drop(over, source));
        }
        if let Some((x, y)) = self.pointer {
            self.update_hover(x, y);
        }
        true
    }

    pub(crate) fn cancel_drag(&mut self) -> bool {
        if !self.carry.as_ref().is_some_and(|c| c.active) {
            return false;
        }
        self.set_over(None);
        self.carry = None;
        self.paint_dirty = true;
        true
    }

    fn file_target(&self, at: Option<(f32, f32)>) -> Option<NodeId> {
        let accepts = |id: &NodeId| self.node(*id).is_some_and(|n| !n.state.disabled && n.extra.as_ref().is_some_and(|e| e.files));
        match at {
            Some((x, y)) => self.hit_path(x, y).into_iter().rev().find(accepts),
            None => (0..self.nodes.len() as NodeId).find(accepts),
        }
    }

    pub fn files_moved(&mut self, at: Option<(f32, f32)>) {
        let over = self.file_target(at);
        let old = std::mem::replace(&mut self.files_over, over);
        if old != over {
            self.set_dropping(old, false);
            self.set_dropping(over, true);
        }
    }

    pub fn files_left(&mut self) {
        let old = self.files_over.take();
        self.set_dropping(old, false);
    }

    pub fn files_dropped(&mut self, at: Option<(f32, f32)>, paths: Vec<String>) {
        self.files_left();
        if let Some(id) = self.file_target(at) {
            self.events.push(Event::Files(id, paths));
        }
    }
}
