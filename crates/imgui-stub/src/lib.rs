#![allow(non_camel_case_types, non_upper_case_globals, unused_variables, dead_code)]

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct TextureId(pub usize);
impl TextureId {
    pub const fn new(id: usize) -> Self { Self(id) }
    pub const fn id(self) -> usize { self.0 }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum MouseButton { Left, Right, Middle, Extra1, Extra2 }

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Key {
    Tab, LeftArrow, RightArrow, UpArrow, DownArrow, PageUp, PageDown,
    Home, End, Insert, Delete, Backspace, Space, Enter, Escape,
    KeyPadEnter, KeypadAdd, KeypadDivide, KeypadDecimal, KeypadEnter,
    KeypadEqual, KeypadMultiply, KeypadSubtract, Apostrophe, Backslash,
    CapsLock, Comma, Equal, GraveAccent, LeftAlt, LeftBracket, LeftCtrl,
    LeftShift, LeftSuper, Menu, Minus, Period, RightAlt, RightBracket,
    RightCtrl, RightShift, RightSuper, Semicolon, Slash,
    PrintScreen, ScrollLock, Pause, NumLock,
    Keypad0, Keypad1, Keypad2, Keypad3, Keypad4, Keypad5, Keypad6, Keypad7, Keypad8, Keypad9,
    Alpha0, Alpha1, Alpha2, Alpha3, Alpha4, Alpha5, Alpha6, Alpha7, Alpha8, Alpha9,
    A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q, R, S, T, U, V, W, X, Y, Z,
    F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Condition { Always, Once, FirstUseEver, Appearing }

pub struct Context { pub io: Io, pub style: Style, pub fonts: FontAtlas }
impl Context {
    pub fn create() -> Self { Self { io: Io::default(), style: Style::default(), fonts: FontAtlas::default() } }
    pub fn io(&self) -> &Io { &self.io }
    pub fn io_mut(&mut self) -> &mut Io { &mut self.io }
    pub fn style_mut(&mut self) -> &mut Style { &mut self.style }
    pub fn fonts(&mut self) -> &mut FontAtlas { &mut self.fonts }
    pub fn set_clipboard_backend<T>(&mut self, _: T) {}
    pub fn set_ini_filename(&mut self, _: Option<std::path::PathBuf>) {}
    pub fn new_frame(&mut self) -> &mut Ui { Box::leak(Box::new(Ui)) }
    pub fn frame(&mut self) -> Ui { Ui }
    pub fn render(&mut self) -> &DrawData { &DrawData { total_vtx_count: 0, total_idx_count: 0 } }
}

#[derive(Default)]
pub struct Io {
    pub display_size: [f32; 2],
    pub display_framebuffer_scale: [f32; 2],
    pub delta_time: f32,
    pub want_capture_mouse: bool,
    pub want_capture_keyboard: bool,
    pub want_text_input: bool,
    pub font_global_scale: f32,
    pub mouse_pos: [f32; 2],
    pub mouse_down: [bool; 5],
    pub mouse_wheel: f32,
    pub mouse_wheel_h: f32,
    pub key_ctrl: bool,
    pub key_shift: bool,
    pub key_alt: bool,
    pub key_super: bool,
}
impl Io {
    pub fn add_input_character(&mut self, _: char) {}
    pub fn update_delta_time(&mut self, _: std::time::Duration) {}
    pub fn add_key_event(&mut self, _: Key, _: bool) {}
    pub fn add_mouse_pos_event(&mut self, _: [f32; 2]) {}
    pub fn add_mouse_button_event(&mut self, _: MouseButton, _: bool) {}
    pub fn add_mouse_wheel_event(&mut self, _: [f32; 2]) {}
}

pub struct Style {
    pub colors: [[f32; 4]; 64],
    pub window_padding: [f32; 2],
    pub frame_padding: [f32; 2],
    pub item_spacing: [f32; 2],
    pub item_inner_spacing: [f32; 2],
    pub indent_spacing: f32,
    pub scrollbar_size: f32,
    pub grab_min_size: f32,
    pub window_border_size: f32,
    pub child_border_size: f32,
    pub popup_border_size: f32,
    pub frame_border_size: f32,
    pub tab_border_size: f32,
    pub window_rounding: f32,
    pub child_rounding: f32,
    pub frame_rounding: f32,
    pub popup_rounding: f32,
    pub scrollbar_rounding: f32,
    pub grab_rounding: f32,
    pub tab_rounding: f32,
    pub window_title_align: [f32; 2],
}
impl Default for Style {
    fn default() -> Self {
        Self {
            colors: [[0.0; 4]; 64],
            window_padding: [0.0; 2],
            frame_padding: [0.0; 2],
            item_spacing: [0.0; 2],
            item_inner_spacing: [0.0; 2],
            indent_spacing: 0.0,
            scrollbar_size: 0.0,
            grab_min_size: 0.0,
            window_border_size: 0.0,
            child_border_size: 0.0,
            popup_border_size: 0.0,
            frame_border_size: 0.0,
            tab_border_size: 0.0,
            window_rounding: 0.0,
            child_rounding: 0.0,
            frame_rounding: 0.0,
            popup_rounding: 0.0,
            scrollbar_rounding: 0.0,
            grab_rounding: 0.0,
            tab_rounding: 0.0,
            window_title_align: [0.0; 2],
        }
    }
}
impl Style {
    pub fn use_dark_colors(&mut self) {}
}

pub struct FontAtlas { pub tex_id: TextureId }
impl Default for FontAtlas {
    fn default() -> Self { Self { tex_id: TextureId(0) } }
}
impl FontAtlas {
    pub fn clear(&mut self) {}
    pub fn add_font(&mut self, _: &[FontSource]) {}
    pub fn build_rgba32_texture(&mut self) -> FontAtlasTexture<'_> {
        FontAtlasTexture { width: 1, height: 1, data: &[0, 0, 0, 0] }
    }
    pub fn set_tex_id(&mut self, id: TextureId) { self.tex_id = id; }
}
pub struct FontAtlasTexture<'a> { pub width: u32, pub height: u32, pub data: &'a [u8] }
pub struct FontConfig { pub size_pixels: f32, pub oversample_h: i32, pub oversample_v: i32, pub pixel_snap_h: bool }
impl Default for FontConfig {
    fn default() -> Self { Self { size_pixels: 13.0, oversample_h: 1, oversample_v: 1, pixel_snap_h: true } }
}
pub enum FontSource<'a> {
    DefaultFontData { config: Option<FontConfig> },
    TtfData { data: &'a [u8], size_pixels: f32, config: Option<FontConfig> },
}

pub struct DrawData { pub total_vtx_count: i32, pub total_idx_count: i32 }
impl DrawData {
    pub fn draw_lists(&self) -> std::iter::Empty<&DrawList> { std::iter::empty() }
    pub fn total_vtx_count(&self) -> i32 { 0 }
    pub fn total_idx_count(&self) -> i32 { 0 }
}
pub struct DrawList;
impl DrawList {
    pub fn vtx_buffer(&self) -> &[DrawVert] { &[] }
    pub fn idx_buffer(&self) -> &[DrawIdx] { &[] }
    pub fn commands(&self) -> std::iter::Empty<DrawCmd> { std::iter::empty() }
}
pub enum DrawCmd { Elements { count: usize, cmd_params: DrawCmdParams }, ResetRenderState, RawCallback }
pub struct DrawCmdParams { pub clip_rect: [f32; 4], pub texture_id: TextureId, pub vtx_offset: usize, pub idx_offset: usize }
pub type DrawIdx = u16;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct DrawVert { pub pos: [f32; 2], pub uv: [f32; 2], pub col: [u8; 4] }

pub trait ClipboardBackend {
    fn get(&mut self) -> Option<String>;
    fn set(&mut self, value: &str);
}

pub struct ImStr;
pub struct ImString(pub String);
impl ImString {
    pub fn new<T: Into<String>>(s: T) -> Self { Self(s.into()) }
    pub fn with_capacity(cap: usize) -> Self { Self(String::with_capacity(cap)) }
    pub fn to_str(&self) -> &str { &self.0 }
    pub fn clear(&mut self) { self.0.clear(); }
}
impl From<String> for ImString {
    fn from(s: String) -> Self { Self(s) }
}
impl AsRef<ImStr> for ImString {
    fn as_ref(&self) -> &ImStr { unsafe { &*(self.0.as_str() as *const str as *const ImStr) } }
}
impl AsRef<str> for ImString {
    fn as_ref(&self) -> &str { &self.0 }
}

pub struct CollapsingHeader;
impl CollapsingHeader {
    pub fn new<T: AsRef<str>>(_: T) -> Self { Self }
    pub fn default_open(self, _: bool) -> Self { self }
    pub fn build(&self, _: &Ui) -> bool { false }
}

pub struct Ui;
impl Ui {
    pub fn is_key_released(&self, _: Key) -> bool { false }
    pub fn is_item_active(&self) -> bool { false }
    pub fn set_keyboard_focus_here(&self) {}
    pub fn button(&self, _: &str) -> bool { false }
    pub fn text(&self, _: impl AsRef<str>) {}
    pub fn text_colored(&self, _: [f32; 4], _: impl AsRef<str>) {}
    pub fn text_wrapped(&self, _: impl AsRef<str>) {}
    pub fn separator(&self) {}
    pub fn same_line(&self) {}
    pub fn checkbox(&self, _: &str, _: &mut bool) -> bool { false }
    pub fn checkbox_flags<T>(&self, _: &str, _: &mut T, _: T) -> bool { false }
    pub fn slider<T>(&self, _: &str, _: T, _: T, _: &mut T) -> bool { false }
    pub fn list_box<T>(&self, _: &str, _: &mut i32, _: &[T], _: i32) -> bool { false }
    pub fn input_text<'a, T>(&'a self, _: &str, buf: &'a mut T) -> InputBuilder<'a, T> { InputBuilder(buf) }
    pub fn input_float2<'a, T>(&'a self, _: &str, buf: &'a mut T) -> InputBuilder<'a, T> { InputBuilder(buf) }
    pub fn bullet(&self) {}
    pub fn window<'a, T: AsRef<str>>(&'a self, _: T) -> Window<'a> { Window(std::marker::PhantomData) }
    pub fn set_cursor_pos(&self, _: [f32; 2]) {}
    pub fn cursor_pos(&self) -> [f32; 2] { [0.0, 0.0] }
    pub fn push_item_width(&self, _: f32) -> ItemWidthToken { ItemWidthToken }
}
pub struct InputBuilder<'a, T>(&'a mut T);
impl<'a, T> InputBuilder<'a, T> {
    pub fn build(self) -> bool { false }
}
pub struct Window<'a>(std::marker::PhantomData<&'a ()>);
impl<'a> Window<'a> {
    pub fn size(self, _: [f32; 2], _: Condition) -> Self { self }
    pub fn position(self, _: [f32; 2], _: Condition) -> Self { self }
    pub fn resizable(self, _: bool) -> Self { self }
    pub fn collapsible(self, _: bool) -> Self { self }
    pub fn collapsed(self, _: bool, _: Condition) -> Self { self }
    pub fn scrollable(self, _: bool) -> Self { self }
    pub fn movable(self, _: bool) -> Self { self }
    pub fn always_vertical_scrollbar(self, _: bool) -> Self { self }
    pub fn opened(self, _: &mut bool) -> Self { self }
    pub fn build<F: FnOnce()>(self, _: F) {}
}
pub struct ItemWidthToken;
impl ItemWidthToken { pub fn pop(self, _: &Ui) {} }

pub mod sys {
    pub const ImGuiCol_Text: usize = 0;
    pub const ImGuiCol_TextDisabled: usize = 1;
    pub const ImGuiCol_WindowBg: usize = 2;
    pub const ImGuiCol_ChildBg: usize = 3;
    pub const ImGuiCol_PopupBg: usize = 4;
    pub const ImGuiCol_Border: usize = 5;
    pub const ImGuiCol_BorderShadow: usize = 6;
    pub const ImGuiCol_FrameBg: usize = 7;
    pub const ImGuiCol_FrameBgHovered: usize = 8;
    pub const ImGuiCol_FrameBgActive: usize = 9;
    pub const ImGuiCol_TitleBg: usize = 10;
    pub const ImGuiCol_TitleBgActive: usize = 11;
    pub const ImGuiCol_TitleBgCollapsed: usize = 12;
    pub const ImGuiCol_MenuBarBg: usize = 13;
    pub const ImGuiCol_ScrollbarBg: usize = 14;
    pub const ImGuiCol_ScrollbarGrab: usize = 15;
    pub const ImGuiCol_ScrollbarGrabHovered: usize = 16;
    pub const ImGuiCol_ScrollbarGrabActive: usize = 17;
    pub const ImGuiCol_CheckMark: usize = 18;
    pub const ImGuiCol_SliderGrab: usize = 19;
    pub const ImGuiCol_SliderGrabActive: usize = 20;
    pub const ImGuiCol_Button: usize = 21;
    pub const ImGuiCol_ButtonHovered: usize = 22;
    pub const ImGuiCol_ButtonActive: usize = 23;
    pub const ImGuiCol_Header: usize = 24;
    pub const ImGuiCol_HeaderHovered: usize = 25;
    pub const ImGuiCol_HeaderActive: usize = 26;
    pub const ImGuiCol_Separator: usize = 27;
    pub const ImGuiCol_SeparatorHovered: usize = 28;
    pub const ImGuiCol_SeparatorActive: usize = 29;
    pub const ImGuiCol_ResizeGrip: usize = 30;
    pub const ImGuiCol_ResizeGripHovered: usize = 31;
    pub const ImGuiCol_ResizeGripActive: usize = 32;
    pub const ImGuiCol_Tab: usize = 33;
    pub const ImGuiCol_TabHovered: usize = 34;
    pub const ImGuiCol_TabActive: usize = 35;
    pub const ImGuiCol_TabUnfocused: usize = 36;
    pub const ImGuiCol_TabUnfocusedActive: usize = 37;
    pub const ImGuiCol_PlotLines: usize = 38;
    pub const ImGuiCol_PlotLinesHovered: usize = 39;
    pub const ImGuiCol_PlotHistogram: usize = 40;
    pub const ImGuiCol_PlotHistogramHovered: usize = 41;
    pub const ImGuiCol_TextSelectedBg: usize = 42;
    pub const ImGuiCol_DragDropTarget: usize = 43;
    pub const ImGuiCol_NavHighlight: usize = 44;
    pub const ImGuiCol_NavWindowingHighlight: usize = 45;
    pub const ImGuiCol_NavWindowingDimBg: usize = 46;
    pub const ImGuiCol_ModalWindowDimBg: usize = 47;
}
