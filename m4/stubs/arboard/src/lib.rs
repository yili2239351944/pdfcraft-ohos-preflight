use std::borrow::Cow;
use std::fmt;
use std::marker::PhantomData;
use std::path::{Path, PathBuf};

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
        Err(Error::ClipboardNotSupported)
    }

    pub fn get_text(&mut self) -> Result<String, Error> {
        Err(Error::ClipboardNotSupported)
    }

    pub fn set_text<'a, T: Into<Cow<'a, str>>>(&mut self, _text: T) -> Result<(), Error> {
        Err(Error::ClipboardNotSupported)
    }

    pub fn get_html(&mut self) -> Result<String, Error> {
        Err(Error::ClipboardNotSupported)
    }

    pub fn set_html<'a, T: Into<Cow<'a, str>>>(
        &mut self,
        _html: T,
        _alt: Option<T>,
    ) -> Result<(), Error> {
        Err(Error::ClipboardNotSupported)
    }

    pub fn get_image(&mut self) -> Result<ImageData<'static>, Error> {
        Err(Error::ClipboardNotSupported)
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
        Err(Error::ClipboardNotSupported)
    }
}

#[derive(Clone, Copy)]
pub struct Get<'a> {
    _marker: PhantomData<&'a Clipboard>,
}

impl Get<'_> {
    pub fn text(self) -> Result<String, Error> {
        Err(Error::ClipboardNotSupported)
    }

    pub fn html(self) -> Result<String, Error> {
        Err(Error::ClipboardNotSupported)
    }

    pub fn image(self) -> Result<ImageData<'static>, Error> {
        Err(Error::ClipboardNotSupported)
    }

    pub fn file_list(self) -> Result<Vec<PathBuf>, Error> {
        Err(Error::ClipboardNotSupported)
    }
}

#[derive(Clone, Copy)]
pub struct Set<'a> {
    _marker: PhantomData<&'a Clipboard>,
}

impl Set<'_> {
    pub fn text<'b, T: Into<Cow<'b, str>>>(self, _text: T) -> Result<(), Error> {
        Err(Error::ClipboardNotSupported)
    }

    pub fn html<'b, T: Into<Cow<'b, str>>>(
        self,
        _html: T,
        _alt: Option<T>,
    ) -> Result<(), Error> {
        Err(Error::ClipboardNotSupported)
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
    fn clipboard(self, _selection: LinuxClipboardKind) -> Result<(), Error> {
        Err(Error::ClipboardNotSupported)
    }
}
