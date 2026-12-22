use std::sync::atomic::{AtomicU64, Ordering};

use layrs_style::{Decl, Interaction, Resolved, Value};
use layrs_text::TextLayout;

pub type NodeId = u64;

pub const ROOT: NodeId = 0;

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

pub fn next_id() -> NodeId {
    NEXT_ID.fetch_add(1, Ordering::Relaxed)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Box,
    Text,
    Button,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
}

pub struct Node {
    pub kind: Kind,
    pub parent: Option<NodeId>,
    pub children: Vec<NodeId>,
    pub decl: Decl,
    pub text: Option<String>,
    pub clickable: bool,
    pub state: Interaction,
    pub style: Resolved,
    pub rect: Rect,
    pub content: Rect,
    pub text_layout: Option<TextLayout>,
    pub(crate) layout_node: taffy::NodeId,
}

#[derive(Debug)]
pub enum Command {
    Create {
        id: NodeId,
        parent: Option<NodeId>,
        index: Option<usize>,
        kind: Kind,
        decl: Decl,
        text: Option<String>,
        clickable: bool,
    },
    SetText { id: NodeId, text: String },
    SetDecl { id: NodeId, decl: Decl },
    SetDisabled { id: NodeId, disabled: bool },
    Remove { id: NodeId },
    Theme(Value),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Click(NodeId),
}
