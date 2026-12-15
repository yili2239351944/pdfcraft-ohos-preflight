//! arboard 3.7's API surface over OH_Pasteboard, the OpenHarmony pasteboard
//! NDK (API 13+). Text and HTML read/write run synchronously through UDMF
//! unified data — no bridge, no ArkTS main-thread round trip, so a worker
//! thread's copy/paste never deadlocks. Image and file-list flavours stay
//! unsupported (reported as `ContentNotAvailable`): pdfcraft's OpenHarmony
//! build copies text and HTML only, and PixelMap staging is deferred.

use std::borrow::Cow;
use std::ffi::{CStr, CString};
use std::fmt;
use std::marker::PhantomData;
use std::os::raw::{c_char, c_int, c_void};
use std::path::{Path, PathBuf};

const MIMETYPE_TEXT_PLAIN: &str = "text/plain";
const MIMETYPE_TEXT_HTML: &str = "text/html";
const ERR_OK: c_int = 0;

#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum Error {
    ContentNotAvailable,
    ClipboardNotSupported,
    ClipboardOccupied,
    ConversionFailure,
    Unknown {
        description: String,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::ContentNotAvailable => write!(f, "content not available"),
            Error::ClipboardNotSupported => write!(f, "clipboard not supported"),
            Error::ClipboardOccupied => write!(f, "clipboard occupied"),
            Error::ConversionFailure => write!(f, "conversion failure"),
            Error::Unknown { description } => write!(f, "{description}"),
        }
    }
}

impl std::error::Error for Error {}

fn unknown(what: &str, code: c_int) -> Error {
    Error::Unknown { description: format!("{what} failed with pasteboard error {code}") }
}

// ─── The pasteboard C API (database/pasteboard/oh_pasteboard.h) ─────────────

// The OH_* names mirror the C API's own spelling.
#[allow(non_camel_case_types)]
type OH_Pasteboard = c_void;
#[allow(non_camel_case_types)]
type OH_UdmfData = c_void;
#[allow(non_camel_case_types)]
type OH_UdmfRecord = c_void;
#[allow(non_camel_case_types)]
type OH_UdsPlainText = c_void;
#[allow(non_camel_case_types)]
type OH_UdsHtml = c_void;

extern "C" {
    fn OH_Pasteboard_Create() -> *mut OH_Pasteboard;
    fn OH_Pasteboard_Destroy(pasteboard: *mut OH_Pasteboard);
    fn OH_Pasteboard_HasType(pasteboard: *mut OH_Pasteboard, kind: *const c_char) -> bool;
    fn OH_Pasteboard_HasData(pasteboard: *mut OH_Pasteboard) -> bool;
    fn OH_Pasteboard_GetData(pasteboard: *mut OH_Pasteboard, status: *mut c_int) -> *mut OH_UdmfData;
    fn OH_Pasteboard_SetData(pasteboard: *mut OH_Pasteboard, data: *mut OH_UdmfData) -> c_int;
    fn OH_Pasteboard_ClearData(pasteboard: *mut OH_Pasteboard) -> c_int;

    fn OH_UdmfData_Create() -> *mut OH_UdmfData;
    fn OH_UdmfData_Destroy(data: *mut OH_UdmfData);
    fn OH_UdmfData_AddRecord(data: *mut OH_UdmfData, record: *mut OH_UdmfRecord) -> c_int;
    fn OH_UdmfData_GetPrimaryPlainText(data: *mut OH_UdmfData, plain_text: *mut OH_UdsPlainText) -> c_int;
    fn OH_UdmfData_GetPrimaryHtml(data: *mut OH_UdmfData, html: *mut OH_UdsHtml) -> c_int;

    fn OH_UdmfRecord_Create() -> *mut OH_UdmfRecord;
    fn OH_UdmfRecord_Destroy(record: *mut OH_UdmfRecord);
    fn OH_UdmfRecord_AddPlainText(record: *mut OH_UdmfRecord, plain_text: *mut OH_UdsPlainText) -> c_int;
    fn OH_UdmfRecord_AddHtml(record: *mut OH_UdmfRecord, html: *mut OH_UdsHtml) -> c_int;

    fn OH_UdsPlainText_Create() -> *mut OH_UdsPlainText;
    fn OH_UdsPlainText_Destroy(plain_text: *mut OH_UdsPlainText);
    fn OH_UdsPlainText_SetContent(plain_text: *mut OH_UdsPlainText, content: *const c_char) -> c_int;
    fn OH_UdsPlainText_GetContent(plain_text: *mut OH_UdsPlainText) -> *const c_char;

    fn OH_UdsHtml_Create() -> *mut OH_UdsHtml;
    fn OH_UdsHtml_Destroy(html: *mut OH_UdsHtml);
    fn OH_UdsHtml_SetContent(html: *mut OH_UdsHtml, content: *const c_char) -> c_int;
    fn OH_UdsHtml_GetContent(html: *mut OH_UdsHtml) -> *const c_char;
}

/// One pasteboard session: created, used, destroyed within a single call.
struct Session {
    pasteboard: *mut OH_Pasteboard,
}

impl Session {
    fn open() -> Result<Self, Error> {
        let pasteboard = unsafe { OH_Pasteboard_Create() };
        if pasteboard.is_null() {
            return Err(Error::ClipboardNotSupported);
        }
        Ok(Self { pasteboard })
    }

    fn has_type(&self, kind: &str) -> bool {
        let Some(kind) = CString::new(kind).ok() else { return false };
        unsafe { OH_Pasteboard_HasType(self.pasteboard, kind.as_ptr()) }
    }

    /// The clipboard's unified data, or `None` when it holds no compatible data.
    fn data(&self) -> Option<Data> {
        let mut status: c_int = ERR_OK;
        let data = unsafe { OH_Pasteboard_GetData(self.pasteboard, &mut status) };
        if data.is_null() || status != ERR_OK {
            return None;
        }
        Some(Data { data })
    }

    fn set_data(&self, data: *mut OH_UdmfData) -> Result<(), Error> {
        let code = unsafe { OH_Pasteboard_SetData(self.pasteboard, data) };
        if code != ERR_OK {
            return Err(unknown("OH_Pasteboard_SetData", code));
        }
        Ok(())
    }

    fn clear(&self) -> Result<(), Error> {
        let code = unsafe { OH_Pasteboard_ClearData(self.pasteboard) };
        if code != ERR_OK {
            return Err(unknown("OH_Pasteboard_ClearData", code));
        }
        Ok(())
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        unsafe { OH_Pasteboard_Destroy(self.pasteboard) };
    }
}

/// A borrowed `OH_UdmfData` from the clipboard; destroyed with the read.
struct Data {
    data: *mut OH_UdmfData,
}

impl Data {
    fn primary_text(&self) -> Option<String> {
        let plain = PlainText::create()?;
        let code = unsafe { OH_UdmfData_GetPrimaryPlainText(self.data, plain.inner) };
        if code != ERR_OK {
            return None;
        }
        plain.content()
    }

    fn primary_html(&self) -> Option<String> {
        let html = Html::create()?;
        let code = unsafe { OH_UdmfData_GetPrimaryHtml(self.data, html.inner) };
        if code != ERR_OK {
            return None;
        }
        html.content()
    }
}

impl Drop for Data {
    fn drop(&mut self) {
        unsafe { OH_UdmfData_Destroy(self.data) };
    }
}

/// Owned UDS values and the record/data builders for a write.
struct PlainText {
    inner: *mut OH_UdsPlainText,
}

impl PlainText {
    fn create() -> Option<Self> {
        let inner = unsafe { OH_UdsPlainText_Create() };
        (!inner.is_null()).then_some(Self { inner })
    }

    fn set_content(&self, content: &str) -> bool {
        let Some(content) = CString::new(content).ok() else { return false };
        unsafe { OH_UdsPlainText_SetContent(self.inner, content.as_ptr()) == ERR_OK }
    }

    fn content(&self) -> Option<String> {
        let raw = unsafe { OH_UdsPlainText_GetContent(self.inner) };
        (!raw.is_null()).then(|| unsafe { CStr::from_ptr(raw) }.to_string_lossy().into_owned())
    }
}

impl Drop for PlainText {
    fn drop(&mut self) {
        unsafe { OH_UdsPlainText_Destroy(self.inner) };
    }
}

struct Html {
    inner: *mut OH_UdsHtml,
}

impl Html {
    fn create() -> Option<Self> {
        let inner = unsafe { OH_UdsHtml_Create() };
        (!inner.is_null()).then_some(Self { inner })
    }

    fn set_content(&self, content: &str) -> bool {
        let Some(content) = CString::new(content).ok() else { return false };
        unsafe { OH_UdsHtml_SetContent(self.inner, content.as_ptr()) == ERR_OK }
    }

    fn content(&self) -> Option<String> {
        let raw = unsafe { OH_UdsHtml_GetContent(self.inner) };
        (!raw.is_null()).then(|| unsafe { CStr::from_ptr(raw) }.to_string_lossy().into_owned())
    }
}

impl Drop for Html {
    fn drop(&mut self) {
        unsafe { OH_UdsHtml_Destroy(self.inner) };
    }
}

/// Writes one record holding the flavours that are present.
fn write_record(plain: Option<&str>, html: Option<&str>) -> Result<(), Error> {
    let session = Session::open()?;
    let plain_uds = match plain {
        Some(text) => {
            let uds = PlainText::create().ok_or(Error::ClipboardNotSupported)?;
            if !uds.set_content(text) {
                return Err(Error::ConversionFailure);
            }
            Some(uds)
        }
        None => None,
    };
    let html_uds = match html {
        Some(markup) => {
            let uds = Html::create().ok_or(Error::ClipboardNotSupported)?;
            if !uds.set_content(markup) {
                return Err(Error::ConversionFailure);
            }
            Some(uds)
        }
        None => None,
    };
    let record = unsafe { OH_UdmfRecord_Create() };
    if record.is_null() {
        return Err(Error::ClipboardNotSupported);
    }
    let mut failed = false;
    if let Some(uds) = &plain_uds {
        if unsafe { OH_UdmfRecord_AddPlainText(record, uds.inner) } != ERR_OK {
            failed = true;
        }
    }
    if let Some(uds) = &html_uds {
        if unsafe { OH_UdmfRecord_AddHtml(record, uds.inner) } != ERR_OK {
            failed = true;
        }
    }
    let data = unsafe { OH_UdmfData_Create() };
    if data.is_null() {
        failed = true;
    } else if unsafe { OH_UdmfData_AddRecord(data, record) } != ERR_OK {
        failed = true;
    }
    let result = if failed {
        Err(Error::ClipboardNotSupported)
    } else {
        session.set_data(data)
    };
    if !data.is_null() {
        unsafe { OH_UdmfData_Destroy(data) };
    }
    unsafe { OH_UdmfRecord_Destroy(record) };
    result
}

fn read_primary(kind: &str, read: impl Fn(&Data) -> Option<String>) -> Result<String, Error> {
    let session = Session::open()?;
    if !session.has_type(kind) {
        return Err(Error::ContentNotAvailable);
    }
    let Some(data) = session.data() else {
        return Err(Error::ContentNotAvailable);
    };
    read(&data).ok_or(Error::ContentNotAvailable)
}

// ─── arboard's API surface ──────────────────────────────────────────────────

#[derive(Clone, Debug)]
pub struct ImageData<'a> {
    pub width: usize,
    pub height: usize,
    pub bytes: Cow<'a, [u8]>,
}

#[derive(Clone, Debug)]
pub struct Clipboard {
    _private: (),
}

impl Clipboard {
    pub fn new() -> Result<Self, Error> {
        Session::open().map(|_| Self { _private: () })
    }

    pub fn get_text(&mut self) -> Result<String, Error> {
        read_primary(MIMETYPE_TEXT_PLAIN, |data| data.primary_text())
    }

    pub fn set_text<'a, T: Into<Cow<'a, str>>>(&mut self, text: T) -> Result<(), Error> {
        write_record(Some(&text.into()), None)
    }

    pub fn get_html(&mut self) -> Result<String, Error> {
        read_primary(MIMETYPE_TEXT_HTML, |data| data.primary_html())
    }

    pub fn set_html<'a, T: Into<Cow<'a, str>>>(
        &mut self,
        html: T,
        alt: Option<T>,
    ) -> Result<(), Error> {
        let html = html.into();
        let plain = alt.map(|alt| alt.into()).unwrap_or_else(|| html.clone());
        write_record(Some(&plain), Some(&html))
    }

    pub fn get_image(&mut self) -> Result<ImageData<'static>, Error> {
        Err(Error::ContentNotAvailable)
    }

    pub fn set_image(&mut self, _image: ImageData<'_>) -> Result<(), Error> {
        Err(Error::ClipboardNotSupported)
    }

    pub fn get(&mut self) -> Get<'_> {
        Get { _marker: PhantomData }
    }

    pub fn set(&mut self) -> Set<'_> {
        Set { _marker: PhantomData }
    }

    pub fn clear(&mut self) -> Result<(), Error> {
        Session::open()?.clear()
    }
}

#[derive(Clone, Copy)]
pub struct Get<'a> {
    _marker: PhantomData<&'a Clipboard>,
}

impl Get<'_> {
    pub fn text(self) -> Result<String, Error> {
        read_primary(MIMETYPE_TEXT_PLAIN, |data| data.primary_text())
    }

    pub fn html(self) -> Result<String, Error> {
        read_primary(MIMETYPE_TEXT_HTML, |data| data.primary_html())
    }

    pub fn image(self) -> Result<ImageData<'static>, Error> {
        Err(Error::ContentNotAvailable)
    }

    pub fn file_list(self) -> Result<Vec<PathBuf>, Error> {
        Err(Error::ContentNotAvailable)
    }
}

#[derive(Clone, Copy)]
pub struct Set<'a> {
    _marker: PhantomData<&'a Clipboard>,
}

impl Set<'_> {
    pub fn text<'b, T: Into<Cow<'b, str>>>(self, text: T) -> Result<(), Error> {
        write_record(Some(&text.into()), None)
    }

    pub fn html<'b, T: Into<Cow<'b, str>>>(
        self,
        html: T,
        alt: Option<T>,
    ) -> Result<(), Error> {
        let html = html.into();
        let plain = alt.map(|alt| alt.into()).unwrap_or_else(|| html.clone());
        write_record(Some(&plain), Some(&html))
    }

    pub fn image(self, _image: ImageData<'_>) -> Result<(), Error> {
        Err(Error::ClipboardNotSupported)
    }

    pub fn file_list(self, _file_list: &[impl AsRef<Path>]) -> Result<(), Error> {
        Err(Error::ClipboardNotSupported)
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum LinuxClipboardKind {
    Clipboard,
    Primary,
    Secondary,
}

pub trait GetExtLinux: Sized {
    fn clipboard(self, selection: LinuxClipboardKind) -> Self;
}

impl GetExtLinux for Get<'_> {
    fn clipboard(self, _selection: LinuxClipboardKind) -> Self {
        self
    }
}

pub trait SetExtLinux: Sized {
    fn wait(self) -> Self {
        self
    }

    fn exclude_from_history(self) -> Self {
        self
    }

    fn clipboard(self, selection: LinuxClipboardKind) -> Self;
}

impl SetExtLinux for Set<'_> {
    fn clipboard(self, _selection: LinuxClipboardKind) -> Self {
        self
    }
}

pub trait ClearExtLinux: Sized {
    fn clipboard(self, selection: LinuxClipboardKind) -> Result<(), Error>;
}

impl ClearExtLinux for Clipboard {
    fn clipboard(mut self, _selection: LinuxClipboardKind) -> Result<(), Error> {
        self.clear()
    }
}
