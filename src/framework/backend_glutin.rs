use std::any::Any;
use std::cell::{RefCell, UnsafeCell};
use std::ffi::c_void;
use std::io::Read;
use std::mem;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::Arc;
use std::vec::Vec;

use glutin::event::{ElementState, Event, TouchPhase, VirtualKeyCode, WindowEvent};
use glutin::event_loop::{ControlFlow, EventLoop};
use glutin::window::{Fullscreen, WindowBuilder};
use glutin::{Api, ContextBuilder, GlProfile, GlRequest, PossiblyCurrent, WindowedContext};
use imgui::{DrawCmdParams, DrawData, DrawIdx, DrawVert};
use winit::dpi::PhysicalPosition;
use winit::monitor::MonitorHandle;
use winit::window::{Icon, Window};

use super::backend::{
    Backend, BackendAudio, BackendCallbacks, BackendEventLoop, BackendRenderer, BackendTexture, DeviceFormFactor,
    WindowDisplay, WindowParams,
};
use super::context::Context;
use super::error::GameResult;
use super::filesystem;
use super::keyboard::ScanCode;
use crate::common::Rect;
use crate::framework::error::GameError;
use crate::framework::render::opengl_impl::{GLContextType, GLPlatformFunctions, OpenGLRenderer};
use crate::game::shared_game_state::WindowMode;
use crate::game::Game;
use crate::input::touch_controls::TouchPoint;

trait WindowModeExt {
    fn get_glutin_fullscreen_type(&self) -> Option<Fullscreen>;
}

impl WindowModeExt for WindowMode {
    fn get_glutin_fullscreen_type(&self) -> Option<Fullscreen> {
        match self {
            WindowMode::Windowed => None,
            WindowMode::Fullscreen => Some(Fullscreen::Borderless(None)),
        }
    }
}

pub struct GlutinBackend;

impl GlutinBackend {
    pub fn new(window_params: WindowParams) -> GameResult<Box<dyn Backend>> {
        Ok(Box::new(GlutinBackend))
    }
}

impl Backend for GlutinBackend {
    fn create_event_loop(&self, _ctx: &Context) -> GameResult<Box<dyn BackendEventLoop>> {
        Ok(Box::new(GlutinEventLoop { refs: Rc::new(RefCell::new(None)) }))
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

type ContextHandle = Rc<WindowedContext<PossiblyCurrent>>;
type Refs = Rc<RefCell<Option<ContextHandle>>>;

pub struct GlutinEventLoop {
    refs: Refs,
}

impl GlutinEventLoop {
    fn get_context(&mut self, ctx: &Context, event_loop: &EventLoop<()>) -> ContextHandle {
        if let Some(rc) = self.refs.borrow().as_ref() {
            return rc.clone();
        }

        #[cfg(target_os = "android")]
        loop {
            match ndk_glue::native_window().as_ref() {
                Some(_) => {
                    log::info!("NativeWindow Found: {:?}", ndk_glue::native_window());
                    break;
                }
                None => (),
            }
        }
		
        // Inside GlutinEventLoop::get_context:
        let (init_w, init_h) = if ctx.window.size.0 > 0.0 && ctx.window.size.1 > 0.0 {
            (ctx.window.size.0 as f64, ctx.window.size.1 as f64)
        } else {
            (854.0, 480.0) // 2x widescreen native (426x240 * 2)
        };

        let mut window = WindowBuilder::new()
            .with_title("doukutsu-rs")
            .with_inner_size(winit::dpi::LogicalSize::new(init_w, init_h));

        #[cfg(target_os = "windows")]
        {
            use glutin::platform::windows::WindowBuilderExtWindows;
            window = window.with_drag_and_drop(false);
        }

        window = window.with_title("doukutsu-rs");

        #[cfg(not(any(target_os = "windows", target_os = "android", target_os = "horizon")))]
        {
            let mut file = filesystem::open(&ctx, "/builtin/icon.bmp").unwrap();
            let mut buf: Vec<u8> = Vec::new();
            file.read_to_end(&mut buf);

            let mut img = image::load_from_memory_with_format(buf.as_slice(), image::ImageFormat::Bmp)
                .and_then(image::DynamicImage::into_rgba8)
                .expect("Cannot set window icon");

            let (width, height) = img.dimensions();
            let icon = Icon::from_rgba(img.into_raw(), width, height).unwrap();

            window = window.with_window_icon(Some(icon));
        }

        // Try desktop GL Core first; fall back to GLES 3.0 on driver rejection
        // (Android, Mesa-less embedded Linux, etc.). `Core` is intentionally
        // omitted on the GLES attempt since GLES has no profile concept and
        // some EGL backends fail the request when both are set.
        let build = |request: GlRequest, core_profile: bool| {
            let mut cb = ContextBuilder::new()
                .with_gl(request)
                .with_pixel_format(24, 8)
                .with_vsync(true)
                .with_gl_debug_flag(false);
            if core_profile {
                cb = cb.with_gl_profile(GlProfile::Core);
            }
            cb.build_windowed(window.clone(), event_loop)
        };

        let windowed_context = build(GlRequest::Latest, true).or_else(|e_gl| {
            log::warn!("Desktop OpenGL context creation failed ({}), retrying with OpenGL ES 3.0", e_gl);
            build(GlRequest::Specific(Api::OpenGlEs, (3, 0)), false)
        });
        if let Err(e) = &windowed_context {
            log::error!("Failed to build windowed context: {}", e);
        }
        let windowed_context = windowed_context.unwrap();

        let windowed_context = unsafe { windowed_context.make_current().expect("Failed to make current") };

        #[cfg(target_os = "android")]
        if let Some(nwin) = ndk_glue::native_window().as_ref() {
            unsafe {
                windowed_context.surface_created(nwin.ptr().as_ptr() as *mut std::ffi::c_void);
            }
        }

        // Move window to the latest used display.
        {
            let wnd = windowed_context.window();
            let target_display = &ctx.window.display;
            let current_display = Self::window_display(wnd);

            if target_display != &current_display {
                if let Some(target_monitor) = Self::find_window_display(wnd, target_display) {
                    let monitor_size = target_monitor.size().cast::<f64>();
                    let monitor_pos = target_monitor.position().cast::<f64>();
                    let window_size = wnd.outer_size().cast::<f64>();

                    let x = monitor_pos.x + (monitor_size.width - window_size.width) / 2.0;
                    let y = monitor_pos.y + (monitor_size.height - window_size.height) / 2.0;
                    wnd.set_outer_position(PhysicalPosition::new(x, y));
                }
            }
        }

        let rc = Rc::new(windowed_context);
        *self.refs.borrow_mut() = Some(rc.clone());

        rc
    }

    fn find_window_display(window: &Window, display: &WindowDisplay) -> Option<MonitorHandle> {
        let mut monitors = window.available_monitors().enumerate();
        let primary_monitor = window.primary_monitor();

        match display {
            WindowDisplay::Primary | WindowDisplay::Idx(0) => primary_monitor,
            WindowDisplay::Idx(monitor_idx) => {
                monitors.find(|(idx, _)| *idx == *monitor_idx as usize).map(|(_, handle)| handle)
            }
            WindowDisplay::Name(name) => {
                monitors.find(|(_, handle)| Some(name) == handle.name().as_ref()).map(|(_, h)| h)
            }
        }
    }

    fn window_display(window: &Window) -> WindowDisplay {
        let primary_monitor = window.primary_monitor();
        let current_monitor = window.current_monitor();

        if current_monitor.is_none() || current_monitor == primary_monitor {
            return WindowDisplay::Primary;
        }

        let monitor_handle = current_monitor.unwrap();
        if let Some(name) = monitor_handle.name() {
            return WindowDisplay::Name(name);
        }

        let mut monitors = window.available_monitors().enumerate();
        let monitor_idx = monitors.find(|(_, handle)| monitor_handle == *handle).map(|(idx, _)| idx).unwrap_or(0);

        WindowDisplay::Idx(monitor_idx as u16)
    }
}

#[cfg(target_os = "android")]
fn request_android_redraw() {
    match ndk_glue::native_window().as_ref() {
        Some(native_window) => {
            let a_native_window: *mut ndk_sys::ANativeWindow = native_window.ptr().as_ptr();
            let a_native_activity: *mut ndk_sys::ANativeActivity = ndk_glue::native_activity().ptr().as_ptr();
            unsafe {
                match (*(*a_native_activity).callbacks).onNativeWindowRedrawNeeded {
                    Some(callback) => callback(a_native_activity, a_native_window),
                    None => (),
                };
            };
        }
        None => (),
    }
}

#[cfg(target_os = "android")]
fn get_insets() -> GameResult<(f32, f32, f32, f32)> {
    unsafe {
        use jni::objects::JObject;
        use jni::JavaVM;

        let vm_ptr = ndk_glue::native_activity().vm();
        let vm = JavaVM::from_raw(vm_ptr)?;
        let vm_env = vm.attach_current_thread()?;

        let class = vm_env.new_global_ref(JObject::from_raw(ndk_glue::native_activity().activity()))?;
        let field = vm_env.get_field(class.as_obj(), "displayInsets", "[I")?.to_jni().l as jni::sys::jintArray;

        let mut elements = [0; 4];
        vm_env.get_int_array_region(field, 0, &mut elements)?;

        vm_env.delete_local_ref(JObject::from_raw(field));

        // The app always run in landscape mode, so the top and bottom cutouts are redundant
        // and only waste part of the screen, causing UI elements to overlap.
        elements[1] = 0;
        elements[3] = 0;

        Ok((elements[0] as f32, elements[1] as f32, elements[2] as f32, elements[3] as f32))
    }
}

impl BackendEventLoop for GlutinEventLoop {
    fn run(&mut self, mut game: Pin<Box<Game>>, mut ctx: Pin<Box<Context>>) {
        const IS_MOBILE: bool = cfg!(any(target_os = "android", target_os = "ios"));
        ctx.flags.set_supports_windowed_fullscreen(!IS_MOBILE);
        ctx.flags.set_has_touch_screen(IS_MOBILE); // TODO: how do we not assume Android always has a touch screen?
        ctx.flags.set_supports_insets(cfg!(target_os = "android"));
        ctx.flags.set_form_factor(if IS_MOBILE { DeviceFormFactor::Mobile } else { DeviceFormFactor::Computer });

        fn handle_err_impl(result: GameResult, shutdown_requested: &mut bool) {
            if let Err(e) = result {
                log::error!("{}", e);
                *shutdown_requested = true;
            }
        };

        macro_rules! handle_err {
            (
                $result:expr
            ) => {
                handle_err_impl($result, &mut ctx.shutdown_requested);
            };
        }

        // Pinned winit predates `refresh_rate_millihertz()`; max over the supported
        // video modes is a fine proxy for the monitor's VRR ceiling.
        fn query_refresh_mhz(window: &Window) -> Option<u32> {
            window
                .current_monitor()
                .and_then(|m| m.video_modes().map(|v| v.refresh_rate() as u32 * 1000).max())
                .filter(|m| *m > 0)
        }

        let event_loop = EventLoop::new();
        let window = self.get_context(&ctx, &event_loop);
        {
            let size = window.window().inner_size();
            ctx.viewport.window_size = (size.width.max(1), size.height.max(1));
            ctx.viewport.refresh_rate_mhz = query_refresh_mhz(window.window());
            handle_err!(game.on_resize(&mut ctx));
        }

        event_loop.run(move |event, _, control_flow| {
            *control_flow = ControlFlow::Wait;

            match event {
                Event::WindowEvent { event: WindowEvent::CloseRequested, window_id }
                    if window_id == window.window().id() =>
                {
                    ctx.shutdown_requested = true;
                }
                Event::Resumed => {
                    handle_err!(game.on_focus_gained(&mut ctx));

                    let size = window.window().inner_size();
                    window.resize(size);
                    ctx.viewport.window_size = (size.width.max(1), size.height.max(1));
                    handle_err!(game.on_resize(&mut ctx));

                    #[cfg(target_os = "android")]
                    if let Some(nwin) = ndk_glue::native_window().as_ref() {
                        handle_err!(game.on_context_lost(&mut ctx));
                        unsafe {
                            window.surface_created(nwin.ptr().as_ptr() as *mut std::ffi::c_void);
                            request_android_redraw();
                        }
                    }
                }
                Event::Suspended => {
                    handle_err!(game.on_focus_lost(&mut ctx));

                    #[cfg(target_os = "android")]
                    unsafe {
                        window.surface_destroyed();
                    }
                }
                Event::WindowEvent { event: WindowEvent::Resized(size), window_id }
                    if window_id == window.window().id() =>
                {
                    if let Some(_renderer) = &ctx.renderer {
                        ctx.viewport.window_size = (size.width.max(1), size.height.max(1));
                        ctx.viewport.refresh_rate_mhz = query_refresh_mhz(window.window());
                        window.resize(size);
                        handle_err!(game.on_resize(&mut ctx));
                    }
                }
                Event::WindowEvent { event: WindowEvent::Moved(_), window_id } if window_id == window.window().id() => {
                    // Crossing monitors may change refresh rate.
                    let new_rate = query_refresh_mhz(window.window());
                    if ctx.viewport.refresh_rate_mhz != new_rate {
                        ctx.viewport.refresh_rate_mhz = new_rate;
                    }

                    let display = Self::window_display(window.window());
                    let old_display = &ctx.window.display;

                    if display.ne(old_display) {
                        log::debug!("Display has changed to {:#}", &display);

                        ctx.window.display = display.clone();
                        game.state.get_mut().settings.window_display = display;
                        let _ = game.state.borrow().settings.save(&ctx);
                    }
                }
                Event::WindowEvent { event: WindowEvent::Touch(touch), window_id }
                    if window_id == window.window().id() =>
                {
                    let state_ref = game.state.get_mut();
                    let mut controls = &mut state_ref.touch_controls;
                    let (logical_w, logical_h) = ctx.viewport.logical_size;
                    let (ww, wh) = ctx.viewport.window_size;
                    let loc_x = touch.location.x * logical_w as f64 / ww.max(1) as f64;
                    let loc_y = touch.location.y * logical_h as f64 / wh.max(1) as f64;

                    match touch.phase {
                        TouchPhase::Started | TouchPhase::Moved => {
                            if let Some(point) = controls.points.iter_mut().find(|p| p.id == touch.id) {
                                point.last_position = point.position;
                                point.position = (loc_x, loc_y);
                            } else {
                                controls.touch_id_counter = controls.touch_id_counter.wrapping_add(1);

                                let point = TouchPoint {
                                    id: touch.id,
                                    touch_id: controls.touch_id_counter,
                                    position: (loc_x, loc_y),
                                    first_position: (loc_x, loc_y),
                                    last_position: (0.0, 0.0),
                                };
                                controls.points.push(point);

                                if touch.phase == TouchPhase::Started {
                                    controls.clicks.push(point);
                                }
                            }
                        }
                        TouchPhase::Ended | TouchPhase::Cancelled => {
                            controls.points.retain(|p| p.id != touch.id);
                            controls.clicks.retain(|p| p.id != touch.id);
                        }
                    }
                }
                Event::WindowEvent { event: WindowEvent::KeyboardInput { input, .. }, window_id }
                    if window_id == window.window().id() =>
                {
                    if let Some(keycode) = input.virtual_keycode {
                        if let Some(drs_scan) = conv_keycode(keycode) {
                            let key_state = match input.state {
                                ElementState::Pressed => true,
                                ElementState::Released => false,
                            };

                            ctx.keyboard_context.set_key(drs_scan, key_state);
                        }
                    }
                }
                Event::RedrawRequested(id) if id == window.window().id() => {
                    {
                        if ctx.suspended {
                            return;
                        }
                    }

                    #[cfg(not(target_os = "android"))]
                    {
                        if let Err(err) = game.draw(&mut ctx) {
                            log::error!("Failed to draw frame: {}", err);
                        }

                        window.window().request_redraw();
                    }

                    #[cfg(target_os = "android")]
                    request_android_redraw();
                }
                Event::MainEventsCleared => {
                    if ctx.shutdown_requested {
                        log::info!("Shutting down...");
                        *control_flow = ControlFlow::Exit;
                        return;
                    }

                    {
                        if ctx.suspended {
                            return;
                        }
                    }

                    #[cfg(not(any(target_os = "android", target_os = "horizon")))]
                    {
                        if ctx.window.mode.get_glutin_fullscreen_type() != window.window().fullscreen() {
                            let fullscreen_type = ctx.window.mode.get_glutin_fullscreen_type();
                            let cursor_visible = ctx.window.mode.should_display_mouse_cursor();

                            window.window().set_fullscreen(fullscreen_type);
                            window.window().set_cursor_visible(cursor_visible);
                        }
                    }

                    if let Err(err) = game.update(&mut ctx) {
                        log::error!("Update loop returned an error: {}", err);
                        *control_flow = ControlFlow::Exit;
                        return;
                    }

                    #[cfg(target_os = "android")]
                    {
                        match get_insets() {
                            Ok(insets) => {
                                if ctx.viewport.raw_insets != insets {
                                    ctx.viewport.raw_insets = insets;
                                    ctx.viewport.recompute();
                                }
                            }
                            Err(e) => {
                                log::error!("Failed to update insets: {}", e);
                            }
                        }

                        if let Err(err) = game.draw(ctx) {
                            log::error!("Failed to draw frame: {}", err);
                        }
                    }
                }
                _ => (),
            }
        });
    }

    fn new_renderer(&self) -> GameResult<Box<dyn BackendRenderer>> {
        struct GlutinGLPlatform(Refs);

        impl GLPlatformFunctions for GlutinGLPlatform {
            fn get_proc_address(&self, name: &str) -> *const c_void {
                let window = self.0.borrow();
                if let Some(window) = window.as_ref() {
                    window.get_proc_address(name)
                } else {
                    std::ptr::null()
                }
            }

            fn swap_buffers(&self) {
                let window = self.0.borrow();
                if let Some(window) = window.as_ref() {
                    let _ = window.swap_buffers();
                }
            }

            fn set_swap_mode(&self, mode: super::graphics::SwapMode) {
                // Not supported by glutin rn
                let _ = mode;
            }

            fn get_context_type(&self) -> GLContextType {
                let window = self.0.borrow();
                let window = window.as_ref().expect("get_context_type called before context is available");
                match window.get_api() {
                    Api::OpenGl => GLContextType::DesktopGL3,
                    Api::OpenGlEs => GLContextType::GLES3,
                    Api::WebGl => GLContextType::GLES3, // TODO
                }
            }
        }

        let platform = Box::new(GlutinGLPlatform(self.refs.clone()));

        Ok(Box::new(OpenGLRenderer::new(platform)))
    }

    fn new_audio(&self) -> GameResult<Box<dyn BackendAudio>> {
        crate::framework::sound::cpal_impl::new_audio()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

fn conv_keycode(code: VirtualKeyCode) -> Option<ScanCode> {
    match code {
        VirtualKeyCode::Key1 => Some(ScanCode::Key1),
        VirtualKeyCode::Key2 => Some(ScanCode::Key2),
        VirtualKeyCode::Key3 => Some(ScanCode::Key3),
        VirtualKeyCode::Key4 => Some(ScanCode::Key4),
        VirtualKeyCode::Key5 => Some(ScanCode::Key5),
        VirtualKeyCode::Key6 => Some(ScanCode::Key6),
        VirtualKeyCode::Key7 => Some(ScanCode::Key7),
        VirtualKeyCode::Key8 => Some(ScanCode::Key8),
        VirtualKeyCode::Key9 => Some(ScanCode::Key9),
        VirtualKeyCode::Key0 => Some(ScanCode::Key0),
        VirtualKeyCode::A => Some(ScanCode::A),
        VirtualKeyCode::B => Some(ScanCode::B),
        VirtualKeyCode::C => Some(ScanCode::C),
        VirtualKeyCode::D => Some(ScanCode::D),
        VirtualKeyCode::E => Some(ScanCode::E),
        VirtualKeyCode::F => Some(ScanCode::F),
        VirtualKeyCode::G => Some(ScanCode::G),
        VirtualKeyCode::H => Some(ScanCode::H),
        VirtualKeyCode::I => Some(ScanCode::I),
        VirtualKeyCode::J => Some(ScanCode::J),
        VirtualKeyCode::K => Some(ScanCode::K),
        VirtualKeyCode::L => Some(ScanCode::L),
        VirtualKeyCode::M => Some(ScanCode::M),
        VirtualKeyCode::N => Some(ScanCode::N),
        VirtualKeyCode::O => Some(ScanCode::O),
        VirtualKeyCode::P => Some(ScanCode::P),
        VirtualKeyCode::Q => Some(ScanCode::Q),
        VirtualKeyCode::R => Some(ScanCode::R),
        VirtualKeyCode::S => Some(ScanCode::S),
        VirtualKeyCode::T => Some(ScanCode::T),
        VirtualKeyCode::U => Some(ScanCode::U),
        VirtualKeyCode::V => Some(ScanCode::V),
        VirtualKeyCode::W => Some(ScanCode::W),
        VirtualKeyCode::X => Some(ScanCode::X),
        VirtualKeyCode::Y => Some(ScanCode::Y),
        VirtualKeyCode::Z => Some(ScanCode::Z),
        VirtualKeyCode::Escape => Some(ScanCode::Escape),
        VirtualKeyCode::F1 => Some(ScanCode::F1),
        VirtualKeyCode::F2 => Some(ScanCode::F2),
        VirtualKeyCode::F3 => Some(ScanCode::F3),
        VirtualKeyCode::F4 => Some(ScanCode::F4),
        VirtualKeyCode::F5 => Some(ScanCode::F5),
        VirtualKeyCode::F6 => Some(ScanCode::F6),
        VirtualKeyCode::F7 => Some(ScanCode::F7),
        VirtualKeyCode::F8 => Some(ScanCode::F8),
        VirtualKeyCode::F9 => Some(ScanCode::F9),
        VirtualKeyCode::F10 => Some(ScanCode::F10),
        VirtualKeyCode::F11 => Some(ScanCode::F11),
        VirtualKeyCode::F12 => Some(ScanCode::F12),
        VirtualKeyCode::F13 => Some(ScanCode::F13),
        VirtualKeyCode::F14 => Some(ScanCode::F14),
        VirtualKeyCode::F15 => Some(ScanCode::F15),
        VirtualKeyCode::F16 => Some(ScanCode::F16),
        VirtualKeyCode::F17 => Some(ScanCode::F17),
        VirtualKeyCode::F18 => Some(ScanCode::F18),
        VirtualKeyCode::F19 => Some(ScanCode::F19),
        VirtualKeyCode::F20 => Some(ScanCode::F20),
        VirtualKeyCode::F21 => Some(ScanCode::F21),
        VirtualKeyCode::F22 => Some(ScanCode::F22),
        VirtualKeyCode::F23 => Some(ScanCode::F23),
        VirtualKeyCode::F24 => Some(ScanCode::F24),
        VirtualKeyCode::Snapshot => Some(ScanCode::Snapshot),
        VirtualKeyCode::Scroll => Some(ScanCode::Scroll),
        VirtualKeyCode::Pause => Some(ScanCode::Pause),
        VirtualKeyCode::Insert => Some(ScanCode::Insert),
        VirtualKeyCode::Home => Some(ScanCode::Home),
        VirtualKeyCode::Delete => Some(ScanCode::Delete),
        VirtualKeyCode::End => Some(ScanCode::End),
        VirtualKeyCode::PageDown => Some(ScanCode::PageDown),
        VirtualKeyCode::PageUp => Some(ScanCode::PageUp),
        VirtualKeyCode::Left => Some(ScanCode::Left),
        VirtualKeyCode::Up => Some(ScanCode::Up),
        VirtualKeyCode::Right => Some(ScanCode::Right),
        VirtualKeyCode::Down => Some(ScanCode::Down),
        VirtualKeyCode::Back => Some(ScanCode::Back),
        VirtualKeyCode::Return => Some(ScanCode::Return),
        VirtualKeyCode::Space => Some(ScanCode::Space),
        VirtualKeyCode::Compose => Some(ScanCode::Compose),
        VirtualKeyCode::Caret => Some(ScanCode::Caret),
        VirtualKeyCode::Numlock => Some(ScanCode::Numlock),
        VirtualKeyCode::Numpad0 => Some(ScanCode::Numpad0),
        VirtualKeyCode::Numpad1 => Some(ScanCode::Numpad1),
        VirtualKeyCode::Numpad2 => Some(ScanCode::Numpad2),
        VirtualKeyCode::Numpad3 => Some(ScanCode::Numpad3),
        VirtualKeyCode::Numpad4 => Some(ScanCode::Numpad4),
        VirtualKeyCode::Numpad5 => Some(ScanCode::Numpad5),
        VirtualKeyCode::Numpad6 => Some(ScanCode::Numpad6),
        VirtualKeyCode::Numpad7 => Some(ScanCode::Numpad7),
        VirtualKeyCode::Numpad8 => Some(ScanCode::Numpad8),
        VirtualKeyCode::Numpad9 => Some(ScanCode::Numpad9),
        VirtualKeyCode::NumpadAdd => Some(ScanCode::NumpadAdd),
        VirtualKeyCode::NumpadDivide => Some(ScanCode::NumpadDivide),
        VirtualKeyCode::NumpadDecimal => Some(ScanCode::NumpadDecimal),
        VirtualKeyCode::NumpadComma => Some(ScanCode::NumpadComma),
        VirtualKeyCode::NumpadEnter => Some(ScanCode::NumpadEnter),
        VirtualKeyCode::NumpadEquals => Some(ScanCode::NumpadEquals),
        VirtualKeyCode::NumpadMultiply => Some(ScanCode::NumpadMultiply),
        VirtualKeyCode::NumpadSubtract => Some(ScanCode::NumpadSubtract),
        VirtualKeyCode::AbntC1 => Some(ScanCode::AbntC1),
        VirtualKeyCode::AbntC2 => Some(ScanCode::AbntC2),
        VirtualKeyCode::Apostrophe => Some(ScanCode::Apostrophe),
        VirtualKeyCode::Apps => Some(ScanCode::Apps),
        VirtualKeyCode::Asterisk => Some(ScanCode::Asterisk),
        VirtualKeyCode::At => Some(ScanCode::At),
        VirtualKeyCode::Ax => Some(ScanCode::Ax),
        VirtualKeyCode::Backslash => Some(ScanCode::Backslash),
        VirtualKeyCode::Calculator => Some(ScanCode::Calculator),
        VirtualKeyCode::Capital => Some(ScanCode::Capital),
        VirtualKeyCode::Colon => Some(ScanCode::Colon),
        VirtualKeyCode::Comma => Some(ScanCode::Comma),
        VirtualKeyCode::Convert => Some(ScanCode::Convert),
        VirtualKeyCode::Equals => Some(ScanCode::Equals),
        VirtualKeyCode::Grave => Some(ScanCode::Grave),
        VirtualKeyCode::Kana => Some(ScanCode::Kana),
        VirtualKeyCode::Kanji => Some(ScanCode::Kanji),
        VirtualKeyCode::LAlt => Some(ScanCode::LAlt),
        VirtualKeyCode::LBracket => Some(ScanCode::LBracket),
        VirtualKeyCode::LControl => Some(ScanCode::LControl),
        VirtualKeyCode::LShift => Some(ScanCode::LShift),
        VirtualKeyCode::LWin => Some(ScanCode::LWin),
        VirtualKeyCode::Mail => Some(ScanCode::Mail),
        VirtualKeyCode::MediaSelect => Some(ScanCode::MediaSelect),
        VirtualKeyCode::MediaStop => Some(ScanCode::MediaStop),
        VirtualKeyCode::Minus => Some(ScanCode::Minus),
        VirtualKeyCode::Mute => Some(ScanCode::Mute),
        VirtualKeyCode::MyComputer => Some(ScanCode::MyComputer),
        VirtualKeyCode::NavigateForward => Some(ScanCode::NavigateForward),
        VirtualKeyCode::NavigateBackward => Some(ScanCode::NavigateBackward),
        VirtualKeyCode::NextTrack => Some(ScanCode::NextTrack),
        VirtualKeyCode::NoConvert => Some(ScanCode::NoConvert),
        VirtualKeyCode::OEM102 => Some(ScanCode::OEM102),
        VirtualKeyCode::Period => Some(ScanCode::Period),
        VirtualKeyCode::PlayPause => Some(ScanCode::PlayPause),
        VirtualKeyCode::Plus => Some(ScanCode::Plus),
        VirtualKeyCode::Power => Some(ScanCode::Power),
        VirtualKeyCode::PrevTrack => Some(ScanCode::PrevTrack),
        VirtualKeyCode::RAlt => Some(ScanCode::RAlt),
        VirtualKeyCode::RBracket => Some(ScanCode::RBracket),
        VirtualKeyCode::RControl => Some(ScanCode::RControl),
        VirtualKeyCode::RShift => Some(ScanCode::RShift),
        VirtualKeyCode::RWin => Some(ScanCode::RWin),
        VirtualKeyCode::Semicolon => Some(ScanCode::Semicolon),
        VirtualKeyCode::Slash => Some(ScanCode::Slash),
        VirtualKeyCode::Sleep => Some(ScanCode::Sleep),
        VirtualKeyCode::Stop => Some(ScanCode::Stop),
        VirtualKeyCode::Sysrq => Some(ScanCode::Sysrq),
        VirtualKeyCode::Tab => Some(ScanCode::Tab),
        VirtualKeyCode::Underline => Some(ScanCode::Underline),
        VirtualKeyCode::Unlabeled => Some(ScanCode::Unlabeled),
        VirtualKeyCode::VolumeDown => Some(ScanCode::VolumeDown),
        VirtualKeyCode::VolumeUp => Some(ScanCode::VolumeUp),
        VirtualKeyCode::Wake => Some(ScanCode::Wake),
        VirtualKeyCode::WebBack => Some(ScanCode::WebBack),
        VirtualKeyCode::WebFavorites => Some(ScanCode::WebFavorites),
        VirtualKeyCode::WebForward => Some(ScanCode::WebForward),
        VirtualKeyCode::WebHome => Some(ScanCode::WebHome),
        VirtualKeyCode::WebRefresh => Some(ScanCode::WebRefresh),
        VirtualKeyCode::WebSearch => Some(ScanCode::WebSearch),
        VirtualKeyCode::WebStop => Some(ScanCode::WebStop),
        VirtualKeyCode::Yen => Some(ScanCode::Yen),
        VirtualKeyCode::Copy => Some(ScanCode::Copy),
        VirtualKeyCode::Paste => Some(ScanCode::Paste),
        VirtualKeyCode::Cut => Some(ScanCode::Cut),
    }
}
