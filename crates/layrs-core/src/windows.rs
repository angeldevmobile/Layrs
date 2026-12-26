use crate::Ui;
use crate::tree::{Command, NodeId, ROOT};

impl Command {
    pub fn target(&self) -> Option<NodeId> {
        match self {
            Command::Create { parent, .. } => Some(parent.unwrap_or(ROOT)),
            Command::SetKeys { id, .. } => (*id != ROOT).then_some(*id),
            Command::Focus { id } => *id,
            Command::Theme(_) | Command::SetSystemTimings { .. } => None,
            Command::SetText { id, .. }
            | Command::SetDecl { id, .. }
            | Command::SetDisabled { id, .. }
            | Command::SetActive { id, .. }
            | Command::SetArrows { id, .. }
            | Command::SetFocusable { id, .. }
            | Command::SetContext { id, .. }
            | Command::SetAlt { id, .. }
            | Command::SetLive { id, .. }
            | Command::SetRole { id, .. }
            | Command::SetRange { id, .. }
            | Command::SetExpanded { id, .. }
            | Command::SetMixed { id, .. }
            | Command::SetCurrent { id, .. }
            | Command::SetDrag { id, .. }
            | Command::SetTip { id, .. }
            | Command::SetFollow { id, .. }
            | Command::SetPlace { id, .. }
            | Command::ListWidth { id, .. }
            | Command::SetSpans { id, .. }
            | Command::SetSelectable { id, .. }
            | Command::SetDrawing { id, .. }
            | Command::TrackPointer { id, .. }
            | Command::SetSource { id, .. }
            | Command::SetTarget { id, .. }
            | Command::AcceptFiles { id, .. }
            | Command::SetSpin { id, .. }
            | Command::SetPlaceholder { id, .. }
            | Command::SetMask { id, .. }
            | Command::SetRows { id, .. }
            | Command::SetImage { id, .. }
            | Command::SetImageSize { id, .. }
            | Command::SetFit { id, .. }
            | Command::SetScrollAxes { id, .. }
            | Command::ScrollTo { id, .. }
            | Command::WatchScroll { id, .. }
            | Command::ListConfig { id, .. }
            | Command::ListReset { id, .. }
            | Command::ListSlot { id, .. }
            | Command::ListScrollToIndex { id, .. }
            | Command::Remove { id, .. }
            | Command::AddWindow { id, .. }
            | Command::TitleWindow { id, .. }
            | Command::ShowWindow { id, .. } => Some(*id),
        }
    }

    pub fn inside(self, window: NodeId) -> Command {
        match self {
            Command::Create { id, parent, index, kind, decl, text, clickable } if parent == Some(window) => {
                Command::Create { id, parent: Some(ROOT), index, kind, decl, text, clickable }
            }
            other => other,
        }
    }
}

impl Ui {
    pub fn sibling(&self) -> Ui {
        let mut ui = Ui::with_text(self.text.sibling());
        ui.theme = self.theme.clone();
        ui.system_dark = self.system_dark;
        ui.system_timings = self.system_timings;
        if let Some(keys) = self.node(ROOT).and_then(|n| n.extra.as_ref()).map(|e| e.keys.clone()) {
            ui.set_extra(ROOT, |e| e.keys = keys);
        }
        ui.restyle_all();
        ui
    }
}
