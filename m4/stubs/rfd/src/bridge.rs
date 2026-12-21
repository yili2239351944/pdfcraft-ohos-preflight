//! The `pdfcraft.files` bridge plugin: system file pickers over the
//! openharmony-ability bridge, with the two-sided staging model every
//! DocumentViewPicker pick needs on OpenHarmony.
//!
//! * **Open** — the ArkTS plugin copies every picked URI into the app sandbox
//!   (`files/PdfCraft/ohos-files/opened/<hash>_<name>`) and answers with the
//!   sandbox path. The document works on that copy; later in-place saves are
//!   committed back to the original URI by the sync poller below.
//! * **Save** — the picker answers with the target URI; the document instead
//!   writes a staging file in the sandbox (`files/PdfCraft/ohos-files/saved/`),
//!   and the poller commits each completed (atomic tmp+rename) write to the URI.
//!
//! The poller watches `(inode, mtime, size)` of every registered staging file:
//! `craft_atomic` replaces the destination by rename, so a completed write is
//! always a new inode — no partial states to debounce.

use std::collections::HashMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::sync::{Mutex, OnceLock};
use std::task::{Context, Poll, Wake, Waker};
use std::thread;
use std::time::Duration;

use napi_derive_ohos::napi;
use openharmony_ability::{
    impl_bridge_napi_type, AsyncBridge, BridgeCallOptions, BridgeClient,
    BridgeContextRequirement, BridgePlugin,
};

/// One `name|pattern` filter as rfd's `add_filter` built it. The pattern is
/// `;`-separated extensions without dots (oha's plugin grammar; the ArkTS
/// side adds the dots and the picker's `name|.ext` choice strings).
#[derive(Clone, Debug)]
pub struct FilterSpec {
    pub name: String,
    pub pattern: String,
}

pub struct PdfFilesPlugin;

impl BridgePlugin for PdfFilesPlugin {
    type Mode = AsyncBridge;

    const ID: &'static str = "pdfcraft.files";
    const REQUIRED_CONTEXTS: &'static [BridgeContextRequirement] =
        &[BridgeContextRequirement::Ability];
}

#[napi(object)]
#[derive(Clone, Debug)]
pub struct PickFilter {
    pub name: Option<String>,
    pub pattern: Option<String>,
}

impl_bridge_napi_type!(PickFilter, "pdfcraft.files.PickFilter");

#[napi(object)]
#[derive(Clone, Debug)]
pub struct PickRequest {
    /// "open", "open-many" or "save".
    pub kind: String,
    pub allow_many: bool,
    pub filters: Vec<PickFilter>,
    pub suggested_name: Option<String>,
}

impl_bridge_napi_type!(PickRequest, "pdfcraft.files.PickRequest");

#[napi(object)]
#[derive(Clone, Debug)]
pub struct PickedFile {
    /// The sandbox path the document works on.
    pub path: String,
    /// The URI the file came from / goes to.
    pub uri: Option<String>,
}

impl_bridge_napi_type!(PickedFile, "pdfcraft.files.PickedFile");

#[napi(object)]
#[derive(Clone, Debug)]
pub struct PickResponse {
    pub files: Vec<PickedFile>,
}

impl_bridge_napi_type!(PickResponse, "pdfcraft.files.PickResponse");

#[napi(object)]
#[derive(Clone, Debug)]
pub struct CommitRequest {
    pub path: String,
    pub uri: String,
}

impl_bridge_napi_type!(CommitRequest, "pdfcraft.files.CommitRequest");

#[napi(object)]
#[derive(Clone, Debug)]
pub struct CommitResponse {
    pub committed: bool,
}

impl_bridge_napi_type!(CommitResponse, "pdfcraft.files.CommitResponse");

#[napi(object)]
#[derive(Clone, Debug)]
pub struct OcrRequest {
    /// The sandbox file holding the RGBA raster the app wants read.
    pub path: String,
    pub width: i32,
    pub height: i32,
}

impl_bridge_napi_type!(OcrRequest, "pdfcraft.files.OcrRequest");

#[napi(object)]
#[derive(Clone, Debug)]
pub struct OcrResponse {
    /// `{"lines":[[{"t":"...","x0":..,"y0":..,"x1":..,"y1":..}]]}` — the system OCR’s
    /// words in reading order, each box in image pixels.
    pub json: String,
}

impl_bridge_napi_type!(OcrResponse, "pdfcraft.files.OcrResponse");

/// The ability entry installs the bridge client here once the session is up.
static CLIENT: OnceLock<BridgeClient> = OnceLock::new();

struct SyncEntry {
    uri: String,
    last: Option<(u64, u64, u64)>,
    committing: bool,
}

static SYNCS: OnceLock<Mutex<HashMap<PathBuf, SyncEntry>>> = OnceLock::new();
static POLLER: OnceLock<()> = OnceLock::new();

/// Called from the wrapper's `#[ability]` entry: remembers the client every
/// pick and commit goes through.
pub fn set_bridge(client: BridgeClient) {
    let _ = CLIENT.set(client);
}

/// Whether picks can be served at all (bridge installed).
pub fn is_ready() -> bool {
    CLIENT.get().is_some()
}

/// Shows a picker through the ArkTS plugin. `kind` selects the dialog; the
/// answer carries the sandbox path every picked file lives at now.
pub async fn pick(
    kind: &str,
    allow_many: bool,
    filters: Vec<FilterSpec>,
    suggested_name: Option<String>,
) -> napi_ohos::Result<PickResponse> {
    let client = CLIENT.get().ok_or_else(|| {
        napi_ohos::Error::from_reason("the pdfcraft.files bridge client is not installed")
    })?;
    let request = PickRequest {
        kind: kind.to_owned(),
        allow_many,
        filters: filters
            .into_iter()
            .map(|f| PickFilter { name: Some(f.name), pattern: Some(f.pattern) })
            .collect(),
        suggested_name,
    };
    let response = client
        .call_async::<PdfFilesPlugin, PickRequest, PickResponse>(
            "pick",
            request,
            BridgeCallOptions::for_user_interaction(),
        )
        .await?;
    for file in &response.files {
        if let Some(uri) = &file.uri {
            register_sync(PathBuf::from(&file.path), uri.clone());
        }
    }
    Ok(response)
}

/// Reads `rgba` (row-major, top-left origin, exactly `width * height * 4`
/// bytes) with the system OCR through the ArkTS plugin: Core Vision Kit reads
/// Chinese, which the app’s own Latin-only models cannot. Blocks the calling
/// worker thread until the answer arrives — the OCR pipeline runs on its own
/// thread, so that is where it belongs. `PDFCRAFT_OHOS_FILES_DIR` is the sandbox
/// folder the plugin can read from.
pub fn system_ocr(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<Vec<(String, [f32; 4])>>, String> {
    let client = CLIENT
        .get()
        .ok_or_else(|| "the pdfcraft.files bridge client is not installed".to_owned())?;
    let base = std::env::var_os("PDFCRAFT_OHOS_FILES_DIR")
        .map(PathBuf::from)
        .ok_or_else(|| "the files directory is not configured".to_owned())?;
    let dir = base.join("ocr");
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let seq = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path = dir.join(format!("input-{seq}.rgba"));
    std::fs::write(&path, rgba).map_err(|error| error.to_string())?;
    let request = OcrRequest {
        path: path.to_string_lossy().into_owned(),
        width: width as i32,
        height: height as i32,
    };
    let response = block_on(client.call_async::<PdfFilesPlugin, OcrRequest, OcrResponse>(
        "ocr",
        request,
        BridgeCallOptions::default().with_timeout_ms(120_000),
    ));
    let _ = std::fs::remove_file(&path);
    let response = response.map_err(|error| error.to_string())?;
    let parsed: serde_json::Value =
        serde_json::from_str(&response.json).map_err(|error| error.to_string())?;
    let mut lines = Vec::new();
    for line in parsed["lines"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
        let mut words = Vec::new();
        for word in line.as_array().map(Vec::as_slice).unwrap_or(&[]) {
            let text = word["t"].as_str().unwrap_or_default().to_owned();
            if text.is_empty() {
                continue;
            }
            let rect = [
                word["x0"].as_f64().unwrap_or(0.0) as f32,
                word["y0"].as_f64().unwrap_or(0.0) as f32,
                word["x1"].as_f64().unwrap_or(0.0) as f32,
                word["y1"].as_f64().unwrap_or(0.0) as f32,
            ];
            words.push((text, rect));
        }
        if !words.is_empty() {
            lines.push(words);
        }
    }
    Ok(lines)
}

/// Starts watching `path` and commits every completed write to `uri`.
fn register_sync(path: PathBuf, uri: String) {
    let map = SYNCS.get_or_init(|| Mutex::new(HashMap::new()));
    {
        let mut guard = map.lock().unwrap_or_else(|e| e.into_inner());
        guard.insert(
            path.clone(),
            SyncEntry { uri, last: stat_tag(&path), committing: false },
        );
    }
    POLLER.get_or_init(|| {
        let spawned = thread::Builder::new()
            .name("rfd-ohos-sync".into())
            .spawn(poll_loop);
        if spawned.is_err() {
            log::error!("rfd-ohos: the write-sync poller could not start");
        }
    });
}

/// `(inode, mtime secs, size)`: a completed atomic write is always a rename,
/// so the inode changes even when content and timestamp coincide.
fn stat_tag(path: &Path) -> Option<(u64, u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    let metadata = std::fs::metadata(path).ok()?;
    Some((metadata.ino(), metadata.mtime() as u64, metadata.size()))
}

fn poll_loop() {
    loop {
        thread::sleep(Duration::from_millis(400));
        let Some(client) = CLIENT.get() else { continue };
        let mut due: Vec<(PathBuf, String)> = Vec::new();
        {
            let Some(map) = SYNCS.get() else { continue };
            let mut guard = map.lock().unwrap_or_else(|e| e.into_inner());
            for (path, entry) in guard.iter_mut() {
                if entry.committing {
                    continue;
                }
                let Some(now) = stat_tag(path) else { continue };
                if entry.last != Some(now) {
                    entry.committing = true;
                    due.push((path.clone(), entry.uri.clone()));
                }
            }
        }
        for (path, uri) in due {
            let request = CommitRequest {
                path: path.to_string_lossy().into_owned(),
                uri: uri.clone(),
            };
            let result = block_on(client.call_async::<PdfFilesPlugin, CommitRequest, CommitResponse>(
                "commit",
                request,
                BridgeCallOptions::for_user_interaction(),
            ));
            let Some(map) = SYNCS.get() else { break };
            let mut guard = map.lock().unwrap_or_else(|e| e.into_inner());
            let Some(entry) = guard.get_mut(&path) else { continue };
            entry.committing = false;
            match result {
                Ok(_) => {
                    entry.last = stat_tag(&path);
                    log::info!("rfd-ohos: committed a completed write to its URI");
                }
                Err(error) => {
                    log::warn!("rfd-ohos: commit failed, retrying next cycle: {error}");
                }
            }
        }
    }
}

/// Parks the poller thread until the bridge future resolves (the TSFN wakes it
/// from the ArkTS side). No executor dependency for this one blocking thread.
fn block_on<F: Future>(future: F) -> F::Output {
    struct ThreadWaker(thread::Thread);

    impl Wake for ThreadWaker {
        fn wake(self: std::sync::Arc<Self>) {
            self.0.unpark();
        }

        fn wake_by_ref(self: &std::sync::Arc<Self>) {
            self.0.unpark();
        }
    }

    let waker = Waker::from(std::sync::Arc::new(ThreadWaker(thread::current())));
    let mut cx = Context::from_waker(&waker);
    let mut future = pin!(future);
    loop {
        match future.as_mut().poll(&mut cx) {
            Poll::Ready(output) => return output,
            Poll::Pending => thread::park(),
        }
    }
}
