use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use winit::window::Window;

static PARENT: Mutex<Option<Arc<Window>>> = Mutex::new(None);

pub(crate) fn set_parent(window: Option<Arc<Window>>) {
    *PARENT.lock().unwrap() = window;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileDialog {
    Open,
    OpenMany,
    Folder,
    Save,
}

impl FileDialog {
    pub fn parse(mode: &str) -> Option<FileDialog> {
        Some(match mode {
            "open" => FileDialog::Open,
            "open_many" => FileDialog::OpenMany,
            "folder" => FileDialog::Folder,
            "save" => FileDialog::Save,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, Default)]
pub struct FileRequest {
    pub title: Option<String>,
    pub filters: Vec<(String, Vec<String>)>,
    pub folder: Option<PathBuf>,
    pub name: Option<String>,
}

pub fn file_dialog(mode: FileDialog, request: FileRequest) -> Vec<PathBuf> {
    let mut dialog = rfd::AsyncFileDialog::new();
    if let Some(title) = request.title {
        dialog = dialog.set_title(title);
    }
    for (name, extensions) in &request.filters {
        dialog = dialog.add_filter(name, extensions);
    }
    if let Some(folder) = request.folder {
        dialog = dialog.set_directory(folder);
    }
    if let Some(name) = request.name {
        dialog = dialog.set_file_name(name);
    }
    if let Some(window) = PARENT.lock().unwrap().clone() {
        dialog = dialog.set_parent(window.as_ref());
    }
    let paths = |files: Option<Vec<rfd::FileHandle>>| files.unwrap_or_default().iter().map(|f| f.path().to_path_buf()).collect();
    pollster::block_on(async move {
        match mode {
            FileDialog::Open => paths(dialog.pick_file().await.map(|f| vec![f])),
            FileDialog::OpenMany => paths(dialog.pick_files().await),
            FileDialog::Folder => paths(dialog.pick_folder().await.map(|f| vec![f])),
            FileDialog::Save => paths(dialog.save_file().await.map(|f| vec![f])),
        }
    })
}
