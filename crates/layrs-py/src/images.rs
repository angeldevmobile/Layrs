use std::collections::HashMap;
use std::panic::catch_unwind;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::SystemTime;

use layrs_core::{Command, NodeId, Picture};
use layrs_platform::Outgoing;

const CACHE_BYTES: usize = 64 << 20;

type Key = (PathBuf, u64, Option<SystemTime>);

pub enum Source {
    File(PathBuf),
    Bytes(Vec<u8>),
}

struct Job {
    id: NodeId,
    ticket: u64,
    source: Source,
}

#[derive(Default)]
struct State {
    tickets: u64,
    latest: HashMap<NodeId, u64>,
    waiting: Vec<Job>,
    cache: Vec<(Key, Picture)>,
}

static STATE: LazyLock<Mutex<State>> = LazyLock::new(Default::default);
static JOBS: LazyLock<Mutex<Sender<Job>>> = LazyLock::new(|| {
    let (tx, rx) = channel();
    let rx = Arc::new(Mutex::new(rx));
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get() / 2).clamp(1, 4);
    for _ in 0..workers {
        let rx = rx.clone();
        std::thread::spawn(move || work(&rx));
    }
    Mutex::new(tx)
});

fn key(path: &PathBuf) -> Option<Key> {
    let meta = std::fs::metadata(path).ok()?;
    Some((path.clone(), meta.len(), meta.modified().ok()))
}

impl State {
    fn cached(&mut self, key: &Key) -> Option<Picture> {
        let at = self.cache.iter().position(|(k, _)| k == key)?;
        let entry = self.cache.remove(at);
        let picture = entry.1.clone();
        self.cache.push(entry);
        Some(picture)
    }

    fn keep(&mut self, key: Key, picture: &Picture) {
        self.cache.retain(|(k, _)| k.0 != key.0);
        self.cache.push((key, picture.clone()));
        let mut total: usize = self.cache.iter().map(|(_, p)| p.bytes).sum();
        while total > CACHE_BYTES {
            total -= self.cache.remove(0).1.bytes;
        }
    }
}

pub fn request(id: NodeId, source: Option<Source>) -> Option<Command> {
    let known = match &source {
        Some(Source::File(path)) => key(path),
        _ => None,
    };
    let mut state = STATE.lock().unwrap();
    state.waiting.retain(|j| j.id != id);
    let Some(source) = source else {
        state.latest.remove(&id);
        return Some(Command::SetImage { id, picture: None });
    };
    if let Some(picture) = known.and_then(|k| state.cached(&k)) {
        state.latest.remove(&id);
        return Some(Command::SetImage { id, picture: Some(picture) });
    }
    state.tickets += 1;
    let ticket = state.tickets;
    state.latest.insert(id, ticket);
    state.waiting.push(Job { id, ticket, source });
    None
}

pub fn dispatch() {
    let jobs = std::mem::take(&mut STATE.lock().unwrap().waiting);
    if jobs.is_empty() {
        return;
    }
    let tx = JOBS.lock().unwrap();
    for job in jobs {
        let _ = tx.send(job);
    }
}

fn load(source: &Source) -> Result<Picture, String> {
    match source {
        Source::Bytes(bytes) => layrs_platform::decode_image(bytes),
        Source::File(path) => {
            let found = key(path);
            if let Some(picture) = found.as_ref().and_then(|k| STATE.lock().unwrap().cached(k)) {
                return Ok(picture);
            }
            let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
            let picture = layrs_platform::decode_image(&bytes)?;
            if let Some(key) = found {
                STATE.lock().unwrap().keep(key, &picture);
            }
            Ok(picture)
        }
    }
}

fn work(rx: &Mutex<Receiver<Job>>) {
    loop {
        let Ok(job) = rx.lock().unwrap().recv() else { return };
        let current = |state: &State| state.latest.get(&job.id) == Some(&job.ticket);
        if !current(&STATE.lock().unwrap()) {
            continue;
        }
        let result = catch_unwind(|| load(&job.source)).unwrap_or_else(|_| Err("the image is damaged".into()));
        let mut state = STATE.lock().unwrap();
        if !current(&state) {
            continue;
        }
        state.latest.remove(&job.id);
        let (picture, error) = match result {
            Ok(picture) => (Some(picture), None),
            Err(e) => (None, Some(e)),
        };
        crate::INBOX.push(vec![Command::SetImage { id: job.id, picture }]);
        if let Some(error) = error {
            let _ = crate::CHANNEL.0.lock().unwrap().send(Outgoing::ImageError(job.id, error));
        }
    }
}
