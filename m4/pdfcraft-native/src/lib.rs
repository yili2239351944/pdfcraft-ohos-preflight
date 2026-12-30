//! PdfCraft on OpenHarmony: the desktop app (apps/pdfcraft) bootstrapped over eframe's
//! OpenHarmony glow integration. Everything below the bootstrap — the UI, the engine, the
//! settings — is the unmodified pdfcraft-ui-egui / pdfcraft-engine workspace code.

use openharmony_ability::OpenHarmonyApp;
use openharmony_ability_derive::ability;
use pdfcraft_ui_egui::PdfCraftApp;

/// The window title, as the desktop app shows it.
const APP_TITLE: &str = "PdfCraft";
/// The app id, as the desktop app's `.desktop` file names it.
const APP_ID: &str = "ai.storyteller.pdfcraft";
/// The app icon: the same hicolor tile the desktop app embeds.
const APP_ICON_PNG: &[u8] = include_bytes!("../../../assets/app-icon/hicolor/256x256/apps/ai.storyteller.pdfcraft.png");
/// PdfCraft's data folder inside the app sandbox, read by the settings resolution's `EnvVar`
/// rule. Set before anything below touches the settings.
const CONFIG_DIR: &str = "/data/storage/el2/base/haps/entry/files/PdfCraft";
/// The sandbox folder the files plugin stages into (the OCR scratch files go under it).
const OHOS_FILES_DIR: &str = "/data/storage/el2/base/haps/entry/files/PdfCraft/ohos-files";

#[ability]
fn openharmony_app(app: OpenHarmonyApp) {
    // log → hilog, first, so everything below is recorded.
    let max_level = match std::env::var("PDFCRAFT_LOG").unwrap_or_default().to_ascii_lowercase().as_str() {
        "trace" => log::LevelFilter::Trace,
        "debug" => log::LevelFilter::Debug,
        "warn" => log::LevelFilter::Warn,
        "error" => log::LevelFilter::Error,
        _ => log::LevelFilter::Info,
    };
    ohos_hilog_binding::log::init_once(
        ohos_hilog_binding::log::Config::default().with_max_level(max_level),
    );
    log::info!("m4: pdfcraft native ability entry");

    // The UI follows the system language: the app's language preference is Auto by
    // default and resolves through the locale variables, which OHOS does not set.
    // Seed them from the ability's configuration so a Chinese system shows Chinese.
    let language = app.config().language;
    if !language.is_empty() {
        std::env::set_var("LANG", &language);
        log::info!("m4: system language = {language}");
    }

    // The `pdfcraft.files` bridge plugin: rfd's file pickers are served by the
    // ArkTS side (DocumentViewPicker + URI staging). Registering the Rust facade
    // here lets the generated startup code pair it with the ArkTS factory by id.
    if let Err(error) = app.register_plugin(rfd::bridge::PdfFilesPlugin) {
        log::warn!("m5: the pdfcraft.files plugin could not be registered: {error}");
    } else {
        log::info!("m5: the pdfcraft.files plugin is registered");
    }
    // Every pick and commit goes through this client, from rfd's worker and the
    // write-sync poller; install it once, before the UI starts.
    // The system OCR (Core Vision Kit) reads Chinese through the ArkTS plugin;
    // install the hook before the UI's OCR can run.
    std::env::set_var("PDFCRAFT_OHOS_FILES_DIR", OHOS_FILES_DIR);
    pdfcraft_ocr::ohos_system::set_hook(|image: &pdfcraft_ocr::OcrImage| {
        rfd::bridge::system_ocr(image.width(), image.height(), image.rgba())
    });
    match app.bridge() {
        Ok(runtime) => {
            rfd::bridge::set_bridge(runtime.client());
            log::info!("m5: the pdfcraft.files bridge client is installed");
        }
        Err(error) => log::warn!("m5: the bridge runtime is not ready: {error}"),
    }

    // 2-in-1 touchpads surface two-finger scrolls as ArkUI pan gestures (the raw
    // XComponent axis callback never fires on PC form factors), so the gesture
    // stream must ride along the raw one: Both keeps raw touch and adds gestures.
    match app.set_touch_input_delivery(openharmony_ability::TouchInputDelivery::Both) {
        Ok(()) => log::info!("m4: touch input delivery = Both"),
        Err(error) => log::warn!("m4: touch input delivery: {error}"),
    }

    // eframe creates the event loop itself (without `with_openharmony_app`), so the ability
    // goes through winit's global OHOS slot, which the event-loop builder falls back to.
    winit::platform::ohos::set_openharmony_app(app);

    if let Err(error) = bootstrap() {
        log::error!("m4: bootstrap failed: {error}");
    }
}

/// The desktop app's `main`, cut to what OpenHarmony needs.
fn bootstrap() -> eframe::Result {
    std::env::set_var("PDFCRAFT_CONFIG_DIR", CONFIG_DIR);
    // The OHOS window keeps its system decorations: the winit OHOS backend has no
    // caption-button handling, so the app's own bar cannot close or maximize the window.
    // This override makes the frame decision `Frame::Native` whatever the preference says.
    std::env::set_var("PDFCRAFT_TITLEBAR", "system");

    // aws-lc detects the CPU's features here, as the desktop app's `main` does first.
    pdfcraft_engine::sign::init_crypto();

    // Every panic, caught or not, is recorded.
    std::panic::set_hook(Box::new(|info| {
        let trace = std::backtrace::Backtrace::capture();
        if trace.status() == std::backtrace::BacktraceStatus::Captured {
            log::error!("internal error: {info}\n{trace}");
        } else {
            log::error!("internal error: {info}");
        }
    }));

    // Who draws the window frame and the interface language, from the stored preferences.
    let (title_bar, saved_lang) = {
        let settings = pdfcraft_ui_egui::settings::open();
        let saved = settings.get();
        let title_bar = saved.layout.system_title_bar.map_or(Default::default(), |on| {
            if on { craft::window::policy::TitleBarPref::System } else { craft::window::policy::TitleBarPref::Integrated }
        });
        (title_bar, saved.behavior.language.clone())
    };
    let lang = startup_lang(saved_lang.as_deref());
    // `PDFCRAFT_TITLEBAR=system` overrides the preference: `Frame::Native`.
    let frame = craft::window::policy::decide_for(
        craft::window::Prefix::new("PDFCRAFT"),
        craft::window::policy::Backend::from_env(),
        title_bar,
    );

    eframe::run_native(APP_TITLE, native_options(), app_creator(frame, lang))
}

/// The language the interface starts in: the saved preference, else the system's.
fn startup_lang(saved: Option<&str>) -> pdfcraft_ui_egui::i18n::Lang {
    use pdfcraft_ui_egui::i18n::{AUTO, Lang, normalize_pref};
    Lang::from_pref(saved.and_then(normalize_pref).unwrap_or(AUTO))
}

/// The window and renderer settings, as the desktop app's `native_options` on the glow renderer.
fn native_options() -> eframe::NativeOptions {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(APP_TITLE)
        .with_inner_size([1440.0, 920.0])
        .with_min_inner_size(pdfcraft_ui_egui::MIN_WINDOW_SIZE)
        .with_app_id(APP_ID);
    match eframe::icon_data::from_png_bytes(APP_ICON_PNG) {
        Ok(icon) => viewport = viewport.with_icon(icon),
        Err(e) => log::warn!("app icon: {e}"),
    }
    // `Frame::Native`: the OHOS window decorations stay on.
    let persistence_path = settings_dir().map(|d| d.join("app.ron"));
    let mut native = eframe::NativeOptions { viewport, persistence_path, renderer: eframe::Renderer::Glow, ..Default::default() };
    // PdfCraft installs its own last-resort system face.
    native.system_font_fallback = false;
    native
}

/// The preferences folder, as the settings resolution chose it.
fn settings_dir() -> Option<std::path::PathBuf> {
    pdfcraft_ui_egui::settings::resolution().dir.clone()
}

/// Installs the framework runtime on eframe's context, with the root window's frame and the
/// interface fonts of `lang`. Once per context, before the app is built.
fn install_runtime(
    cc: &eframe::CreationContext<'_>,
    frame: craft::window::policy::Decision,
    lang: pdfcraft_ui_egui::i18n::Lang,
) -> Result<(), String> {
    use craft::host::target::{Backend, ShellInfo};
    use craft::ui::InstallSpec;
    let ctx = cc.egui_ctx.clone();
    let system = craft::ui::runtime::env::SystemReader::start(move || ctx.request_repaint());
    let windows = std::sync::Arc::new(craft::window::system::SystemWindows);
    let spec = InstallSpec::new(ShellInfo::default().backend(Backend::from_env()), windows).system(system).app_id(APP_ID).frame(frame);
    craft::ui::shell::embed::install(&cc.egui_ctx, spec, &pdfcraft_ui_egui::fonts::ui_fonts(lang))
        .map(drop)
        .map_err(|error| format!("the runtime could not be installed: {error}"))
}

/// Wraps the app to record the rendering cadence and the process footprint: one info line
/// every ten seconds, so scrolling and memory on a device can be measured from the logs.
struct PerfProbe<A: eframe::App> {
    inner: A,
    frames: u32,
    last_log: std::time::Instant,
    last_frame: std::time::Instant,
    sum_ms: f64,
    max_ms: f64,
    over_33: u32,
    over_50: u32,
    idle_gaps: u32,
    ui_sum_ms: f64,
    ui_frames: u32,
    logic_sum_ms: f64,
    logic_calls: u32,
}

impl<A: eframe::App> PerfProbe<A> {
    fn new(inner: A) -> Self {
        let now = std::time::Instant::now();
        Self {
            inner,
            frames: 0,
            last_log: now,
            last_frame: now,
            sum_ms: 0.0,
            max_ms: 0.0,
            over_33: 0,
            over_50: 0,
            idle_gaps: 0,
            ui_sum_ms: 0.0,
            ui_frames: 0,
            logic_sum_ms: 0.0,
            logic_calls: 0,
        }
    }
    fn tick(&mut self) {
        let now = std::time::Instant::now();
        let delta_ms = now.duration_since(self.last_frame).as_secs_f64() * 1000.0;
        self.last_frame = now;
        // The UI repaints on demand: a gap of hundreds of milliseconds is the app idling
        // between interactions, not a slow frame. Exclude it from the cadence.
        if delta_ms > 200.0 {
            self.idle_gaps += 1;
            if now.duration_since(self.last_log) >= std::time::Duration::from_secs(10) {
                log::info!("m7: idle (last gap {delta_ms:.0} ms), rss {}", rss_kib());
                self.last_log = now;
            }
            return;
        }
        self.frames += 1;
        self.sum_ms += delta_ms;
        if delta_ms > self.max_ms {
            self.max_ms = delta_ms;
        }
        if delta_ms > 33.0 {
            self.over_33 += 1;
        }
        if delta_ms > 50.0 {
            self.over_50 += 1;
        }
        let window = now.duration_since(self.last_log);
        if window < std::time::Duration::from_secs(10) {
            return;
        }
        let fps_wall = f64::from(self.frames) / window.as_secs_f64();
        let fps_active = if self.sum_ms > 0.0 { f64::from(self.frames) / (self.sum_ms / 1000.0) } else { 0.0 };
        let avg_ms = self.sum_ms / f64::from(self.frames.max(1));
        let ui_avg_ms = self.ui_sum_ms / f64::from(self.ui_frames.max(1));
        let logic_avg_ms = self.logic_sum_ms / f64::from(self.logic_calls.max(1));
        log::info!(
            "m7: fps {fps_active:.1} (wall {fps_wall:.1}), avg {avg_ms:.1} ms (ui {ui_avg_ms:.1} ms x{}, logic {logic_avg_ms:.1} ms x{}), max {:.1} ms, >33ms {} >50ms {} of {}, idle {}, rss {}",
            self.ui_frames,
            self.logic_calls,
            self.max_ms,
            self.over_33,
            self.over_50,
            self.frames,
            self.idle_gaps,
            rss_kib()
        );

        self.frames = 0;
        self.sum_ms = 0.0;
        self.max_ms = 0.0;
        self.over_33 = 0;
        self.over_50 = 0;
        self.idle_gaps = 0;
        self.ui_sum_ms = 0.0;
        self.ui_frames = 0;
        self.logic_sum_ms = 0.0;
        self.logic_calls = 0;
        self.last_log = now;
    }
}

/// Resident set size in KiB from /proc/self/statm (field 2, pages * 4 KiB).
fn rss_kib() -> u64 {
    let Ok(statm) = std::fs::read_to_string("/proc/self/statm") else {
        return 0;
    };
    let pages = statm
        .split_whitespace()
        .nth(1)
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0);
    pages * 4
}

impl<A: eframe::App + 'static> eframe::App for PerfProbe<A> {
    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        let started = std::time::Instant::now();
        self.inner.logic(ctx, frame);
        self.logic_sum_ms += started.elapsed().as_secs_f64() * 1000.0;
        self.logic_calls += 1;
    }
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.tick();
        let started = std::time::Instant::now();
        self.inner.ui(ui, frame);
        let cost = started.elapsed().as_secs_f64() * 1000.0;
        self.ui_sum_ms += cost;
        self.ui_frames += 1;
    }
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.inner.save(storage);
    }
    fn on_exit(&mut self, gl: Option<&eframe::glow::Context>) {
        self.inner.on_exit(gl);
    }
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        self.inner.raw_input_hook(ctx, raw_input);
    }
}

/// Build the [`eframe::AppCreator`] closure that initializes [`PdfCraftApp`] once the window and renderer are ready.
fn app_creator(frame: craft::window::policy::Decision, lang: pdfcraft_ui_egui::i18n::Lang) -> eframe::AppCreator<'static> {
    Box::new(move |cc| {
        install_runtime(cc, frame, lang)?;
        let ctx = cc.egui_ctx.clone();
        let wake = craft::host::Wake::new(move || ctx.request_repaint());
        let intake = craft::platform::open::FileIntake::new(wake).0;
        let mut app = PdfCraftApp::with_intake(&cc.egui_ctx, intake);
        // The Windows compatibility frame doesn't apply here.
        app.requires_native_frame = false;
        // First start (or settings from before Units existed): the region's unit.
        app.units = pdfcraft_ui_egui::units::Unit::system();
        // The stored preferences.
        let settings = pdfcraft_ui_egui::settings::open();
        app.apply_settings(settings.get());
        app.attach_settings(settings);
        // The desktop updater doesn't run on OpenHarmony.
        app.set_startup_update_check(false);
        // The OCR Verify screen stores its per-language dictionary in the data folder.
        app.ocr_verify.dictionary_dir = pdfcraft_ui_egui::settings::dictionary_dir();
        // A data folder that can't be written: say where settings went.
        if let Some(warning) = &pdfcraft_ui_egui::settings::resolution().warning {
            app.notify(warning.clone());
        }
        // Last session's files come back, as the preference asks (none on a fresh install).
        app.reopen_last_files(&[]);
        app.startup_time = Some(std::time::Instant::now());
        log::info!("m4: entering the UI event loop");
        Ok(Box::new(PerfProbe::new(app)))
    })
}
