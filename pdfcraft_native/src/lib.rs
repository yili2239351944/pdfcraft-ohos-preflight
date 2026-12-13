//! M3: egui on OpenHarmony — EGL + glow + egui-winit 渲染管线验证。
//!
//! 验收标准：HAP 启动后 egui 界面以 ~60fps 渲染，中文文本正常显示，
//! 触摸点击按钮有响应，hilog 出现 "m3:" 前缀日志。

mod egl;

use std::sync::Arc;
use std::time::Instant;

use openharmony_ability::OpenHarmonyApp;
use openharmony_ability_derive::ability;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::platform::ohos::{EventLoopBuilderExtOpenHarmony, EventLoopExtOpenHarmony};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::{Window, WindowAttributes, WindowId};

const CLEAR_COLOR: [f32; 4] = [0.10, 0.11, 0.13, 1.0];

/// UI 数据（独立小结构体，便于跨闭包借用拆分）。
struct UiData {
    counter: u32,
    frames: u64,
    fps_frames: u32,
    fps: f32,
}

struct EguiApp {
    egui_ctx: egui::Context,
    /// winit window（OHOS XComponent 窗口的包装），`resumed` 时创建。
    window: Option<Arc<Window>>,
    /// EGL display + config + ES3 context，进程内一份。
    egl: Option<egl::EglSystem>,
    /// 当前窗口 surface；suspend 时销毁，resume 时重建。
    surface: Option<egl::EglSurface>,
    /// glow GL 上下文（loader 经 `eglGetProcAddress`）。
    gl: Option<Arc<egui_glow::glow::Context>>,
    /// egui glow 画笔；纹理/着色器住在 GL context 里，随 context 存活。
    painter: Option<egui_glow::Painter>,
    /// winit → egui 事件翻译状态。
    egui_winit: Option<egui_winit::State>,
    ui_data: UiData,
    fps_window_start: Instant,
    last_fps_log: Instant,
}

#[ability]
fn openharmony_app(app: OpenHarmonyApp) {
    // log → hilog 桥：winit/egui 内部 log 也能落到 hilog。
    ohos_hilog_binding::log::init_once(
        ohos_hilog_binding::log::Config::default().with_max_level(log::LevelFilter::Info),
    );
    log::info!("m3: pdfcraft_native ability entry");

    let mut builder = EventLoop::builder();
    builder.with_openharmony_app(app);
    let event_loop = match builder.build() {
        Ok(event_loop) => event_loop,
        Err(err) => {
            log::error!("m3: event loop build failed: {err}");
            return;
        }
    };
    if let Err(err) = event_loop.run_app_openharmony(EguiApp::new()) {
        log::error!("m3: run_app_openharmony failed: {err}");
    }
}

impl EguiApp {
    fn new() -> Self {
        let egui_ctx = egui::Context::default();
        install_cjk_font(&egui_ctx);
        Self {
            egui_ctx,
            window: None,
            egl: None,
            surface: None,
            gl: None,
            painter: None,
            egui_winit: None,
            ui_data: UiData {
                counter: 0,
                frames: 0,
                fps_frames: 0,
                fps: 0.0,
            },
            fps_window_start: Instant::now(),
            last_fps_log: Instant::now(),
        }
    }

    /// 从 winit window 取 OHOS native window 指针。
    fn native_window_ptr(window: &Window) -> Option<*mut std::ffi::c_void> {
        match window.window_handle() {
            Ok(handle) => match handle.as_raw() {
                RawWindowHandle::OhosNdk(ohos) => Some(ohos.native_window.as_ptr()),
                other => {
                    log::error!("m3: unexpected raw window handle: {other:?}");
                    None
                }
            },
            Err(err) => {
                log::warn!("m3: window_handle unavailable: {err}");
                None
            }
        }
    }

    fn redraw(&mut self) {
        let Some(window) = self.window.clone() else { return };
        let Some(surface) = self.surface else { return };
        let Some(egl) = self.egl.as_ref() else { return };
        let Some(gl) = self.gl.clone() else { return };
        let Some(painter) = self.painter.as_mut() else { return };
        let Some(egui_winit) = self.egui_winit.as_mut() else { return };
        let ui_data = &mut self.ui_data;

        if let Err(err) = egl.make_current(&surface) {
            log::error!("m3: make_current failed: {err}");
            return;
        }

        let mut raw_input = egui_winit.take_egui_input(&window);

        // fps 统计（1 秒窗口）。
        ui_data.frames += 1;
        ui_data.fps_frames += 1;
        let now = Instant::now();
        let window_secs = now.duration_since(self.fps_window_start).as_secs_f32();
        if window_secs >= 1.0 {
            ui_data.fps = ui_data.fps_frames as f32 / window_secs;
            ui_data.fps_frames = 0;
            self.fps_window_start = now;
        }

        let egui_ctx = self.egui_ctx.clone();
        let full_output = egui_ctx.run_ui(raw_input, |ui| draw_ui(ui, ui_data));

        let egui::FullOutput {
            platform_output,
            textures_delta,
            shapes,
            pixels_per_point,
            ..
        } = full_output;
        egui_winit.handle_platform_output(&window, platform_output);

        let size_px = window.inner_size();
        if size_px.width == 0 || size_px.height == 0 {
            return;
        }

        let clipped_primitives = egui_ctx.tessellate(shapes, pixels_per_point);
        painter.clear([size_px.width, size_px.height], CLEAR_COLOR);
        let mut textures_delta = textures_delta;
        painter.paint_and_update_textures(
            [size_px.width, size_px.height],
            pixels_per_point,
            &clipped_primitives,
            &mut textures_delta,
        );

        if let Err(err) = egl.swap_buffers(&surface) {
            log::error!("m3: swap_buffers failed: {err}");
            return;
        }

        window.request_redraw();

        // 周期性 fps 日志（每 5 秒一条，验证持续渲染）。
        if now.duration_since(self.last_fps_log).as_secs_f32() >= 5.0 {
            self.last_fps_log = now;
            log::info!(
                "m3: frames={} fps={:.1} counter={}",
                ui_data.frames,
                ui_data.fps,
                ui_data.counter
            );
        }
    }
}

impl ApplicationHandler for EguiApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        log::info!("m3: resumed");

        // 1. winit window（首个 Resumed 创建一次）。
        if self.window.is_none() {
            match event_loop.create_window(WindowAttributes::default()) {
                Ok(window) => {
                    let size = window.inner_size();
                    log::info!(
                        "m3: window created {}x{} scale={}",
                        size.width,
                        size.height,
                        window.scale_factor()
                    );
                    self.window = Some(Arc::new(window));
                }
                Err(err) => {
                    log::error!("m3: create_window failed: {err}");
                    return;
                }
            }
        }
        let window = self.window.as_ref().expect("window").clone();

        // 2. EGL system（一次）。
        if self.egl.is_none() {
            match egl::EglSystem::new() {
                Ok(system) => self.egl = Some(system),
                Err(err) => {
                    log::error!("m3: EGL init failed: {err}");
                    return;
                }
            }
        }
        let egl = self.egl.as_ref().expect("egl");

        // 3. window surface（每个 resume 周期一次：native window 可能已换）。
        if self.surface.is_none() {
            let Some(native_window) = Self::native_window_ptr(&window) else {
                return;
            };
            match egl.create_window_surface(native_window) {
                Ok(surface) => {
                    log::info!("m3: EGL window surface created");
                    self.surface = Some(surface);
                }
                Err(err) => {
                    log::error!("m3: create_window_surface failed: {err}");
                    return;
                }
            }
        }
        let surface = self.surface.expect("surface");

        // 4. 绑定 context。
        if let Err(err) = egl.make_current(&surface) {
            log::error!("m3: make_current failed: {err}");
            return;
        }

        // 5. glow context（一次）。
        if self.gl.is_none() {
            let gl = unsafe {
                egui_glow::glow::Context::from_loader_function(|name| {
                    egl.get_proc_address(name)
                })
            };
            log::info!("m3: glow context created");
            self.gl = Some(Arc::new(gl));
        }
        let gl = self.gl.as_ref().expect("gl").clone();

        // 6. egui_glow painter（一次）。
        if self.painter.is_none() {
            match egui_glow::Painter::new(gl, "", None, false) {
                Ok(painter) => {
                    log::info!(
                        "m3: painter created, max_texture_side={}",
                        painter.max_texture_side()
                    );
                    self.painter = Some(painter);
                }
                Err(err) => {
                    log::error!("m3: Painter::new failed: {err:?}");
                    return;
                }
            }
        }

        // 7. egui-winit state（一次）。
        if self.egui_winit.is_none() {
            let max_texture_side = self.painter.as_ref().expect("painter").max_texture_side();
            let state = egui_winit::State::new(
                self.egui_ctx.clone(),
                egui::ViewportId::ROOT,
                &window,
                None,
                None,
                Some(max_texture_side),
            );
            self.egui_winit = Some(state);
        }

        window.request_redraw();
    }

    fn suspended(&mut self) {
        log::info!("m3: suspended");
        // 释放并销毁 surface；GL context 与 painter 纹理保留，
        // 下一个 resume 周期用新 native window 重建 surface。
        if let Some(egl) = self.egl.as_ref() {
            if let Some(surface) = self.surface.take() {
                egl.release_current();
                egl.destroy_surface(surface);
                log::info!("m3: EGL surface released");
            }
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(window) = self.window.clone() else { return };
        let Some(egui_winit) = self.egui_winit.as_mut() else {
            return;
        };
        let response = egui_winit.on_window_event(&window, &event);

        match event {
            WindowEvent::RedrawRequested => {
                self.redraw();
            }
            WindowEvent::Resized(size) => {
                log::info!("m3: resized {}x{}", size.width, size.height);
                window.request_redraw();
            }
            WindowEvent::CloseRequested => {
                event_loop.exit();
            }
            _ => {
                if response.repaint {
                    window.request_redraw();
                }
            }
        }
    }
}

/// 注册 Noto Sans SC（构建时由 CI 下载，OFL 许可）为 CJK 回退字体。
fn install_cjk_font(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let bytes: Vec<u8> = include_bytes!("NotoSansSC-Regular.otf").to_vec();
    fonts.font_data.insert(
        "noto-sans-sc".to_owned(),
        Arc::new(egui::FontData::from_owned(bytes)),
    );
    for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        if let Some(list) = fonts.families.get_mut(&family) {
            list.push("noto-sans-sc".to_owned());
        }
    }
    ctx.set_fonts(fonts);
    log::info!("m3: CJK font installed (Noto Sans SC)");
}

/// M3 demo 界面：中英文混排 + 按钮 + fps。
fn draw_ui(ui: &mut egui::Ui, data: &mut UiData) {
    ui.heading("PdfCraft M3");
    ui.label("egui on OpenHarmony · EGL + glow");
    ui.add_space(12.0);

    ui.label("中文渲染验证：鸿蒙原生 egui 演示");
    ui.label("触摸按钮测试事件链路：");
    ui.add_space(8.0);
    if ui.button("点我 +1").clicked() {
        data.counter += 1;
        log::info!("m3: button clicked, counter={}", data.counter);
    }
    ui.label(format!("按钮计数：{}", data.counter));
    ui.add_space(8.0);
    ui.label(format!("帧率：{:.1} fps", data.fps));
    ui.label(format!("累计帧数：{}", data.frames));
}
