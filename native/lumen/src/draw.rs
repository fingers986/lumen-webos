use crate::ffi::*;
use crate::gfx::{Gfx, Program, Tex, DESIGN_H, DESIGN_W};
use crate::look::Look;
use crate::pictures::Pictures;
use crate::shaders;
use crate::text::{inked, Fonts, Line, Shadow};
use std::collections::HashMap;
use std::ffi::CString;


pub(crate) const DEFAULT_SCROLL_FADE: f32 = 40.0;
// Neutral face shared by Settings controls and Home context-menu focus.
pub(crate) const FOCUS_FACE_GRAY: f32 = 230.0 / 255.0;

const SETTINGS_AMBIENT_GRAY: f32 = 20.0 / 255.0;
const SETTINGS_AMBIENT_DOWNSAMPLE: [i32; 4] = [2, 2, 2, 3];

const GLASS_SHADOW_SIDE: f32 = 19.0;
const GLASS_SHADOW_ABOVE: f32 = 11.0;
const GLASS_SHADOW_BELOW: f32 = 27.0;
const PICTURE_BUDGET_BYTES: usize = 28 * 1024 * 1024;

pub struct Programs {
    pub copy: Program,
    idle_print: Program,
    pub blur: Program,
    pub liquid_blur: Program,
    pub backdrop: Program,
    settings_ambient: Program,
    pub lens: Program,
    pub gloss: Program,
    pub bar_middle: Program,
    pub bar_rim: Program,
    pub shine: Program,
    pub tile: Program,
    cached_tile: Program,
    pub picture: Program,
    glass_picture: Program,
    rounded_art: Program,
    plate: Program,
    pub glass: Program,
    pub liquid: Program,
    pub ink: Program,
    pub dim: Program,
    pub menu_dim: Program,
    pub fill: Program,
    pub spin: Program,
}

#[derive(Clone, Copy)]
pub struct Style {
    pub px: i32,
    pub weight: &'static str,
    pub spacing_em: f32,
    pub feature: &'static str,
    pub ink: [f32; 3],
    pub shadows: &'static [Shadow],
}

#[derive(Clone, Copy)]
pub struct Text {
    pub picture: Tex,
    pub left: f32,
    pub baseline: f32,
    pub advance: f32,
    pub(crate) ink_y: [f32; 2],
}

fn text_ink_y(line: &crate::text::Line) -> [f32; 2] {
    let rows = line.rgba.chunks_exact((line.w.max(1) as usize) * 4);
    let visible = |row: &[u8]| row.chunks_exact(4).any(|px| px[3] >= 32);
    if let (Some(top), Some(bottom)) = (rows.clone().position(visible), rows.rev().position(visible)) {
        [top as f32 - line.baseline as f32, (line.h - bottom as i32 - line.baseline) as f32]
    } else { [0.0; 2] }
}

impl Text {
    pub fn draw(&self, d: &Draw, x: f32, baseline: f32, alpha: f32) {
        d.picture(self.picture, x - self.left, baseline - self.baseline, self.picture.w as f32, self.picture.h as f32, alpha);
    }

    pub fn draw_scaled(&self, d: &Draw, x: f32, baseline: f32, scale: f32, alpha: f32) {
        self.draw_scaled_axes(d, x, baseline, [scale; 2], alpha);
    }

    pub(crate) fn draw_scaled_axes(&self, d: &Draw, x: f32, baseline: f32, [sx, sy]: [f32; 2], alpha: f32) {
        d.picture(self.picture, x - self.left * sx, baseline - self.baseline * sy,
            self.picture.w as f32 * sx, self.picture.h as f32 * sy, alpha);
    }
}

#[derive(Clone, Copy)]
pub struct Glass {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub radius: f32,
    pub blur: f32,
    pub sheen: f32,
    pub rim: f32,
    pub alpha: f32,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Shape {
    pub cx: f32,
    pub cy: f32,
    pub hw: f32,
    pub hh: f32,
    pub radius: f32,
    pub focus: f32,
    pub alpha: f32,
    pub list: bool,
    pub tail: (f32, f32),
    pub swell: (f32, f32),
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Drop {
    pub x: f32,
    pub y: f32,
    pub r: f32,
}

#[derive(Clone, Copy)]
pub struct Plate {
    pub h: f32,
    pub radius: f32,
    pub fill: [f32; 4],
    pub rim: f32,
    pub shadow: [f32; 3],
    pub ring: f32,
}

pub struct Decoded {
    pub rgba: Vec<u8>,
    pub w: i32,
    pub h: i32,
}

const SPIN_MS: u32 = 900;

pub(crate) type GlassScene = (Tex, [f32; 4]);

enum LiquidSource {
    Wallpaper(Option<(Tex, f32)>),
    Scene(GlassScene),
    Overlay,
}

#[derive(Default)]
pub(crate) struct NoticeBackdrop {
    capture: Tex,
    filter: [Tex; 2],
}

impl NoticeBackdrop {
    pub fn clear(&mut self, d: &Draw) {
        d.gfx.free(&mut self.capture);
        for tex in &mut self.filter {
            d.gfx.free(tex);
        }
    }

    pub fn bytes(&self) -> usize {
        self.capture.bytes() + self.filter.iter().map(Tex::bytes).sum::<usize>()
    }
}

// Include the falling bead, its tail and the capsule's swell, not just the
// final label. Pad for the lens and filter, and round the crop outward so a
// subpixel change in the animation doesn't reallocate all three textures.
pub(crate) const GLASS_RIM_MAX_MULTIPLIER: f32 = 1.35;

fn notice_capture_rect(shapes: &[Shape], bend: f32, magnify: f32, merge: f32) -> Option<[f32; 4]> {
    let mut edges = [f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY];
    for s in shapes.iter().filter(|s| s.alpha > 0.004 && s.hw > 0.5 && s.hh > 0.5) {
        let reach = 2.2 * s.tail.1.max(0.0) + 1.3 * s.swell.1.max(0.0) + merge * 0.25;
        let size = |half: f32| (half + reach) * (1.0 + magnify.abs()) + bend.abs() * GLASS_RIM_MAX_MULTIPLIER + 32.0;
        let (x, y) = (size(s.hw), size(s.hh));
        edges[0] = edges[0].min(s.cx - x);
        edges[1] = edges[1].min(s.cy - y);
        edges[2] = edges[2].max(s.cx + x);
        edges[3] = edges[3].max(s.cy + y);
    }
    let snap = |a: f32, lower: bool, limit: f32| {
        let p = a / 64.0;
        ((if lower { p.floor() } else { p.ceil() }) * 64.0).clamp(0.0, limit)
    };
    let (left, top) = (snap(edges[0], true, DESIGN_W), snap(edges[1], true, DESIGN_H));
    let (right, bottom) = (snap(edges[2], false, DESIGN_W), snap(edges[3], false, DESIGN_H));
    (right > left && bottom > top).then_some([left, top, right - left, bottom - top])
}

fn scroll_fade_edges((x, y, w, h): (f32, f32, f32, f32), depth: f32, [above, below]: [bool; 2])
    -> ((f32, f32, f32, f32), [f32; 4])
{
    let (upper, lower) = (if above { depth } else { 0.0 }, if below { depth } else { 0.0 });
    let (top, bottom) = (y - upper, y + h + lower);
    // The framebuffer may end inside the fade; do not move the gradient inward.
    let (clip_top, clip_bottom) = (top.max(0.0), bottom.min(DESIGN_H));
    ((x, clip_top, w, (clip_bottom - clip_top).max(0.0)), [top, bottom, upper, lower])
}

pub struct Draw {
    pub gfx: Gfx,
    pub p: Programs,
    pub pictures: Pictures<Tex>,
    pub look: Look,
    pub liquid: bool,
    pub see_through: bool,
    pub fonts: Fonts,
    pub app_dir: String,
    pub glass_backdrop: Tex,
    glass_wallpaper_fade: Option<(Tex, f32)>,
    glass_home_veil: Option<(Tex, Tex, f32)>,
    glass_home_scene: Option<GlassScene>,
    grid_control_glass: bool,
    photo_ink_print: f32,
    ambient_print_mix: f32,
    pub veil_backdrop: Tex,
    pub(crate) veil_fade: Option<(Tex, f32)>,
    pub(crate) settings_ambient: (Tex, Option<(Tex, f32)>),
    measures: HashMap<String, (f32, f32, f32, [f32; 2])>,
    fits: HashMap<String, String>,
}

pub fn decoded(path: &str) -> Option<Decoded> {
    let c_path = CString::new(path).ok()?;
    let loaded = unsafe { IMG_Load(c_path.as_ptr()) };
    rgba_of(loaded)
}

pub fn decoded_bytes(bytes: &[u8]) -> Option<Decoded> {
    let reader = unsafe { SDL_RWFromConstMem(bytes.as_ptr().cast(), bytes.len() as i32) };
    if reader.is_null() {
        return None;
    }
    rgba_of(unsafe { IMG_Load_RW(reader, 1) })
}

fn rgba_of(loaded: *mut SDL_Surface) -> Option<Decoded> {
    unsafe {
        if loaded.is_null() {
            return None;
        }
        let surface = SDL_ConvertSurfaceFormat(loaded, SDL_PIXELFORMAT_RGBA32, 0);
        SDL_FreeSurface(loaded);
        if surface.is_null() {
            return None;
        }
        let (w, h, pitch) = ((*surface).w as usize, (*surface).h as usize, (*surface).pitch as usize);
        let mut rgba = vec![0u8; w * h * 4];
        for (y, row) in rgba.chunks_exact_mut(w * 4).enumerate() {
            std::ptr::copy_nonoverlapping((*surface).pixels.cast::<u8>().add(y * pitch), row.as_mut_ptr(), w * 4);
        }
        SDL_FreeSurface(surface);
        Some(Decoded { rgba, w: w as i32, h: h as i32 })
    }
}

fn ordinary_panel_blur_steps(uv: [f32; 4]) -> (f32, f32) {
    const STEP_PX: f32 = 3.5;
    (STEP_PX * uv[0].abs() / DESIGN_W, STEP_PX * uv[1].abs() / DESIGN_H)
}

struct LiquidKernel {
    center: f32,
    count: usize,
    pairs: [[f32; 4]; shaders::LIQUID_BLUR_PAIRS],
}

impl LiquidKernel {
    fn from_reach(reach: f32) -> Self {
        // Match the approximate spread of the old five taps, not their skipped
        // pixels. The Glass Lab control keeps its range and saved values.
        let sigma = 1.8 * reach.clamp(0.0, 4.0);
        let mut kernel = Self { center: 1.0, count: 0, pairs: [[0.0; 4]; shaders::LIQUID_BLUR_PAIRS] };
        if sigma <= 0.0 { return kernel; }
        let radius = (3.0 * sigma).ceil() as usize;
        let weight = |i: usize| (-0.5 * (i as f32 / sigma).powi(2)).exp();
        let mut sum = 1.0;
        // Pack adjacent texels into a bilinear lookup; sampling never jumps
        // over unweighted pixels even at the widest setting.
        for i in (1..=radius).step_by(2) {
            let a = weight(i);
            let b = if i < radius { weight(i + 1) } else { 0.0 };
            if a + b <= 0.0 { break; }
            let pair = a + b;
            kernel.pairs[kernel.count] = [i as f32 + b / pair, pair, 0.0, 0.0];
            kernel.count += 1;
            sum += 2.0 * pair;
        }
        kernel.center = 1.0 / sum;
        for pair in &mut kernel.pairs[..kernel.count] {
            pair[1] /= sum;
        }
        kernel
    }
}

fn vector_glyph_coverage(path: &str, size: i32, width: f32) -> Vec<u8> {
    if path == crate::home::CONTROL_CENTER_GLYPH {
        crate::vector::control_center(size as u32)
    } else {
        crate::vector::stroke(path, 24.0, size as u32, width)
    }
}

impl Draw {
    pub fn new(screen_w: i32, screen_h: i32, app_dir: &str, look: Look) -> Draw {
        let began = std::time::Instant::now();
        let gfx = Gfx::new(screen_w, screen_h);
        let p = Programs {
            copy: Program::new("copy", shaders::COPY_FRAGMENT),
            idle_print: Program::new("idle paper", shaders::IDLE_PRINT_FRAGMENT),
            blur: Program::new("blur", shaders::BLUR_FRAGMENT),
            liquid_blur: Program::new("Liquid Gaussian blur", shaders::LIQUID_BLUR_FRAGMENT),
            backdrop: Program::new("backdrop", shaders::BACKDROP_FRAGMENT),
            settings_ambient: Program::new("Settings ambient wallpaper", shaders::SETTINGS_AMBIENT_FRAGMENT),
            lens: Program::new("lens", shaders::LENS_FRAGMENT),
            gloss: Program::new("gloss", shaders::GLOSS_FRAGMENT),
            bar_middle: Program::new("bar middle", shaders::BAR_MIDDLE_FRAGMENT),
            bar_rim: Program::new("bar rim", shaders::BAR_RIM_FRAGMENT),
            shine: Program::new("shine", shaders::SHINE_FRAGMENT),
            tile: Program::fadable("tile", shaders::TILE_FRAGMENT),
            cached_tile: Program::fadable("cached tile edge", shaders::CACHED_TILE_FRAGMENT),
            picture: Program::fadable("picture", shaders::PICTURE_FRAGMENT),
            glass_picture: Program::fadable("glass picture", shaders::GLASS_PICTURE_FRAGMENT),
            rounded_art: Program::fadable("rounded artwork", shaders::ROUNDED_ART_FRAGMENT),
            plate: Program::fadable("analytic plate", shaders::PLATE_FRAGMENT),
            glass: Program::fadable("glass", shaders::GLASS_FRAGMENT),
            liquid: Program::new("liquid", shaders::LIQUID_FRAGMENT),
            ink: Program::fadable("ink", shaders::INK_FRAGMENT),
            dim: Program::new("dim", shaders::DIM_FRAGMENT),
            menu_dim: Program::new("context menu dim", shaders::MENU_DIM_FRAGMENT),
            fill: Program::fadable("fill", shaders::FILL_FRAGMENT),
            spin: Program::new("spin", shaders::SPIN_FRAGMENT),
        };
        let compiled = began.elapsed().as_millis();
        let fonts = Fonts::new(app_dir);
        crate::note!("draw: shaders {} ms, fonts {} ms", compiled, began.elapsed().as_millis() - compiled);
        Draw {
            gfx,
            p,
            pictures: Pictures::new(PICTURE_BUDGET_BYTES),
            look,
            liquid: false,
            see_through: false,
            fonts,
            app_dir: app_dir.to_string(),
            glass_backdrop: Tex::default(),
            glass_wallpaper_fade: None,
            glass_home_veil: None,
            glass_home_scene: None,
            grid_control_glass: false,
            photo_ink_print: 0.0,
            ambient_print_mix: 0.0,
            veil_backdrop: Tex::default(),
            veil_fade: None,
            settings_ambient: (Tex::default(), None),
            measures: HashMap::new(),
            fits: HashMap::new(),
        }
    }

    pub fn text(&mut self, text: &str, style: &Style) -> Option<Text> {
        self.text_at_ink_alpha(text, style, 1.0)
    }

    pub(crate) fn text_at_ink_alpha(&mut self, text: &str, style: &Style, ink_opacity: f32) -> Option<Text> {
        if text.is_empty() {
            return None;
        }
        let key = format!("text:{}:{}:{}:{}:{:?}:{:?}:{}:{}", style.px, style.weight, style.spacing_em,
            style.feature, style.ink, style.shadows, ink_opacity.to_bits(), text);
        if let (Some(picture), Some(&(left, baseline, advance, ink_y))) = (self.pictures.find(&key), self.measures.get(&key)) {
            return Some(Text { picture, left, baseline, advance, ink_y });
        }
        let line = self.fonts.line(text, style.px, style.weight, style.spacing_em * style.px as f32, style.feature)?;
        let shadowed = inked(&line, style.ink, style.shadows, ink_opacity);
        let picture = self.keep_line(&key, &shadowed);
        let made = (shadowed.left as f32, shadowed.baseline as f32, shadowed.advance as f32, text_ink_y(&line));
        if self.measures.len() > 2000 {
            self.measures.clear();
        }
        self.measures.insert(key, made);
        Some(Text { picture, left: made.0, baseline: made.1, advance: made.2, ink_y: made.3 })
    }

    pub fn text_fit(&mut self, text: &str, style: &Style, max_w: f32) -> Option<Text> {
        let key = format!("{}:{}:{}:{}", style.px, style.weight, max_w as i32, text);
        if let Some(fitted) = self.fits.get(&key).cloned() {
            return self.text(&fitted, style);
        }
        let full = self.text(text, style)?;
        let chars: Vec<char> = text.chars().collect();
        let mut keep = if full.advance <= max_w { chars.len() } else { ((chars.len() as f32 * max_w / full.advance) as usize).min(chars.len() - 1) };
        let fitted = loop {
            let shown: String = if keep == chars.len() { text.to_string() } else { format!("{}…", chars[..keep].iter().collect::<String>().trim_end()) };
            if keep == 0 || self.text(&shown, style).is_some_and(|t| t.advance <= max_w) {
                break shown;
            }
            keep -= 1;
        };
        if self.fits.len() > 500 {
            self.fits.clear();
        }
        self.fits.insert(key, fitted.clone());
        self.text(&fitted, style)
    }

    pub fn clip(&self, area: Option<(f32, f32, f32, f32)>) {
        self.gfx.set_vertical_fade([0.0; 4]);
        let Some((x, y, w, h)) = area else { return unsafe { glDisable(GL_SCISSOR_TEST) } };
        unsafe { glEnable(GL_SCISSOR_TEST) }
        self.gfx.scissor(x, y, w, h);
    }

    /// Keep the viewport fully opaque. Only paint the portions outside it
    /// into the fade shoulders; the caller's input bounds stay unchanged.
    pub(crate) fn clip_scroll(&self, area: (f32, f32, f32, f32), sides: [bool; 2]) {
        self.clip_scroll_faded(area, DEFAULT_SCROLL_FADE, sides);
    }

    pub(crate) fn clip_scroll_faded(&self, area: (f32, f32, f32, f32), depth: f32, sides: [bool; 2]) {
        self.clip_scroll_faded_with_top_bias(area, depth, sides, 0.0);
    }

    pub(crate) fn clip_scroll_faded_with_top_bias(&self, area: (f32, f32, f32, f32), depth: f32, sides: [bool; 2], top_bias: f32) {
        let (outer, mut fade) = scroll_fade_edges(area, depth, sides);
        // Keep the physical clip below the header even when protecting the
        // expanded first card by moving the top curve away from its face.
        fade[0] -= top_bias;
        self.clip(Some(outer));
        if sides != [false; 2] {
            self.gfx.set_vertical_fade(fade);
        }
    }

    fn screen_pixel(&self) -> [f32; 2] {
        if self.gfx.drawing_layer() { [1.0, 1.0] }
        else { [DESIGN_W / self.gfx.screen_w.max(1) as f32, DESIGN_H / self.gfx.screen_h.max(1) as f32] }
    }

    pub fn plate(&self, style: &Plate, x: f32, y: f32, w: f32, h: f32, alpha: f32) {
        self.paint_plate(style, [x, y, w, h], h / style.h, alpha, false);
    }

    pub(crate) fn settings_plate(&self, style: &Plate, rect: [f32; 4], width_scale: f32, alpha: f32) {
        self.paint_plate(style, rect, width_scale, alpha, true);
    }

    fn paint_plate(&self, style: &Plate, [x, y, w, h]: [f32; 4], sx: f32, alpha: f32, settings: bool) {
        if w <= 0.0 || h <= 0.0 || sx <= 0.0 || alpha <= 0.0 { return; }
        let sy = h / style.h;
        let [px, py] = self.screen_pixel();
        let p = &self.p.plate;
        p.activate();
        p.set4(c"u_box", x, y, w, h);
        p.set2(c"u_inverse_scale", 1.0 / sx, 1.0 / sy);
        p.set2(c"u_pixel", px, py);
        p.set4(c"u_style", style.radius, style.rim, style.ring, if settings { 1.0 } else { 0.0 });
        let [r, g, b, a] = style.fill;
        p.set4(c"u_fill", r, g, b, a);
        p.set3(c"u_shadow", style.shadow);
        p.set1(c"u_alpha", alpha);
        let shadow_pad = if style.shadow[2] > 0.0 { style.shadow[0].abs() + style.shadow[1] } else { 0.0 };
        let (mx, my) = (shadow_pad * sx + px, shadow_pad * sy + py);
        self.gfx.quad(p, x - mx, y - my, w + 2.0 * mx, h + 2.0 * my);
    }

    /// Soft-mask the shape at its final position; keep the artwork itself cached.
    pub(crate) fn rounded_art(&self, picture: Tex, [x, y, w, h]: [f32; 4], radius: f32, alpha: f32) {
        if w <= 0.0 || h <= 0.0 || alpha <= 0.0 { return; }
        let p = &self.p.rounded_art;
        let [px, py] = self.screen_pixel();
        p.bind(0, c"u_tex", picture.tex);
        p.set4(c"u_box", x, y, w, h);
        p.set2(c"u_pixel", px, py);
        p.set1(c"u_radius", radius);
        p.set1(c"u_alpha", alpha);
        self.gfx.quad(p, x - px, y - py, w + 2.0 * px, h + 2.0 * py);
    }

    pub fn glyph(&mut self, path: &str, size: i32, width: f32) -> Tex {
        let key = format!("glyph:{size}:{width}:{path}");
        if let Some(picture) = self.pictures.find(&key) {
            return picture;
        }
        if path == crate::home::INPUTS {
            let file = format!("{}/icons/inputs/{}", self.app_dir, crate::inputs::HDMI_ICON);
            if let Some(icon) = decoded(&file) {
                let picture = self.gfx.upload_rgba(&icon.rgba, icon.w, icon.h);
                self.keep(&key, picture);
                return picture;
            }
        }
        let coverage = vector_glyph_coverage(path, size, width);
        let rgba: Vec<u8> = coverage.iter().flat_map(|&a| [a, a, a, a]).collect();
        let picture = self.gfx.upload_rgba(&rgba, size, size);
        self.keep(&key, picture);
        picture
    }

    pub(crate) fn shortcut_glyph_shadow(&mut self, path: &str, [x, y, w, h]: [f32; 4], alpha: f32) {
        const SIZE: i32 = 34;
        const SOFT: Shadow = Shadow { drop: 2, blur: 6, strength: 0.40 };
        let key = format!("home-shortcut-shadow:{path}");
        let picture = self.pictures.find(&key).unwrap_or_else(|| {
            let rgba = vector_glyph_coverage(path, SIZE, 1.8).into_iter().flat_map(|a| [a; 4]).collect();
            let mask = Line { rgba, w: SIZE, h: SIZE, left: 0, baseline: 0, advance: SIZE };
            let shadow = inked(&mask, [0.0; 3], &[SOFT], 0.0);
            self.keep_line(&key, &shadow)
        });
        let sx = w / SIZE as f32;
        let sy = h / SIZE as f32;
        let pad = (2 * SOFT.blur + SOFT.drop.abs()) as f32;
        self.picture(picture, x - pad * sx, y - pad * sy, picture.w as f32 * sx, picture.h as f32 * sy, alpha);
    }

    pub fn inked_picture(&self, picture: Tex, x: f32, y: f32, w: f32, h: f32, ink: [f32; 4]) {
        self.inked_picture_region(picture, [x, y, w, h], [x, y, w, h], ink);
    }

    pub(crate) fn inked_picture_region(&self, picture: Tex, [x, y, w, h]: [f32; 4], [qx, qy, qw, qh]: [f32; 4], ink: [f32; 4]) {
        self.p.ink.bind(0, c"u_tex", picture.tex);
        self.p.ink.set4(c"u_box", x, y, w, h);
        self.p.ink.set4(c"u_ink", ink[0], ink[1], ink[2], ink[3]);
        self.p.ink.set1(c"u_home_print", self.photo_ink_print);
        self.gfx.quad(&self.p.ink, qx, qy, qw, qh);
    }

    pub fn hole(&self, x: f32, y: f32, w: f32, h: f32, radius: f32) {
        let p = &self.p.fill;
        p.activate();
        p.set4(c"u_box", x, y, w, h);
        p.set1(c"u_radius", radius);
        p.set4(c"u_ink", 0.0, 0.0, 0.0, 1.0);
        unsafe { glBlendFuncSeparate(GL_ZERO, GL_ONE_MINUS_SRC_ALPHA, GL_ZERO, GL_ONE_MINUS_SRC_ALPHA) }
        self.gfx.quad(p, x, y, w, h);
        self.blend_over(GL_ZERO, GL_ONE);
    }

    pub fn blend_over(&self, alpha_from: GLenum, alpha_kept: GLenum) {
        let (from, kept) = if self.gfx.drawing_layer() { (GL_ONE, GL_ONE_MINUS_SRC_ALPHA) } else { (alpha_from, alpha_kept) };
        unsafe {
            glEnable(GL_BLEND);
            glBlendFuncSeparate(GL_ONE, GL_ONE_MINUS_SRC_ALPHA, from, kept);
        }
    }

    pub fn veil(&self) {
        if !self.gfx.drawing_layer() {
            if self.veil_fade.is_some() {
                self.cover_veil(1.0);
            } else {
                self.copy_whole(self.veil_backdrop, 1.0, 1.0, 0.0, 0.0);
            }
        }
    }

    pub(crate) fn cover_veil(&self, opacity: f32) {
        if let Some((previous, fade)) = self.veil_fade {
            self.wallpaper_mix_alpha([self.veil_backdrop; 2], [previous; 2], fade, 0.0, opacity);
        } else {
            self.picture(self.veil_backdrop, 0.0, 0.0, DESIGN_W, DESIGN_H, opacity);
        }
    }

    pub(crate) fn bake_settings_ambient(&self, wallpaper: Tex) -> Tex {
        // Bake just for Settings at 1/24 per axis; the Home and Dock blur paths stay separate.
        let mut soft = self.blur_texture_steps(wallpaper, SETTINGS_AMBIENT_DOWNSAMPLE, 4, 1.5, 1.0, None);
        let ambient = self.gfx.blank(soft.w, soft.h);
        self.gfx.stretched_over(&ambient);
        let p = &self.p.settings_ambient;
        p.bind(0, c"u_tex", soft.tex);
        p.set3(c"u_base", [SETTINGS_AMBIENT_GRAY; 3]);
        self.gfx.quad(p, 0.0, 0.0, DESIGN_W, DESIGN_H);
        self.gfx.free(&mut soft);
        ambient
    }

    pub(crate) fn cover_settings(&self, opacity: f32) {
        let (ambient, previous) = self.settings_ambient;
        if ambient.tex == 0 {
            self.fill(0.0, 0.0, DESIGN_W, DESIGN_H, 0.0, [SETTINGS_AMBIENT_GRAY, SETTINGS_AMBIENT_GRAY, SETTINGS_AMBIENT_GRAY, opacity]);
        } else if let Some((previous, fade)) = previous {
            self.wallpaper_mix_alpha([ambient; 2], [previous; 2], fade, 0.0, opacity);
        } else {
            self.picture(ambient, 0.0, 0.0, DESIGN_W, DESIGN_H, opacity);
        }
    }

    pub fn clear_alpha(&self) -> f32 {
        if self.gfx.drawing_layer() { 0.0 } else { 1.0 }
    }

    pub fn spinner(&self, x: f32, y: f32, size: f32, width: f32, now: u32) {
        let p = &self.p.spin;
        p.activate();
        p.set4(c"u_box", x, y, size, size);
        p.set1(c"u_width", width);
        p.set1(c"u_turn", (now % SPIN_MS) as f32 / SPIN_MS as f32 * std::f32::consts::TAU);
        self.gfx.quad(p, x, y, size, size);
    }

    pub fn bend(&self) -> f32 {
        if self.liquid { self.look.bend } else { 0.0 }
    }

    pub fn magnify(&self) -> f32 {
        if self.liquid { self.look.magnify } else { 0.0 }
    }

    pub fn light(&self) -> [f32; 2] {
        let a = self.look.light_angle.to_radians();
        [a.sin(), -a.cos()]
    }

    pub fn fill(&self, x: f32, y: f32, w: f32, h: f32, radius: f32, ink: [f32; 4]) {
        let p = &self.p.fill;
        p.activate();
        p.set4(c"u_box", x, y, w, h);
        p.set1(c"u_radius", radius);
        p.set4(c"u_ink", ink[0], ink[1], ink[2], ink[3]);
        p.set1(c"u_home_print", self.photo_ink_print);
        self.gfx.quad(p, x, y, w, h);
    }

    /// A readout over a photo uses Print Look by default. The ambient pass
    /// takes over the ink grade as its mix advances, so settled Idle grades once.
    pub(crate) fn photo_readout(&mut self, paint: impl FnOnce(&mut Self)) {
        let previous = std::mem::replace(&mut self.photo_ink_print, 1.0 - self.ambient_print_mix);
        paint(self);
        self.photo_ink_print = previous;
    }

    pub(crate) fn with_ambient_print(&mut self, mix: f32, paint: impl FnOnce(&mut Self)) {
        let previous = std::mem::replace(&mut self.ambient_print_mix, mix.clamp(0.0, 1.0));
        paint(self);
        self.ambient_print_mix = previous;
    }

    pub(crate) fn with_home_glass(&mut self, fade: Option<(Tex, f32)>, veil: Option<(Tex, Tex, f32)>, scene: Option<GlassScene>, paint: impl FnOnce(&mut Self)) {
        let before = std::mem::replace(&mut self.glass_wallpaper_fade, fade);
        let before_veil = std::mem::replace(&mut self.glass_home_veil, veil);
        let before_scene = std::mem::replace(&mut self.glass_home_scene, scene);
        paint(self);
        self.glass_wallpaper_fade = before;
        self.glass_home_veil = before_veil;
        self.glass_home_scene = before_scene;
    }

    pub(crate) fn with_grid_control_glass(&mut self, enabled: bool, paint: impl FnOnce(&mut Self)) {
        let previous = std::mem::replace(&mut self.grid_control_glass, enabled);
        paint(self);
        self.grid_control_glass = previous;
    }

    pub fn glass(&self, g: &Glass) {
        self.glass_bent(g, 0.5, 1.0);
    }

    pub fn glass_bent(&self, g: &Glass, depth: f32, bend: f32) {
        self.draw_glass_from_scene(g, depth, bend, None);
    }

    fn draw_glass_from_scene(&self, g: &Glass, depth: f32, bend: f32, scene: Option<GlassScene>) {
        if let Some((sampled, uv)) = scene.or(self.glass_home_scene) {
            return self.draw_glass(g, depth, bend, sampled, uv, None, None);
        }
        self.draw_glass(g, depth, bend, self.glass_backdrop, [1.0, 1.0, 0.0, 0.0], self.glass_wallpaper_fade, self.glass_home_veil);
    }

    pub(crate) fn control_list_glass(&self, mut g: Glass, depth: f32, bend: f32, scene: Option<GlassScene>) {
        // Keep the Home scene fully blurred for every option. The overlay
        // still uses a translucent material over the unsampleable compositor.
        if !self.see_through {
            g.blur = 1.0;
        }
        self.draw_glass_from_scene(&g, depth, bend, scene);
    }

    pub fn glass_over(&self, g: &Glass, sampled: Tex, uv: [f32; 4]) {
        self.glass_bent_over(g, 0.5, 1.0, (sampled, uv));
    }

    pub(crate) fn glass_bent_over(&self, g: &Glass, depth: f32, bend: f32, (sampled, uv): GlassScene) {
        self.draw_glass(g, depth, bend, sampled, uv, None, None);
    }

    fn draw_glass(&self, g: &Glass, depth: f32, bend: f32, backdrop: Tex, [sx, sy, dx, dy]: [f32; 4], previous: Option<(Tex, f32)>, veil: Option<(Tex, Tex, f32)>) {
        let p = &self.p.glass;
        if let Some((old, _)) = previous {
            p.bind(1, c"u_prev_glass", old.tex);
        }
        p.bind(0, c"u_glass", backdrop.tex);
        p.set2(c"u_depth", depth, bend);
        p.set1(c"u_grid_control_glass", if self.grid_control_glass && self.liquid { 1.0 } else { 0.0 });
        p.set1(c"u_wall_fade", previous.map_or(1.0, |(_, fade)| fade));
        // Assign every sampler a distinct unit even when its branch is off.
        let (grid, old_grid, amount) = veil.unwrap_or((backdrop, backdrop, 0.0));
        p.bind(2, c"u_home_veil", grid.tex);
        p.bind(3, c"u_prev_home_veil", old_grid.tex);
        p.set1(c"u_home_veil_mix", amount);
        p.set4(c"u_glass_uv", sx, sy, dx, dy);
        p.set4(c"u_box", g.x, g.y, g.w, g.h);
        let blur = if self.liquid { 1.0 } else { g.blur };
        p.set1(c"u_live_tint", if self.see_through { 1.0 } else { 0.0 });
        p.set1(c"u_liquid_finish", if self.liquid { 1.0 } else { 0.0 });
        p.set4(c"u_look", g.radius, blur, g.sheen * self.look.sheen, g.rim * self.look.rim_light);
        p.set3(c"u_tone", [self.look.saturate, self.look.brighten, self.look.tint]);
        p.set1(c"u_alpha", g.alpha);
        p.set1(c"u_shadow_strength", self.look.glass_shadow);
        p.set2(c"u_bend", self.bend(), self.look.bezel);
        p.set3(c"u_shape", [self.look.edge_shape, self.magnify(), self.look.glow]);
        let [lx, ly] = self.light();
        p.set3(c"u_light", [lx, ly, self.look.specular]);
        p.set2(c"u_side", self.look.side_width, self.look.side_bend);
        self.gfx.quad(p, g.x - GLASS_SHADOW_SIDE, g.y - GLASS_SHADOW_ABOVE, g.w + 2.0 * GLASS_SHADOW_SIDE, g.h + GLASS_SHADOW_ABOVE + GLASS_SHADOW_BELOW);
    }

    pub fn liquid_glass_transition(&self, shapes: &[Shape], drops: &[Drop], merge: f32, list_merge: f32, previous: Option<(Tex, f32)>) {
        self.draw_liquid(shapes, drops, merge, list_merge, LiquidSource::Wallpaper(previous), self.look.glass_shadow);
    }

    /// A single Home shortcut plate casts a soft shadow only while visible.
    /// Reuse the existing glass shadow so it follows the plate's pose and fade.
    pub(crate) fn home_shortcut_plate(&self, shape: Shape, previous: Option<(Tex, f32)>) {
        self.draw_liquid(&[shape], &[], self.look.cc_merge, 3.0,
            LiquidSource::Wallpaper(previous), self.look.glass_shadow.max(0.18));
    }

    pub(crate) fn liquid_notice(&self, shapes: &[Shape], backdrop: &mut NoticeBackdrop, overlay: bool) {
        let merge = self.look.msg_merge;
        let source = if overlay {
            // Nothing in this GL framebuffer is the TV's video or another
            // app. Apply the same dark tint over the compositor, without blur.
            backdrop.clear(self);
            LiquidSource::Overlay
        } else {
            let scene = notice_capture_rect(shapes, self.bend(), self.magnify(), merge)
                .and_then(|rect| self.gfx.capture_screen(&mut backdrop.capture, rect))
                .map(|uv| {
                    let scene = backdrop.capture;
                    self.soften_panel_scene((scene, uv), &mut backdrop.filter).unwrap_or((scene, uv))
                });
            scene.map_or(LiquidSource::Wallpaper(None), LiquidSource::Scene)
        };
        self.draw_liquid(shapes, &[], 1.0, merge, source, self.look.glass_shadow);
    }

    fn draw_liquid(&self, shapes: &[Shape], drops: &[Drop], merge: f32, list_merge: f32, source: LiquidSource, shadow_strength: f32) {
        let shown: Vec<&Shape> = shapes.iter().filter(|s| s.alpha > 0.004 && s.hw > 0.5 && s.hh > 0.5).take(shaders::LIQUID_SHAPES).collect();
        if shown.is_empty() {
            return;
        }
        let mut boxes = [[0.0f32; 4]; shaders::LIQUID_SHAPES];
        let mut drop = [[0.0f32; 4]; shaders::LIQUID_SHAPES];
        let mut kind = [[0.0f32; 4]; shaders::LIQUID_SHAPES];
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for (i, s) in shown.iter().enumerate() {
            boxes[i] = [s.cx, s.cy, s.hw, s.hh];
            drop[i] = [s.tail.0, s.tail.1.max(0.0), s.swell.0, s.swell.1.max(0.0)];
            kind[i] = [s.focus.clamp(0.0, 1.0), s.alpha.clamp(0.0, 1.0), if s.list { 1.0 } else { 0.0 }, s.radius];
            let reach = 2.2 * s.tail.1.max(0.0) + 1.3 * s.swell.1.max(0.0);
            x0 = x0.min(s.cx - s.hw - reach);
            x1 = x1.max(s.cx + s.hw + reach);
            y0 = y0.min(s.cy - s.hh - reach);
            y1 = y1.max(s.cy + s.hh + reach);
        }
        let mut blobs = [[0.0f32; 4]; 2];
        for (i, b) in drops.iter().take(2).enumerate() {
            blobs[i] = [b.x, b.y, b.r.max(0.0), 0.0];
            if b.r > 0.05 {
                x0 = x0.min(b.x - b.r);
                x1 = x1.max(b.x + b.r);
                y0 = y0.min(b.y - b.r);
                y1 = y1.max(b.y + b.r);
            }
        }
        let p = &self.p.liquid;
        let live_tint = matches!(&source, LiquidSource::Overlay);
        let (backdrop, [sx, sy, dx, dy], (previous, fade), overlay) = match source {
            LiquidSource::Wallpaper(previous) => (
                self.glass_backdrop, [1.0, 1.0, 0.0, 0.0],
                previous.unwrap_or((self.glass_backdrop, 1.0)), self.see_through,
            ),
            LiquidSource::Scene((scene, uv)) => (scene, uv, (scene, 1.0), false),
            LiquidSource::Overlay => (Tex::default(), [1.0, 1.0, 0.0, 0.0], (Tex::default(), 1.0), true),
        };
        p.bind(0, c"u_glass", backdrop.tex);
        p.bind(1, c"u_prev_glass", previous.tex);
        p.set4(c"u_glass_uv", sx, sy, dx, dy);
        p.set1(c"u_wall_fade", fade);
        p.set4v(c"u_box", &boxes);
        p.set4v(c"u_drop", &drop);
        p.set4v(c"u_kind", &kind);
        p.set4v(c"u_blob", &blobs);
        p.set1(c"u_count", shown.len() as f32);
        p.set4(c"u_join", merge.max(0.5), list_merge.max(0.5), self.look.cc_point, if live_tint { 1.0 } else { 0.0 });
        let full = if overlay { -1.0 } else if self.liquid { 1.0 } else { 0.0 };
        p.set4(c"u_look", 0.0, full, self.look.sheen, self.look.rim_light);
        p.set3(c"u_tone", [self.look.saturate, self.look.brighten, self.look.tint]);
        p.set1(c"u_shadow_strength", shadow_strength);
        p.set2(c"u_bend", self.bend(), self.look.bezel);
        p.set3(c"u_shape", [self.look.edge_shape, self.magnify(), self.look.glow]);
        let [lx, ly] = self.light();
        p.set3(c"u_light", [lx, ly, self.look.specular]);
        p.set2(c"u_side", self.look.side_width, self.look.side_bend);
        let margin = 30.0;
        self.gfx.quad(p, x0 - margin, y0 - margin, x1 - x0 + 2.0 * margin, y1 - y0 + 2.0 * margin);
    }

    pub fn keep(&mut self, key: &str, picture: Tex) {
        let dropped = self.pictures.keep(key, picture, picture.bytes());
        self.gfx.free_all(dropped);
    }

    pub fn let_go(&mut self, which: impl Fn(&str) -> bool) {
        let dropped = self.pictures.let_go(which);
        self.gfx.free_all(dropped);
    }

    pub fn keep_line(&mut self, key: &str, line: &Line) -> Tex {
        let picture = self.gfx.upload_rgba(&line.rgba, line.w, line.h);
        self.keep(key, picture);
        picture
    }

    pub fn wallpaper_mix(&self, current: [Tex; 2], previous: [Tex; 2], fade: f32, veiled: f32) {
        self.wallpaper_mix_alpha(current, previous, fade, veiled, 1.0);
    }

    fn wallpaper_mix_alpha(&self, [wall, veil]: [Tex; 2], [old_wall, old_veil]: [Tex; 2], fade: f32, veiled: f32, opacity: f32) {
        let p = &self.p.backdrop;
        p.bind(0, c"u_wall", wall.tex);
        p.bind(1, c"u_veil", veil.tex);
        p.bind(2, c"u_old_wall", old_wall.tex);
        p.bind(3, c"u_old_veil", old_veil.tex);
        p.set2(c"u_mix", fade, veiled);
        p.set1(c"u_opacity", opacity.clamp(0.0, 1.0));
        self.gfx.quad(p, 0.0, 0.0, DESIGN_W, DESIGN_H);
    }

    /// Retain the picture that was being shown when a new wallpaper arrives.
    pub fn keep_wallpaper_source(&self, previous: &mut Tex, current: &mut Tex, fade: f32) {
        if previous.tex != 0 && fade <= 0.0 {
            self.gfx.free(current);
        } else if previous.tex != 0 && current.tex != 0 && fade < 1.0 {
            let frozen = self.gfx.blank(current.w, current.h);
            self.gfx.stretched_over(&frozen);
            self.wallpaper_mix([*current; 2], [*previous; 2], fade, 0.0);
            self.gfx.free(previous);
            self.gfx.free(current);
            *previous = frozen;
        } else {
            self.gfx.free(previous);
            *previous = std::mem::take(current);
        }
    }

    pub fn copy_whole(&self, from: Tex, scale_x: f32, scale_y: f32, offset_x: f32, offset_y: f32) {
        self.copy_dimmed(from, (scale_x, scale_y, offset_x, offset_y), 1.0);
    }

    pub fn copy_dimmed(&self, from: Tex, uvx: (f32, f32, f32, f32), mul: f32) {
        self.copy_printed(from, uvx, mul, false);
    }

    pub fn copy_printed(&self, from: Tex, (scale_x, scale_y, offset_x, offset_y): (f32, f32, f32, f32), mul: f32, print: bool) {
        self.copy_layer(from, (scale_x, scale_y, offset_x, offset_y), mul, print, false, 1.0);
    }

    pub(crate) fn print_ambient_layer(&self, scene: Tex, home: [Tex; 2], old: [Tex; 2],
        ambient: [Tex; 2], amounts: [f32; 3],
    ) {
        let p = &self.p.idle_print;
        for (unit, (name, tex)) in [
            (c"u_scene", scene), (c"u_home_wall", home[0]), (c"u_home_veil", home[1]),
            (c"u_old_wall", old[0]), (c"u_old_veil", old[1]),
            (c"u_idle_wall", ambient[0]), (c"u_old_idle_wall", ambient[1]),
        ].into_iter().enumerate() {
            p.bind(unit as u32, name, tex.tex);
        }
        p.set3(c"u_amounts", amounts);
        self.gfx.quad(p, 0.0, 0.0, DESIGN_W, DESIGN_H);
    }

    fn copy_layer(&self, from: Tex, (scale_x, scale_y, offset_x, offset_y): (f32, f32, f32, f32), mul: f32, print: bool, keep_alpha: bool, opacity: f32) {
        self.p.copy.bind(0, c"u_tex", from.tex);
        self.p.copy.set1(c"u_mul", mul);
        self.p.copy.set1(c"u_print", if print { 1.0 } else { 0.0 });
        self.p.copy.set1(c"u_keep_alpha", if keep_alpha { 1.0 } else { 0.0 });
        self.p.copy.set1(c"u_layer_opacity", opacity.clamp(0.0, 1.0));
        self.p.copy.set4(c"u_uvx", scale_x, scale_y, offset_x, offset_y);
        self.gfx.quad(&self.p.copy, 0.0, 0.0, DESIGN_W, DESIGN_H);
    }

    pub(crate) fn cached_tile(&self, picture: Tex, [x, y, w, h]: [f32; 4], radius: f32, pad: f32,
        dye: [f32; 3], shadow: [f32; 3], alpha: f32)
    {
        let p = &self.p.cached_tile;
        let [px, py] = self.screen_pixel();
        let (cx, cy, cw, ch) = (x - pad, y - pad, w + 2.0 * pad, h + 2.0 * pad);
        p.bind(0, c"u_tex", picture.tex);
        p.set4(c"u_box", x, y, w, h);
        p.set4(c"u_cache_box", cx, cy, cw, ch);
        p.set2(c"u_pixel", px, py);
        p.set1(c"u_radius", radius);
        p.set3(c"u_dye", dye.map(|v| (v * 1.35).clamp(0.0, 1.0)));
        p.set3(c"u_shadow", shadow);
        p.set1(c"u_alpha", alpha);
        self.gfx.quad(p, cx, cy, cw, ch);
    }

    pub fn picture(&self, picture: Tex, x: f32, y: f32, w: f32, h: f32, alpha: f32) {
        self.picture_with_print(picture, [x, y, w, h], alpha, [self.photo_ink_print, 0.0]);
    }

    pub(crate) fn printed_photo(&self, picture: Tex, rect: [f32; 4], alpha: f32) {
        self.picture_with_print(picture, rect, alpha, [1.0, 1.0]);
    }

    fn picture_with_print(&self, picture: Tex, [x, y, w, h]: [f32; 4], alpha: f32, [amount, photo]: [f32; 2]) {
        self.p.picture.bind(0, c"u_tex", picture.tex);
        self.p.picture.set4(c"u_box", x, y, w, h);
        self.p.picture.set1(c"u_alpha", alpha);
        self.p.picture.set2(c"u_photo_print", amount, photo);
        self.gfx.quad(&self.p.picture, x, y, w, h);
    }

    pub fn picture_in_glass(&self, picture: Tex, g: &Glass, alpha: f32) {
        let p = &self.p.glass_picture;
        p.bind(0, c"u_tex", picture.tex);
        p.set4(c"u_box", g.x, g.y, g.w, g.h);
        p.set1(c"u_radius", g.radius);
        p.set1(c"u_alpha", alpha);
        // Include the same half-pixel AA coverage beyond the edges as glass.
        self.gfx.quad(p, g.x - 1.0, g.y - 1.0, g.w + 2.0, g.h + 2.0);
    }

    pub fn picture_part(&self, picture: Tex, from: [f32; 4], to: [f32; 4], alpha: f32) {
        let (kx, ky) = (to[2] / from[2], to[3] / from[3]);
        self.p.picture.bind(0, c"u_tex", picture.tex);
        self.p.picture.set4(c"u_box", to[0] - from[0] * kx, to[1] - from[1] * ky, DESIGN_W * kx, DESIGN_H * ky);
        self.p.picture.set1(c"u_alpha", alpha);
        self.p.picture.set2(c"u_photo_print", self.photo_ink_print, 0.0);
        self.gfx.quad(&self.p.picture, to[0], to[1], to[2], to[3]);
    }

    fn draw_blur_pass(&self, from: Tex, into: &Tex, step: (f32, f32), mul: f32) {
        self.gfx.stretched_over(into);
        self.p.blur.bind(0, c"u_tex", from.tex);
        self.p.blur.set2(c"u_step", step.0, step.1);
        self.p.blur.set1(c"u_mul", mul);
        self.gfx.quad(&self.p.blur, 0.0, 0.0, DESIGN_W, DESIGN_H);
    }

    fn draw_liquid_blur_pass(&self, from: Tex, into: &Tex, horizontal: bool, kernel: &LiquidKernel) {
        self.gfx.stretched_over(into);
        let p = &self.p.liquid_blur;
        p.bind(0, c"u_tex", from.tex);
        let x = if horizontal { 1.0 / from.w as f32 } else { 0.0 };
        let y = if horizontal { 0.0 } else { 1.0 / from.h as f32 };
        p.set2(c"u_texel", x, y);
        p.set2(c"u_kernel", kernel.center, kernel.count as f32);
        p.set4v(c"u_pairs", &kernel.pairs);
        self.gfx.quad(p, 0.0, 0.0, DESIGN_W, DESIGN_H);
    }

    pub(crate) fn soften_panel_scene(&self, (scene, uv): GlassScene, filter: &mut [Tex; 2]) -> Option<GlassScene> {
        if scene.tex == 0 { return None; }
        if self.liquid && self.look.liquid_blur == 0.0 { return Some((scene, uv)); }
        let (w, h) = ((scene.w / 2).max(1), (scene.h / 2).max(1));
        for target in filter.iter_mut() {
            if target.tex == 0 || (target.w, target.h) != (w, h) {
                self.gfx.free(target);
                *target = self.gfx.blank(w, h);
            }
            if target.tex == 0 { return None; }
        }
        unsafe { glDisable(GL_BLEND) };
        if self.liquid {
            let kernel = LiquidKernel::from_reach(self.look.liquid_blur);
            // Establish the half-res texel grid once. Both Gaussian passes
            // must read adjacent texels on that same grid.
            self.gfx.stretched_over(&filter[1]);
            self.copy_whole(scene, 1.0, 1.0, 0.0, 0.0);
            self.draw_liquid_blur_pass(filter[1], &filter[0], true, &kernel);
            self.draw_liquid_blur_pass(filter[0], &filter[1], false, &kernel);
        } else {
            let (x_step, y_step) = ordinary_panel_blur_steps(uv);
            self.draw_blur_pass(scene, &filter[0], (x_step, 0.0), 1.0);
            self.draw_blur_pass(filter[0], &filter[1], (0.0, y_step), 1.0);
        }
        self.gfx.into_screen();
        unsafe { glEnable(GL_BLEND) };
        Some((filter[1], uv))
    }

    pub(crate) fn blurred_liquid(&self, from: Tex, halvings: i32, passes: i32, reach: f32) -> Tex {
        self.blur_texture(from, halvings, passes, reach, 1.0, Some(LiquidKernel::from_reach(reach)))
    }

    pub fn blurred(&self, from: Tex, halvings: i32, passes: i32, reach: f32, mul: f32) -> Tex {
        self.blur_texture(from, halvings, passes, reach, mul, None)
    }

    fn blur_texture(&self, from: Tex, halvings: i32, passes: i32, reach: f32, mul: f32, liquid: Option<LiquidKernel>) -> Tex {
        let shrink = if halvings > 0 { 2 } else { 1 };
        let steps = std::iter::repeat(shrink).take(halvings.max(1) as usize);
        self.blur_texture_steps(from, steps, passes, reach, mul, liquid)
    }

    fn blur_texture_steps(&self, from: Tex, steps: impl IntoIterator<Item = i32>, passes: i32,
        reach: f32, mul: f32, liquid: Option<LiquidKernel>) -> Tex
    {
        let mut current = Tex::default();
        let mut source = from;
        for shrink in steps {
            let next = self.gfx.blank((source.w / shrink).max(1), (source.h / shrink).max(1));
            self.gfx.stretched_over(&next);
            self.copy_whole(source, 1.0, 1.0, 0.0, 0.0);
            self.gfx.free(&mut current);
            current = next;
            source = current;
        }
        if liquid.as_ref().is_some_and(|k| k.count == 0) { return current; }
        let mut other = self.gfx.blank(current.w, current.h);
        if let Some(kernel) = liquid {
            for _ in 0..passes {
                self.draw_liquid_blur_pass(current, &other, true, &kernel);
                self.draw_liquid_blur_pass(other, &current, false, &kernel);
            }
        } else {
            for pass in 0..passes {
                self.draw_blur_pass(current, &other, (reach / current.w as f32, 0.0), 1.0);
                self.draw_blur_pass(other, &current, (0.0, reach / current.h as f32), if pass == passes - 1 { mul } else { 1.0 });
            }
        }
        self.gfx.free(&mut other);
        current
    }
}

/// The complete scene behind an open Home folder. Keep the downsample chain
/// allocated while the folder is active; changing its focus does not allocate
/// new frame-sized textures.
#[derive(Default)]
pub(crate) struct GridBackdrop {
    captured: Tex,
    chain: Vec<Tex>,
    scratch: Tex,
}

impl GridBackdrop {
    fn target(d: &Draw, t: &mut Tex, w: i32, h: i32) {
        if t.tex == 0 || t.w != w || t.h != h {
            d.gfx.free(t);
            *t = d.gfx.blank(w, h);
        }
    }

    pub(crate) fn bytes(&self) -> usize {
        self.captured.bytes() + self.scratch.bytes() + self.chain.iter().map(|t| t.bytes()).sum::<usize>()
    }

    pub(crate) fn clear(&mut self, d: &Draw) {
        d.gfx.free(&mut self.captured);
        d.gfx.free(&mut self.scratch);
        d.gfx.free_all(std::mem::take(&mut self.chain));
    }

    pub(crate) fn paint(&mut self, d: &Draw, opacity: f32) -> Option<GlassScene> {
        let uv = d.gfx.capture_screen(&mut self.captured, [0.0, 0.0, DESIGN_W, DESIGN_H])?;
        // Match Home's wallpaper veil: start at half-resolution, then apply
        // the same downsampling, pass count and texel reach. Folder dimming
        // is already in the source image; do not tint it a second time.
        let levels = d.look.veil_halvings as usize;
        while self.chain.len() > levels + 1 {
            if let Some(mut t) = self.chain.pop() { d.gfx.free(&mut t); }
        }
        self.chain.resize(levels + 1, Tex::default());
        let mut prior = self.captured;
        for (i, target) in self.chain.iter_mut().enumerate() {
            Self::target(d, target, (prior.w / 2).max(1), (prior.h / 2).max(1));
            if target.tex == 0 {
                d.gfx.into_screen();
                d.blend_over(GL_ZERO, GL_ONE);
                return None;
            }
            unsafe { glDisable(GL_BLEND); }
            d.gfx.stretched_over(target);
            if i == 0 {
                // A direct screen capture may be bottom-up; normalize once.
                d.copy_whole(prior, uv[0], uv[1], uv[2], uv[3]);
            } else {
                d.copy_whole(prior, 1.0, 1.0, 0.0, 0.0);
            }
            prior = *target;
        }
        Self::target(d, &mut self.scratch, prior.w, prior.h);
        if self.scratch.tex == 0 {
            d.gfx.into_screen();
            d.blend_over(GL_ZERO, GL_ONE);
            return None;
        }
        for _ in 0..d.look.veil_passes as i32 {
            d.draw_blur_pass(prior, &self.scratch, (1.0 / prior.w as f32, 0.0), 1.0);
            d.draw_blur_pass(self.scratch, &prior, (0.0, 1.0 / prior.h as f32), 1.0);
        }
        d.gfx.into_screen();
        d.blend_over(GL_ZERO, GL_ONE);
        d.copy_layer(prior, (1.0, 1.0, 0.0, 0.0), 1.0, false, false, opacity);
        Some((prior, [1.0, 1.0, 0.0, 0.0]))
    }
}

#[cfg(test)]
mod panel_blur_tests {
    use super::*;

    #[test]
    fn notice_crop_covers_the_capsule_and_falling_bead_with_lens_room() {
        let shape = |cy, hw, hh, tail, swell| Shape {
            cx: 960.0, cy, hw, hh, alpha: 1.0, tail: (0.0, tail), swell: (0.0, swell), ..Shape::default()
        };
        assert_eq!(notice_capture_rect(&[], 10.0, 0.15, 28.0), None);
        let pill = shape(77.0, 145.0, 29.0, 0.0, 24.0);
        let bead = shape(12.0, 17.0, 17.0, 24.0, 0.0);
        let [x, y, w, h] = notice_capture_rect(&[pill, bead], 10.0, 0.15, 28.0).unwrap();
        assert_eq!(y, 0.0);
        assert!(x < 960.0 - 145.0 - 40.0 && x + w > 960.0 + 145.0 + 40.0);
        assert!(y + h > 77.0 + 29.0 + 24.0 && h < DESIGN_H / 3.0);
        assert!(w < DESIGN_W / 2.0);
    }

    #[test]
    fn liquid_kernel_stays_monotone_and_preserves_light_across_the_full_slider_range() {
        for step in 0..=80 {
            let reach = step as f32 * 0.05;
            let k = LiquidKernel::from_reach(reach);
            let mut impulse = vec![k.center];
            for &[offset, weight, _, _] in &k.pairs[..k.count] {
                assert_eq!(offset.floor(), impulse.len() as f32);
                impulse.push(weight * (1.0 - offset.fract()));
                impulse.push(weight * offset.fract());
            }
            assert!(impulse.windows(2).all(|w| w[0] + 1e-6 >= w[1]), "{reach}: {impulse:?}");
            let sum = impulse[0] + 2.0 * impulse[1..].iter().sum::<f32>();
            assert!((sum - 1.0).abs() < 1e-6, "{reach}: sum={sum}");
        }
        let k = LiquidKernel::from_reach(Look::defaults().liquid_blur);
        assert_eq!(k.count, 4); // nine lookups per direction at the default
    }

    #[test]
    fn ordinary_scene_blur_keeps_the_same_design_space_reach_across_crops() {
        let uv = [4.0, -3.0, -0.5, 1.5];
        let (x, y) = ordinary_panel_blur_steps(uv);
        assert_eq!(x * DESIGN_W / uv[0].abs(), 3.5);
        assert_eq!(y * DESIGN_H / uv[1].abs(), 3.5);
    }
}


#[cfg(test)]
mod scroll_fade_tests {
    use super::{scroll_fade_edges, DEFAULT_SCROLL_FADE};
    const CORE: (f32, f32, f32, f32) = (10.0, 170.0, 820.0, 720.0);

    #[test]
    fn full_width_shoulders_preserve_every_pixel_in_the_viewport() {
        let (outer, fade) = scroll_fade_edges(CORE, DEFAULT_SCROLL_FADE, [true; 2]);
        assert_eq!(outer, (10.0, 130.0, 820.0, 800.0));
        assert_eq!(fade, [130.0, 930.0, 40.0, 40.0]);
        assert_eq!(fade[0] + fade[2], CORE.1);
        assert_eq!(fade[1] - fade[3], CORE.1 + CORE.3);
    }

    #[test]
    fn scaled_popup_keeps_its_width_and_screen_edge_never_moves_fade_inward() {
        let (outer, fade) = scroll_fade_edges((0.0, 8.0, 100.0, 1060.0), 14.0 * 1.5, [true; 2]);
        assert_eq!(outer, (0.0, 0.0, 100.0, 1080.0));
        assert_eq!(fade, [-13.0, 1089.0, 21.0, 21.0]);
    }
}


#[cfg(test)]
#[test]
fn optical_ink_bounds_ignore_the_transparent_texture_margin() {
    let mut rgba = vec![0; 3 * 8 * 4];
    rgba[(2 * 3 + 1) * 4 + 3] = 220;
    rgba[(5 * 3 + 1) * 4 + 3] = 127;
    rgba[(7 * 3 + 1) * 4 + 3] = 1;
    let line = crate::text::Line { rgba, w: 3, h: 8, left: 0, baseline: 5, advance: 3 };
    assert_eq!(text_ink_y(&line), [-3.0, 1.0]);
}
