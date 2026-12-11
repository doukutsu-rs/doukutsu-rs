use std::collections::HashMap;
use std::io::{BufReader, Read, Seek, SeekFrom};

use image::RgbaImage;
use itertools::Itertools;

use crate::common;
use crate::common::{Rect, FILE_TYPES};
use crate::engine_constants::EngineConstants;
use crate::framework::backend::BackendTexture;
use crate::framework::context::Context;
use crate::framework::error::{GameError, GameResult};
use crate::framework::filesystem;
use crate::framework::graphics::{create_texture, FilterMode};
use crate::framework::render::sprite_batch::{SpriteBatch as FrameworkSpriteBatch, SpriteBatchCommand};

pub static mut I_MAG: f32 = 1.0;
pub static mut G_MAG: f32 = 1.0;

/// Coordinate space contract for the `add*` family below: positions are in
/// logical (viewport) pixels. Implementations multiply by `I_MAG`
/// internally to reach canvas pixels. Do not pre-multiply call-site
/// coordinates by `state.scale` - that double-applies the scale and produces
/// errors that grow quadratically with the pixel scale (invisible at 1×/2×,
/// many pixels off at 4K).
pub trait SpriteBatch {
    fn width(&self) -> usize;

    fn height(&self) -> usize;

    fn dimensions(&self) -> (usize, usize);

    fn real_dimensions(&self) -> (usize, usize);

    fn scale(&self) -> (f32, f32);

    fn has_glow_layer(&self) -> bool;

    fn has_normal_layer(&self) -> bool;

    fn glow(&mut self) -> Option<&mut dyn SpriteBatch> {
        None
    }

    fn normal(&mut self) -> Option<&mut dyn SpriteBatch> {
        None
    }

    fn to_rect(&self) -> common::Rect<usize>;

    fn clear(&mut self);

    fn add(&mut self, x: f32, y: f32);

    fn add_rect(&mut self, x: f32, y: f32, rect: &common::Rect<u16>);

    fn add_rect_flip(&mut self, x: f32, y: f32, flip_x: bool, flip_y: bool, rect: &common::Rect<u16>);

    fn add_rect_tinted(&mut self, x: f32, y: f32, color: (u8, u8, u8, u8), rect: &common::Rect<u16>);

    fn add_rect_flip_tinted(
        &mut self,
        x: f32,
        y: f32,
        flip_x: bool,
        flip_y: bool,
        color: (u8, u8, u8, u8),
        rect: &common::Rect<u16>,
    );

    fn add_rect_scaled(&mut self, x: f32, y: f32, scale_x: f32, scale_y: f32, rect: &common::Rect<u16>);

    fn add_rect_scaled_tinted(
        &mut self,
        x: f32,
        y: f32,
        color: (u8, u8, u8, u8),
        scale_x: f32,
        scale_y: f32,
        rect: &common::Rect<u16>,
    );

    fn draw(&mut self, ctx: &mut Context) -> GameResult;

    fn draw_filtered(&mut self, _filter: FilterMode, _ctx: &mut Context) -> GameResult;

    fn get_texture(&self) -> Option<&Box<dyn BackendTexture>>;
}

pub struct DummyBatch;

impl SpriteBatch for DummyBatch {
    fn width(&self) -> usize {
        1
    }

    fn height(&self) -> usize {
        1
    }

    fn dimensions(&self) -> (usize, usize) {
        (1, 1)
    }

    fn real_dimensions(&self) -> (usize, usize) {
        (1, 1)
    }

    fn scale(&self) -> (f32, f32) {
        (1.0, 1.0)
    }

    fn has_glow_layer(&self) -> bool {
        false
    }

    fn has_normal_layer(&self) -> bool {
        false
    }

    fn to_rect(&self) -> Rect<usize> {
        Rect::new(0, 0, 1, 1)
    }

    fn clear(&mut self) {}

    fn add(&mut self, _x: f32, _y: f32) {}

    fn add_rect(&mut self, _x: f32, _y: f32, _rect: &Rect<u16>) {}

    fn add_rect_flip(&mut self, _x: f32, _y: f32, _flip_x: bool, _flip_y: bool, _rect: &Rect<u16>) {}

    fn add_rect_tinted(&mut self, _x: f32, _y: f32, _color: (u8, u8, u8, u8), _rect: &Rect<u16>) {}

    fn add_rect_flip_tinted(
        &mut self,
        _x: f32,
        _y: f32,
        _flip_x: bool,
        _flip_y: bool,
        _color: (u8, u8, u8, u8),
        _rect: &Rect<u16>,
    ) {
    }

    fn add_rect_scaled(&mut self, _x: f32, _y: f32, _scale_x: f32, _scale_y: f32, _rect: &Rect<u16>) {}

    fn add_rect_scaled_tinted(
        &mut self,
        _x: f32,
        _y: f32,
        _color: (u8, u8, u8, u8),
        _scale_x: f32,
        _scale_y: f32,
        _rect: &Rect<u16>,
    ) {
    }

    fn draw(&mut self, _ctx: &mut Context) -> GameResult {
        Ok(())
    }

    fn draw_filtered(&mut self, _filter: FilterMode, _ctx: &mut Context) -> GameResult {
        Ok(())
    }

    fn get_texture(&self) -> Option<&Box<dyn BackendTexture>> {
        None
    }
}

pub struct SubBatch {
    batch: FrameworkSpriteBatch,
    width: u16,
    height: u16,
    real_width: u16,
    real_height: u16,
    scale_x: f32,
    scale_y: f32,
}

pub struct CombinedBatch {
    main_batch: SubBatch,
    glow_batch: Option<SubBatch>,
}

impl SpriteBatch for SubBatch {
    #[inline(always)]
    fn width(&self) -> usize {
        self.width as _
    }

    #[inline(always)]
    fn height(&self) -> usize {
        self.height as _
    }

    #[inline(always)]
    fn dimensions(&self) -> (usize, usize) {
        (self.width as _, self.height as _)
    }

    #[inline(always)]
    fn real_dimensions(&self) -> (usize, usize) {
        (self.real_width as _, self.real_height as _)
    }

    #[inline(always)]
    fn scale(&self) -> (f32, f32) {
        (self.scale_x, self.scale_y)
    }

    #[inline(always)]
    fn has_glow_layer(&self) -> bool {
        false
    }

    #[inline(always)]
    fn has_normal_layer(&self) -> bool {
        false
    }

    #[inline(always)]
    fn to_rect(&self) -> common::Rect<usize> {
        common::Rect::<usize>::new(0, 0, self.width as _, self.height as _)
    }

    #[inline(always)]
    fn clear(&mut self) {
        self.batch.clear();
    }

    fn add(&mut self, x: f32, y: f32) {
        let mag = unsafe { I_MAG };

        self.batch.add(SpriteBatchCommand::DrawRect(
            Rect { left: 0 as f32, top: 0 as f32, right: self.real_width as f32, bottom: self.real_height as f32 },
            Rect {
                left: x * mag,
                top: y * mag,
                right: (x + self.width() as f32) * mag,
                bottom: (y + self.height() as f32) * mag,
            },
        ));
    }

    #[inline(always)]
    fn add_rect(&mut self, x: f32, y: f32, rect: &common::Rect<u16>) {
        self.add_rect_scaled(x, y, 1.0, 1.0, rect)
    }

    fn add_rect_flip(&mut self, x: f32, y: f32, flip_x: bool, flip_y: bool, rect: &common::Rect<u16>) {
        if (rect.right - rect.left) == 0 || (rect.bottom - rect.top) == 0 {
            return;
        }

        let mag = unsafe { I_MAG };

        self.batch.add(SpriteBatchCommand::DrawRectFlip(
            Rect {
                left: rect.left as f32 / self.scale_x,
                top: rect.top as f32 / self.scale_y,
                right: rect.right as f32 / self.scale_x,
                bottom: rect.bottom as f32 / self.scale_y,
            },
            Rect {
                left: x * mag,
                top: y * mag,
                right: (x + rect.width() as f32) * mag,
                bottom: (y + rect.height() as f32) * mag,
            },
            flip_x,
            flip_y,
        ));
    }

    #[inline(always)]
    fn add_rect_tinted(&mut self, x: f32, y: f32, color: (u8, u8, u8, u8), rect: &common::Rect<u16>) {
        self.add_rect_scaled_tinted(x, y, color, 1.0, 1.0, rect)
    }

    fn add_rect_flip_tinted(
        &mut self,
        x: f32,
        y: f32,
        flip_x: bool,
        flip_y: bool,
        color: (u8, u8, u8, u8),
        rect: &common::Rect<u16>,
    ) {
        if (rect.right.saturating_sub(rect.left)) == 0 || (rect.bottom.saturating_sub(rect.top)) == 0 {
            return;
        }

        let mag = unsafe { I_MAG };

        self.batch.add(SpriteBatchCommand::DrawRectFlipTinted(
            Rect {
                left: rect.left as f32 / self.scale_x,
                top: rect.top as f32 / self.scale_y,
                right: rect.right as f32 / self.scale_x,
                bottom: rect.bottom as f32 / self.scale_y,
            },
            Rect {
                left: x * mag,
                top: y * mag,
                right: (x + rect.width() as f32) * mag,
                bottom: (y + rect.height() as f32) * mag,
            },
            flip_x,
            flip_y,
            color.into(),
        ));
    }

    fn add_rect_scaled(&mut self, x: f32, y: f32, scale_x: f32, scale_y: f32, rect: &common::Rect<u16>) {
        if (rect.right.saturating_sub(rect.left)) == 0 || (rect.bottom.saturating_sub(rect.top)) == 0 {
            return;
        }

        let mag = unsafe { I_MAG };

        self.batch.add(SpriteBatchCommand::DrawRect(
            Rect {
                left: rect.left as f32 / self.scale_x,
                top: rect.top as f32 / self.scale_y,
                right: rect.right as f32 / self.scale_x,
                bottom: rect.bottom as f32 / self.scale_y,
            },
            Rect {
                left: x * mag,
                top: y * mag,
                right: (x + rect.width() as f32 * scale_x) * mag,
                bottom: (y + rect.height() as f32 * scale_y) * mag,
            },
        ));
    }

    fn add_rect_scaled_tinted(
        &mut self,
        x: f32,
        y: f32,
        color: (u8, u8, u8, u8),
        scale_x: f32,
        scale_y: f32,
        rect: &common::Rect<u16>,
    ) {
        if (rect.right.saturating_sub(rect.left)) == 0 || (rect.bottom.saturating_sub(rect.top)) == 0 {
            return;
        }

        let mag = unsafe { I_MAG };

        self.batch.add(SpriteBatchCommand::DrawRectTinted(
            Rect {
                left: rect.left as f32 / self.scale_x,
                top: rect.top as f32 / self.scale_y,
                right: rect.right as f32 / self.scale_x,
                bottom: rect.bottom as f32 / self.scale_y,
            },
            Rect {
                left: x * mag,
                top: y * mag,
                right: (x + rect.width() as f32 * scale_x) * mag,
                bottom: (y + rect.height() as f32 * scale_y) * mag,
            },
            color.into(),
        ));
    }

    #[inline(always)]
    fn draw(&mut self, ctx: &mut Context) -> GameResult {
        self.draw_filtered(FilterMode::Nearest, ctx)
    }

    fn draw_filtered(&mut self, _filter: FilterMode, ctx: &mut Context) -> GameResult {
        //self.batch.set_filter(filter);
        self.batch.draw(ctx)?;
        self.batch.clear();
        Ok(())
    }

    fn get_texture(&self) -> Option<&Box<dyn BackendTexture>> {
        None // TODO: expose texture from framework SpriteBatch
    }
}

impl SpriteBatch for CombinedBatch {
    fn width(&self) -> usize {
        self.main_batch.width as _
    }

    fn height(&self) -> usize {
        self.main_batch.height as _
    }

    fn dimensions(&self) -> (usize, usize) {
        self.main_batch.dimensions()
    }

    fn real_dimensions(&self) -> (usize, usize) {
        self.main_batch.real_dimensions()
    }

    fn scale(&self) -> (f32, f32) {
        self.main_batch.scale()
    }

    fn has_glow_layer(&self) -> bool {
        self.glow_batch.is_some()
    }

    fn has_normal_layer(&self) -> bool {
        false
    }

    fn glow(&mut self) -> Option<&mut dyn SpriteBatch> {
        self.glow_batch.as_mut().map(|batch| batch as &mut dyn SpriteBatch)
    }

    fn to_rect(&self) -> Rect<usize> {
        self.main_batch.to_rect()
    }

    fn clear(&mut self) {
        self.main_batch.clear()
    }

    fn add(&mut self, x: f32, y: f32) {
        self.main_batch.add(x, y)
    }

    fn add_rect(&mut self, x: f32, y: f32, rect: &Rect<u16>) {
        self.main_batch.add_rect(x, y, rect)
    }

    fn add_rect_flip(&mut self, x: f32, y: f32, flip_x: bool, flip_y: bool, rect: &Rect<u16>) {
        self.main_batch.add_rect_flip(x, y, flip_x, flip_y, rect)
    }

    fn add_rect_tinted(&mut self, x: f32, y: f32, color: (u8, u8, u8, u8), rect: &Rect<u16>) {
        self.main_batch.add_rect_tinted(x, y, color, rect)
    }

    fn add_rect_flip_tinted(
        &mut self,
        x: f32,
        y: f32,
        flip_x: bool,
        flip_y: bool,
        color: (u8, u8, u8, u8),
        rect: &common::Rect<u16>,
    ) {
        self.main_batch.add_rect_flip_tinted(x, y, flip_x, flip_y, color, rect)
    }

    fn add_rect_scaled(&mut self, x: f32, y: f32, scale_x: f32, scale_y: f32, rect: &Rect<u16>) {
        self.main_batch.add_rect_scaled(x, y, scale_x, scale_y, rect)
    }

    fn add_rect_scaled_tinted(
        &mut self,
        x: f32,
        y: f32,
        color: (u8, u8, u8, u8),
        scale_x: f32,
        scale_y: f32,
        rect: &Rect<u16>,
    ) {
        self.main_batch.add_rect_scaled_tinted(x, y, color, scale_x, scale_y, rect)
    }

    fn draw(&mut self, ctx: &mut Context) -> GameResult {
        self.main_batch.draw(ctx)
    }

    fn draw_filtered(&mut self, filter: FilterMode, ctx: &mut Context) -> GameResult {
        self.main_batch.draw_filtered(filter, ctx)
    }

    fn get_texture(&self) -> Option<&Box<dyn BackendTexture>> {
        self.main_batch.get_texture()
    }
}

pub struct TextureSet {
    pub tex_map: HashMap<String, Box<dyn SpriteBatch>>,
    dummy_batch: Box<dyn SpriteBatch>,
}

impl TextureSet {
    pub fn new() -> TextureSet {
        TextureSet { tex_map: HashMap::new(), dummy_batch: Box::new(DummyBatch) }
    }

    pub fn unload_all(&mut self) {
        self.tex_map.clear();
    }

    fn make_transparent(rgba: &mut RgbaImage) {
        for (r, g, b, a) in rgba.iter_mut().tuples() {
            if *r == 0 && *g == 0 && *b == 0 {
                *a = 0;
            }
        }
    }

    fn load_image(&self, ctx: &mut Context, roots: &Vec<String>, path: &str) -> GameResult<Box<dyn BackendTexture>> {
        let img = {
            let mut buf = [0u8; 8];

            // If a provided texture is "hi-res only", the provided path may not be the texture name, but its full path.
            // Since the path "/" may not awlays been present in the path list, we need to check whether `path` var is a full path to the texture
            // (whether `path` exists as a file relative to the game data dir).
            let mut reader = filesystem::open_find(ctx, roots, path).or(filesystem::open(ctx, format!("/{path}")))?;
            reader.read_exact(&mut buf)?;
            reader.seek(SeekFrom::Start(0))?;

            let image = image::load(BufReader::new(reader), image::guess_format(&buf)?)?;
            let mut rgba = image.to_rgba8();
            if image.color().channel_count() != 4 {
                TextureSet::make_transparent(&mut rgba);
            }
            rgba
        };
        let (width, height) = img.dimensions();

        create_texture(ctx, width as u16, height as u16, &img)
    }

    pub fn find_texture(ctx: &Context, roots: &Vec<String>, name: &str, ignore_ogph: bool) -> Option<String> {
        let mut file_path: Option<String> = None;

        let path = FILE_TYPES.iter().map(|ext| [name, ext].join("")).find(|path| {
            for root in roots {
                if ignore_ogph && root.contains("ogph/") {
                    continue;
                }

                let mut full_path = root.to_string();
                full_path.push_str(path);

                if ctx.filesystem.exists(&full_path) {
                    // We assume the first and last character in the root path is /
                    file_path = Some(full_path.split_off(1));
                    return true;
                }
            }

            false
        });

        if path.is_some() && ignore_ogph {
            // Return full path for "always hi-res" textures,
            // otherwise the ogph version of the texture will be loaded by `Self::load_image`.
            return file_path;
        }

        path
    }

    pub fn load_texture(
        &self,
        ctx: &mut Context,
        constants: &EngineConstants,
        name: &str,
    ) -> GameResult<Box<dyn SpriteBatch>> {
        let ignore_ogph = constants.ignore_ogph_textures.contains(&(name.to_lowercase()));

        let path = Self::find_texture(ctx, &constants.base_paths, name, ignore_ogph)
            .ok_or_else(|| GameError::ResourceLoadError(format!("Texture \"{}\" is missing.", name)))?;

        let glow_path = Self::find_texture(ctx, &constants.base_paths, &[name, ".glow"].join(""), ignore_ogph);

        log::info!("Loading texture: {} -> {}", name, path);

        fn make_batch(
            ctx: &mut Context,
            name: &str,
            constants: &EngineConstants,
            texture: Box<dyn BackendTexture>,
            ignore_ogph: bool,
        ) -> GameResult<SubBatch> {
            let size = texture.dimensions();

            let orig_dimensions = constants.tex_sizes.get(name).unwrap_or(&size);

            let scale =
                if f32::abs((orig_dimensions.0 as f32 / size.0 as f32) - (orig_dimensions.1 as f32 / size.1 as f32))
                    <= f32::EPSILON
                {
                    orig_dimensions.0 as f32 / size.0 as f32
                } else if constants.is_cs_plus
                    && constants.base_paths.iter().any(|p| p.contains("/ogph"))
                    && !ignore_ogph
                {
                    1.0
                } else if constants.is_cs_plus {
                    0.5
                } else {
                    1.0
                };

            let width = (size.0 as f32 * scale) as _;
            let height = (size.1 as f32 * scale) as _;

            let batch = FrameworkSpriteBatch::new(ctx, texture)?;

            Ok(SubBatch {
                batch,
                width,
                height,
                scale_x: scale,
                scale_y: scale,
                real_width: size.0 as _,
                real_height: size.1 as _,
            })
        }

        let main_tex = self.load_image(ctx, &constants.base_paths, &path)?;
        let main_batch = make_batch(ctx, name, constants, main_tex, ignore_ogph)?;
        let glow_batch = if let Some(glow_path) = glow_path {
            match self.load_image(ctx, &constants.base_paths, &glow_path) {
                Ok(tex) => Some(make_batch(ctx, name, constants, tex, ignore_ogph)?),
                Err(_) => None,
            }
        } else {
            None
        };

        Ok(Box::new(CombinedBatch { main_batch, glow_batch }))
    }

    pub fn get_or_load_batch(
        &mut self,
        ctx: &mut Context,
        constants: &EngineConstants,
        name: &str,
    ) -> GameResult<&mut Box<dyn SpriteBatch>> {
        if ctx.headless {
            return Ok(&mut self.dummy_batch);
        }

        if !self.tex_map.contains_key(name) {
            let batch = self.load_texture(ctx, constants, name)?;
            self.tex_map.insert(name.to_owned(), batch);
        }

        Ok(self.tex_map.get_mut(name).unwrap())
    }
}
