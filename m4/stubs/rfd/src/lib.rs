//! rfd 0.17.2's API surface over the `pdfcraft.files` OpenHarmony bridge.
//!
//! What pdfcraft uses — `AsyncFileDialog` (`pick_file`/`pick_files`/`save_file`)
//! through craft-dialogs' worker — runs the real DocumentViewPicker through the
//! ArkTS plugin and answers with sandbox-staged paths (see [`bridge`]). The
//! synchronous `FileDialog` and both `MessageDialog`s stay inert: no code in
//! the built OpenHarmony graph reaches them (pdfcraft's own `main` and the
//! web picker paths are not part of the build).

use std::future::Future;
use std::path::{Path, PathBuf};

use raw_window_handle::{HasDisplayHandle, HasWindowHandle};

pub mod bridge;

use bridge::FilterSpec;

/// The dialog state both the sync and async dialogs share.
#[derive(Default, Debug, Clone)]
struct DialogState {
    filters: Vec<FilterSpec>,
    file_name: Option<String>,
}

impl DialogState {
    fn add_filter(mut self_state: Self, name: impl Into<String>, extensions: &[impl ToString]) -> Self {
        let pattern = extensions
            .iter()
            .map(|extension| extension.to_string())
            .collect::<Vec<_>>()
            .join(";");
        self_state.filters.push(FilterSpec { name: name.into(), pattern });
        self_state
    }

    fn set_file_name(mut self_state: Self, file_name: impl Into<String>) -> Self {
        self_state.file_name = Some(file_name.into());
        self_state
    }
}

/// One pick through the bridge; `None` cancels or fails the pick.
async fn pick_paths(
    kind: &str,
    allow_many: bool,
    state: &DialogState,
) -> Option<Vec<PathBuf>> {
    let response = bridge::pick(kind, allow_many, state.filters.clone(), state.file_name.clone())
        .await
        .map_err(|error| {
            log::info!("rfd-ohos: {kind} pick ended without files: {error}");
            error
        })
        .ok()?;
    if response.files.is_empty() {
        return None;
    }
    Some(response.files.into_iter().map(|file| PathBuf::from(file.path)).collect())
}

#[derive(Default, Debug, Clone)]
pub struct FileDialog {
    state: DialogState,
}

impl FileDialog {
    pub fn new() -> Self {
        Self { state: DialogState::default() }
    }

    pub fn add_filter(self, name: impl Into<String>, extensions: &[impl ToString]) -> Self {
        Self { state: self.state.add_filter(name, extensions) }
    }

    pub fn set_directory<P: AsRef<Path>>(self, _path: P) -> Self {
        // The picker keeps its own last location; sandbox paths are not
        // addressable by the picker anyway.
        self
    }

    pub fn set_file_name(self, file_name: impl Into<String>) -> Self {
        Self { state: self.state.set_file_name(file_name) }
    }

    pub fn set_title(self, _title: impl Into<String>) -> Self {
        self
    }

    pub fn set_parent<W: HasWindowHandle + HasDisplayHandle + ?Sized>(self, _parent: &W) -> Self {
        self
    }

    pub fn set_can_create_directories(self, _can: bool) -> Self {
        self
    }

    pub fn pick_file(self) -> Option<PathBuf> {
        // The blocking dialogs are unused in the OpenHarmony build (the worker
        // drives the async ones); an immediate empty answer is honest.
        None
    }

    pub fn pick_files(self) -> Option<Vec<PathBuf>> {
        None
    }

    pub fn pick_folder(self) -> Option<PathBuf> {
        None
    }

    pub fn pick_folders(self) -> Option<Vec<PathBuf>> {
        None
    }

    pub fn save_file(self) -> Option<PathBuf> {
        None
    }
}

#[derive(Default, Debug, Clone)]
pub struct AsyncFileDialog {
    state: DialogState,
}

impl AsyncFileDialog {
    pub fn new() -> Self {
        Self { state: DialogState::default() }
    }

    pub fn add_filter(self, name: impl Into<String>, extensions: &[impl ToString]) -> Self {
        Self { state: self.state.add_filter(name, extensions) }
    }

    pub fn set_directory<P: AsRef<Path>>(self, _path: P) -> Self {
        self
    }

    pub fn set_file_name(self, file_name: impl Into<String>) -> Self {
        Self { state: self.state.set_file_name(file_name) }
    }

    pub fn set_title(self, _title: impl Into<String>) -> Self {
        self
    }

    pub fn set_parent<W: HasWindowHandle + HasDisplayHandle + ?Sized>(self, _parent: &W) -> Self {
        self
    }

    pub fn set_can_create_directories(self, _can: bool) -> Self {
        self
    }

    pub fn pick_file(self) -> impl Future<Output = Option<FileHandle>> + Send {
        async move {
            let mut paths = pick_paths("open", false, &self.state).await?;
            Some(FileHandle(paths.remove(0)))
        }
    }

    pub fn pick_files(self) -> impl Future<Output = Option<Vec<FileHandle>>> + Send {
        async move {
            let paths = pick_paths("open", true, &self.state).await?;
            Some(paths.into_iter().map(FileHandle).collect())
        }
    }

    pub fn pick_folder(self) -> impl Future<Output = Option<FileHandle>> + Send {
        // Folder picks need URI grants on every enumerated file — genuinely
        // unsupported by the staging model; answer empty (pdfcraft shows its
        // "unavailable" path).
        std::future::ready(None)
    }

    pub fn pick_folders(self) -> impl Future<Output = Option<Vec<FileHandle>>> + Send {
        std::future::ready(None)
    }

    pub fn save_file(self) -> impl Future<Output = Option<FileHandle>> + Send {
        async move {
            let mut paths = pick_paths("save", false, &self.state).await?;
            Some(FileHandle(paths.remove(0)))
        }
    }
}

#[derive(Clone, Debug)]
pub struct FileHandle(PathBuf);

impl FileHandle {
    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn file_name(&self) -> &str {
        self.0.file_name().and_then(|name| name.to_str()).unwrap_or_default()
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum MessageLevel {
    Info,
    Warning,
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MessageButtons {
    Ok,
    OkCancel,
    YesNo,
    YesNoCancel,
    OkCustom(String),
    OkCancelCustom(String, String),
    YesNoCancelCustom(String, String, String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MessageDialogResult {
    Ok,
    Cancel,
    Yes,
    No,
    Custom(String),
}

#[derive(Default, Debug, Clone)]
pub struct MessageDialog;

impl MessageDialog {
    pub fn new() -> Self {
        Self
    }

    pub fn set_level(self, _level: MessageLevel) -> Self {
        self
    }

    pub fn set_title(self, _title: impl Into<String>) -> Self {
        self
    }

    pub fn set_description(self, _description: impl Into<String>) -> Self {
        self
    }

    pub fn set_buttons(self, _buttons: MessageButtons) -> Self {
        self
    }

    pub fn set_parent<W: HasWindowHandle + HasDisplayHandle + ?Sized>(self, _parent: &W) -> Self {
        self
    }

    pub fn show(self) -> MessageDialogResult {
        MessageDialogResult::Cancel
    }
}

#[derive(Default, Debug, Clone)]
pub struct AsyncMessageDialog;

impl AsyncMessageDialog {
    pub fn new() -> Self {
        Self
    }

    pub fn set_level(self, _level: MessageLevel) -> Self {
        self
    }

    pub fn set_title(self, _title: impl Into<String>) -> Self {
        self
    }

    pub fn set_description(self, _description: impl Into<String>) -> Self {
        self
    }

    pub fn set_buttons(self, _buttons: MessageButtons) -> Self {
        self
    }

    pub fn set_parent<W: HasWindowHandle + HasDisplayHandle + ?Sized>(self, _parent: &W) -> Self {
        self
    }

    pub fn show(self) -> impl Future<Output = MessageDialogResult> + Send {
        std::future::ready(MessageDialogResult::Cancel)
    }
}
