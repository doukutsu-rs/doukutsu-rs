use itertools::Itertools;

use crate::common::Rect;
use crate::framework::context::Context;
use crate::framework::error::GameResult;
use crate::framework::viewport::{InsetMode, ScalingMode};
use crate::framework::filesystem;
use crate::game::aspect_ratio::AspectRatio;
use crate::game::settings::VSyncMode;
use crate::game::shared_game_state::{CutsceneSkipMode, ScreenShakeIntensity, SharedGameState, TimingMode, WindowMode};
use crate::graphics::font::{Font, Symbols};
use crate::input::combined_menu_controller::CombinedMenuController;
use crate::menu::MenuEntry;
use crate::menu::{Menu, MenuSelectionResult};
use crate::scene::title_scene::TitleScene;
use crate::sound::InterpolationMode;
use crate::util::browser;

use super::controls_menu::ControlsMenu;

#[derive(PartialEq, Eq, Copy, Clone)]
#[repr(u8)]
#[allow(unused)]
enum CurrentMenu {
    MainMenu,
    GraphicsMenu,
    SoundMenu,
    ControlsMenu,
    SoundtrackMenu,
    LanguageMenu,
    BehaviorMenu,
    LinksMenu,
    AdvancedMenu,
    PortableMenu,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
enum MainMenuEntry {
    Graphics,
    Sound,
    Controls,
    Language,
    Behavior,
    Links,
    Advanced,
    Back,
}

impl Default for MainMenuEntry {
    fn default() -> Self {
        MainMenuEntry::Graphics
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
enum GraphicsMenuEntry {
    VSyncMode,
    WindowMode,
    AspectRatio,
    ScalingMode,
    InsetMode,
    LightingEffects,
    WeaponLightCone,
    ScreenShake,
    MotionInterpolation,
    SubpixelScrolling,
    OriginalTextures,
    SeasonalTextures,
    Renderer,
    Back,
}

impl Default for GraphicsMenuEntry {
    fn default() -> Self {
        GraphicsMenuEntry::VSyncMode
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
enum SoundMenuEntry {
    MusicVolume,
    EffectsVolume,
    BGMInterpolation,
    Soundtrack,
    Back,
}

impl Default for SoundMenuEntry {
    fn default() -> Self {
        SoundMenuEntry::MusicVolume
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
enum SoundtrackMenuEntry {
    Soundtrack(usize),
    Back,
}

impl Default for SoundtrackMenuEntry {
    fn default() -> Self {
        SoundtrackMenuEntry::Soundtrack(0)
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
enum LanguageMenuEntry {
    Title,
    Language(String),
    Spacer,
    Warning,
    Back,
}

impl Default for LanguageMenuEntry {
    fn default() -> Self {
        LanguageMenuEntry::Back
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
enum BehaviorMenuEntry {
    GameTiming,
    PauseOnFocusLoss,
    AllowStrafe,
    CutsceneSkipMode,
    #[cfg(feature = "discord-rpc")]
    DiscordRPC,
    Back,
    HudShockOff,
}

impl Default for BehaviorMenuEntry {
    fn default() -> Self {
        BehaviorMenuEntry::GameTiming
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
enum LinksMenuEntry {
    Title,
    Link(&'static str),
    Back,
}

impl Default for LinksMenuEntry {
    fn default() -> Self {
        #[cfg(not(target_os = "emscripten"))]
        return LinksMenuEntry::Link(DISCORD_LINK);
        #[cfg(target_os = "emscripten")]
        return LinksMenuEntry::Back;
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
enum AdvancedMenuEntry {
    OpenUserData,
    OpenGameData,
    MakePortable,
    Back,
}

impl Default for AdvancedMenuEntry {
    fn default() -> Self {
        AdvancedMenuEntry::OpenUserData
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
enum PortableMenuEntry {
    Title,
    Explanation,
    RestartQuestion,
    Yes,
    No,
    Spacer,
}

impl Default for PortableMenuEntry {
    fn default() -> Self {
        PortableMenuEntry::No
    }
}

pub struct SettingsMenu {
    current: CurrentMenu,
    main: Menu<MainMenuEntry>,
    graphics: Menu<GraphicsMenuEntry>,
    sound: Menu<SoundMenuEntry>,
    soundtrack: Menu<SoundtrackMenuEntry>,
    language: Menu<LanguageMenuEntry>,
    behavior: Menu<BehaviorMenuEntry>,
    links: Menu<LinksMenuEntry>,
    advanced: Menu<AdvancedMenuEntry>,
    portable: Menu<PortableMenuEntry>,
    controls_menu: ControlsMenu,
    pub on_title: bool,
}

#[cfg(not(target_os = "emscripten"))]
static DISCORD_LINK: &str = "https://discord.gg/fbRsNNB";
#[cfg(not(target_os = "emscripten"))]
static GITHUB_LINK: &str = "https://github.com/doukutsu-rs/doukutsu-rs";
#[cfg(not(target_os = "emscripten"))]
static DOCS_LINK: &str = "https://doukutsu-rs.gitbook.io/docs/";
#[cfg(not(target_os = "emscripten"))]
static TRIBUTE_LINK: &str = "https://www.cavestory.org/";
#[cfg(not(target_os = "emscripten"))]
static GENERAL_LINK: &str = "https://discord.gg/cavestory";
#[cfg(not(target_os = "emscripten"))]
static MODDING_LINK: &str = "https://discord.gg/xRsWpz6";
#[cfg(not(target_os = "emscripten"))]
static GETPLUS_LINK: &str = "https://www.nicalis.com/games/cavestory+";

impl SettingsMenu {
    pub fn new() -> SettingsMenu {
        let main = Menu::new(0, 0, 220, 0);
        let graphics = Menu::new(0, 0, 180, 0);
        let sound = Menu::new(0, 0, 260, 0);
        let soundtrack = Menu::new(0, 0, 260, 0);
        let language = Menu::new(0, 0, 120, 0);
        let behavior = Menu::new(0, 0, 220, 0);
        let links = Menu::new(0, 0, 220, 0);
        let advanced = Menu::new(0, 0, 220, 0);
        let portable = Menu::new(0, 0, 220, 0);

        let controls_menu = ControlsMenu::new();

        SettingsMenu {
            current: CurrentMenu::MainMenu,
            main,
            graphics,
            sound,
            soundtrack,
            language,
            behavior,
            links,
            advanced,
            controls_menu,
            portable,
            on_title: false,
        }
    }

    pub fn init(&mut self, state: &mut SharedGameState, ctx: &mut Context) -> GameResult {
        let initial_vsync_index = match state.settings.vsync_mode {
            VSyncMode::Uncapped => 0,
            VSyncMode::VSync => 1,
            VSyncMode::VRRTickSync1x => 2,
            // 2x/3x are legacy serde values; surface them as Auto in the menu.
            VSyncMode::VRRTickSync2x | VSyncMode::VRRTickSync3x | VSyncMode::VRRTickSyncAuto => 3,
        };
        self.graphics.push_entry(
            GraphicsMenuEntry::VSyncMode,
            MenuEntry::DescriptiveOptions(
                state.loc.t("menus.options_menu.graphics_menu.vsync_mode.entry").to_owned(),
                initial_vsync_index,
                vec![
                    state.loc.t("menus.options_menu.graphics_menu.vsync_mode.uncapped").to_owned(),
                    state.loc.t("menus.options_menu.graphics_menu.vsync_mode.vsync").to_owned(),
                    state.loc.t("menus.options_menu.graphics_menu.vsync_mode.vrr_1x").to_owned(),
                    state.loc.t("menus.options_menu.graphics_menu.vsync_mode.vrr_auto").to_owned(),
                ],
                vec![
                    state.loc.t("menus.options_menu.graphics_menu.vsync_mode.uncapped_desc").to_owned(),
                    state.loc.t("menus.options_menu.graphics_menu.vsync_mode.vsync_desc").to_owned(),
                    state.loc.t("menus.options_menu.graphics_menu.vsync_mode.vrr_1x_desc").to_owned(),
                    state.loc.t("menus.options_menu.graphics_menu.vsync_mode.vrr_auto_desc").to_owned(),
                ],
            ),
        );

        if ctx.flags.supports_windowed_fullscreen() {
            self.graphics.push_entry(
                GraphicsMenuEntry::WindowMode,
                MenuEntry::Options(
                    state.loc.t("menus.options_menu.graphics_menu.window_mode.entry").to_owned(),
                    // The value in the context can be set via CLI args, but it will be overwritten by the value in the settings,
                    // if they're modified
                    ctx.window.mode as usize,
                    vec![
                        state.loc.t("menus.options_menu.graphics_menu.window_mode.windowed").to_owned(),
                        state.loc.t("menus.options_menu.graphics_menu.window_mode.fullscreen").to_owned(),
                    ],
                ),
            );
        }

        if cfg!(not(target_os = "emscripten")) {
            self.graphics.push_entry(
                GraphicsMenuEntry::AspectRatio,
                MenuEntry::Options(
                    state.loc.t("menus.options_menu.graphics_menu.aspect_ratio.entry").to_owned(),
                    aspect_ratio_index(&state.settings.aspect_ratio),
                    aspect_ratio_option_labels(state),
                ),
            );
        }

        if cfg!(not(target_os = "emscripten")) {
            self.graphics.push_entry(
                GraphicsMenuEntry::ScalingMode,
                MenuEntry::Options(
                    state.loc.t("menus.options_menu.graphics_menu.scaling_mode.entry").to_owned(),
                    state.settings.scaling_mode as usize,
                    vec![
                        state.loc.t("menus.options_menu.graphics_menu.scaling_mode.integer").to_owned(),
                        state.loc.t("menus.options_menu.graphics_menu.scaling_mode.scaled").to_owned(),
                    ],
                ),
            );
        }

        if ctx.flags.supports_insets() {
            self.graphics.push_entry(
                GraphicsMenuEntry::InsetMode,
                MenuEntry::Options(
                    state.loc.t("menus.options_menu.graphics_menu.inset_mode.entry").to_owned(),
                    state.settings.inset_mode as usize,
                    vec![
                        state.loc.t("menus.options_menu.graphics_menu.inset_mode.fill_screen").to_owned(),
                        state.loc.t("menus.options_menu.graphics_menu.inset_mode.fit_safe_area").to_owned(),
                    ],
                ),
            );
        }

        self.graphics.push_entry(
            GraphicsMenuEntry::LightingEffects,
            MenuEntry::Toggle(
                state.loc.t("menus.options_menu.graphics_menu.lighting_effects").to_owned(),
                state.settings.shader_effects,
            ),
        );
        self.graphics.push_entry(
            GraphicsMenuEntry::WeaponLightCone,
            MenuEntry::Toggle(
                state.loc.t("menus.options_menu.graphics_menu.weapon_light_cone").to_owned(),
                state.settings.light_cone,
            ),
        );
        self.graphics.push_entry(
            GraphicsMenuEntry::ScreenShake,
            MenuEntry::Options(
                state.loc.t("menus.options_menu.graphics_menu.screen_shake.entry").to_owned(),
                state.settings.screen_shake_intensity as usize,
                vec![
                    state.loc.t("menus.options_menu.graphics_menu.screen_shake.full").to_owned(),
                    state.loc.t("menus.options_menu.graphics_menu.screen_shake.half").to_owned(),
                    state.loc.t("menus.options_menu.graphics_menu.screen_shake.off").to_owned(),
                ],
            ),
        );
        self.graphics.push_entry(
            GraphicsMenuEntry::MotionInterpolation,
            MenuEntry::Toggle(
                state.loc.t("menus.options_menu.graphics_menu.motion_interpolation").to_owned(),
                state.settings.motion_interpolation,
            ),
        );
        self.graphics.push_entry(
            GraphicsMenuEntry::SubpixelScrolling,
            MenuEntry::Toggle(
                state.loc.t("menus.options_menu.graphics_menu.subpixel_scrolling").to_owned(),
                state.settings.subpixel_coords,
            ),
        );

        // NS version uses two different maps, therefore we can't dynamically switch between graphics presets.
        if state.constants.supports_og_textures {
            if !state.constants.is_switch || self.on_title {
                self.graphics.push_entry(
                    GraphicsMenuEntry::OriginalTextures,
                    MenuEntry::Toggle(
                        state.loc.t("menus.options_menu.graphics_menu.original_textures").to_owned(),
                        state.settings.original_textures,
                    ),
                );
            } else {
                self.graphics.push_entry(
                    GraphicsMenuEntry::OriginalTextures,
                    MenuEntry::Disabled(state.loc.t("menus.options_menu.graphics_menu.original_textures").to_owned()),
                );
            }
        }

        if state.constants.is_cs_plus {
            self.graphics.push_entry(
                GraphicsMenuEntry::SeasonalTextures,
                MenuEntry::Toggle(
                    state.loc.t("menus.options_menu.graphics_menu.seasonal_textures").to_owned(),
                    state.settings.seasonal_textures,
                ),
            );
        }

        self.graphics.push_entry(
            GraphicsMenuEntry::Renderer,
            MenuEntry::Disabled(format!(
                "{} {}",
                state.loc.t("menus.options_menu.graphics_menu.renderer").to_owned(),
                ctx.renderer.as_ref().unwrap().renderer_name()
            )),
        );

        self.graphics.push_entry(GraphicsMenuEntry::Back, MenuEntry::Active(state.loc.t("common.back").to_owned()));

        self.main.push_entry(
            MainMenuEntry::Graphics,
            MenuEntry::Active(state.loc.t("menus.options_menu.graphics").to_owned()),
        );
        self.main
            .push_entry(MainMenuEntry::Sound, MenuEntry::Active(state.loc.t("menus.options_menu.sound").to_owned()));

        self.main.push_entry(
            MainMenuEntry::Controls,
            MenuEntry::Active(state.loc.t("menus.options_menu.controls").to_owned()),
        );

        // TODO: find an elegant way to convert char into str without allocations
        let save_warn_char = ('!', "!");
        let no_data_char = ('0', "0");

        self.language.symbols = Some(
            Symbols {
                // TODO: dehardcode this Rect
                symbols: &[
                    (save_warn_char.0, Rect::new_size(16, 0, 16, 16)), // ! - locale with different data type
                    (no_data_char.0, Rect::new_size(32, 0, 16, 16)), // 0 - locale with no data
                ],
                texture: "icons",
            }
            .to_owned(),
        );
        self.language.push_entry(
            LanguageMenuEntry::Title,
            MenuEntry::Disabled(state.loc.t("menus.options_menu.language").to_owned()),
        );

        let mut has_diff_data_locales = false;
        let mut has_no_data_locales = false;

        for locale in &state.constants.locales {
            if !locale.is_present {
                has_no_data_locales = true;
            }

            // The main root is always present, so we can safely unwrap it
            let main_root = state.constants.roots.get("/").unwrap();
            let active_root = &state.constants.active_root;

            let mut entry = locale.name.clone();
            if !locale.is_present {
                entry.push(no_data_char.0)
            } else if locale.code != state.constants.base_locale && active_root.support_locales && active_root.data_type != locale.data_type || main_root.data_type != locale.data_type {
                has_diff_data_locales = true;
                entry.push(save_warn_char.0);
            }

            self.language.push_entry(LanguageMenuEntry::Language(locale.code.clone()), MenuEntry::Active(entry));
        }

        self.language.push_entry(LanguageMenuEntry::Spacer, MenuEntry::Spacer(8.0));

        if has_diff_data_locales {
            self.language.push_entry(
                LanguageMenuEntry::Warning,
                MenuEntry::LongText(
                    state.loc.tt("menus.options_menu.language_menu.warnings.different_type", &[("icon", save_warn_char.1)]),
                    false,
                    false,
                ),
            );
        }

        if has_no_data_locales {
            self.language.push_entry(
                LanguageMenuEntry::Warning,
                MenuEntry::LongText(
                    state.loc.tt("menus.options_menu.language_menu.warnings.no_data", &[("icon", no_data_char.1)]),
                    false,
                    false,
                ),
            );
        }

        if has_no_data_locales || has_diff_data_locales {
            self.language.push_entry(LanguageMenuEntry::Spacer, MenuEntry::Spacer(8.0));
        }

        self.language.push_entry(LanguageMenuEntry::Back, MenuEntry::Active(state.loc.t("common.back").to_owned()));

        if self.on_title {
            self.main.push_entry(
                MainMenuEntry::Language,
                MenuEntry::Active(state.loc.t("menus.options_menu.language").to_owned()),
            );
        }

        self.main.push_entry(
            MainMenuEntry::Behavior,
            MenuEntry::Active(state.loc.t("menus.options_menu.behavior").to_owned()),
        );

        #[cfg(not(target_os = "emscripten"))]
        {
        self.main
            .push_entry(MainMenuEntry::Links, MenuEntry::Active(state.loc.t("menus.options_menu.links").to_owned()));

        self.links
            .push_entry(LinksMenuEntry::Title, MenuEntry::Disabled(state.loc.t("menus.options_menu.links").to_owned()));
        self.links.push_entry(LinksMenuEntry::Link(DISCORD_LINK), MenuEntry::Active("doukutsu-rs Discord".to_owned()));
        self.links.push_entry(LinksMenuEntry::Link(GITHUB_LINK), MenuEntry::Active("doukutsu-rs GitHub".to_owned()));
        self.links.push_entry(LinksMenuEntry::Link(DOCS_LINK), MenuEntry::Active("doukutsu-rs Docs".to_owned()));
        self.links
            .push_entry(LinksMenuEntry::Link(TRIBUTE_LINK), MenuEntry::Active("Cave Story Tribute Website".to_owned()));
        self.links.push_entry(LinksMenuEntry::Link(GENERAL_LINK), MenuEntry::Active("Cave Story Discord".to_owned()));
        self.links.push_entry(
            LinksMenuEntry::Link(MODDING_LINK),
            MenuEntry::Active("Cave Story Modding Community".to_owned()),
        );
        self.links.push_entry(LinksMenuEntry::Link(GETPLUS_LINK), MenuEntry::Active("Get Cave Story+".to_owned()));
        }

        #[allow(unused_mut)]
        let mut has_any_advanced_entries = false;

        if ctx.flags.supports_open_directory() {
            self.advanced.push_entry(
                AdvancedMenuEntry::OpenUserData,
                MenuEntry::Active(state.loc.t("menus.options_menu.advanced_menu.open_user_data").to_owned()),
            );
            self.advanced.push_entry(
                AdvancedMenuEntry::OpenGameData,
                MenuEntry::Active(state.loc.t("menus.options_menu.advanced_menu.open_game_data").to_owned()),
            );
            has_any_advanced_entries = true;
        }

        if let (Some(fs_container), true) = (&state.fs_container, ctx.flags.supports_portable()) {
            if !fs_container.is_portable && self.on_title {
                self.advanced.push_entry(
                    AdvancedMenuEntry::MakePortable,
                    MenuEntry::Active(state.loc.t("menus.options_menu.advanced_menu.make_portable").to_owned()),
                );
                has_any_advanced_entries = true;
            }
        }

        self.advanced.push_entry(AdvancedMenuEntry::Back, MenuEntry::Active(state.loc.t("common.back").to_owned()));

        if has_any_advanced_entries {
            self.main.push_entry(
                MainMenuEntry::Advanced,
                MenuEntry::Active(state.loc.t("menus.options_menu.advanced").to_owned()),
            );
        }

        self.portable.center_options = true;

        self.portable.push_entry(
            PortableMenuEntry::Title,
            MenuEntry::Title(state.loc.t("menus.options_menu.advanced_menu.make_portable").to_owned(), true, false),
        );

        self.portable.push_entry(PortableMenuEntry::Spacer, MenuEntry::Spacer(8.0));

        self.portable.push_entry(
            PortableMenuEntry::Explanation,
            MenuEntry::LongText(state.loc.t("menus.options_menu.portable_menu.explanation").to_owned(), true, true),
        );

        self.portable.push_entry(PortableMenuEntry::Spacer, MenuEntry::Spacer(8.0));

        self.portable.push_entry(
            PortableMenuEntry::RestartQuestion,
            MenuEntry::LongText(
                state.loc.t("menus.options_menu.portable_menu.restart_question").to_owned(),
                true,
                true,
            ),
        );

        self.portable.push_entry(PortableMenuEntry::Spacer, MenuEntry::Spacer(8.0));

        self.portable.push_entry(
            PortableMenuEntry::Yes,
            MenuEntry::Active(state.loc.t("menus.options_menu.portable_menu.restart").to_owned()),
        );

        self.portable.push_entry(
            PortableMenuEntry::No,
            MenuEntry::Active(state.loc.t("menus.options_menu.portable_menu.cancel").to_owned()),
        );

        self.main.push_entry(MainMenuEntry::Back, MenuEntry::Active(state.loc.t("common.back").to_owned()));

        self.sound.push_entry(
            SoundMenuEntry::MusicVolume,
            MenuEntry::OptionsBar(
                state.loc.t("menus.options_menu.sound_menu.music_volume").to_owned(),
                state.settings.bgm_volume,
            ),
        );
        self.sound.push_entry(
            SoundMenuEntry::EffectsVolume,
            MenuEntry::OptionsBar(
                state.loc.t("menus.options_menu.sound_menu.effects_volume").to_owned(),
                state.settings.sfx_volume,
            ),
        );

        self.sound.push_entry(
            SoundMenuEntry::BGMInterpolation,
            MenuEntry::DescriptiveOptions(
                state.loc.t("menus.options_menu.sound_menu.bgm_interpolation.entry").to_owned(),
                state.settings.organya_interpolation as usize,
                vec![
                    state.loc.t("menus.options_menu.sound_menu.bgm_interpolation.nearest").to_owned(),
                    state.loc.t("menus.options_menu.sound_menu.bgm_interpolation.linear").to_owned(),
                    state.loc.t("menus.options_menu.sound_menu.bgm_interpolation.cosine").to_owned(),
                    state.loc.t("menus.options_menu.sound_menu.bgm_interpolation.cubic").to_owned(),
                    state.loc.t("menus.options_menu.sound_menu.bgm_interpolation.linear_lp").to_owned(),
                ],
                vec![
                    state.loc.t("menus.options_menu.sound_menu.bgm_interpolation.nearest_desc").to_owned(),
                    state.loc.t("menus.options_menu.sound_menu.bgm_interpolation.linear_desc").to_owned(),
                    state.loc.t("menus.options_menu.sound_menu.bgm_interpolation.cosine_desc").to_owned(),
                    state.loc.t("menus.options_menu.sound_menu.bgm_interpolation.cubic_desc").to_owned(),
                    state.loc.t("menus.options_menu.sound_menu.bgm_interpolation.linear_lp_desc").to_owned(),
                ],
            ),
        );
        self.sound.push_entry(
            SoundMenuEntry::Soundtrack,
            MenuEntry::Active(state.loc.tt(
                "menus.options_menu.sound_menu.soundtrack",
                &[("soundtrack", state.get_localized_soundtrack_name(&state.settings.soundtrack).as_str())],
            )),
        );
        self.sound.push_entry(SoundMenuEntry::Back, MenuEntry::Active(state.loc.t("common.back").to_owned()));

        let mut soundtrack_entries = state
            .constants
            .soundtracks
            .iter()
            .filter(|s| s.available)
            .map(|s| state.loc.t(format!("soundtrack.{}", s.id).as_str()).to_owned())
            .collect_vec();
        soundtrack_entries.push(state.loc.t("soundtrack.organya").to_owned());

        // TODO: check if this will work correctly if type of the active root is not `Translation`.
        if let Ok(dir) = filesystem::read_dir(ctx, "/Soundtracks/") {
            for entry in dir {
                if filesystem::is_dir(ctx, &entry) {
                    let filename = entry.file_name().unwrap().to_string_lossy().to_string();

                    if !soundtrack_entries.contains(&filename) {
                        soundtrack_entries.push(filename);
                    }
                }
            }
        }

        soundtrack_entries.sort();

        for (idx, soundtrack) in soundtrack_entries.iter().enumerate() {
            self.soundtrack.push_entry(SoundtrackMenuEntry::Soundtrack(idx), MenuEntry::Active(soundtrack.to_string()));
        }

        self.soundtrack.width = soundtrack_entries
            .into_iter()
            .map(|str| state.font.builder().compute_width(&str))
            .max_by(|a, b| a.abs().partial_cmp(&b.abs()).unwrap())
            .unwrap_or(self.soundtrack.width as f32) as u16
            + 32;

        self.soundtrack.push_entry(SoundtrackMenuEntry::Back, MenuEntry::Active(state.loc.t("common.back").to_owned()));

        self.behavior.push_entry(
            BehaviorMenuEntry::GameTiming,
            MenuEntry::Options(
                state.loc.t("menus.options_menu.behavior_menu.game_timing.entry").to_owned(),
                if state.settings.timing_mode == TimingMode::_50Hz { 0 } else { 1 },
                vec![
                    state.loc.t("menus.options_menu.behavior_menu.game_timing.50tps").to_owned(),
                    state.loc.t("menus.options_menu.behavior_menu.game_timing.60tps").to_owned(),
                ],
            ),
        );

        self.behavior.push_entry(
            BehaviorMenuEntry::PauseOnFocusLoss,
            MenuEntry::Toggle(
                state.loc.t("menus.options_menu.behavior_menu.pause_on_focus_loss").to_owned(),
                state.settings.pause_on_focus_loss,
            ),
        );

        self.behavior.push_entry(
            BehaviorMenuEntry::AllowStrafe,
            MenuEntry::Toggle(
                state.loc.t("menus.options_menu.behavior_menu.allow_strafe").to_owned(),
                state.settings.allow_strafe,
            ),
        );

        self.behavior.push_entry(
            BehaviorMenuEntry::HudShockOff, 
            MenuEntry::Toggle(
                state.loc.t("menus.options_menu.behavior_menu.hud_shock_off").to_owned(),
                state.settings.hud_shock_off,
            ),
        );

        self.behavior.push_entry(
            BehaviorMenuEntry::CutsceneSkipMode,
            MenuEntry::Options(
                state.loc.t("menus.options_menu.behavior_menu.cutscene_skip_method.entry").to_owned(),
                state.settings.cutscene_skip_mode as usize,
                vec![
                    state.loc.t("menus.options_menu.behavior_menu.cutscene_skip_method.hold").to_owned(),
                    state.loc.t("menus.options_menu.behavior_menu.cutscene_skip_method.fastforward").to_owned(),
                    state.loc.t("menus.options_menu.behavior_menu.cutscene_skip_method.auto").to_owned(),
                ],
            ),
        );

        #[cfg(feature = "discord-rpc")]
        self.behavior.push_entry(
            BehaviorMenuEntry::DiscordRPC,
            MenuEntry::Toggle(
                state.loc.t("menus.options_menu.behavior_menu.discord_rpc").to_owned(),
                state.settings.discord_rpc,
            ),
        );

        self.behavior.push_entry(BehaviorMenuEntry::Back, MenuEntry::Active(state.loc.t("common.back").to_owned()));

        self.links.push_entry(LinksMenuEntry::Back, MenuEntry::Active(state.loc.t("common.back").to_owned()));

        self.controls_menu.init(state, ctx)?;

        self.update_sizes(state);

        Ok(())
    }

    fn update_sizes(&mut self, state: &SharedGameState) {
        self.main.update_width(state);
        self.main.update_height(state);
        self.main.x = ((state.canvas_size.0 - self.main.width as f32) / 2.0).floor() as isize;
        self.main.y = 30 + ((state.canvas_size.1 - self.main.height as f32) / 2.0).floor() as isize;

        self.graphics.update_width(state);
        self.graphics.update_height(state);
        self.graphics.x = ((state.canvas_size.0 - self.graphics.width as f32) / 2.0).floor() as isize;
        self.graphics.y = 20 + ((state.canvas_size.1 - self.graphics.height as f32) / 2.0).floor() as isize;

        self.sound.update_width(state);
        self.sound.update_height(state);
        self.sound.x = ((state.canvas_size.0 - self.sound.width as f32) / 2.0).floor() as isize;
        self.sound.y = 30 + ((state.canvas_size.1 - self.sound.height as f32) / 2.0).floor() as isize;

        self.soundtrack.update_width(state);
        self.soundtrack.update_height(state);
        self.soundtrack.x = ((state.canvas_size.0 - self.soundtrack.width as f32) / 2.0).floor() as isize;
        self.soundtrack.y = ((state.canvas_size.1 - self.soundtrack.height as f32) / 2.0).floor() as isize;

        self.language.update_width(state);
        self.language.update_height(state);
        self.language.x = ((state.canvas_size.0 - self.language.width as f32) / 2.0).floor() as isize;
        self.language.y = ((state.canvas_size.1 - self.language.height as f32) / 2.0).floor() as isize;

        self.behavior.update_width(state);
        self.behavior.update_height(state);
        self.behavior.x = ((state.canvas_size.0 - self.behavior.width as f32) / 2.0).floor() as isize;
        self.behavior.y = 30 + ((state.canvas_size.1 - self.behavior.height as f32) / 2.0).floor() as isize;

        self.links.update_width(state);
        self.links.update_height(state);
        self.links.x = ((state.canvas_size.0 - self.links.width as f32) / 2.0).floor() as isize;
        self.links.y = 30 + ((state.canvas_size.1 - self.links.height as f32) / 2.0).floor() as isize;

        self.advanced.update_width(state);
        self.advanced.update_height(state);
        self.advanced.x = ((state.canvas_size.0 - self.advanced.width as f32) / 2.0).floor() as isize;
        self.advanced.y = 30 + ((state.canvas_size.1 - self.advanced.height as f32) / 2.0).floor() as isize;

        self.portable.update_width(state);
        self.portable.update_height(state);
        self.portable.x = ((state.canvas_size.0 - self.portable.width as f32) / 2.0).floor() as isize;
        self.portable.y = 30 + ((state.canvas_size.1 - self.portable.height as f32) / 2.0).floor() as isize;
    }

    pub fn tick(
        &mut self,
        exit_action: &mut dyn FnMut(),
        controller: &mut CombinedMenuController,
        state: &mut SharedGameState,
        ctx: &mut Context,
    ) -> GameResult {
        self.update_sizes(state);

        // TODO: we really need some sort of reactive UI system for this
        for opt in &mut self.graphics.entries {
            if let (GraphicsMenuEntry::WindowMode, MenuEntry::Options(_, value, _)) = opt {
                *value = ctx.window.mode as usize;
            }
        }

        match self.current {
            CurrentMenu::MainMenu => match self.main.tick(controller, state) {
                MenuSelectionResult::Selected(MainMenuEntry::Graphics, _) => {
                    self.current = CurrentMenu::GraphicsMenu;
                }
                MenuSelectionResult::Selected(MainMenuEntry::Sound, _) => {
                    self.current = CurrentMenu::SoundMenu;
                }
                MenuSelectionResult::Selected(MainMenuEntry::Controls, _) => {
                    self.current = CurrentMenu::ControlsMenu;
                }
                MenuSelectionResult::Selected(MainMenuEntry::Language, _) => {
                    self.current = CurrentMenu::LanguageMenu;
                }
                MenuSelectionResult::Selected(MainMenuEntry::Behavior, _) => {
                    self.current = CurrentMenu::BehaviorMenu;
                }
                MenuSelectionResult::Selected(MainMenuEntry::Links, _) => {
                    self.current = CurrentMenu::LinksMenu;
                }
                MenuSelectionResult::Selected(MainMenuEntry::Advanced, _) => {
                    self.current = CurrentMenu::AdvancedMenu;
                }
                MenuSelectionResult::Selected(MainMenuEntry::Back, _) | MenuSelectionResult::Canceled => exit_action(),
                _ => (),
            },
            CurrentMenu::GraphicsMenu => match self.graphics.tick(controller, state) {
                MenuSelectionResult::Selected(GraphicsMenuEntry::WindowMode, toggle)
                | MenuSelectionResult::Right(GraphicsMenuEntry::WindowMode, toggle, _)
                | MenuSelectionResult::Left(GraphicsMenuEntry::WindowMode, toggle, _) => {
                    if let MenuEntry::Options(_, value, _) = toggle {
                        let (new_mode, new_value) = match *value {
                            0 => (WindowMode::Fullscreen, 1),
                            1 => (WindowMode::Windowed, 0),
                            _ => unreachable!(),
                        };

                        *value = new_value;
                        state.settings.window_mode = new_mode;
                        ctx.window.mode = new_mode;

                        let _ = state.settings.save(ctx);
                    }
                }
                MenuSelectionResult::Selected(GraphicsMenuEntry::VSyncMode, toggle)
                | MenuSelectionResult::Right(GraphicsMenuEntry::VSyncMode, toggle, _) => {
                    if let MenuEntry::DescriptiveOptions(_, value, _, _) = toggle {
                        let (new_mode, new_value) = match *value {
                            0 => (VSyncMode::VSync, 1),
                            1 => (VSyncMode::VRRTickSync1x, 2),
                            2 => (VSyncMode::VRRTickSyncAuto, 3),
                            _ => (VSyncMode::Uncapped, 0),
                        };

                        *value = new_value;
                        state.settings.vsync_mode = new_mode;

                        let _ = state.settings.save(ctx);
                    }
                }
                MenuSelectionResult::Left(GraphicsMenuEntry::VSyncMode, toggle, _) => {
                    if let MenuEntry::DescriptiveOptions(_, value, _, _) = toggle {
                        let (new_mode, new_value) = match *value {
                            0 => (VSyncMode::VRRTickSyncAuto, 3),
                            1 => (VSyncMode::Uncapped, 0),
                            2 => (VSyncMode::VSync, 1),
                            _ => (VSyncMode::VRRTickSync1x, 2),
                        };

                        *value = new_value;
                        state.settings.vsync_mode = new_mode;

                        let _ = state.settings.save(ctx);
                    }
                }
                MenuSelectionResult::Selected(GraphicsMenuEntry::AspectRatio, toggle)
                | MenuSelectionResult::Right(GraphicsMenuEntry::AspectRatio, toggle, _) => {
                    if let MenuEntry::Options(_, value, options) = toggle {
                        *value = (*value + 1) % options.len();
                        state.settings.aspect_ratio = aspect_ratio_from_index(*value);
                        let _ = state.settings.save(ctx);
                        state.handle_resize(ctx)?;
                    }
                }
                MenuSelectionResult::Left(GraphicsMenuEntry::AspectRatio, toggle, _) => {
                    if let MenuEntry::Options(_, value, options) = toggle {
                        *value = if *value == 0 { options.len() - 1 } else { *value - 1 };
                        state.settings.aspect_ratio = aspect_ratio_from_index(*value);
                        let _ = state.settings.save(ctx);
                        state.handle_resize(ctx)?;
                    }
                }
                MenuSelectionResult::Selected(GraphicsMenuEntry::ScalingMode, toggle)
                | MenuSelectionResult::Right(GraphicsMenuEntry::ScalingMode, toggle, _)
                | MenuSelectionResult::Left(GraphicsMenuEntry::ScalingMode, toggle, _) => {
                    if let MenuEntry::Options(_, value, options) = toggle {
                        *value = (*value + 1) % options.len();
                        state.settings.scaling_mode = match *value {
                            0 => ScalingMode::Integer,
                            _ => ScalingMode::Scaled,
                        };
                        let _ = state.settings.save(ctx);
                        state.handle_resize(ctx)?;
                    }
                }
                MenuSelectionResult::Selected(GraphicsMenuEntry::InsetMode, toggle)
                | MenuSelectionResult::Right(GraphicsMenuEntry::InsetMode, toggle, _)
                | MenuSelectionResult::Left(GraphicsMenuEntry::InsetMode, toggle, _) => {
                    if let MenuEntry::Options(_, value, options) = toggle {
                        *value = (*value + 1) % options.len();
                        state.settings.inset_mode = match *value {
                            0 => InsetMode::FillScreen,
                            _ => InsetMode::FitSafeArea,
                        };
                        let _ = state.settings.save(ctx);
                        state.handle_resize(ctx)?;
                    }
                }
                MenuSelectionResult::Selected(GraphicsMenuEntry::LightingEffects, toggle) => {
                    if let MenuEntry::Toggle(_, value) = toggle {
                        state.settings.shader_effects = !state.settings.shader_effects;
                        let _ = state.settings.save(ctx);

                        *value = state.settings.shader_effects;
                    }
                }
                MenuSelectionResult::Selected(GraphicsMenuEntry::WeaponLightCone, toggle) => {
                    if let MenuEntry::Toggle(_, value) = toggle {
                        state.settings.light_cone = !state.settings.light_cone;
                        let _ = state.settings.save(ctx);

                        *value = state.settings.light_cone;
                    }
                }
                MenuSelectionResult::Selected(GraphicsMenuEntry::ScreenShake, toggle)
                | MenuSelectionResult::Right(GraphicsMenuEntry::ScreenShake, toggle, _) => {
                    if let MenuEntry::Options(_, value, _) = toggle {
                        let (new_intensity, new_value) = match *value {
                            0 => (ScreenShakeIntensity::Half, 1),
                            1 => (ScreenShakeIntensity::Off, 2),
                            _ => (ScreenShakeIntensity::Full, 0),
                        };

                        *value = new_value;
                        state.settings.screen_shake_intensity = new_intensity;

                        let _ = state.settings.save(ctx);
                    }
                }
                MenuSelectionResult::Left(GraphicsMenuEntry::ScreenShake, toggle, _) => {
                    if let MenuEntry::Options(_, value, _) = toggle {
                        let (new_intensity, new_value) = match *value {
                            0 => (ScreenShakeIntensity::Off, 2),
                            1 => (ScreenShakeIntensity::Full, 0),
                            _ => (ScreenShakeIntensity::Half, 1),
                        };

                        *value = new_value;
                        state.settings.screen_shake_intensity = new_intensity;

                        let _ = state.settings.save(ctx);
                    }
                }
                MenuSelectionResult::Selected(GraphicsMenuEntry::MotionInterpolation, toggle) => {
                    if let MenuEntry::Toggle(_, value) = toggle {
                        state.settings.motion_interpolation = !state.settings.motion_interpolation;
                        let _ = state.settings.save(ctx);

                        *value = state.settings.motion_interpolation;
                    }
                }
                MenuSelectionResult::Selected(GraphicsMenuEntry::SubpixelScrolling, toggle) => {
                    if let MenuEntry::Toggle(_, value) = toggle {
                        state.settings.subpixel_coords = !state.settings.subpixel_coords;
                        let _ = state.settings.save(ctx);

                        *value = state.settings.subpixel_coords;
                    }
                }
                MenuSelectionResult::Selected(GraphicsMenuEntry::OriginalTextures, toggle) => {
                    if let MenuEntry::Toggle(_, value) = toggle {
                        state.settings.original_textures = !state.settings.original_textures;
                        if self.on_title {
                            state.reload_resources(ctx)?;
                        } else {
                            state.reload_graphics();
                        }
                        let _ = state.settings.save(ctx);

                        *value = state.settings.original_textures;
                    }
                }
                MenuSelectionResult::Selected(GraphicsMenuEntry::SeasonalTextures, toggle) => {
                    if let MenuEntry::Toggle(_, value) = toggle {
                        state.settings.seasonal_textures = !state.settings.seasonal_textures;
                        state.reload_graphics();
                        let _ = state.settings.save(ctx);

                        *value = state.settings.seasonal_textures;
                    }
                }
                MenuSelectionResult::Selected(GraphicsMenuEntry::Back, _) | MenuSelectionResult::Canceled => {
                    self.current = CurrentMenu::MainMenu
                }
                _ => (),
            },
            CurrentMenu::SoundMenu => match self.sound.tick(controller, state) {
                MenuSelectionResult::Left(SoundMenuEntry::MusicVolume, bgm, direction)
                | MenuSelectionResult::Right(SoundMenuEntry::MusicVolume, bgm, direction) => {
                    if let MenuEntry::OptionsBar(_, value) = bgm {
                        *value = (*value * 10.0 + (direction as f32)).clamp(0.0, 10.0) / 10.0;
                        state.settings.bgm_volume = *value;
                        state.sound_manager.set_song_volume(*value);

                        let _ = state.settings.save(ctx);
                    }
                }
                MenuSelectionResult::Left(SoundMenuEntry::EffectsVolume, sfx, direction)
                | MenuSelectionResult::Right(SoundMenuEntry::EffectsVolume, sfx, direction) => {
                    if let MenuEntry::OptionsBar(_, value) = sfx {
                        *value = (*value * 10.0 + (direction as f32)).clamp(0.0, 10.0) / 10.0;
                        state.settings.sfx_volume = *value;
                        state.sound_manager.set_sfx_volume(*value);

                        let _ = state.settings.save(ctx);
                    }
                }
                MenuSelectionResult::Selected(SoundMenuEntry::BGMInterpolation, toggle)
                | MenuSelectionResult::Right(SoundMenuEntry::BGMInterpolation, toggle, _) => {
                    if let MenuEntry::DescriptiveOptions(_, value, _, _) = toggle {
                        let (new_mode, new_value) = match *value {
                            0 => (InterpolationMode::Linear, 1),
                            1 => (InterpolationMode::Cosine, 2),
                            2 => (InterpolationMode::Cubic, 3),
                            3 => (InterpolationMode::Polyphase, 4),
                            _ => (InterpolationMode::Nearest, 0),
                        };

                        *value = new_value;
                        state.settings.organya_interpolation = new_mode;
                        state.sound_manager.set_org_interpolation(new_mode);
                        let _ = state.settings.save(ctx);
                    }
                }
                MenuSelectionResult::Left(SoundMenuEntry::BGMInterpolation, toggle, _) => {
                    if let MenuEntry::DescriptiveOptions(_, value, _, _) = toggle {
                        let (new_mode, new_value) = match *value {
                            0 => (InterpolationMode::Polyphase, 4),
                            1 => (InterpolationMode::Nearest, 0),
                            2 => (InterpolationMode::Linear, 1),
                            3 => (InterpolationMode::Cosine, 2),
                            _ => (InterpolationMode::Cubic, 3),
                        };

                        *value = new_value;
                        state.settings.organya_interpolation = new_mode;
                        state.sound_manager.set_org_interpolation(new_mode);
                        let _ = state.settings.save(ctx);
                    }
                }
                MenuSelectionResult::Selected(SoundMenuEntry::Soundtrack, _) => {
                    let mut active_soundtrack = SoundtrackMenuEntry::Soundtrack(0);

                    for (id, entry) in &self.soundtrack.entries {
                        if let MenuEntry::Active(soundtrack) = entry {
                            if soundtrack == &state.get_localized_soundtrack_name(&state.settings.soundtrack) {
                                active_soundtrack = *id;
                                let _ = state.settings.save(ctx);
                                break;
                            }
                        }
                    }

                    self.soundtrack.selected = active_soundtrack;

                    self.current = CurrentMenu::SoundtrackMenu
                }
                MenuSelectionResult::Selected(SoundMenuEntry::Back, _) | MenuSelectionResult::Canceled => {
                    self.current = CurrentMenu::MainMenu
                }
                _ => (),
            },
            CurrentMenu::ControlsMenu => {
                let cm = &mut self.current;
                self.controls_menu.tick(
                    &mut || {
                        *cm = CurrentMenu::MainMenu;
                    },
                    controller,
                    state,
                    ctx,
                )?;
            }
            CurrentMenu::LanguageMenu => match self.language.tick(controller, state) {
                MenuSelectionResult::Selected(LanguageMenuEntry::Language(new_locale), entry) => {
                    if let MenuEntry::Active(_) = entry {
                        if new_locale == state.settings.locale {
                            self.current = CurrentMenu::MainMenu;
                        } else {
                            state.settings.locale = new_locale;
                            state.update_locale(ctx);

                            let _ = state.settings.save(ctx);

                            let mut new_menu = TitleScene::new();
                            new_menu.open_settings_menu()?;
                            state.next_scene = Some(Box::new(new_menu));
                        }
                    }

                    self.current = CurrentMenu::MainMenu;
                }
                MenuSelectionResult::Selected(LanguageMenuEntry::Back, _) | MenuSelectionResult::Canceled => {
                    self.current = CurrentMenu::MainMenu;
                }
                _ => {}
            },
            CurrentMenu::SoundtrackMenu => match self.soundtrack.tick(controller, state) {
                MenuSelectionResult::Selected(SoundtrackMenuEntry::Soundtrack(_), entry) => {
                    if let MenuEntry::Active(name) = entry {
                        state.settings.soundtrack = state
                            .constants
                            .soundtracks
                            .iter()
                            .find(|s| state.loc.t(format!("soundtrack.{}", s.id).as_str()) == name)
                            .map_or_else(|| name.to_owned(), |s| s.id.clone());

                        if state.settings.soundtrack == "Organya" || state.settings.soundtrack == "オルガーニャ" {
                            state.settings.soundtrack = "organya".to_owned();
                        }

                        let _ = state.settings.save(ctx);

                        self.sound.set_entry(
                            SoundMenuEntry::Soundtrack,
                            MenuEntry::Active(state.loc.tt(
                                "menus.options_menu.sound_menu.soundtrack",
                                &[(
                                    "soundtrack",
                                    state.get_localized_soundtrack_name(&state.settings.soundtrack).as_str(),
                                )],
                            )),
                        );
                        state.sound_manager.reload_songs(&state.constants, &state.settings, ctx)?;
                    }

                    self.current = CurrentMenu::SoundMenu;
                }
                MenuSelectionResult::Selected(SoundtrackMenuEntry::Back, _) | MenuSelectionResult::Canceled => {
                    self.current = CurrentMenu::SoundMenu;
                }
                _ => (),
            },
            CurrentMenu::BehaviorMenu => match self.behavior.tick(controller, state) {
                MenuSelectionResult::Selected(BehaviorMenuEntry::GameTiming, toggle) => {
                    if let MenuEntry::Options(_, value, _) = toggle {
                        match state.settings.timing_mode {
                            TimingMode::_50Hz => {
                                state.settings.timing_mode = TimingMode::_60Hz;
                                *value = 1;
                            }
                            TimingMode::_60Hz => {
                                state.settings.timing_mode = TimingMode::_50Hz;
                                *value = 0;
                            }
                            _ => {}
                        }
                        let _ = state.settings.save(ctx);
                    }
                }
                MenuSelectionResult::Selected(BehaviorMenuEntry::PauseOnFocusLoss, toggle) => {
                    if let MenuEntry::Toggle(_, value) = toggle {
                        state.settings.pause_on_focus_loss = !state.settings.pause_on_focus_loss;
                        let _ = state.settings.save(ctx);

                        *value = state.settings.pause_on_focus_loss;
                    }
                }
                MenuSelectionResult::Selected(BehaviorMenuEntry::AllowStrafe, toggle) => {
                    if let MenuEntry::Toggle(_, value) = toggle {
                        state.settings.allow_strafe = !state.settings.allow_strafe;
                        let _ = state.settings.save(ctx);

                        *value = state.settings.allow_strafe;
                    }
                }

                MenuSelectionResult::Selected(BehaviorMenuEntry::HudShockOff, toggle) => {
                    if let MenuEntry::Toggle(_, value) = toggle {
                        state.settings.hud_shock_off = !state.settings.hud_shock_off;
                        let _ = state.settings.save(ctx);

                        *value = state.settings.hud_shock_off;
                    }
                }

                MenuSelectionResult::Selected(BehaviorMenuEntry::CutsceneSkipMode, toggle)
                | MenuSelectionResult::Right(BehaviorMenuEntry::CutsceneSkipMode, toggle, _) => {
                    if let MenuEntry::Options(_, value, _) = toggle {
                        let (new_mode, new_value) = match state.settings.cutscene_skip_mode {
                            CutsceneSkipMode::Hold => (CutsceneSkipMode::FastForward, 1),
                            CutsceneSkipMode::FastForward => (CutsceneSkipMode::Auto, 2),
                            CutsceneSkipMode::Auto => (CutsceneSkipMode::Hold, 0),
                        };

                        state.settings.cutscene_skip_mode = new_mode;
                        *value = new_value;
                        let _ = state.settings.save(ctx);
                    }
                }
                MenuSelectionResult::Left(BehaviorMenuEntry::CutsceneSkipMode, toggle, _) => {
                    if let MenuEntry::Options(_, value, _) = toggle {
                        let (new_mode, new_value) = match state.settings.cutscene_skip_mode {
                            CutsceneSkipMode::Hold => (CutsceneSkipMode::Auto, 2),
                            CutsceneSkipMode::FastForward => (CutsceneSkipMode::Hold, 0),
                            CutsceneSkipMode::Auto => (CutsceneSkipMode::FastForward, 1),
                        };

                        state.settings.cutscene_skip_mode = new_mode;
                        *value = new_value;
                        let _ = state.settings.save(ctx);
                    }
                }
                #[cfg(feature = "discord-rpc")]
                MenuSelectionResult::Selected(BehaviorMenuEntry::DiscordRPC, toggle) => {
                    if let MenuEntry::Toggle(_, value) = toggle {
                        state.settings.discord_rpc = !state.settings.discord_rpc;
                        let _ = state.settings.save(ctx);

                        *value = state.settings.discord_rpc;
                        state.discord_rpc.enabled = state.settings.discord_rpc;

                        if state.discord_rpc.enabled {
                            if !state.discord_rpc.ready {
                                state.discord_rpc.start()?;
                            }

                            state.discord_rpc.set_idling()?;
                        } else {
                            state.discord_rpc.clear()?;
                        }
                    }
                }
                MenuSelectionResult::Selected(BehaviorMenuEntry::Back, _) | MenuSelectionResult::Canceled => {
                    self.current = CurrentMenu::MainMenu;
                }
                _ => (),
            },
            CurrentMenu::LinksMenu => match self.links.tick(controller, state) {
                MenuSelectionResult::Selected(LinksMenuEntry::Link(url), _) => {
                    if let Err(e) = browser::open(&url) {
                        log::warn!("Error opening web browser: {}", e);
                    }
                }
                MenuSelectionResult::Selected(LinksMenuEntry::Back, _) | MenuSelectionResult::Canceled => {
                    self.current = CurrentMenu::MainMenu;
                }
                _ => (),
            },
            CurrentMenu::AdvancedMenu => match self.advanced.tick(controller, state) {
                MenuSelectionResult::Selected(AdvancedMenuEntry::OpenUserData, _) => {
                    if let Some(fs_container) = &state.fs_container {
                        fs_container.open_user_directory()?;
                    }
                }
                MenuSelectionResult::Selected(AdvancedMenuEntry::OpenGameData, _) => {
                    if let Some(fs_container) = &state.fs_container {
                        fs_container.open_game_directory()?;
                    }
                }
                MenuSelectionResult::Selected(AdvancedMenuEntry::MakePortable, _) => {
                    self.current = CurrentMenu::PortableMenu;
                }
                MenuSelectionResult::Selected(AdvancedMenuEntry::Back, _) | MenuSelectionResult::Canceled => {
                    self.current = CurrentMenu::MainMenu;
                }
                _ => {}
            },
            CurrentMenu::PortableMenu => match self.portable.tick(controller, state) {
                MenuSelectionResult::Selected(PortableMenuEntry::Yes, _) => {
                    if let Some(fs_container) = &mut state.fs_container {
                        fs_container.make_portable_user_directory(ctx)?;
                        state.next_scene = Some(Box::new(TitleScene::new()));
                    }
                }
                MenuSelectionResult::Selected(PortableMenuEntry::No, _) | MenuSelectionResult::Canceled => {
                    self.current = CurrentMenu::AdvancedMenu;
                }
                _ => {}
            },
        }
        Ok(())
    }

    pub fn draw(&self, state: &mut SharedGameState, ctx: &mut Context) -> GameResult {
        match self.current {
            CurrentMenu::MainMenu => self.main.draw(state, ctx)?,
            CurrentMenu::GraphicsMenu => self.graphics.draw(state, ctx)?,
            CurrentMenu::SoundMenu => self.sound.draw(state, ctx)?,
            CurrentMenu::SoundtrackMenu => self.soundtrack.draw(state, ctx)?,
            CurrentMenu::ControlsMenu => self.controls_menu.draw(state, ctx)?,
            CurrentMenu::LanguageMenu => self.language.draw(state, ctx)?,
            CurrentMenu::BehaviorMenu => self.behavior.draw(state, ctx)?,
            CurrentMenu::LinksMenu => self.links.draw(state, ctx)?,
            CurrentMenu::AdvancedMenu => self.advanced.draw(state, ctx)?,
            CurrentMenu::PortableMenu => self.portable.draw(state, ctx)?,
        }

        Ok(())
    }
}

/// Aspect-ratio presets shown in the Graphics menu.
/// Update this list to add/remove menu entries - the labels and index lookups flow from here,
/// so you don't have to edit three places in sync.
const ASPECT_PRESETS: &[(u32, u32)] = &[(4, 3), (16, 9), (16, 10), (5, 3)];

/// Special (non-numeric) aspect modes that precede the numeric presets. Keep the order in sync
/// with the `aspect_ratio_index` / `aspect_ratio_from_index` match arms.
const ASPECT_SPECIAL: &[&str] = &["default", "unrestricted", "stretch"];

fn aspect_ratio_option_labels(state: &SharedGameState) -> Vec<String> {
    let mut v = Vec::with_capacity(ASPECT_SPECIAL.len() + ASPECT_PRESETS.len());
    for id in ASPECT_SPECIAL {
        v.push(state.loc.t(&format!("menus.options_menu.graphics_menu.aspect_ratio.{}", id)).to_owned());
    }
    v.extend(ASPECT_PRESETS.iter().map(|(w, h)| format!("{}:{}", w, h)));
    v
}

fn aspect_ratio_index(value: &str) -> usize {
    match AspectRatio::parse(value) {
        AspectRatio::Default => 0,
        AspectRatio::Unrestricted => 1,
        AspectRatio::Stretch => 2,
        AspectRatio::Locked { w, h } => ASPECT_PRESETS
            .iter()
            .position(|&(pw, ph)| pw == w && ph == h)
            .map_or(0, |i| i + ASPECT_SPECIAL.len()),
    }
}

fn aspect_ratio_from_index(index: usize) -> String {
    if let Some(special) = ASPECT_SPECIAL.get(index) {
        return (*special).to_owned();
    }
    let preset_idx = index - ASPECT_SPECIAL.len();
    if let Some(&(w, h)) = ASPECT_PRESETS.get(preset_idx) {
        format!("{}:{}", w, h)
    } else {
        "default".to_owned()
    }
}
