//! Minimal direct-EGL bindings for OpenHarmony (no khronos-egl dependency).
//!
//! Mirrors the proven FFI pattern from `ohos-rs/winit-ohos` `examples/demo`:
//! `#[link(name = "EGL")]` resolves against the OHOS SDK sysroot at link time.

use std::ffi::{c_char, c_void, CString};
use std::ptr;

type EGLDisplay = *mut c_void;
type EGLConfig = *mut c_void;
type EGLContext = *mut c_void;
type EGLSurface = *mut c_void;
type EGLNativeDisplayType = *mut c_void;
type EGLNativeWindowType = *mut c_void;
type EGLint = i32;
type EGLBoolean = u32;
type EGLenum = u32;

const EGL_TRUE: EGLBoolean = 1;
const EGL_NONE: EGLint = 0x3038;
const EGL_RED_SIZE: EGLint = 0x3024;
const EGL_GREEN_SIZE: EGLint = 0x3023;
const EGL_BLUE_SIZE: EGLint = 0x3022;
const EGL_ALPHA_SIZE: EGLint = 0x3021;
const EGL_SURFACE_TYPE: EGLint = 0x3033;
const EGL_WINDOW_BIT: EGLint = 0x0004;
const EGL_RENDERABLE_TYPE: EGLint = 0x3040;
const EGL_OPENGL_ES3_BIT: EGLint = 0x0000_0040;
const EGL_CONTEXT_CLIENT_VERSION: EGLint = 0x3098;
const EGL_OPENGL_ES_API: EGLenum = 0x30A0;

#[link(name = "EGL")]
unsafe extern "C" {
    fn eglGetDisplay(display_id: EGLNativeDisplayType) -> EGLDisplay;
    fn eglInitialize(display: EGLDisplay, major: *mut EGLint, minor: *mut EGLint) -> EGLBoolean;
    fn eglBindAPI(api: EGLenum) -> EGLBoolean;
    fn eglChooseConfig(
        display: EGLDisplay,
        attrib_list: *const EGLint,
        configs: *mut EGLConfig,
        config_size: EGLint,
        num_config: *mut EGLint,
    ) -> EGLBoolean;
    fn eglCreateContext(
        display: EGLDisplay,
        config: EGLConfig,
        share_context: EGLContext,
        attrib_list: *const EGLint,
    ) -> EGLContext;
    fn eglCreateWindowSurface(
        display: EGLDisplay,
        config: EGLConfig,
        win: EGLNativeWindowType,
        attrib_list: *const EGLint,
    ) -> EGLSurface;
    fn eglMakeCurrent(
        display: EGLDisplay,
        draw: EGLSurface,
        read: EGLSurface,
        ctx: EGLContext,
    ) -> EGLBoolean;
    fn eglSwapInterval(display: EGLDisplay, interval: EGLint) -> EGLBoolean;
    fn eglSwapBuffers(display: EGLDisplay, surface: EGLSurface) -> EGLBoolean;
    fn eglDestroySurface(display: EGLDisplay, surface: EGLSurface) -> EGLBoolean;
    fn eglDestroyContext(display: EGLDisplay, ctx: EGLContext) -> EGLBoolean;
    fn eglTerminate(display: EGLDisplay) -> EGLBoolean;
    fn eglGetProcAddress(procname: *const c_char) -> *mut c_void;
    fn eglGetError() -> EGLint;
}

/// A live EGL window surface. Copyable raw handle; ownership stays with
/// [`EglSystem::destroy_surface`].
#[derive(Clone, Copy)]
pub struct EglSurface {
    raw: EGLSurface,
}

/// One EGL display + config + ES3 context, shared by every window surface.
///
/// The GL context (and every GL object living in it, such as the egui_glow
/// painter's textures) survives surface destruction, so suspend/resume cycles
/// only need to recreate the [`EglSurface`].
pub struct EglSystem {
    display: EGLDisplay,
    config: EGLConfig,
    context: EGLContext,
}

impl EglSystem {
    pub fn new() -> Result<Self, String> {
        unsafe {
            let display = eglGetDisplay(ptr::null_mut());
            if display.is_null() {
                return Err(format!("eglGetDisplay failed: 0x{:x}", eglGetError()));
            }
            let mut major = 0;
            let mut minor = 0;
            if eglInitialize(display, &mut major, &mut minor) != EGL_TRUE {
                return Err(format!("eglInitialize failed: 0x{:x}", eglGetError()));
            }
            if eglBindAPI(EGL_OPENGL_ES_API) != EGL_TRUE {
                let err = eglGetError();
                let _ = eglTerminate(display);
                return Err(format!("eglBindAPI failed: 0x{err:x}"));
            }

            let config_attribs = [
                EGL_SURFACE_TYPE,
                EGL_WINDOW_BIT,
                EGL_RENDERABLE_TYPE,
                EGL_OPENGL_ES3_BIT,
                EGL_RED_SIZE,
                8,
                EGL_GREEN_SIZE,
                8,
                EGL_BLUE_SIZE,
                8,
                EGL_ALPHA_SIZE,
                8,
                EGL_NONE,
            ];
            let mut config: EGLConfig = ptr::null_mut();
            let mut num_config = 0;
            if eglChooseConfig(
                display,
                config_attribs.as_ptr(),
                &mut config,
                1,
                &mut num_config,
            ) != EGL_TRUE
                || num_config == 0
                || config.is_null()
            {
                let err = eglGetError();
                let _ = eglTerminate(display);
                return Err(format!("eglChooseConfig failed: 0x{err:x}"));
            }

            let context_attribs = [EGL_CONTEXT_CLIENT_VERSION, 3, EGL_NONE];
            let context =
                eglCreateContext(display, config, ptr::null_mut(), context_attribs.as_ptr());
            if context.is_null() {
                let err = eglGetError();
                let _ = eglTerminate(display);
                return Err(format!("eglCreateContext failed: 0x{err:x}"));
            }

            log::info!("m3: EGL {major}.{minor} initialized");
            Ok(Self {
                display,
                config,
                context,
            })
        }
    }

    /// Create a window surface bound to the OHOS native window behind the
    /// winit `Window`'s raw handle.
    pub fn create_window_surface(&self, native_window: *mut c_void) -> Result<EglSurface, String> {
        unsafe {
            let surface = eglCreateWindowSurface(self.display, self.config, native_window, ptr::null());
            if surface.is_null() {
                return Err(format!(
                    "eglCreateWindowSurface failed: 0x{:x}",
                    eglGetError()
                ));
            }
            Ok(EglSurface { raw: surface })
        }
    }

    pub fn make_current(&self, surface: &EglSurface) -> Result<(), String> {
        unsafe {
            if eglMakeCurrent(self.display, surface.raw, surface.raw, self.context) != EGL_TRUE {
                return Err(format!("eglMakeCurrent failed: 0x{:x}", eglGetError()));
            }
            // The OHOS ability already drives a vsync cadence through
            // `WindowRedraw`; don't block a second time inside eglSwapBuffers.
            let _ = eglSwapInterval(self.display, 0);
            Ok(())
        }
    }

    /// Unbind the current context (called before destroying the surface).
    pub fn release_current(&self) {
        unsafe {
            let _ = eglMakeCurrent(
                self.display,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
            );
        }
    }

    pub fn swap_buffers(&self, surface: &EglSurface) -> Result<(), String> {
        unsafe {
            if eglSwapBuffers(self.display, surface.raw) != EGL_TRUE {
                return Err(format!("eglSwapBuffers failed: 0x{:x}", eglGetError()));
            }
            Ok(())
        }
    }

    pub fn destroy_surface(&self, surface: EglSurface) {
        unsafe {
            let _ = eglDestroySurface(self.display, surface.raw);
        }
    }

    /// Loader for `glow::Context::from_loader_function`.
    pub fn get_proc_address(&self, name: &str) -> *const c_void {
        let Ok(cname) = CString::new(name) else {
            return ptr::null();
        };
        unsafe { eglGetProcAddress(cname.as_ptr()) as *const c_void }
    }
}

impl Drop for EglSystem {
    fn drop(&mut self) {
        unsafe {
            self.release_current();
            if !self.context.is_null() {
                let _ = eglDestroyContext(self.display, self.context);
            }
            if !self.display.is_null() {
                let _ = eglTerminate(self.display);
            }
        }
    }
}
