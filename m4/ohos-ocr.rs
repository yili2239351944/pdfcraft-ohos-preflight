//! OHOS system OCR: Core Vision Kit's textRecognition, called through the app's
//! bridge. The system service reads Simplified and Traditional Chinese, English,
//! Japanese and Korean in one pass — the scripts the app's own Latin-only models
//! cannot. The wrapper installs the hook at startup; nothing here touches the
//! network or the file system itself.

use std::sync::Mutex;

use crate::{Line, OcrError, OcrImage, RecognizeOptions, Recognizer, Word};

/// What the app installs: the system OCR's lines of words, each word's box in
/// image pixels `[left, top, right, bottom]`.
pub type SystemOcr = fn(&OcrImage) -> Result<Vec<Vec<(String, [f32; 4])>>, String>;

/// The app's hook, set once before recognition runs.
static HOOK: Mutex<Option<SystemOcr>> = Mutex::new(None);

/// Installs the system OCR; later calls replace it (the last one wins).
pub fn set_hook(hook: SystemOcr) {
    if let Ok(mut slot) = HOOK.lock() {
        *slot = Some(hook);
    }
}

/// The system OCR as a [`Recognizer`].
pub struct SystemOcrRecognizer;

impl Recognizer for SystemOcrRecognizer {
    fn id(&self) -> &'static str {
        "ohos"
    }

    fn available(&self) -> bool {
        HOOK.lock().map(|slot| slot.is_some()).unwrap_or(false)
    }

    fn languages(&self) -> Vec<(String, String)> {
        [
            ("zh", "简体中文"),
            ("zh-Hant", "繁體中文"),
            ("en", "English"),
            ("ja", "日本語"),
            ("ko", "한국어"),
        ]
        .iter()
        .map(|(code, name)| ((*code).to_owned(), (*name).to_owned()))
        .collect()
    }

    fn recognize(&self, image: &OcrImage, _options: &RecognizeOptions) -> Result<Vec<Line>, OcrError> {
        let hook = HOOK
            .lock()
            .map_err(|_| OcrError::Process("the system OCR hook is poisoned".to_owned()))?
            .ok_or_else(|| OcrError::Process("the system OCR is not installed".to_owned()))?;
        let lines = hook(image).map_err(OcrError::Process)?;
        Ok(lines
            .into_iter()
            .map(|words| Line {
                words: words
                    .into_iter()
                    .map(|(text, rect)| Word::new(text, rect, "ohos"))
                    .collect(),
            })
            .filter(|line| !line.words.is_empty())
            .collect())
    }
}
