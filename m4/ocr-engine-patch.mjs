// Patch pdfcraft's OCR engine for OpenHarmony: add the system OCR (Core Vision
// Kit) as the Automatic engine on OHOS, ahead of the Latin-only ocrs models.
// Runs in CI after the source clone (node is on the runner).
import fs from 'node:fs';

const ocrLib = 'crates/ocr/src/lib.rs';
const engine = 'crates/engine/src/ocr.rs';

// 1) crates/ocr/src/lib.rs: declare the new module (appending a `mod` is valid).
{
  const s = fs.readFileSync(ocrLib, 'utf8');
  if (!s.includes('pub mod ohos_system;')) {
    if (!s.includes('mod ocrs;')) {
      console.error('::error::crates/ocr/src/lib.rs has no `mod ocrs;` to anchor on');
      process.exit(1);
    }
    fs.appendFileSync(
      ocrLib,
      '\n#[cfg(all(target_os = "linux", target_env = "ohos"))]\npub mod ohos_system;\n',
    );
    console.log('ocr lib.rs: ohos_system declared');
  }
}

// 1b) crates/ocr/src/ocrs.rs: the language list the UI offers, extended with the
// scripts the system OCR reads (the ocrs models themselves still read only Latin).
{
  const p = 'crates/ocr/src/ocrs.rs';
  const t = fs.readFileSync(p, 'utf8');
  const old = 'pub const LANGUAGES: &[(&str, &str)] = &[("en", "English")];';
  const next =
    'pub const LANGUAGES: &[(&str, &str)] = &[("en", "English"), ("zh", "Simplified Chinese"), ("zh-Hant", "Traditional Chinese"), ("ja", "Japanese"), ("ko", "Korean")];';
  if (t.includes(old)) {
    fs.writeFileSync(p, t.replace(old, next));
    console.log('ocrs: language list extended');
  } else if (!t.includes('("zh", "Simplified Chinese")')) {
    console.error('::error::crates/ocr/src/ocrs.rs LANGUAGES anchor missing');
    process.exit(1);
  }
}

// 2) crates/engine/src/ocr.rs: the system engine helper + the Automatic arm.
let s = fs.readFileSync(engine, 'utf8');

const anchorFn = 'pub fn recognizers(settings: &OcrSettings) -> Result<Recognizers, String> {';
if (!s.includes(anchorFn)) {
  console.error('::error::crates/engine/src/ocr.rs recognizers() anchor missing');
  process.exit(1);
}
if (!s.includes('fn system_engine()')) {
  const helper = `/// The OHOS system OCR, when the app installed it: it reads Chinese (and the
/// other scripts Core Vision Kit knows), which the Latin-only ocrs models cannot.
fn system_engine() -> Option<Arc<dyn Recognizer>> {
    #[cfg(all(target_os = "linux", target_env = "ohos"))]
    {
        let engine: Arc<dyn Recognizer> = Arc::new(pdfcraft_ocr::ohos_system::SystemOcrRecognizer);
        return engine.available().then_some(engine);
    }
    #[cfg(not(all(target_os = "linux", target_env = "ohos")))]
    None
}

${anchorFn}`;
  s = s.replace(anchorFn, helper);
  console.log('engine: system_engine() added');
}

const oldAuto = `        EngineChoice::Auto => match (ocrs, tesseract) {
            (Some(p), s) => Ok(Recognizers { primary: p, secondary: s }),
            (None, Some(p)) => Ok(Recognizers { primary: p, secondary: None }),
            (None, None) => Err(models_missing()),
        },`;
const newAuto = `        EngineChoice::Auto => match (system_engine(), ocrs, tesseract) {
            (Some(p), o, _t) => Ok(Recognizers { primary: p, secondary: o }),
            (None, Some(p), s) => Ok(Recognizers { primary: p, secondary: s }),
            (None, None, Some(p)) => Ok(Recognizers { primary: p, secondary: None }),
            (None, None, None) => Err(models_missing()),
        },`;
if (s.includes(oldAuto)) {
  s = s.replace(oldAuto, newAuto);
  console.log('engine: Automatic prefers the system OCR');
} else if (!s.includes('(Some(p), o, _t)')) {
  console.error('::error::crates/engine/src/ocr.rs Automatic arm anchor missing');
  process.exit(1);
}

// 3) The UI's availability check learns the system engine too.
const oldAvail = 'ocrs_loaded() || Models::find().is_some() || tesseract_engine(configured.as_deref()).is_some()';
if (s.includes(oldAvail)) {
  s = s.replace(
    oldAvail,
    'ocrs_loaded() || Models::find().is_some() || tesseract_engine(configured.as_deref()).is_some() || system_engine().is_some()',
  );
  console.log('engine: available() counts the system OCR');
}

// 4) The UI's disabled-button reason learns the system engine too.
const oldReason = `        EngineChoice::Auto => match (ocrs, tesseract) {
            (true, _) | (false, Ok(())) => None,
            (false, Err(why)) => Some(format!("{}; {why}", models_missing())),
        },`;
const newReason = `        EngineChoice::Auto => match (ocrs, tesseract, system_engine().is_some()) {
            (true, _, _) | (false, Ok(()), _) | (false, _, true) => None,
            (false, Err(why), false) => Some(format!("{}; {why}", models_missing())),
        },`;
if (s.includes(oldReason)) {
  s = s.replace(oldReason, newReason);
  console.log('engine: unavailable reason counts the system OCR');
} else if (!s.includes('system_engine().is_some()) {')) {
  console.error('::error::crates/engine/src/ocr.rs unavailable-reason anchor missing');
  process.exit(1);
}

fs.writeFileSync(engine, s);
console.log('engine patch done');
