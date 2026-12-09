fn main() {
    let event_loop = winit::event_loop::EventLoop::<()>::builder().build();
    match event_loop {
        Ok(event_loop) => {
            let _proxy = event_loop.create_proxy();
            println!("m2-probe: winit ohos skeleton linked");
        },
        Err(err) => println!("m2-probe: event loop creation failed: {err}"),
    }
}
