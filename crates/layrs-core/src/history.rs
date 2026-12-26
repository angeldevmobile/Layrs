use std::collections::VecDeque;
use std::ops::Range;
use std::time::{Duration, Instant};

const MAX_STEPS: usize = 1000;
const MAX_BYTES: usize = 8 << 20;
const REPLY: Duration = Duration::from_millis(500);

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Typing,
    Erasing,
    Other,
}

struct Change {
    at: usize,
    removed: String,
    inserted: String,
}

struct Step {
    kind: Kind,
    changes: Vec<Change>,
    before: (usize, usize),
    after: usize,
}

impl Step {
    fn bytes(&self) -> usize {
        self.changes.iter().map(|c| c.removed.len() + c.inserted.len()).sum()
    }
}

#[derive(Default)]
pub(crate) struct History {
    undo: VecDeque<Step>,
    redo: Vec<Step>,
    bytes: usize,
    awaiting: Option<Instant>,
}

impl History {
    pub fn clear(&mut self) {
        *self = History::default();
    }

    pub fn can(&self, redo: bool) -> bool {
        if redo { !self.redo.is_empty() } else { !self.undo.is_empty() }
    }

    pub fn settle(&mut self) {
        self.awaiting = None;
    }

    pub fn record(&mut self, value: &str, range: Range<usize>, insert: &str, selection: (usize, usize)) {
        let removed = &value[range.clone()];
        let single = |s: &str| s.chars().count() == 1;
        let caret = selection.0 == selection.1;
        let kind = match (removed.is_empty(), insert.is_empty()) {
            (_, false) if single(insert) => Kind::Typing,
            (false, true) if caret && single(removed) => Kind::Erasing,
            _ => Kind::Other,
        };
        let space = |s: &str| s.ends_with(char::is_whitespace);
        self.redo.clear();
        self.awaiting = Some(Instant::now());
        self.bytes += removed.len() + insert.len();
        let after = range.start + insert.len();
        if let Some(last) = self.undo.back_mut()
            && caret
            && kind != Kind::Other
            && last.kind == kind
            && last.after == selection.0
            && (kind == Kind::Erasing
                || removed.is_empty() && insert != "\n" && (space(insert) || !space(&value[..range.start])))
        {
            last.after = after;
            match last.changes.last_mut() {
                Some(c) if removed.is_empty() && c.at + c.inserted.len() == range.start => c.inserted.push_str(insert),
                _ => last.changes.push(Change { at: range.start, removed: removed.into(), inserted: insert.into() }),
            }
        } else {
            let change = Change { at: range.start, removed: removed.into(), inserted: insert.into() };
            self.undo.push_back(Step { kind, changes: vec![change], before: selection, after });
        }
        self.trim();
    }

    pub fn replaced(&mut self, old: &str, new: &str) {
        let replied = self.awaiting.take().is_some_and(|t| t.elapsed() < REPLY);
        let Some(last) = self.undo.back_mut().filter(|_| replied && !new.is_empty()) else {
            self.clear();
            return;
        };
        let start = old.char_indices().zip(new.chars()).find(|((_, a), b)| a != b).map_or(old.len().min(new.len()), |((i, _), _)| i);
        let tail: usize =
            old[start..].chars().rev().zip(new[start..].chars().rev()).take_while(|(a, b)| a == b).map(|(a, _)| a.len_utf8()).sum();
        let change = Change {
            at: start,
            removed: old[start..old.len() - tail].into(),
            inserted: new[start..new.len() - tail].into(),
        };
        self.bytes += change.removed.len() + change.inserted.len();
        last.changes.push(change);
        last.after = new.len();
        self.trim();
    }

    pub fn travel(&mut self, value: &mut String, redo: bool) -> Option<(usize, usize)> {
        let step = if redo { self.redo.pop() } else { self.undo.pop_back() }?;
        self.awaiting = None;
        let swap = |value: &mut String, at: usize, from: &str, to: &str| {
            let range = at..at + from.len();
            let fits = value.get(range.clone()) == Some(from);
            if fits {
                value.replace_range(range, to);
            }
            fits
        };
        let mut next = value.clone();
        let fits = if redo {
            step.changes.iter().all(|c| swap(&mut next, c.at, &c.removed, &c.inserted))
        } else {
            step.changes.iter().rev().all(|c| swap(&mut next, c.at, &c.inserted, &c.removed))
        };
        if !fits {
            self.clear();
            return None;
        }
        *value = next;
        let selection = if redo { (step.after, step.after) } else { step.before };
        if redo {
            self.bytes += step.bytes();
            self.undo.push_back(step);
        } else {
            self.bytes -= step.bytes();
            self.redo.push(step);
        }
        Some(selection)
    }

    fn trim(&mut self) {
        while self.undo.len() > MAX_STEPS || self.bytes > MAX_BYTES && self.undo.len() > 1 {
            self.bytes -= self.undo.pop_front().map_or(0, |s| s.bytes());
        }
    }
}
