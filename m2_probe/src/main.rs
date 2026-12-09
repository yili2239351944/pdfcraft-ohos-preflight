use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::ActiveEventLoop;
use winit::platform::ohos::{
    EventLoopBuilderExtOpenHarmony, EventLoopExtOpenHarmony, OpenHarmonyApp,
};
use winit::window::WindowId;

/// Minimal `ApplicationHandler` consumer of the OHOS backend contract.
struct ProbeApp {
    user_events: u32,
}

impl ApplicationHandler<u32> for ProbeApp {
    fn resumed(&mut self, _event_loop: &ActiveEventLoop) {
        println!("m2-probe: resumed");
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
        println!("m2-probe: window event: {event:?}");
    }

    fn memory_warning(&mut self, _event_loop: &ActiveEventLoop) {
        println!("m2-probe: memory warning");
    }
}

fn main() {
    // API-surface probe: exercises the OHOS winit backend register-and-return
    // contract (EventLoop construction, proxy, owned ApplicationHandler
    // registration). CI compiles + links this for aarch64-unknown-linux-ohos;
    // the on-device run happens in a later milestone.
    let app = OpenHarmonyApp::default();

    let mut builder = winit::event_loop::EventLoop::<u32>::with_user_event();
    builder.with_openharmony_app(app.clone());
    let event_loop = builder.build().expect("build ohos event loop");
    let _proxy = event_loop.create_proxy();

    event_loop
        .run_app_openharmony(ProbeApp { user_events: 0 })
        .expect("register-and-return run");

    println!("m2-probe: application registered; run returned immediately");
}
