use std::any::Any;
use std::cell::RefCell;
use std::ffi::c_void;
use std::pin::Pin;
use std::rc::Rc;

use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use winit_web::application::ApplicationHandler;
use winit_web::dpi::LogicalSize;
use winit_web::event::{ElementState, KeyEvent, WindowEvent};
use winit_web::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit_web::keyboard::{KeyCode, PhysicalKey};
use winit_web::platform::web::{EventLoopExtWebSys, WindowExtWebSys};
use winit_web::window::{Window, WindowId};

use super::backend::{
    Backend, BackendAudio, BackendCallbacks, BackendEventLoop, BackendRenderer, DeviceFormFactor, WindowParams,
};
use super::context::Context;
use super::error::{GameError, GameResult};
use super::graphics::SwapMode;
use super::keyboard::ScanCode;
use crate::framework::render::opengl_impl::{GLContextType, GLPlatformFunctions, OpenGLRenderer};
use crate::game::{self, Game, LaunchOptions};

#[wasm_bindgen]
pub fn register_data_file(path: &str, data: &[u8]) {
    crate::framework::vfs::web_insert_data_file(path, data.to_vec());
}

#[wasm_bindgen]
pub fn start_doukutsu() {
    let options = LaunchOptions::default();
    if let Err(e) = game::init(options) {
        web_sys::console::error_1(&format!("doukutsu-rs init error: {}", e).into());
    }
}

fn enforce_canvas_size(window: &Window) -> (u32, u32) {
    let dpr = web_sys::window().map(|w| w.device_pixel_ratio()).unwrap_or(1.0);
    let (target_w, target_h) = if let Some(container) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id("game-container"))
    {
        let cw = container.client_width();
        let ch = container.client_height();
        if cw > 300 && ch > 150 {
            ((cw as f64 * dpr).round() as u32, (ch as f64 * dpr).round() as u32)
        } else {
            ((854.0 * dpr).round() as u32, (480.0 * dpr).round() as u32)
        }
    } else {
        ((854.0 * dpr).round() as u32, (480.0 * dpr).round() as u32)
    };

    if let Some(canvas) = window.canvas() {
        if canvas.width() != target_w || canvas.height() != target_h {
            canvas.set_width(target_w);
            canvas.set_height(target_h);
        }
    }

    (target_w, target_h)
}

pub struct WebBackend {
    window_params: WindowParams,
}

impl WebBackend {
    pub fn new(window_params: WindowParams) -> GameResult<Box<dyn Backend>> {
        Ok(Box::new(Self { window_params }))
    }
}

impl Backend for WebBackend {
    fn create_event_loop(&self, _ctx: &Context) -> GameResult<Box<dyn BackendEventLoop>> {
        let event_loop = EventLoop::new().map_err(|e| GameError::RenderError(format!("EventLoop error: {e}")))?;

        let (w, h) = if self.window_params.size_hint.0 >= 320 && self.window_params.size_hint.1 >= 240 {
            (self.window_params.size_hint.0, self.window_params.size_hint.1)
        } else {
            (854, 480)
        };

        let attrs = Window::default_attributes()
            .with_title("doukutsu-rs")
            .with_inner_size(LogicalSize::new(w, h));

        #[allow(deprecated)]
        let window =
            event_loop.create_window(attrs).map_err(|e| GameError::RenderError(format!("Window error: {e}")))?;

        if let Some(canvas) = window.canvas() {
            canvas.set_id("canvas");
            if let Some(doc) = web_sys::window().and_then(|w| w.document()) {
                if let Some(container) =
                    doc.get_element_by_id("game-container").or_else(|| doc.body().map(|b| b.into()))
                {
                    let _ = container.append_child(&canvas);
                }
            }
            let _ = enforce_canvas_size(&window);
            let _ = canvas.focus();
        }

        Ok(Box::new(WebEventLoop { event_loop: RefCell::new(Some(event_loop)), window: Rc::new(window) }))
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

struct WebGLPlatform;

impl GLPlatformFunctions for WebGLPlatform {
    fn get_proc_address(&self, _name: &str) -> *const c_void {
        std::ptr::null()
    }

    fn swap_buffers(&self) {}

    fn set_swap_mode(&self, _mode: SwapMode) {}

    fn get_context_type(&self) -> GLContextType {
        GLContextType::GLES3
    }
}

pub struct WebEventLoop {
    event_loop: RefCell<Option<EventLoop<()>>>,
    window: Rc<Window>,
}

struct WebApp {
    window: Rc<Window>,
    game: Pin<Box<Game>>,
    ctx: Pin<Box<Context>>,
}

impl ApplicationHandler for WebApp {
    fn resumed(&mut self, _event_loop: &ActiveEventLoop) {
        let (w, h) = enforce_canvas_size(&self.window);
        self.ctx.viewport.window_size = (w, h);
        let _ = self.game.on_resize(&mut self.ctx);
        let _ = self.game.on_focus_gained(&mut self.ctx);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        event_loop.set_control_flow(ControlFlow::Poll);

        match event {
            WindowEvent::CloseRequested => {
                self.ctx.shutdown_requested = true;
                event_loop.exit();
            }
            WindowEvent::Focused(focused) => {
                if focused {
                    let _ = self.game.on_focus_gained(&mut self.ctx);
                } else {
                    let _ = self.game.on_focus_lost(&mut self.ctx);
                }
            }
            WindowEvent::Resized(_) => {
                let (w, h) = enforce_canvas_size(&self.window);
                if self.ctx.viewport.window_size != (w, h) {
                    self.ctx.viewport.window_size = (w, h);
                    let _ = self.game.on_resize(&mut self.ctx);
                }
            }
            WindowEvent::KeyboardInput {
                event: KeyEvent { physical_key: PhysicalKey::Code(code), state, .. }, ..
            } => {
                if let Some(scan) = conv_keycode(code) {
                    self.ctx.keyboard_context.set_key(scan, state == ElementState::Pressed);
                }
            }
            WindowEvent::RedrawRequested => {
                if self.ctx.shutdown_requested {
                    event_loop.exit();
                    return;
                }

                let (w, h) = enforce_canvas_size(&self.window);
                if self.ctx.viewport.window_size != (w, h) {
                    self.ctx.viewport.window_size = (w, h);
                    let _ = self.game.on_resize(&mut self.ctx);
                }

                if !self.ctx.suspended {
                    if let Err(err) = self.game.update(&mut self.ctx) {
                        log::error!("Update error: {}", err);
                    }
                    if let Err(err) = self.game.draw(&mut self.ctx) {
                        log::error!("Draw error: {}", err);
                    }
                }
                self.window.request_redraw();
            }
            _ => (),
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {}
}

impl BackendEventLoop for WebEventLoop {
    fn run(&mut self, mut game: Pin<Box<Game>>, mut ctx: Pin<Box<Context>>) {
        ctx.flags.set_supports_windowed_fullscreen(true);
        ctx.flags.set_has_touch_screen(false);
        ctx.flags.set_supports_insets(false);
        ctx.flags.set_form_factor(DeviceFormFactor::Computer);

        let (w, h) = enforce_canvas_size(&self.window);
        ctx.viewport.window_size = (w, h);
        let _ = game.on_resize(&mut ctx);

        if let Some(event_loop) = self.event_loop.borrow_mut().take() {
            let app = WebApp { window: self.window.clone(), game, ctx };
            event_loop.spawn_app(app);
        }
    }

    fn new_renderer(&self) -> GameResult<Box<dyn BackendRenderer>> {
        let _ = enforce_canvas_size(&self.window);
        let canvas = self
            .window
            .canvas()
            .ok_or_else(|| GameError::RenderError("Failed to get HTMLCanvasElement from winit window".into()))?;

        let webgl2 = canvas
            .get_context("webgl2")
            .map_err(|e| GameError::RenderError(format!("getContext('webgl2') failed: {:?}", e)))?
            .ok_or_else(|| GameError::RenderError("WebGL2 is not supported by this browser".into()))?
            .dyn_into::<web_sys::WebGl2RenderingContext>()
            .map_err(|_| GameError::RenderError("Failed to cast to WebGl2RenderingContext".into()))?;

        Ok(Box::new(OpenGLRenderer::new_webgl2(Box::new(WebGLPlatform), webgl2)))
    }

    fn new_audio(&self) -> GameResult<Box<dyn BackendAudio>> {
        crate::framework::sound::cpal_impl::new_audio()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

fn conv_keycode(code: KeyCode) -> Option<ScanCode> {
    match code {
        KeyCode::Digit1 => Some(ScanCode::Key1),
        KeyCode::Digit2 => Some(ScanCode::Key2),
        KeyCode::Digit3 => Some(ScanCode::Key3),
        KeyCode::Digit4 => Some(ScanCode::Key4),
        KeyCode::Digit5 => Some(ScanCode::Key5),
        KeyCode::Digit6 => Some(ScanCode::Key6),
        KeyCode::Digit7 => Some(ScanCode::Key7),
        KeyCode::Digit8 => Some(ScanCode::Key8),
        KeyCode::Digit9 => Some(ScanCode::Key9),
        KeyCode::Digit0 => Some(ScanCode::Key0),
        KeyCode::KeyA => Some(ScanCode::A),
        KeyCode::KeyB => Some(ScanCode::B),
        KeyCode::KeyC => Some(ScanCode::C),
        KeyCode::KeyD => Some(ScanCode::D),
        KeyCode::KeyE => Some(ScanCode::E),
        KeyCode::KeyF => Some(ScanCode::F),
        KeyCode::KeyG => Some(ScanCode::G),
        KeyCode::KeyH => Some(ScanCode::H),
        KeyCode::KeyI => Some(ScanCode::I),
        KeyCode::KeyJ => Some(ScanCode::J),
        KeyCode::KeyK => Some(ScanCode::K),
        KeyCode::KeyL => Some(ScanCode::L),
        KeyCode::KeyM => Some(ScanCode::M),
        KeyCode::KeyN => Some(ScanCode::N),
        KeyCode::KeyO => Some(ScanCode::O),
        KeyCode::KeyP => Some(ScanCode::P),
        KeyCode::KeyQ => Some(ScanCode::Q),
        KeyCode::KeyR => Some(ScanCode::R),
        KeyCode::KeyS => Some(ScanCode::S),
        KeyCode::KeyT => Some(ScanCode::T),
        KeyCode::KeyU => Some(ScanCode::U),
        KeyCode::KeyV => Some(ScanCode::V),
        KeyCode::KeyW => Some(ScanCode::W),
        KeyCode::KeyX => Some(ScanCode::X),
        KeyCode::KeyY => Some(ScanCode::Y),
        KeyCode::KeyZ => Some(ScanCode::Z),
        KeyCode::Escape => Some(ScanCode::Escape),
        KeyCode::F1 => Some(ScanCode::F1),
        KeyCode::F2 => Some(ScanCode::F2),
        KeyCode::F3 => Some(ScanCode::F3),
        KeyCode::F4 => Some(ScanCode::F4),
        KeyCode::F5 => Some(ScanCode::F5),
        KeyCode::F6 => Some(ScanCode::F6),
        KeyCode::F7 => Some(ScanCode::F7),
        KeyCode::F8 => Some(ScanCode::F8),
        KeyCode::F9 => Some(ScanCode::F9),
        KeyCode::F10 => Some(ScanCode::F10),
        KeyCode::F11 => Some(ScanCode::F11),
        KeyCode::F12 => Some(ScanCode::F12),
        KeyCode::Insert => Some(ScanCode::Insert),
        KeyCode::Home => Some(ScanCode::Home),
        KeyCode::Delete => Some(ScanCode::Delete),
        KeyCode::End => Some(ScanCode::End),
        KeyCode::PageDown => Some(ScanCode::PageDown),
        KeyCode::PageUp => Some(ScanCode::PageUp),
        KeyCode::ArrowLeft => Some(ScanCode::Left),
        KeyCode::ArrowUp => Some(ScanCode::Up),
        KeyCode::ArrowRight => Some(ScanCode::Right),
        KeyCode::ArrowDown => Some(ScanCode::Down),
        KeyCode::Backspace => Some(ScanCode::Back),
        KeyCode::Enter => Some(ScanCode::Return),
        KeyCode::Space => Some(ScanCode::Space),
        KeyCode::Numpad0 => Some(ScanCode::Numpad0),
        KeyCode::Numpad1 => Some(ScanCode::Numpad1),
        KeyCode::Numpad2 => Some(ScanCode::Numpad2),
        KeyCode::Numpad3 => Some(ScanCode::Numpad3),
        KeyCode::Numpad4 => Some(ScanCode::Numpad4),
        KeyCode::Numpad5 => Some(ScanCode::Numpad5),
        KeyCode::Numpad6 => Some(ScanCode::Numpad6),
        KeyCode::Numpad7 => Some(ScanCode::Numpad7),
        KeyCode::Numpad8 => Some(ScanCode::Numpad8),
        KeyCode::Numpad9 => Some(ScanCode::Numpad9),
        KeyCode::NumpadAdd => Some(ScanCode::NumpadAdd),
        KeyCode::NumpadDivide => Some(ScanCode::NumpadDivide),
        KeyCode::NumpadDecimal => Some(ScanCode::NumpadDecimal),
        KeyCode::NumpadEnter => Some(ScanCode::NumpadEnter),
        KeyCode::NumpadMultiply => Some(ScanCode::NumpadMultiply),
        KeyCode::NumpadSubtract => Some(ScanCode::NumpadSubtract),
        KeyCode::Quote => Some(ScanCode::Apostrophe),
        KeyCode::Backslash => Some(ScanCode::Backslash),
        KeyCode::Comma => Some(ScanCode::Comma),
        KeyCode::Equal => Some(ScanCode::Equals),
        KeyCode::Backquote => Some(ScanCode::Grave),
        KeyCode::AltLeft => Some(ScanCode::LAlt),
        KeyCode::BracketLeft => Some(ScanCode::LBracket),
        KeyCode::ControlLeft => Some(ScanCode::LControl),
        KeyCode::ShiftLeft => Some(ScanCode::LShift),
        KeyCode::SuperLeft => Some(ScanCode::LWin),
        KeyCode::Minus => Some(ScanCode::Minus),
        KeyCode::Period => Some(ScanCode::Period),
        KeyCode::AltRight => Some(ScanCode::RAlt),
        KeyCode::BracketRight => Some(ScanCode::RBracket),
        KeyCode::ControlRight => Some(ScanCode::RControl),
        KeyCode::ShiftRight => Some(ScanCode::RShift),
        KeyCode::SuperRight => Some(ScanCode::RWin),
        KeyCode::Semicolon => Some(ScanCode::Semicolon),
        KeyCode::Slash => Some(ScanCode::Slash),
        KeyCode::Tab => Some(ScanCode::Tab),
        _ => None,
    }
}