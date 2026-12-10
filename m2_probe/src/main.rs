use raw_window_handle::HasWindowHandle;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::ActiveEventLoop;
use winit::platform::ohos::{
    EventLoopBuilderExtOpenHarmony, EventLoopExtOpenHarmony, OpenHarmonyApp,
};
use winit::window::{Window, WindowId};

/// Minimal `ApplicationHandler` consumer of the OHOS backend contract.
struct ProbeApp {
    user_events: u32,
    window: Option<Window>,
}

impl ApplicationHandler<u32> for ProbeApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        println!("m2-probe: resumed");
        if self.window.is_none() {
            let window = event_loop
                .create_window(Window::default_attributes())
                .expect("create ohos window");
            println!(
                "m2-probe: window created: inner {:?}, outer {:?}, scale {}",
                window.inner_size(),
                window.outer_size(),
                window.scale_factor()
            );
            match window.raw_window_handle() {
                Ok(handle) => println!("m2-probe: raw window handle: {handle:?}"),
                Err(err) => println!("m2-probe: raw window handle unavailable: {err}"),
            }
            window.request_redraw();
            self.window = Some(window);
        }
    }

    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        println!("m2-probe: suspended");
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, event: u32) {
        self.user_events = self.user_events.wrapping_add(1);
        println!("m2-probe: user event {event} (#{})", self.user_events);
    }

    fn window_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::Resized(size) => println!("m2-probe: resized to {size:?}"),
            WindowEvent::Focused(focused) => println!("m2-probe: focused: {focused}"),
            WindowEvent::RedrawRequested => {
                println!("m2-probe: redraw requested");
                // Keep the vsync redraw path exercised while the probe runs.
                if let Some(window) = self.window.as_ref() {
                    window.request_redraw();
                }
            },
            other => println!("m2-probe: window event: {other:?}"),
        }
    }

    fn memory_warning(&mut self, _event_loop: &ActiveEventLoop) {
        println!("m2-probe: memory warning");
    }
}

fn main() {
    // API-surface probe: exercises the OHOS winit backend register-and-return
    // contract (EventLoop construction, proxy, owned ApplicationHandler
    // registration) plus the M2.3 surface plumbing (native window handle,
    // content-rect size, scale factor, redraw bookkeeping). CI compiles +
    // links this for aarch64-unknown-linux-ohos; the on-device run happens in
    // a later milestone.
    let app = OpenHarmonyApp::default();

    let mut builder = winit::event_loop::EventLoop::<u32>::with_user_event();
    builder.with_openharmony_app(app.clone());
    let event_loop = builder.build().expect("build ohos event loop");
    let _proxy = event_loop.create_proxy();

    event_loop
        .run_app_openharmony(ProbeApp { user_events: 0, window: None })
        .expect("register-and-return run");

    println!("m2-probe: application registered; run returned immediately");
}
