use std::ops::Range;
use std::time::{Duration, Instant};

use layrs_text::{Caret, Field, Selection};

use layrs_style::Direction;

use crate::tree::{Edit, Event, Kind, Node, NodeId, Preedit, ROOT, Rect};
use crate::Ui;

const DEFAULT_BLINK_MS: f32 = 530.0;
const DEFAULT_DOUBLE_CLICK_MS: f32 = 500.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    Backspace,
    Delete,
    Enter,
    Tab,
    Escape,
    Space,
    PageUp,
    PageDown,
    Insert,
    F(u8),
    Char(char),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mods {
    pub shift: bool,
    pub command: bool,
    pub word: bool,
    pub control: bool,
    pub alt: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shortcut {
    pub name: String,
    key: Key,
    control: bool,
    shift: bool,
    alt: bool,
}

impl Shortcut {
    pub fn parse(name: &str) -> Result<Shortcut, String> {
        let unknown = || format!("unknown shortcut {name:?}: use something like \"Ctrl+K\", \"Ctrl+Shift+S\" or \"F5\"");
        let (mods, last) = match name.strip_suffix("++") {
            Some(mods) => (mods, "+"),
            None => name.rsplit_once('+').unwrap_or(("", name)),
        };
        let mut shortcut = Shortcut { name: name.into(), key: Key::Space, control: false, shift: false, alt: false };
        for part in mods.split('+').filter(|p| !p.is_empty()) {
            match part.trim().to_ascii_lowercase().as_str() {
                "ctrl" | "control" | "cmd" | "cmdorctrl" => shortcut.control = true,
                "shift" => shortcut.shift = true,
                "alt" | "option" => shortcut.alt = true,
                _ => return Err(unknown()),
            }
        }
        let last = if last.trim().is_empty() { last } else { last.trim() };
        let mut chars = last.chars();
        shortcut.key = match (last.to_ascii_lowercase().as_str(), chars.next(), chars.next()) {
            (" ", ..) | ("space", ..) => Key::Space,
            (_, Some(c), None) => Key::Char(c.to_lowercase().next().unwrap_or(c)),
            ("left", ..) => Key::Left,
            ("right", ..) => Key::Right,
            ("up", ..) => Key::Up,
            ("down", ..) => Key::Down,
            ("home", ..) => Key::Home,
            ("end", ..) => Key::End,
            ("backspace", ..) => Key::Backspace,
            ("delete", ..) => Key::Delete,
            ("insert", ..) => Key::Insert,
            ("enter", ..) => Key::Enter,
            ("tab", ..) => Key::Tab,
            ("escape" | "esc", ..) => Key::Escape,
            ("pageup", ..) => Key::PageUp,
            ("pagedown", ..) => Key::PageDown,
            (f, ..) => match f.strip_prefix('f').and_then(|n| n.parse().ok()) {
                Some(n @ 1..=24) => Key::F(n),
                _ => return Err(unknown()),
            },
        };
        Ok(shortcut)
    }

    pub(crate) fn matches(&self, key: Key, mods: Mods) -> bool {
        let same = match (key, self.key) {
            (Key::Char(a), Key::Char(b)) => a.to_lowercase().eq(b.to_lowercase()),
            (a, b) => a == b,
        };
        let symbol = matches!(self.key, Key::Char(c) if !c.is_alphanumeric());
        same && self.control == (mods.control || mods.command) && self.alt == mods.alt && (symbol || self.shift == mods.shift)
    }

    fn edits_text(&self) -> bool {
        if self.alt || matches!(self.key, Key::F(_) | Key::Escape | Key::Insert) {
            return false;
        }
        !self.control || !matches!(self.key, Key::Char(c) if !"acvxyz".contains(c))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CursorShape {
    Default,
    Pointer,
    Text,
    Columns,
    Grabbing,
}

pub trait Clipboard {
    fn get(&mut self) -> Option<String>;
    fn set(&mut self, text: &str);
}

#[derive(Default)]
pub(crate) struct Focus {
    pub node: Option<NodeId>,
    pub since: Option<Instant>,
    pub dragging: bool,
    pub keyboard: bool,
    pub pressed_key: Option<(Key, NodeId)>,
    pub last_click: Option<(Instant, NodeId, (f32, f32), u8)>,
}

pub(crate) fn display_text(value: &str, mask: Option<char>) -> String {
    match mask {
        Some(m) => std::iter::repeat_n(m, value.chars().count()).collect(),
        None => value.replace('\t', " "),
    }
}

pub(crate) fn edit_text(value: &str, edit: &Edit) -> String {
    let mut text = display_text(value, edit.mask);
    if let Some(p) = &edit.preedit {
        text.replace_range(p.replaced.clone(), &p.text);
    }
    text
}

pub(crate) fn unix_lines(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

pub(crate) fn clean_text(node: &Node, text: &str) -> String {
    if node.multiline() {
        unix_lines(text).chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).collect()
    } else {
        text.chars().filter(|c| !c.is_control()).collect()
    }
}

fn to_value(value: &str, edit: &Edit, i: usize) -> usize {
    let Some(mask) = edit.mask else {
        return i.min(value.len());
    };
    let n = i / mask.len_utf8();
    value.char_indices().nth(n).map_or(value.len(), |(b, _)| b)
}

fn to_display(value: &str, edit: &Edit, i: usize) -> usize {
    match edit.mask {
        Some(mask) => value[..i].chars().count() * mask.len_utf8(),
        None => i,
    }
}

pub(crate) fn row_height(node: &Node) -> f32 {
    node.style.text.size * node.style.text.line_height
}

pub(crate) fn text_height(node: &Node) -> f32 {
    let height = match &node.edit {
        Some(edit) => edit.field.height(),
        None => node.text_layout.as_ref().map_or(0.0, |l| l.height()),
    };
    if height > 0.0 { height } else { row_height(node) }
}

pub fn line_height(node: &Node) -> f32 {
    if node.multiline() { row_height(node) } else { text_height(node) }
}

pub fn text_offset(node: &Node) -> (f32, f32) {
    if node.multiline() {
        return (node.content.x, node.content.y - node.scroller.map_or(0.0, |s| s.offset[1]));
    }
    let scroll = node.edit.as_ref().map_or(0.0, |e| e.scroll);
    let dy = ((node.content.h - line_height(node)) / 2.0).max(0.0);
    (node.content.x - scroll, node.content.y + dy)
}

impl Ui {
    pub fn focused(&self) -> Option<NodeId> {
        self.focus.node
    }

    pub(crate) fn focusable(&self, id: NodeId) -> bool {
        self.node(id).is_some_and(|n| {
            (n.kind == Kind::Input || n.clickable) && n.focusable && !n.state.disabled && !n.style.hidden
        })
    }

    pub(crate) fn set_keyboard_mode(&mut self, keyboard: bool) {
        if self.focus.keyboard == keyboard {
            return;
        }
        self.focus.keyboard = keyboard;
        if let Some(id) = self.focus.node
            && let Some(node) = self.node_mut(id)
        {
            let visible = keyboard || node.kind == Kind::Input;
            if node.state.focus_visible != visible {
                node.state.focus_visible = visible;
                self.restyle(id);
            }
        }
    }

    pub fn use_keyboard(&mut self) {
        self.set_keyboard_mode(true);
    }

    pub fn focus(&mut self, id: Option<NodeId>) {
        if id.is_some_and(|id| !self.focusable(id)) {
            return;
        }
        self.list_target = None;
        if id == self.focus.node {
            return;
        }
        self.finish_preedit();
        if let Some(old) = self.focus.node.take() {
            if let Some(node) = self.node_mut(old) {
                node.state.focused = false;
                node.state.focus_visible = false;
                if let Some(edit) = node.edit.as_mut() {
                    edit.selection = edit.selection.collapse();
                }
            }
            self.restyle(old);
            self.events.push(Event::Blur(old));
        }
        self.focus.dragging = false;
        self.release_key();
        if let Some(new) = id {
            let keyboard = self.focus.keyboard;
            if let Some(node) = self.node_mut(new) {
                node.state.focused = true;
                node.state.focus_visible = keyboard || node.kind == Kind::Input;
                if let Some(edit) = node.edit.as_mut().filter(|e| !e.multiline()) {
                    edit.selection = edit.field.all();
                }
            }
            self.focus.node = Some(new);
            self.remember_list_row(new);
            self.restyle(new);
            self.want_caret(new);
            self.scroll_into_view(new);
            self.events.push(Event::Focus(new));
        }
        self.focus.since = Some(Instant::now());
        self.paint_dirty = true;
    }

    pub(crate) fn forget_focus(&mut self, id: NodeId) {
        if self.focus.node == Some(id) {
            self.focus = Focus { keyboard: self.focus.keyboard, ..Default::default() };
            self.paint_dirty = true;
        }
    }

    fn blink_period(&self) -> Option<Duration> {
        let ms = self.theme.caret_blink.or(self.system_timings.0).unwrap_or(DEFAULT_BLINK_MS);
        (ms > 0.0).then(|| Duration::from_secs_f32(ms / 1000.0))
    }

    fn double_click_time(&self) -> Duration {
        let ms = self.theme.double_click.or(self.system_timings.1).unwrap_or(DEFAULT_DOUBLE_CLICK_MS);
        Duration::from_secs_f32(ms / 1000.0)
    }

    pub fn caret_visible(&self, now: Instant) -> bool {
        match self.focus.since {
            Some(since) if self.focus.node.is_some() => {
                match self.blink_period() {
                    None => true,
                    Some(p) => (now.saturating_duration_since(since).as_millis() / p.as_millis()).is_multiple_of(2),
                }
            }
            _ => false,
        }
    }

    pub fn next_blink(&self, now: Instant) -> Option<Instant> {
        self.focus.node?;
        let since = self.focus.since?;
        let period = self.blink_period()?;
        let ticks = now.saturating_duration_since(since).as_millis() / period.as_millis() + 1;
        Some(since + period * ticks as u32)
    }

    fn touch(&mut self, id: NodeId) {
        self.focus.since = Some(Instant::now());
        self.want_caret(id);
        self.paint_dirty = true;
    }

    pub(crate) fn want_caret(&mut self, id: NodeId) {
        let pending = self.layout_dirty;
        if let Some(edit) = self.node_mut(id).and_then(|n| n.edit.as_mut()) {
            edit.reveal = pending && edit.multiline();
            if !edit.reveal {
                self.reveal_caret(id);
            }
        }
    }

    pub(crate) fn reveal_caret(&mut self, id: NodeId) {
        let Some(node) = self.node_mut(id) else { return };
        let (width, height) = (node.content.w, node.content.h);
        let Some(edit) = node.edit.as_mut() else { return };
        if edit.multiline() {
            let Some(sc) = node.scroller.as_mut() else { return };
            let b = edit.field.caret_box(edit.selection.focus(), 0.0);
            let (top, bottom, at) = (b.y0 as f32, b.y1 as f32, sc.offset[1]);
            let to = if top < at { top } else if bottom > at + height { bottom - height } else { at };
            sc.offset[1] = to.clamp(0.0, sc.max(1));
            return;
        }
        let caret = edit.field.caret_box(edit.selection.focus(), 0.0).x0 as f32;
        let max = (edit.field.width() + 2.0 - width).max(0.0);
        if caret - edit.scroll > width - 2.0 {
            edit.scroll = caret - width + 2.0;
        }
        if caret < edit.scroll {
            edit.scroll = caret;
        }
        edit.scroll = edit.scroll.clamp(0.0, max);
    }

    fn local_point(&self, id: NodeId, x: f32, y: f32) -> (f32, f32) {
        let node = self.node(id).unwrap();
        let (ox, oy) = text_offset(node);
        let h = text_height(node);
        (x - ox, (y - oy).clamp(0.0, (h - 1.0).max(0.0)))
    }

    pub(crate) fn select_with(&mut self, id: NodeId, f: impl FnOnce(Selection, &Field) -> Selection) {
        let Some(node) = self.node_mut(id) else { return };
        if let Some(edit) = node.edit.as_mut() {
            edit.selection = f(edit.selection, &edit.field);
        }
        self.touch(id);
    }

    pub(crate) fn input_pointer_down(&mut self, input: Option<NodeId>, shift: bool) {
        let Some(id) = input.filter(|id| self.focusable(*id)) else {
            self.focus(None);
            return;
        };
        if self.focus.node == Some(id) {
            self.finish_preedit();
        }
        let (px, py) = self.pointer.unwrap_or_default();
        let count = self.count_click(id);
        self.focus(Some(id));
        let (x, y) = self.local_point(id, px, py);
        let multiline = self.node(id).is_some_and(Node::multiline);
        self.select_with(id, |sel, field| match count {
            1 if shift => field.shift_click(sel, x, y),
            1 => field.caret_at(x, y).into(),
            2 => field.word_at(x, y),
            _ if multiline => field.paragraph_at(y),
            _ => field.all(),
        });
        self.focus.dragging = count == 1;
    }

    pub(crate) fn count_click(&mut self, id: NodeId) -> u8 {
        let (px, py) = self.pointer.unwrap_or_default();
        let now = Instant::now();
        let count = match self.focus.last_click {
            Some((at, node, (lx, ly), n))
                if node == id
                    && now - at < self.double_click_time()
                    && (px - lx).abs() < 4.0
                    && (py - ly).abs() < 4.0 =>
            {
                n % 3 + 1
            }
            _ => 1,
        };
        self.focus.last_click = Some((now, id, (px, py), count));
        count
    }

    pub(crate) fn input_pointer_moved(&mut self, x: f32, y: f32) {
        let Some(id) = self.focus.node.filter(|_| self.focus.dragging) else { return };
        let (x, y) = self.local_point(id, x, y);
        self.select_with(id, |sel, field| field.extend_to(sel, x, y));
    }

    pub(crate) fn context_caret(&mut self, id: NodeId, x: f32, y: f32) {
        if !self.focusable(id) {
            return;
        }
        let kept = self.focused() == Some(id);
        if kept {
            self.finish_preedit();
        }
        self.focus(Some(id));
        let (x, y) = self.local_point(id, x, y);
        self.select_with(id, |sel, field| {
            let at = field.caret_at(x, y);
            if kept && sel.text_range().contains(&at.index()) { sel } else { at.into() }
        });
    }

    pub fn selection(&self) -> Option<(NodeId, Range<usize>)> {
        let id = self.focus.node?;
        Some((id, self.node(id)?.edit.as_ref()?.selection.text_range()))
    }

    pub fn select(&mut self, id: NodeId, range: Range<usize>) {
        self.focus(Some(id));
        if self.focused() == Some(id) {
            self.select_with(id, |_, field| field.select(range));
        }
    }

    pub(crate) fn input_pointer_up(&mut self) {
        self.focus.dragging = false;
    }

    fn selected(&self, id: NodeId) -> Option<(Range<usize>, String)> {
        let node = self.node(id)?;
        let (edit, value) = (node.edit.as_ref()?, node.text.as_deref()?);
        let r = edit.selection.text_range();
        let r = to_value(value, edit, r.start)..to_value(value, edit, r.end);
        Some((r.clone(), value[r].to_string()))
    }

    pub(crate) fn replace(&mut self, id: NodeId, display: Range<usize>, insert: &str) {
        let Some(node) = self.node_mut(id) else { return };
        let (Some(edit), Some(value)) = (node.edit.as_mut(), node.text.as_mut()) else { return };
        if display.is_empty() && insert.is_empty() {
            return;
        }
        let range = to_value(value, edit, display.start)..to_value(value, edit, display.end);
        if edit.mask.is_none() {
            let at = |c: Caret| c.index().min(value.len());
            let selection = (at(edit.selection.anchor()), at(edit.selection.focus()));
            edit.history.record(value, range.clone(), insert, selection);
        }
        value.replace_range(range.clone(), insert);
        let caret = range.start + insert.len();
        self.edited(id, (caret, caret));
    }

    pub fn can_undo(&self, id: NodeId, redo: bool) -> bool {
        self.node(id).and_then(|n| n.edit.as_ref()).is_some_and(|e| e.history.can(redo))
    }

    pub fn undo(&mut self, id: NodeId, redo: bool) {
        if self.focused() == Some(id) {
            self.cancel_preedit();
        }
        let Some(node) = self.node_mut(id).filter(|n| !n.state.disabled) else { return };
        let (Some(edit), Some(value)) = (node.edit.as_mut(), node.text.as_mut()) else { return };
        if let Some(selection) = edit.history.travel(value, redo) {
            self.edited(id, selection);
        }
    }

    fn edited(&mut self, id: NodeId, (anchor, focus): (usize, usize)) {
        let value = self.node(id).and_then(|n| n.text.clone()).unwrap_or_default();
        self.rebuild_text(id);
        let node = self.node_mut(id).unwrap();
        if let Some(edit) = node.edit.as_mut() {
            let at = |i| edit.field.caret(to_display(&value, edit, i));
            edit.selection = Selection::new(at(anchor), at(focus));
        }
        self.touch(id);
        self.events.push(Event::Change(id, value));
    }

    fn replace_selection(&mut self, id: NodeId, insert: &str) {
        let Some(range) = self.node(id).and_then(|n| n.edit.as_ref()).map(|e| e.selection.text_range()) else {
            return;
        };
        self.replace(id, range, insert);
    }

    pub fn insert_text(&mut self, text: &str) {
        let Some(id) = self.focus.node else { return };
        let clean = self.node(id).map_or_else(String::new, |n| clean_text(n, text));
        if !clean.is_empty() {
            self.replace_selection(id, &clean);
        }
    }

    pub fn composing(&self) -> bool {
        self.focus.node.and_then(|id| self.node(id)?.edit.as_ref()).is_some_and(|e| e.preedit.is_some())
    }

    pub fn set_preedit(&mut self, text: &str, cursor: Option<(usize, usize)>) {
        if text.is_empty() {
            self.cancel_preedit();
            return;
        }
        let Some(id) = self.focus.node else { return };
        let Some(edit) = self.node_mut(id).and_then(|n| n.edit.as_mut()).filter(|e| e.mask.is_none()) else { return };
        let text: String = text.chars().map(|c| if c.is_ascii_control() { ' ' } else { c }).collect();
        let boundary = |i: usize| (0..=i.min(text.len())).rev().find(|i| text.is_char_boundary(*i)).unwrap_or(0);
        let cursor = cursor.map(|(from, to)| (boundary(from.min(to)), boundary(from.max(to))));
        let replaced = edit.preedit.take().map_or_else(|| edit.selection.text_range(), |p| p.replaced);
        let caret = replaced.start + cursor.map_or(text.len(), |c| c.1);
        edit.preedit = Some(Preedit { text, cursor, replaced });
        self.focus.dragging = false;
        self.rebuild_text(id);
        self.select_with(id, |_, field| field.caret(caret).into());
    }

    pub fn commit_text(&mut self, text: &str) {
        self.cancel_preedit();
        self.insert_text(text);
    }

    pub(crate) fn cancel_preedit(&mut self) -> Option<String> {
        let id = self.focus.node?;
        let p = self.node_mut(id)?.edit.as_mut()?.preedit.take()?;
        self.rebuild_text(id);
        self.select_with(id, |_, field| {
            Selection::new(field.caret(p.replaced.start), field.caret(p.replaced.end))
        });
        Some(p.text)
    }

    pub(crate) fn finish_preedit(&mut self) {
        if let Some(text) = self.cancel_preedit() {
            self.insert_text(&text);
        }
    }

    pub fn ime_area(&self) -> Option<Rect> {
        let node = self.node(self.focus.node?)?;
        let edit = node.edit.as_ref().filter(|e| e.mask.is_none())?;
        let caret = edit.selection.focus().index();
        let range = edit.preedit.as_ref().map_or(caret..caret, |p| p.target().unwrap_or(p.range()));
        let (ox, oy) = text_offset(node);
        let x = |i| {
            let x = edit.field.caret_box(edit.field.caret(i), 0.0).x0 as f32;
            (ox + x).clamp(node.content.x, node.content.x + node.content.w)
        };
        let (x0, x1) = (x(range.start), x(range.end));
        if node.multiline() {
            let b = edit.field.caret_box(edit.field.caret(range.start), 0.0);
            let y = (oy + b.y0 as f32).clamp(node.content.y, node.content.y + node.content.h);
            return Some(Rect { x: x0, y, w: (x1 - x0).max(1.0), h: line_height(node) });
        }
        Some(Rect { x: x0, y: oy, w: (x1 - x0).max(1.0), h: line_height(node) })
    }

    fn cycle_focus(&mut self, back: bool) {
        let mut order = Vec::new();
        self.collect_focusable(self.top().unwrap_or(ROOT), &mut order);
        if order.is_empty() {
            return;
        }
        let at = self.focus.node.and_then(|f| order.iter().position(|id| *id == f));
        let next = match (at, back) {
            (None, false) => 0,
            (None, true) => order.len() - 1,
            (Some(i), false) => (i + 1) % order.len(),
            (Some(i), true) => (i + order.len() - 1) % order.len(),
        };
        self.focus(Some(order[next]));
    }

    pub(crate) fn collect_focusable(&self, id: NodeId, out: &mut Vec<NodeId>) {
        let Some(node) = self.node(id) else { return };
        if node.style.hidden {
            return;
        }
        if node.list.is_some() {
            out.extend(self.list_entry(id));
            return;
        }
        if node.arrows && id != ROOT {
            let members = self.group_members(id);
            let pick = members
                .iter()
                .find(|m| self.focus.node == Some(**m))
                .or_else(|| members.iter().find(|m| self.node(**m).is_some_and(|n| n.state.active)))
                .or(members.first());
            out.extend(pick);
            return;
        }
        if self.focusable(id) {
            out.push(id);
        }
        for child in &node.children {
            self.collect_focusable(*child, out);
        }
    }

    pub(crate) fn group_members(&self, group: NodeId) -> Vec<NodeId> {
        let mut out = Vec::new();
        if let Some(node) = self.node(group) {
            if self.focusable(group) {
                out.push(group);
            }
            for child in &node.children {
                self.collect_focusable(*child, &mut out);
            }
        }
        out
    }

    fn arrow_group(&self, id: NodeId) -> Option<NodeId> {
        let mut at = self.node(id)?.parent?;
        loop {
            let node = self.node(at)?;
            if node.arrows {
                return Some(at);
            }
            at = node.parent?;
        }
    }

    fn move_in_group(&mut self, id: NodeId, key: Key) -> bool {
        let Some(group) = self.arrow_group(id) else { return false };
        let row = self.node(group).unwrap().style.direction == Direction::Row;
        let members = self.group_members(group);
        let Some(at) = members.iter().position(|m| *m == id) else { return false };
        let n = members.len();
        let next = match (key, row) {
            (Key::Home, _) => 0,
            (Key::End, _) => n - 1,
            (Key::Down, false) | (Key::Right, true) => (at + 1) % n,
            (Key::Up, false) | (Key::Left, true) => (at + n - 1) % n,
            _ => return false,
        };
        self.focus(Some(members[next]));
        true
    }

    fn release_key(&mut self) {
        if let Some((_, id)) = self.focus.pressed_key.take() {
            self.set_pressed(id, false);
        }
    }

    pub(crate) fn settle_history(&mut self) {
        if let Some(edit) = self.focus.node.and_then(|id| self.node_mut(id)?.edit.as_mut()) {
            edit.history.settle();
        }
    }

    pub fn key_up(&mut self, key: Key) {
        if let Some((pressed, id)) = self.focus.pressed_key
            && pressed == key
        {
            self.release_key();
            if self.focus.node == Some(id) {
                self.events.push(Event::Click(id));
            }
        }
    }

    fn shortcut(&self, key: Key, mods: Mods) -> Option<(NodeId, String)> {
        let found = |id: NodeId, app: bool, typing: bool| {
            let keys = &self.node(id)?.extra.as_ref()?.keys;
            let hit = keys.iter().rev().find(|s| s.matches(key, mods) && !(app && typing && s.edits_text()))?;
            Some((id, hit.name.clone()))
        };
        let top = self.top();
        let mut at = self.focus.node.or(top);
        while let Some(id) = at.filter(|id| *id != ROOT) {
            let node = self.node(id)?;
            if !node.state.disabled && let Some(hit) = found(id, false, false) {
                return Some(hit);
            }
            at = node.parent;
        }
        let typing = self.focus.node.and_then(|id| self.node(id)).is_some_and(|n| n.edit.is_some());
        if top.is_some() { None } else { found(ROOT, true, typing) }
    }

    pub fn key_down(&mut self, key: Key, mods: Mods, clipboard: &mut dyn Clipboard) -> bool {
        if self.composing() {
            return true;
        }
        if key == Key::Escape && self.cancel_drag() {
            return true;
        }
        if mods.command && self.marked_key(key, clipboard) {
            return true;
        }
        if let Some((id, name)) = self.shortcut(key, mods) {
            self.set_keyboard_mode(true);
            self.settle_history();
            self.events.push(Event::Key(id, name));
            return true;
        }
        self.set_keyboard_mode(true);
        self.settle_history();
        if key == Key::Tab {
            self.cycle_focus(mods.shift);
            return true;
        }
        if key == Key::Escape
            && let Some(layer) = self.top()
        {
            self.events.push(Event::Dismiss(layer));
            return true;
        }
        let Some(id) = self.focus.node else { return false };
        let node = self.node(id).unwrap();
        if node.edit.is_none() {
            return match key {
                Key::Enter | Key::Space if !mods.command => {
                    if self.focus.pressed_key.is_none() {
                        self.focus.pressed_key = Some((key, id));
                        self.set_pressed(id, true);
                    }
                    true
                }
                Key::Escape => {
                    self.focus(None);
                    true
                }
                Key::Up | Key::Down | Key::Left | Key::Right | Key::Home | Key::End | Key::PageUp | Key::PageDown
                    if !mods.command =>
                {
                    self.move_in_group(id, key) || self.move_in_list(id, key)
                }
                _ => false,
            };
        }
        let password = node.edit.as_ref().is_some_and(|e| e.mask.is_some());
        let edit = node.edit.as_ref().unwrap();
        let sel = edit.selection;
        let extend = mods.shift;
        let multiline = node.multiline();
        let page = ((node.content.h / row_height(node)) as isize - 1).max(1);
        match key {
            Key::Left | Key::Right if !extend && !sel.is_collapsed() => {
                let r = sel.text_range();
                let at = if key == Key::Left { r.start } else { r.end };
                self.select_with(id, |_, field| field.caret(at).into());
            }
            Key::Left if mods.word => self.select_with(id, |s, field| field.step(s, false, true, extend)),
            Key::Left => self.select_with(id, |s, field| field.step(s, false, false, extend)),
            Key::Right if mods.word => self.select_with(id, |s, field| field.step(s, true, true, extend)),
            Key::Right => self.select_with(id, |s, field| field.step(s, true, false, extend)),
            Key::Home if multiline && mods.command => self.select_with(id, |s, field| field.move_lines(s, isize::MIN, extend)),
            Key::End if multiline && mods.command => self.select_with(id, |s, field| field.move_lines(s, isize::MAX, extend)),
            Key::Up if multiline => self.select_with(id, |s, field| field.move_lines(s, -1, extend)),
            Key::Down if multiline => self.select_with(id, |s, field| field.move_lines(s, 1, extend)),
            Key::PageUp if multiline => self.select_with(id, |s, field| field.move_lines(s, -page, extend)),
            Key::PageDown if multiline => self.select_with(id, |s, field| field.move_lines(s, page, extend)),
            Key::Enter if multiline && !mods.command => self.replace_selection(id, "\n"),
            Key::Home | Key::Up => self.select_with(id, |s, field| field.line_start(s, extend)),
            Key::End | Key::Down => self.select_with(id, |s, field| field.line_end(s, extend)),
            Key::Backspace | Key::Delete => {
                let range = if !sel.is_collapsed() {
                    Some(sel.text_range())
                } else if key == Key::Backspace {
                    edit.field.erase_back(sel.focus(), mods.word)
                } else {
                    edit.field.erase_forward(sel.focus(), mods.word)
                };
                if let Some(range) = range {
                    self.replace(id, range, "");
                }
            }
            Key::Enter => self.events.push(Event::Submit(id)),
            Key::Escape => self.focus(None),
            Key::Char(c) if mods.command => match c.to_ascii_lowercase() {
                'a' => self.select_with(id, |_, field| field.all()),
                'c' | 'x' if !password => {
                    if let Some((_, text)) = self.selected(id).filter(|(r, _)| !r.is_empty()) {
                        clipboard.set(&text);
                        if c.eq_ignore_ascii_case(&'x') {
                            self.replace_selection(id, "");
                        }
                    }
                }
                'v' => {
                    if let Some(text) = clipboard.get() {
                        let lines = unix_lines(&text);
                        self.insert_text(&if multiline { lines } else { lines.replace('\n', " ") });
                    }
                }
                'z' => self.undo(id, extend),
                'y' => self.undo(id, true),
                _ => return false,
            },
            Key::Char(_) | Key::Tab | Key::Space | Key::PageUp | Key::PageDown | Key::Insert | Key::F(_) => return false,
        }
        true
    }

    pub fn cursor_shape(&self) -> CursorShape {
        if self.ghost().is_some() {
            return CursorShape::Grabbing;
        }
        if self.over_link() {
            return CursorShape::Pointer;
        }
        let drag = |id: NodeId| self.node(id).filter(|n| !n.state.disabled)?.extra.as_ref()?.drag;
        if let Some(cursor) = self.grabbed().and_then(drag) {
            return cursor;
        }
        for id in self.hovered.iter().rev() {
            let Some(node) = self.node(*id) else { continue };
            if let Some(cursor) = drag(*id) {
                return cursor;
            }
            if node.kind == Kind::Input && !node.state.disabled {
                return CursorShape::Text;
            }
            if node.clickable && !node.state.disabled {
                return CursorShape::Pointer;
            }
            if node.extra.as_ref().is_some_and(|e| e.selectable) {
                return CursorShape::Text;
            }
        }
        CursorShape::Default
    }
}

pub fn layout_text(node: &Node) -> String {
    let value = node.text.as_deref().unwrap_or("");
    node.edit.as_ref().map_or_else(|| display_text(value, None), |e| edit_text(value, e))
}
