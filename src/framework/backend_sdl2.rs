use core::mem;
use std::any::Any;
use std::cell::{RefCell, UnsafeCell};
use std::ffi::c_void;
use std::io::Read;
use std::ops::Deref;
use std::pin::Pin;
use std::ptr::{null, null_mut};
use std::rc::Rc;
use std::time::{Duration, Instant};
use std::vec::Vec;

use sdl2::controller::GameController;
use sdl2::event::{Event, WindowEvent};
use sdl2::keyboard::Scancode;
use sdl2::mouse::{Cursor, MouseButton as Sdl2MouseButton, SystemCursor};
use sdl2::pixels::PixelFormatEnum;
use sdl2::render::{Texture, TextureCreator, TextureQuery, WindowCanvas};
use sdl2::rwops::RWops;
use sdl2::surface::Surface;
use sdl2::video::{FullscreenType, GLProfile, Window, WindowContext, WindowPos};
use sdl2::{controller, keyboard, pixels, EventPump, GameControllerSubsystem, Sdl, VideoSubsystem};

use super::backend::{
    Backend, BackendAudio, BackendCallbacks, BackendEventLoop, BackendGamepad, BackendRenderer,
    DeviceFormFactor, WindowDisplay, WindowParams,
};
use super::clipboard::{ClipboardBackend, ClipboardContext};
use super::context::Context;
use super::error::{GameError, GameResult};
use super::filesystem;
use super::gamepad::{Axis, Button, GamepadType};
use super::graphics::SwapMode;
use super::input::MouseButton;
use super::keyboard::ScanCode;
use crate::game::shared_game_state::WindowMode;
use crate::game::Game;
use crate::input::touch_controls::TouchEvent;

fn handle_err_impl(result: GameResult, shutdown_requested: &mut bool) {
    if let Err(e) = result {
        log::error!("{}", e);
        *shutdown_requested = true;
    }
}

trait WindowModeExt {
    fn get_sdl2_fullscreen_type(&self) -> sdl2::video::FullscreenType;
}

impl WindowModeExt for WindowMode {
    fn get_sdl2_fullscreen_type(&self) -> sdl2::video::FullscreenType {
        match self {
            WindowMode::Windowed => sdl2::video::FullscreenType::Off,
            WindowMode::Fullscreen => sdl2::video::FullscreenType::Desktop,
        }
    }
}

pub struct SDL2Backend {
    context: Sdl,
}

impl SDL2Backend {
    pub fn new(window_params: WindowParams) -> GameResult<Box<dyn Backend>> {
        sdl2::hint::set("SDL_JOYSTICK_THREAD", "1");
        // only have input when canvas is focused
        #[cfg(target_os = "emscripten")]
        sdl2::hint::set("SDL_EMSCRIPTEN_KEYBOARD_ELEMENT", "#canvas");

        let context = sdl2::init().map_err(GameError::WindowError)?;

        let backend = SDL2Backend { context };

        Ok(Box::new(backend))
    }
}

impl Backend for SDL2Backend {
    fn create_event_loop(&self, ctx: &Context) -> GameResult<Box<dyn BackendEventLoop>> {
        SDL2EventLoop::new(&self.context, ctx)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

pub(crate) enum WindowOrCanvas {
    None,
    Win(Window),
    Canvas(WindowCanvas, TextureCreator<WindowContext>),
}

impl Default for WindowOrCanvas {
    fn default() -> Self {
        WindowOrCanvas::None
    }
}

impl WindowOrCanvas {
    #[inline]
    pub fn window(&self) -> &Window {
        match self {
            WindowOrCanvas::Win(ref window) => window,
            WindowOrCanvas::Canvas(ref canvas, _) => canvas.window(),
            _ => unsafe {
                std::hint::unreachable_unchecked();
            },
        }
    }

    #[inline]
    pub fn window_mut(&mut self) -> &mut Window {
        match self {
            WindowOrCanvas::Win(ref mut window) => window,
            WindowOrCanvas::Canvas(ref mut canvas, _) => canvas.window_mut(),
            _ => unsafe {
                std::hint::unreachable_unchecked();
            },
        }
    }

    #[inline]
    pub fn canvas(&mut self) -> &mut WindowCanvas {
        match self {
            WindowOrCanvas::Canvas(ref mut canvas, _) => canvas,
            _ => unsafe {
                std::hint::unreachable_unchecked();
            },
        }
    }

    #[inline]
    pub fn texture_creator(&mut self) -> &mut TextureCreator<WindowContext> {
        match self {
            WindowOrCanvas::Canvas(_, ref mut texture_creator) => texture_creator,
            _ => unsafe {
                std::hint::unreachable_unchecked();
            },
        }
    }

    pub fn make_canvas(self) -> GameResult<WindowOrCanvas> {
        if let WindowOrCanvas::Win(window) = self {
            let canvas = window.into_canvas().build().map_err(|e| GameError::RenderError(e.to_string()))?;

            let texture_creator = canvas.texture_creator();

            Ok(WindowOrCanvas::Canvas(canvas, texture_creator))
        } else {
            Ok(self)
        }
    }
}

struct SDL2EventLoop {
    event_pump: EventPump,
    refs: Rc<RefCell<SDL2Context>>,
    #[cfg(target_os = "emscripten")]
    page_fullscreen: bool,
}

pub(crate) struct SDL2Context {
    pub(crate) video: VideoSubsystem,
    pub(crate) window: WindowOrCanvas,
    pub(crate) gl_context: Option<sdl2::video::GLContext>,
    pub(crate) blend_mode: sdl2::render::BlendMode,
    pub(crate) fullscreen_type: sdl2::video::FullscreenType,
    pub(crate) game_controller: GameControllerSubsystem,
    pub(crate) preferred_renderer: Option<String>,
}

impl SDL2EventLoop {
    pub fn new(sdl: &Sdl, ctx: &Context) -> GameResult<Box<dyn BackendEventLoop>> {
        let event_pump = sdl.event_pump().map_err(GameError::WindowError)?;
        let video = sdl.video().map_err(GameError::WindowError)?;

        let game_controller = sdl.game_controller().map_err(GameError::GamepadError)?;
        let mut controller_mappings = filesystem::open(ctx, "/builtin/gamecontrollerdb.txt")?;
        game_controller.load_mappings_from_read(&mut controller_mappings).unwrap();

        #[cfg(target_os = "emscripten")]
        let (win_w, win_h): (u32, u32) = (1, 1);
        #[cfg(not(target_os = "emscripten"))]
        let (win_w, win_h): (u32, u32) = (ctx.window.size_hint.0 as _, ctx.window.size_hint.1 as _);

        let mut win_builder = video.window("Cave Story (doukutsu-rs)", win_w, win_h);
        win_builder.position_centered();
        win_builder.allow_highdpi();
        #[cfg(not(target_os = "android"))]
        win_builder.resizable();

        if cfg!(not(target_os = "emscripten")) && ctx.window.mode.is_fullscreen() {
            win_builder.fullscreen_desktop();
        }

        #[cfg(feature = "render-opengl")]
        win_builder.opengl();

        #[allow(unused_mut)]
        let mut window = win_builder.build().map_err(|e| GameError::WindowError(e.to_string()))?;
        #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "android", target_os = "horizon", target_os = "emscripten")))]
        {
            let mut file = filesystem::open(&ctx, "/builtin/icon.bmp").unwrap();
            let mut buf: Vec<u8> = Vec::new();
            file.read_to_end(&mut buf)?;

            let mut rwops = RWops::from_bytes(buf.as_slice()).unwrap();
            let icon = Surface::load_bmp_rw(&mut rwops).unwrap();

            window.set_icon(icon);
        }

        // Move window to the latest used display.
        let target_display_idx = Self::window_display_idx(window.subsystem(), &ctx.window.display);
        let current_display_idx = window.display_index().unwrap_or(0);
        log::debug!("Display idx (current -> target): {current_display_idx} -> {target_display_idx}");

        if target_display_idx as i32 != current_display_idx {
            if let Ok(bounds) = window.subsystem().display_bounds(target_display_idx as i32) {
                let (width, height) = window.size();

                let mut window_bounds = sdl2::rect::Rect::new(bounds.x(), bounds.y(), width, height);
                window_bounds.center_on(bounds.center());

                // HACK: the Fullscreen::Desktop mode is binded to the primary display,
                // so we temporary disable the fullscreen mode of the window to change its position.
                let fullscreen_state = window.fullscreen_state();
                window.set_fullscreen(FullscreenType::Off);
                window.set_position(
                    WindowPos::Positioned(window_bounds.x()),
                    WindowPos::Positioned(window_bounds.y()),
                );
                // If we dont't restore the fullscreen state, it will be restored later in the `handle_event` function,
                // however, in that case, the window would remain in an incorrect state for a longer period of time,
                // which is pretty bad UX
                window.set_fullscreen(fullscreen_state);
            } else {
                log::warn!("Failed to obtain bounds for display {:#}", WindowDisplay::Idx(target_display_idx));
            }
        }

        // Disable non-latin IME (fix stuck)
        window.subsystem().text_input().stop();

        // Translate the legacy env var into an explicit picker preference so
        // the existing user-facing knob keeps working.
        let preferred_renderer = ctx.preferred_renderer.clone().or_else(|| {
            match std::env::var("CAVESTORY_NO_OPENGL") {
                Ok(ref v) if v == "1" => Some("sdl2".to_owned()),
                _ => None,
            }
        });

        let event_loop = SDL2EventLoop {
            event_pump,
            #[cfg(target_os = "emscripten")]
            page_fullscreen: false,
            refs: Rc::new(RefCell::new(SDL2Context {
                video,
                window: WindowOrCanvas::Win(window),
                gl_context: None,
                blend_mode: sdl2::render::BlendMode::Blend,
                fullscreen_type: sdl2::video::FullscreenType::Off,
                game_controller,
                preferred_renderer,
            })),
        };

        Ok(Box::new(event_loop))
    }

    fn window_display(&self) -> WindowDisplay {
        let refs = self.refs.borrow();
        let idx = refs.window.window().display_index().unwrap_or(0);

        if idx == 0 {
            return WindowDisplay::Primary;
        }

        WindowDisplay::Idx(idx as u16)
    }

    fn window_display_idx(video: &VideoSubsystem, display: &WindowDisplay) -> u16 {
        match display {
            WindowDisplay::Primary => 0,
            WindowDisplay::Idx(idx) => *idx,
            WindowDisplay::Name(name) => (0..video.num_video_displays().unwrap_or(1).max(1))
                .rfind(|&i| video.display_name(i).is_ok_and(|display_name| display_name.eq(name)))
                .unwrap_or(0) as u16,
        }
    }

    fn set_seamless_titlebar(&mut self, enabled: bool) {
        // #[cfg(target_os = "macos")]
        #[cfg(any())] // buggy, disable for now.
        #[allow(non_upper_case_globals)]
        unsafe {
            use objc2::ffi::*;
            use objc2::*;

            const NSWindowTitleVisible: i32 = 0;
            const NSWindowTitleHidden: i32 = 1;
            const NSWindowStyleMaskFullSizeContentView: u32 = 1 << 15;

            // safety: fields are initialized by SDL_GetWindowWMInfo
            let mut winfo: sdl2_sys::SDL_SysWMinfo = mem::MaybeUninit::zeroed().assume_init();
            winfo.version.major = sdl2_sys::SDL_MAJOR_VERSION as _;
            winfo.version.minor = sdl2_sys::SDL_MINOR_VERSION as _;
            winfo.version.patch = sdl2_sys::SDL_PATCHLEVEL as _;

            let mut whandle = self.refs.deref().borrow().window.window().raw();

            if sdl2_sys::SDL_GetWindowWMInfo(whandle, &mut winfo as *mut _) != sdl2_sys::SDL_bool::SDL_FALSE {
                let window = winfo.info.x11.display as *mut objc2::runtime::AnyObject;

                if enabled {
                    let _: () = msg_send![window, setTitlebarAppearsTransparent:YES];
                    let _: () = msg_send![window, setTitleVisibility:NSWindowTitleHidden];
                } else {
                    let _: () = msg_send![window, setTitlebarAppearsTransparent:NO];
                    let _: () = msg_send![window, setTitleVisibility:NSWindowTitleVisible];
                }

                let mut style_mask: u32 = msg_send![window, styleMask];

                if enabled {
                    style_mask |= NSWindowStyleMaskFullSizeContentView;
                } else {
                    style_mask &= !NSWindowStyleMaskFullSizeContentView;
                }

                let _: () = msg_send![window, setStyleMask: style_mask];
            }
        }

        let _ = enabled;
    }

    #[cfg(target_os = "emscripten")]
    fn fullscreen_update(&mut self, ctx: &mut Context, game: &mut Game) {
        use crate::framework::web;

        if let Some(on) = web::take_fullscreen() {
            self.page_fullscreen = on;
            ctx.window.mode = if on { WindowMode::Fullscreen } else { WindowMode::Windowed };
            let _ = game.on_fullscreen_state_changed(ctx, ctx.window.mode);
        } else if ctx.window.mode.is_fullscreen() != self.page_fullscreen {
            self.page_fullscreen = ctx.window.mode.is_fullscreen();
            web::set_fullscreen(self.page_fullscreen);
        }
    }

    #[cfg(not(target_os = "emscripten"))]
    fn fullscreen_update(&self, ctx: &mut Context, game: &mut Game) {
        let mut refs = self.refs.borrow_mut();
        let window = refs.window.window_mut();
        let requested_fullscreen_type = ctx.window.mode.get_sdl2_fullscreen_type();
        let current_fullscreen_type = window.fullscreen_state();

        if requested_fullscreen_type != current_fullscreen_type {
            let show_cursor = ctx.window.mode.should_display_mouse_cursor();

            #[cfg(target_os = "macos")]
            let show_cursor = true; // always display it on macOS

            window.set_fullscreen(requested_fullscreen_type);
            window.subsystem().sdl().mouse().show_cursor(show_cursor);

            let _ = game.on_fullscreen_state_changed(ctx, ctx.window.mode);
        }
    }

    /// Pull the current physical window size + DPI from SDL2 and sync them
    /// onto `Viewport`. If nothing changed, skip the `on_resize` to avoid
    /// spurious canvas texture reallocations when SDL2 also happens to post
    /// a redundant `SizeChanged` right after an explicit refresh.
    fn refresh_viewport_metrics(ctx: &mut Context, game: &mut Game, refs: &Rc<RefCell<SDL2Context>>) {
        let (dw, dh, lw, lh, refresh_mhz) = {
            let r = refs.borrow();
            let w = r.window.window();
            let (dw, dh) = w.drawable_size();
            let (lw, lh) = w.size();
            let refresh_mhz = w
                .display_index()
                .ok()
                .and_then(|idx| r.video.current_display_mode(idx).ok())
                .map(|m| m.refresh_rate)
                .filter(|hz| *hz > 0)
                .map(|hz| (hz as u32).saturating_mul(1000));
            (dw, dh, lw, lh, refresh_mhz)
        };

        let new_size = (dw.max(1), dh.max(1));
        let new_dpi = (dw as f32 / lw.max(1) as f32, dh as f32 / lh.max(1) as f32);

        if ctx.viewport.window_size == new_size
            && ctx.viewport.dpi_scale == new_dpi
            && ctx.viewport.refresh_rate_mhz == refresh_mhz
        {
            return;
        }

        ctx.viewport.window_size = new_size;
        ctx.viewport.dpi_scale = new_dpi;
        ctx.viewport.refresh_rate_mhz = refresh_mhz;
        let _ = game.on_resize(ctx);
    }

    fn handle_event(event: Event, ctx: &mut Context, game: &mut Game, refs: &Rc<RefCell<SDL2Context>>) {
        macro_rules! handle_err {
            (
                $result:expr
            ) => {
                handle_err_impl($result, &mut ctx.shutdown_requested);
            };
        }

        match event {
            Event::Quit { .. } => {
                ctx.shutdown_requested = true;
            }
            Event::Window { win_event, .. } => match win_event {
                WindowEvent::FocusGained | WindowEvent::Shown => {
                    game.on_focus_gained(ctx);
                }
                WindowEvent::FocusLost | WindowEvent::Hidden => {
                    game.on_focus_lost(ctx);
                }
                WindowEvent::SizeChanged(_, _) => {
                    Self::refresh_viewport_metrics(ctx, game, refs);
                }
                WindowEvent::DisplayChanged(display_idx) => {
                    log::debug!("Display has changed to idx={display_idx}");

                    let display = if display_idx > 0 {
                        let idx = display_idx.try_into().unwrap();
                        refs
                            .borrow()
                            .video
                            .display_name(display_idx)
                            .map(WindowDisplay::Name)
                            .unwrap_or(WindowDisplay::Idx(idx))
                    } else {
                        WindowDisplay::Primary
                    };

                    let old_display = &ctx.window.display;
                    if old_display != &display {
                        ctx.window.display = display.clone();
                        game.state.get_mut().settings.window_display = display;
                        let _ = game.state.get_mut().settings.save(ctx);
                    }
                }
                _ => {}
            },
            Event::KeyDown { scancode: Some(scancode), repeat, keymod, .. } => {
                if let Some(drs_scan) = conv_scancode(scancode) {
                    ctx.input.on_key(&mut ctx.keyboard_context, drs_scan, true);
                    if !repeat {
                        handle_err!(game.on_key_down(ctx, drs_scan));
                        if !ctx.input.want_capture_keyboard
                            && keymod.intersects(keyboard::Mod::RALTMOD | keyboard::Mod::LALTMOD)
                            && drs_scan == ScanCode::Return
                        {
                            let new_mode = match ctx.window.mode {
                                WindowMode::Windowed => WindowMode::Fullscreen,
                                WindowMode::Fullscreen => WindowMode::Windowed,
                            };
                            ctx.window.mode = new_mode;
                        }
                    }
                }
            }
            Event::KeyUp { scancode: Some(scancode), .. } => {
                if let Some(drs_scan) = conv_scancode(scancode) {
                    ctx.input.on_key(&mut ctx.keyboard_context, drs_scan, false);
                    handle_err!(game.on_key_up(ctx, drs_scan));
                }
            }
            Event::TextInput { text, .. } => {
                ctx.input.on_text(&text);
            }
            Event::MouseMotion { x, y, .. } => {
                let (px, py) = ctx.viewport.logical_to_physical(x as f32, y as f32);
                let (ox, oy) = ctx.viewport.window_to_overlay(px, py);
                ctx.input.on_mouse_move(ox, oy);
            }
            Event::MouseButtonDown { mouse_btn, .. } => {
                if let Some(btn) = conv_mouse_button(mouse_btn) {
                    ctx.input.on_mouse_button(btn, true);
                }
            }
            Event::MouseButtonUp { mouse_btn, .. } => {
                if let Some(btn) = conv_mouse_button(mouse_btn) {
                    ctx.input.on_mouse_button(btn, false);
                }
            }
            Event::MouseWheel { precise_x, precise_y, .. } => {
                ctx.input.on_mouse_wheel(precise_x, precise_y);
            }
            Event::JoyDeviceAdded { which, .. } => {
                let game_controller = &refs.borrow().game_controller;

                if game_controller.is_game_controller(which) {
                    let controller = game_controller.open(which).unwrap();
                    let id = controller.instance_id();

                    log::info!("Connected gamepad: {} (ID: {})", controller.name(), id);

                    let axis_sensitivity = game.state.get_mut().settings.get_gamepad_axis_sensitivity(which);
                    ctx.gamepad_context.add_gamepad(SDL2Gamepad::new(controller), axis_sensitivity);

                    unsafe {
                        let controller_type =
                            get_game_controller_type(sdl2_sys::SDL_GameControllerTypeForIndex(id as _));
                        ctx.gamepad_context.set_gamepad_type(id, controller_type);
                    }
                }
            }
            Event::ControllerDeviceRemoved { which, .. } => {
                let game_controller = &refs.borrow().game_controller;
                log::info!("Disconnected gamepad with ID {}", which);
                ctx.gamepad_context.remove_gamepad(which);
            }
            Event::ControllerAxisMotion { which, axis, value, .. } => {
                if let Some(drs_axis) = conv_gamepad_axis(axis) {
                    let new_value = (value as f64) / i16::MAX as f64;
                    ctx.gamepad_context.set_axis_value(which, drs_axis, new_value);
                    ctx.gamepad_context.update_axes(which);
                }
            }
            Event::ControllerButtonDown { which, button, .. } => {
                if let Some(drs_button) = conv_gamepad_button(button) {
                    ctx.gamepad_context.set_button(which, drs_button, true);
                }
            }
            Event::ControllerButtonUp { which, button, .. } => {
                if let Some(drs_button) = conv_gamepad_button(button) {
                    ctx.gamepad_context.set_button(which, drs_button, false);
                }
            }
            Event::FingerDown { finger_id, x, y, .. } => {
                let state = game.state.get_mut();
                // SDL2 normalizes finger coords to [0,1] of window logical size.
                // Scale by physical window_size to get physical pixels.
                let px = x * ctx.viewport.window_size.0 as f32;
                let py = y * ctx.viewport.window_size.1 as f32;
                let (cx, cy) = ctx.viewport.window_to_canvas(px, py);
                let is_primary = state.touch_controls.points.is_empty();
                state.touch_controls.apply_event(TouchEvent::Down { id: finger_id as u64, x: cx as f64, y: cy as f64 });
                let (ox, oy) = ctx.viewport.window_to_overlay(px, py);
                ctx.input.on_overlay_touch_down(ox, oy, is_primary);
            }
            Event::FingerMotion { finger_id, x, y, .. } => {
                let state = game.state.get_mut();
                let px = x * ctx.viewport.window_size.0 as f32;
                let py = y * ctx.viewport.window_size.1 as f32;
                let (cx, cy) = ctx.viewport.window_to_canvas(px, py);
                let is_primary = state.touch_controls.points.first().map(|p| p.id) == Some(finger_id as u64);
                state.touch_controls.apply_event(TouchEvent::Move { id: finger_id as u64, x: cx as f64, y: cy as f64 });
                let (ox, oy) = ctx.viewport.window_to_overlay(px, py);
                ctx.input.on_overlay_touch_move(ox, oy, is_primary);
            }
            Event::FingerUp { finger_id, .. } => {
                let state = game.state.get_mut();
                state.touch_controls.apply_event(TouchEvent::Up { id: finger_id as u64 });
                let last_finger = state.touch_controls.points.is_empty();
                ctx.input.on_overlay_touch_up(last_finger);
            }
            _ => {}
        }
    }
}

#[cfg(target_os = "android")]
fn get_insets() -> GameResult<(f32, f32, f32, f32)> {
    unsafe {
        use jni::objects::JObject;
        use jni::JavaVM;

        let vm_ptr = ndk_context::android_context().vm().cast();
        let vm = JavaVM::from_raw(vm_ptr)?;
        let vm_env = vm.attach_current_thread()?;

        let class = vm_env.new_global_ref(JObject::from_raw(ndk_context::android_context().context().cast()))?;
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

/// Platform callbacks consumed by `OpenGLRenderer`. Lifted to module scope
/// so both the desktop-GL and GLES factories share a single implementation;
/// `get_context_type` reads back the live SDL profile mask, so a single
/// `SDL2GLPlatform` works regardless of which profile the picker landed on.
#[cfg(feature = "render-opengl")]
struct SDL2GLPlatform(Rc<RefCell<SDL2Context>>);

#[cfg(feature = "render-opengl")]
impl crate::framework::render::opengl_impl::GLPlatformFunctions for SDL2GLPlatform {
    fn get_proc_address(&self, name: &str) -> *const c_void {
        let refs = self.0.borrow();
        refs.video.gl_get_proc_address(name) as *const _
    }

    fn swap_buffers(&self) {
        let refs = self.0.borrow();
        refs.window.window().gl_swap_window();
    }

    fn set_swap_mode(&self, mode: SwapMode) {
        if cfg!(target_os = "emscripten") {
            return;
        }

        match mode {
            SwapMode::Immediate => unsafe {
                sdl2_sys::SDL_GL_SetSwapInterval(0);
            },
            SwapMode::VSync => unsafe {
                sdl2_sys::SDL_GL_SetSwapInterval(1);
            },
            SwapMode::Adaptive => unsafe {
                if sdl2_sys::SDL_GL_SetSwapInterval(-1) == -1 {
                    log::warn!("Failed to enable variable refresh rate, falling back to non-V-Sync.");
                    sdl2_sys::SDL_GL_SetSwapInterval(0);
                }
            },
        }
    }

    fn get_context_type(&self) -> crate::framework::render::opengl_impl::GLContextType {
        use crate::framework::render::opengl_impl::GLContextType;
        use sdl2_sys::{SDL_GLattr, SDL_GLprofile};

        let mut attributes = 0;
        let ok =
            unsafe { sdl2_sys::SDL_GL_GetAttribute(SDL_GLattr::SDL_GL_CONTEXT_PROFILE_MASK, &mut attributes) };

        if ok == 0 {
            if ((attributes as u32) & (SDL_GLprofile::SDL_GL_CONTEXT_PROFILE_ES as u32)) != 0 {
                GLContextType::GLES3
            } else {
                GLContextType::DesktopGL3
            }
        } else {
            GLContextType::Unknown
        }
    }
}

impl SDL2EventLoop {
    /// Create an OpenGL context with the given profile/version, make it
    /// current, stash it on the SDL2Context, and wrap an [`OpenGLRenderer`]
    /// around it. Caller-controlled profile lets the picker iterate through
    /// `(Core, GLES)` as separate candidates instead of doing in-band fallback.
    #[cfg(feature = "render-opengl")]
    fn try_create_gl_context_renderer(
        &self,
        profile: GLProfile,
        version: (u8, u8),
    ) -> GameResult<Box<dyn BackendRenderer>> {
        use crate::framework::render::opengl_impl::OpenGLRenderer;

        let mut refs = self.refs.borrow_mut();
        {
            let gl_attr = refs.video.gl_attr();
            gl_attr.set_context_profile(profile);
            gl_attr.set_context_version(version.0, version.1);
        }

        let gl_ctx = refs
            .window
            .window()
            .gl_create_context()
            .map_err(|e| GameError::RenderError(format!("gl_create_context failed: {}", e)))?;
        refs.window.window().gl_make_current(&gl_ctx).map_err(|e| GameError::RenderError(e.to_string()))?;
        refs.gl_context = Some(gl_ctx);
        drop(refs);

        let platform = Box::new(SDL2GLPlatform(self.refs.clone()));
        Ok(Box::new(OpenGLRenderer::new(platform)))
    }

    #[cfg(feature = "render-opengl")]
    fn try_create_opengl_desktop(&self) -> GameResult<Box<dyn BackendRenderer>> {
        self.try_create_gl_context_renderer(GLProfile::Core, (3, 2))
    }

    #[cfg(feature = "render-opengl")]
    fn try_create_opengl_es(&self) -> GameResult<Box<dyn BackendRenderer>> {
        self.try_create_gl_context_renderer(GLProfile::GLES, (3, 0))
    }

    fn try_create_sdl2_renderer(&self) -> GameResult<Box<dyn BackendRenderer>> {
        use crate::framework::render::sdl2_impl::SDL2Renderer;

        let mut refs = self.refs.borrow_mut();
        let window = std::mem::take(&mut refs.window);
        refs.window = window.make_canvas()?;
        Ok(Box::new(SDL2Renderer::new(self.refs.clone())))
    }
}

impl SDL2EventLoop {
    /// runs a single iteration of the main loop then returns false once the game should exit.
    /// Changed so that the loop tells the browser that its allowed to draw the picture and take input now. without the change the game would be unplayable atleast on WASM
    fn tick(&mut self, game: &mut Pin<Box<Game>>, ctx: &mut Pin<Box<Context>>) -> bool {
        macro_rules! handle_err {
            (
                $result:expr
            ) => {
                handle_err_impl($result, &mut ctx.shutdown_requested);
            };
        }

        for event in self.event_pump.poll_iter() {
            Self::handle_event(event, ctx, game, &self.refs);
        }

        if let Some(active) = ctx.input.consume_text_input_change() {
            let refs = self.refs.borrow();
            let ti = refs.video.text_input();
            if active {
                ti.start();
            } else {
                ti.stop();
            }
        }

        self.fullscreen_update(ctx, game);

        if ctx.shutdown_requested {
            log::info!("Shutting down...");
            return false;
        }

        if ctx.suspended {
            #[cfg(not(target_os = "emscripten"))]
            if let Some(event) = self.event_pump.wait_event_timeout(1) {
                Self::handle_event(event, ctx, game, &self.refs);
            }
            return true;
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
        }

        if let Some(requested) = ctx.pending_window_resize.take() {
            let resized = if cfg!(target_os = "emscripten") {
                false
            } else {
                let mut refs = self.refs.borrow_mut();
                let window = refs.window.window_mut();
                if window.fullscreen_state() == FullscreenType::Off {
                    let _ = window.set_size(requested.0.max(1), requested.1.max(1));
                    true
                } else {
                    false
                }
            };
            if resized {
                Self::refresh_viewport_metrics(ctx, game, &self.refs);
            }
        }

        handle_err!(game.update(ctx));
        handle_err!(game.draw(ctx));
        true
    }
}

impl BackendEventLoop for SDL2EventLoop {
    fn run(&mut self, mut game: Pin<Box<Game>>, mut ctx: Pin<Box<Context>>) {
        const IS_MOBILE: bool = cfg!(any(target_os = "android", target_os = "ios"));
        const IS_CONSOLE: bool = cfg!(any(target_os = "horizon"));

        // SDL has no API for this so we need to guess :)
        ctx.flags.set_supports_windowed_fullscreen(!IS_MOBILE && !IS_CONSOLE);
        // TODO: detect platforms without a touch screen (e.g. Android TV).
        // Maybe call `SDL_GetNumTouchDevices` directly from `sdl2_sys`?
        ctx.flags.set_has_touch_screen(IS_MOBILE);
        ctx.flags.set_supports_insets(cfg!(target_os = "android"));
        ctx.flags.set_form_factor(match (IS_MOBILE, IS_CONSOLE) {
            (true, _) => DeviceFormFactor::Mobile,
            (_, true) => DeviceFormFactor::Console,
            (false, false) => DeviceFormFactor::Computer,
        });

        Self::refresh_viewport_metrics(&mut ctx, &mut game, &self.refs);

        #[cfg(target_os = "emscripten")]
        {
            use crate::framework::web;

            struct LoopState {
                event_loop: *mut SDL2EventLoop,
                game: Pin<Box<Game>>,
                ctx: Pin<Box<Context>>,
            }

            unsafe extern "C" fn step(arg: *mut c_void) {
                let state = &mut *(arg as *mut LoopState);
                if !(*state.event_loop).tick(&mut state.game, &mut state.ctx) {
                    web::emscripten_cancel_main_loop();
                    web::exit();
                }
            }

            // Both the event loop and this state live for as long as the page does:
            // `simulate_infinite_loop` never returns to the caller.
            let state = Box::into_raw(Box::new(LoopState { event_loop: self as *mut _, game, ctx }));
            unsafe { web::emscripten_set_main_loop_arg(step, state as *mut c_void, 0, 1) };
        }

        #[cfg(not(target_os = "emscripten"))]
        while self.tick(&mut game, &mut ctx) {}
    }

    fn new_renderer(&self) -> GameResult<Box<dyn BackendRenderer>> {
        use crate::framework::backend::pick_renderer;

        let mut candidates: Vec<crate::framework::backend::RendererCandidate<Self>> = Vec::new();

        #[cfg(feature = "render-opengl")]
        {
            use crate::framework::render::opengl_impl::OpenGLRenderer;
            #[cfg(not(target_os = "emscripten"))]
            candidates.push((OpenGLRenderer::RENDERER_ID_GL, Self::try_create_opengl_desktop));
            candidates.push((OpenGLRenderer::RENDERER_ID_GLES, Self::try_create_opengl_es));
        }

        {
            use crate::framework::render::sdl2_impl::SDL2Renderer;
            candidates.push((SDL2Renderer::RENDERER_ID, Self::try_create_sdl2_renderer));
        }

        let preferred = self.refs.borrow().preferred_renderer.clone();
        pick_renderer(self, preferred.as_deref(), &candidates)
    }

    fn new_audio(&self) -> GameResult<Box<dyn BackendAudio>> {
        #[cfg(any(target_os = "haiku", target_os = "emscripten"))]
        { crate::framework::sound::sdl_impl::new_audio() }
        #[cfg(not(any(target_os = "haiku", target_os = "emscripten")))]
        { crate::framework::sound::cpal_impl::new_audio() }
    }

    fn create_clipboard(&self) -> Option<ClipboardContext> {
        let refs = self.refs.borrow();
        Some(ClipboardContext::new(Sdl2Clipboard { util: refs.video.clipboard() }))
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

fn get_game_controller_type(ctype: sdl2_sys::SDL_GameControllerType) -> GamepadType {
    match ctype as i32 {
        1 => GamepadType::Xbox360,
        2 => GamepadType::XboxOne,
        3 => GamepadType::PS3,
        4 => GamepadType::PS4,
        5 => GamepadType::NintendoSwitchPro,
        6 => GamepadType::Virtual,
        7 => GamepadType::PS5,
        8 => GamepadType::AmazonLuma,
        9 => GamepadType::GoogleStadia,
        10 => GamepadType::NVIDIAShield,
        11 => GamepadType::NintendoSwitchJoyConLeft,
        12 => GamepadType::NintendoSwitchJoyConRight,
        13 => GamepadType::NintendoSwitchJoyConPair,
        _ => GamepadType::Unknown,
    }
}

struct SDL2Gamepad {
    inner: GameController,
}

impl SDL2Gamepad {
    pub fn new(inner: GameController) -> Box<dyn BackendGamepad> {
        Box::new(SDL2Gamepad { inner })
    }
}

impl BackendGamepad for SDL2Gamepad {
    fn set_rumble(&mut self, low_freq: u16, high_freq: u16, duration_ms: u32) -> GameResult {
        let _ = self.inner.set_rumble(low_freq, high_freq, duration_ms);
        Ok(())
    }

    fn instance_id(&self) -> u32 {
        self.inner.instance_id()
    }
}

fn conv_mouse_button(btn: Sdl2MouseButton) -> Option<MouseButton> {
    match btn {
        Sdl2MouseButton::Left => Some(MouseButton::Left),
        Sdl2MouseButton::Right => Some(MouseButton::Right),
        Sdl2MouseButton::Middle => Some(MouseButton::Middle),
        Sdl2MouseButton::X1 => Some(MouseButton::Extra1),
        Sdl2MouseButton::X2 => Some(MouseButton::Extra2),
        Sdl2MouseButton::Unknown => None,
    }
}

fn conv_scancode(code: keyboard::Scancode) -> Option<ScanCode> {
    match code {
        Scancode::A => Some(ScanCode::A),
        Scancode::B => Some(ScanCode::B),
        Scancode::C => Some(ScanCode::C),
        Scancode::D => Some(ScanCode::D),
        Scancode::E => Some(ScanCode::E),
        Scancode::F => Some(ScanCode::F),
        Scancode::G => Some(ScanCode::G),
        Scancode::H => Some(ScanCode::H),
        Scancode::I => Some(ScanCode::I),
        Scancode::J => Some(ScanCode::J),
        Scancode::K => Some(ScanCode::K),
        Scancode::L => Some(ScanCode::L),
        Scancode::M => Some(ScanCode::M),
        Scancode::N => Some(ScanCode::N),
        Scancode::O => Some(ScanCode::O),
        Scancode::P => Some(ScanCode::P),
        Scancode::Q => Some(ScanCode::Q),
        Scancode::R => Some(ScanCode::R),
        Scancode::S => Some(ScanCode::S),
        Scancode::T => Some(ScanCode::T),
        Scancode::U => Some(ScanCode::U),
        Scancode::V => Some(ScanCode::V),
        Scancode::W => Some(ScanCode::W),
        Scancode::X => Some(ScanCode::X),
        Scancode::Y => Some(ScanCode::Y),
        Scancode::Z => Some(ScanCode::Z),
        Scancode::Num1 => Some(ScanCode::Key1),
        Scancode::Num2 => Some(ScanCode::Key2),
        Scancode::Num3 => Some(ScanCode::Key3),
        Scancode::Num4 => Some(ScanCode::Key4),
        Scancode::Num5 => Some(ScanCode::Key5),
        Scancode::Num6 => Some(ScanCode::Key6),
        Scancode::Num7 => Some(ScanCode::Key7),
        Scancode::Num8 => Some(ScanCode::Key8),
        Scancode::Num9 => Some(ScanCode::Key9),
        Scancode::Num0 => Some(ScanCode::Key0),
        Scancode::Return => Some(ScanCode::Return),
        Scancode::Escape => Some(ScanCode::Escape),
        Scancode::Backspace => Some(ScanCode::Backspace),
        Scancode::Tab => Some(ScanCode::Tab),
        Scancode::Space => Some(ScanCode::Space),
        Scancode::Minus => Some(ScanCode::Minus),
        Scancode::Equals => Some(ScanCode::Equals),
        Scancode::LeftBracket => Some(ScanCode::LBracket),
        Scancode::RightBracket => Some(ScanCode::RBracket),
        Scancode::Backslash => Some(ScanCode::Backslash),
        Scancode::NonUsHash => Some(ScanCode::NonUsHash),
        Scancode::Semicolon => Some(ScanCode::Semicolon),
        Scancode::Apostrophe => Some(ScanCode::Apostrophe),
        Scancode::Grave => Some(ScanCode::Grave),
        Scancode::Comma => Some(ScanCode::Comma),
        Scancode::Period => Some(ScanCode::Period),
        Scancode::Slash => Some(ScanCode::Slash),
        Scancode::CapsLock => Some(ScanCode::Capslock),
        Scancode::F1 => Some(ScanCode::F1),
        Scancode::F2 => Some(ScanCode::F2),
        Scancode::F3 => Some(ScanCode::F3),
        Scancode::F4 => Some(ScanCode::F4),
        Scancode::F5 => Some(ScanCode::F5),
        Scancode::F6 => Some(ScanCode::F6),
        Scancode::F7 => Some(ScanCode::F7),
        Scancode::F8 => Some(ScanCode::F8),
        Scancode::F9 => Some(ScanCode::F9),
        Scancode::F10 => Some(ScanCode::F10),
        Scancode::F11 => Some(ScanCode::F11),
        Scancode::F12 => Some(ScanCode::F12),
        Scancode::PrintScreen => Some(ScanCode::Sysrq),
        Scancode::ScrollLock => Some(ScanCode::Scrolllock),
        Scancode::Pause => Some(ScanCode::Pause),
        Scancode::Insert => Some(ScanCode::Insert),
        Scancode::Home => Some(ScanCode::Home),
        Scancode::PageUp => Some(ScanCode::PageUp),
        Scancode::Delete => Some(ScanCode::Delete),
        Scancode::End => Some(ScanCode::End),
        Scancode::PageDown => Some(ScanCode::PageDown),
        Scancode::Right => Some(ScanCode::Right),
        Scancode::Left => Some(ScanCode::Left),
        Scancode::Down => Some(ScanCode::Down),
        Scancode::Up => Some(ScanCode::Up),
        Scancode::NumLockClear => Some(ScanCode::Numlock),
        Scancode::KpDivide => Some(ScanCode::NumpadDivide),
        Scancode::KpMultiply => Some(ScanCode::NumpadMultiply),
        Scancode::KpMinus => Some(ScanCode::NumpadSubtract),
        Scancode::KpPlus => Some(ScanCode::NumpadAdd),
        Scancode::KpEnter => Some(ScanCode::NumpadEnter),
        Scancode::Kp1 => Some(ScanCode::Numpad1),
        Scancode::Kp2 => Some(ScanCode::Numpad2),
        Scancode::Kp3 => Some(ScanCode::Numpad3),
        Scancode::Kp4 => Some(ScanCode::Numpad4),
        Scancode::Kp5 => Some(ScanCode::Numpad5),
        Scancode::Kp6 => Some(ScanCode::Numpad6),
        Scancode::Kp7 => Some(ScanCode::Numpad7),
        Scancode::Kp8 => Some(ScanCode::Numpad8),
        Scancode::Kp9 => Some(ScanCode::Numpad9),
        Scancode::Kp0 => Some(ScanCode::Numpad0),
        Scancode::NonUsBackslash => Some(ScanCode::NonUsBackslash),
        Scancode::Application => Some(ScanCode::Apps),
        Scancode::Power => Some(ScanCode::Power),
        Scancode::KpEquals => Some(ScanCode::NumpadEquals),
        Scancode::F13 => Some(ScanCode::F13),
        Scancode::F14 => Some(ScanCode::F14),
        Scancode::F15 => Some(ScanCode::F15),
        Scancode::F16 => Some(ScanCode::F16),
        Scancode::F17 => Some(ScanCode::F17),
        Scancode::F18 => Some(ScanCode::F18),
        Scancode::F19 => Some(ScanCode::F19),
        Scancode::F20 => Some(ScanCode::F20),
        Scancode::F21 => Some(ScanCode::F21),
        Scancode::F22 => Some(ScanCode::F22),
        Scancode::F23 => Some(ScanCode::F23),
        Scancode::F24 => Some(ScanCode::F24),
        Scancode::Stop => Some(ScanCode::Stop),
        Scancode::Cut => Some(ScanCode::Cut),
        Scancode::Copy => Some(ScanCode::Copy),
        Scancode::Paste => Some(ScanCode::Paste),
        Scancode::Mute => Some(ScanCode::Mute),
        Scancode::VolumeUp => Some(ScanCode::VolumeUp),
        Scancode::VolumeDown => Some(ScanCode::VolumeDown),
        Scancode::KpComma => Some(ScanCode::NumpadComma),
        Scancode::SysReq => Some(ScanCode::Sysrq),
        Scancode::Return2 => Some(ScanCode::NumpadEnter),
        Scancode::LCtrl => Some(ScanCode::LControl),
        Scancode::LShift => Some(ScanCode::LShift),
        Scancode::LAlt => Some(ScanCode::LAlt),
        Scancode::LGui => Some(ScanCode::LWin),
        Scancode::RCtrl => Some(ScanCode::RControl),
        Scancode::RShift => Some(ScanCode::RShift),
        Scancode::RAlt => Some(ScanCode::RAlt),
        Scancode::RGui => Some(ScanCode::RWin),
        Scancode::AudioNext => Some(ScanCode::NextTrack),
        Scancode::AudioPrev => Some(ScanCode::PrevTrack),
        Scancode::AudioStop => Some(ScanCode::MediaStop),
        Scancode::AudioPlay => Some(ScanCode::PlayPause),
        Scancode::AudioMute => Some(ScanCode::Mute),
        Scancode::MediaSelect => Some(ScanCode::MediaSelect),
        Scancode::Mail => Some(ScanCode::Mail),
        Scancode::Calculator => Some(ScanCode::Calculator),
        Scancode::Sleep => Some(ScanCode::Sleep),
        _ => None,
    }
}

fn conv_gamepad_button(code: controller::Button) -> Option<Button> {
    match code {
        controller::Button::A => Some(Button::South),
        controller::Button::B => Some(Button::East),
        controller::Button::X => Some(Button::West),
        controller::Button::Y => Some(Button::North),
        controller::Button::Back => Some(Button::Back),
        controller::Button::Guide => Some(Button::Guide),
        controller::Button::Start => Some(Button::Start),
        controller::Button::LeftStick => Some(Button::LeftStick),
        controller::Button::RightStick => Some(Button::RightStick),
        controller::Button::LeftShoulder => Some(Button::LeftShoulder),
        controller::Button::RightShoulder => Some(Button::RightShoulder),
        controller::Button::DPadUp => Some(Button::DPadUp),
        controller::Button::DPadDown => Some(Button::DPadDown),
        controller::Button::DPadLeft => Some(Button::DPadLeft),
        controller::Button::DPadRight => Some(Button::DPadRight),
        _ => None,
    }
}

fn conv_gamepad_axis(code: controller::Axis) -> Option<Axis> {
    match code {
        controller::Axis::LeftX => Some(Axis::LeftX),
        controller::Axis::LeftY => Some(Axis::LeftY),
        controller::Axis::RightX => Some(Axis::RightX),
        controller::Axis::RightY => Some(Axis::RightY),
        controller::Axis::TriggerLeft => Some(Axis::TriggerLeft),
        controller::Axis::TriggerRight => Some(Axis::TriggerRight),
        _ => None,
    }
}

struct Sdl2Clipboard {
    util: sdl2::clipboard::ClipboardUtil,
}

impl ClipboardBackend for Sdl2Clipboard {
    fn get_text(&mut self) -> Option<String> {
        if !self.util.has_clipboard_text() {
            return None;
        }
        self.util.clipboard_text().ok()
    }

    fn set_text(&mut self, text: &str) {
        let _ = self.util.set_clipboard_text(text);
    }
}
