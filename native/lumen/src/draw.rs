use crate::ffi::*;
use crate::gfx::{Gfx, Program, Tex, DESIGN_H, DESIGN_W};
use crate::look::Look;
use crate::pictures::Pictures;
use crate::shaders;
use crate::text::{inked, Fonts, Line, Shadow};
use std::collections::HashMap;
use std::ffi::CString;

pub(crate) const HOME_DARK_GLASS_TINT: f32 = 0.0;

const GLASS_SHADOW_SIDE: f32 = 19.0;
const GLASS_SHADOW_ABOVE: f32 = 11.0;
const GLASS_SHADOW_BELOW: f32 = 27.0;
const PICTURE_BUDGET_BYTES: usize = 28 * 1024 * 1024;

pub struct Programs {
    pub copy: Program,
    idle_print: Program,
    pub blur: Program,
    pub backdrop: Program,
    pub lens: Program,
    pub gloss: Program,
    pub bar_middle: Program,
    pub bar_rim: Program,
    pub shine: Program,
    pub tile: Program,
    pub picture: Program,
    glass_picture: Program,
    pub glass: Program,
    pub liquid: Program,
    pub ink: Program,
    pub dim: Program,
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
}

impl Text {
    pub fn draw(&self, d: &Draw, x: f32, baseline: f32, alpha: f32) {
        d.picture(self.picture, x - self.left, baseline - self.baseline, self.picture.w as f32, self.picture.h as f32, alpha);
    }

    pub fn draw_scaled(&self, d: &Draw, x: f32, baseline: f32, scale: f32, alpha: f32) {
        d.picture(self.picture, x - self.left * scale, baseline - self.baseline * scale, self.picture.w as f32 * scale, self.picture.h as f32 * scale, alpha);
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

/// Enable a fade only when an edge cuts across a row, not when the
/// scissor sits in the gap between two rows (or before/after the list).
pub(crate) fn clipped_row_fades(
    bounds: [f32; 2], first: f32, step: f32, height: f32, count: usize, depth: f32,
) -> [f32; 2] {
    if count == 0 {
        return [0.0; 2];
    }
    bounds.map(|edge| {
        let from_first = edge - first;
        let row = (from_first / step).floor();
        let inside = from_first - row * step;
        if row >= 0.0 && row < count as f32 && inside > 0.0 && inside < height {
            depth
        } else {
            0.0
        }
    })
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
    pub veil_backdrop: Tex,
    pub(crate) veil_fade: Option<(Tex, f32)>,
    measures: HashMap<String, (f32, f32, f32)>,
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

fn panel_blur_steps(liquid: bool, liquid_blur: f32, w: i32, h: i32, uv: [f32; 4]) -> (f32, f32) {
    if liquid {
        // Match the Liquid wallpaper kernel's reach in half-resolution pixels.
        (liquid_blur / w as f32, liquid_blur / h as f32)
    } else {
        // The ordinary glass keeps its existing, stronger screen-space blur.
        const STEP_PX: f32 = 3.5;
        (STEP_PX * uv[0].abs() / DESIGN_W, STEP_PX * uv[1].abs() / DESIGN_H)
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
            backdrop: Program::new("backdrop", shaders::BACKDROP_FRAGMENT),
            lens: Program::new("lens", shaders::LENS_FRAGMENT),
            gloss: Program::new("gloss", shaders::GLOSS_FRAGMENT),
            bar_middle: Program::new("bar middle", shaders::BAR_MIDDLE_FRAGMENT),
            bar_rim: Program::new("bar rim", shaders::BAR_RIM_FRAGMENT),
            shine: Program::new("shine", shaders::SHINE_FRAGMENT),
            tile: Program::fadable("tile", shaders::TILE_FRAGMENT),
            picture: Program::fadable("picture", shaders::PICTURE_FRAGMENT),
            glass_picture: Program::fadable("glass picture", shaders::GLASS_PICTURE_FRAGMENT),
            glass: Program::fadable("glass", shaders::GLASS_FRAGMENT),
            liquid: Program::new("liquid", shaders::LIQUID_FRAGMENT),
            ink: Program::fadable("ink", shaders::INK_FRAGMENT),
            dim: Program::new("dim", shaders::DIM_FRAGMENT),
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
            veil_backdrop: Tex::default(),
            veil_fade: None,
            measures: HashMap::new(),
            fits: HashMap::new(),
        }
    }

    pub fn text(&mut self, text: &str, style: &Style) -> Option<Text> {
        if text.is_empty() {
            return None;
        }
        let key = format!("text:{}:{}:{}:{}:{:?}:{}", style.px, style.weight, style.spacing_em, style.feature, style.ink, text);
        if let (Some(picture), Some(&(left, baseline, advance))) = (self.pictures.find(&key), self.measures.get(&key)) {
            return Some(Text { picture, left, baseline, advance });
        }
        let line = self.fonts.line(text, style.px, style.weight, style.spacing_em * style.px as f32, style.feature)?;
        let shadowed = inked(&line, style.ink, style.shadows);
        let picture = self.keep_line(&key, &shadowed);
        let made = (shadowed.left as f32, shadowed.baseline as f32, shadowed.advance as f32);
        if self.measures.len() > 2000 {
            self.measures.clear();
        }
        self.measures.insert(key, made);
        Some(Text { picture, left: made.0, baseline: made.1, advance: made.2 })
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

    /// Retain the scissor for geometry and hit testing. Fade only the UI
    /// drawn inside it, over the real scene (including a transparent overlay).
    pub(crate) fn clip_scroll(&self, area: (f32, f32, f32, f32), fades: [f32; 2]) {
        self.clip(Some(area));
        if fades != [0.0; 2] {
            self.gfx.set_vertical_fade([area.1, area.1 + area.3, fades[0], fades[1]]);
        }
    }

    pub fn plate(&mut self, p: &Plate, x: f32, y: f32, w: f32, h: f32, alpha: f32) {
        let margin = (p.shadow[0].abs() + p.shadow[1]).ceil();
        let key = format!("plate:{}:{}:{:?}:{}:{:?}:{}", p.h, p.radius, p.fill, p.rim, p.shadow, p.ring);
        let picture = match self.pictures.find(&key) {
            Some(picture) => picture,
            None => {
                let made = plate_picture(p, margin);
                let picture = self.gfx.upload_rgba(&made.rgba, made.w, made.h);
                self.keep(&key, picture);
                picture
            }
        };
        let s = h / p.h;
        let (m, cap) = (margin * s, (p.radius + margin) * s);
        let pw = picture.w as f32;
        let cap_u = (p.radius + margin) / pw;
        let (top, tall) = (y - m, h + 2.0 * m);
        let piece = |d: &Draw, from_u: f32, to_u: f32, at: f32, width: f32| {
            if width <= 0.0 {
                return;
            }
            let full = width / (to_u - from_u);
            d.p.picture.bind(0, c"u_tex", picture.tex);
            d.p.picture.set4(c"u_box", at - from_u * full, top, full, tall);
            d.p.picture.set1(c"u_alpha", alpha);
            d.gfx.quad(&d.p.picture, at, top, width, tall);
        };
        let left = x - m;
        let middle = (w + 2.0 * m - 2.0 * cap).max(0.0);
        piece(self, 0.0, cap_u, left, cap);
        piece(self, cap_u, 1.0 - cap_u, left + cap, middle);
        piece(self, 1.0 - cap_u, 1.0, left + cap + middle, cap);
    }

    pub fn glyph(&mut self, path: &str, size: i32, width: f32) -> Tex {
        let key = format!("glyph:{size}:{width}:{path}");
        if let Some(picture) = self.pictures.find(&key) {
            return picture;
        }
        let coverage = crate::vector::stroke(path, 24.0, size as u32, width);
        let rgba: Vec<u8> = coverage.iter().flat_map(|&a| [a, a, a, a]).collect();
        let picture = self.gfx.upload_rgba(&rgba, size, size);
        self.keep(&key, picture);
        picture
    }

    pub fn inked_picture(&self, picture: Tex, x: f32, y: f32, w: f32, h: f32, ink: [f32; 4]) {
        self.p.ink.bind(0, c"u_tex", picture.tex);
        self.p.ink.set4(c"u_box", x, y, w, h);
        self.p.ink.set4(c"u_ink", ink[0], ink[1], ink[2], ink[3]);
        self.gfx.quad(&self.p.ink, x, y, w, h);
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
        self.gfx.quad(p, x, y, w, h);
    }

    pub(crate) fn with_home_glass(&mut self, fade: Option<(Tex, f32)>, veil: Option<(Tex, Tex, f32)>, scene: Option<GlassScene>, dark: bool, paint: impl FnOnce(&mut Self)) {
        let before = std::mem::replace(&mut self.glass_wallpaper_fade, fade);
        let before_veil = std::mem::replace(&mut self.glass_home_veil, veil);
        let before_scene = std::mem::replace(&mut self.glass_home_scene, scene);
        let before_tint = self.look.tint;
        if dark && self.liquid && !self.see_through {
            self.look.tint = HOME_DARK_GLASS_TINT;
        }
        paint(self);
        self.look.tint = before_tint;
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
        if let Some((scene, uv)) = self.glass_home_scene {
            return self.draw_glass(g, depth, bend, scene, uv, None, None);
        }
        self.draw_glass(g, depth, bend, self.glass_backdrop, [1.0, 1.0, 0.0, 0.0], self.glass_wallpaper_fade, self.glass_home_veil);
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
        p.set1(c"u_overlay_frost", if self.see_through { 1.0 } else { 0.0 });
        p.set4(c"u_look", g.radius, blur, g.sheen * self.look.sheen, g.rim * self.look.rim_light);
        p.set3(c"u_tone", [self.look.saturate, self.look.brighten, self.look.tint]);
        p.set1(c"u_alpha", g.alpha);
        p.set1(c"u_shadow_strength", self.look.glass_shadow);
        p.set2(c"u_bend", self.bend(), self.look.bezel);
        p.set4(c"u_shape", self.look.edge_shape, self.magnify(), self.look.frost, self.look.glow);
        let [lx, ly] = self.light();
        p.set3(c"u_light", [lx, ly, self.look.specular]);
        p.set2(c"u_side", self.look.side_width, self.look.side_bend);
        self.gfx.quad(p, g.x - GLASS_SHADOW_SIDE, g.y - GLASS_SHADOW_ABOVE, g.w + 2.0 * GLASS_SHADOW_SIDE, g.h + GLASS_SHADOW_ABOVE + GLASS_SHADOW_BELOW);
    }

    pub fn liquid_glass_transition(&self, shapes: &[Shape], drops: &[Drop], merge: f32, list_merge: f32, previous: Option<(Tex, f32)>) {
        self.draw_liquid(shapes, drops, merge, list_merge, LiquidSource::Wallpaper(previous));
    }

    pub(crate) fn liquid_notice(&self, shapes: &[Shape], backdrop: &mut NoticeBackdrop, overlay: bool) {
        let merge = self.look.msg_merge;
        let source = if overlay {
            // Nothing in this GL framebuffer is the TV's video or another
            // app. Keep a premultiplied frost over the compositor's surface.
            backdrop.clear(self);
            LiquidSource::Overlay
        } else {
            let scene = notice_capture_rect(shapes, self.bend(), self.magnify(), merge)
                .and_then(|rect| self.gfx.capture_screen(&mut backdrop.capture, rect))
                .map(|uv| {
                    let scene = backdrop.capture;
                    let steps = if self.liquid {
                        let reach = self.look.liquid_blur;
                        (2.0 * reach / scene.w as f32, 2.0 * reach / scene.h as f32)
                    } else {
                        // Same spacing as the ordinary panel's kernel, but
                        // expressed in this smaller screen-space crop.
                        (3.5 * uv[0] / DESIGN_W, 3.5 * uv[1].abs() / DESIGN_H)
                    };
                    let filtered = self.soften_scene(scene, &mut backdrop.filter, steps).unwrap_or(scene);
                    (filtered, uv)
                });
            scene.map_or(LiquidSource::Wallpaper(None), LiquidSource::Scene)
        };
        self.draw_liquid(shapes, &[], 1.0, merge, source);
    }

    fn draw_liquid(&self, shapes: &[Shape], drops: &[Drop], merge: f32, list_merge: f32, source: LiquidSource) {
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
        let notice_frost = matches!(&source, LiquidSource::Overlay);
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
        p.set4(c"u_join", merge.max(0.5), list_merge.max(0.5), self.look.cc_point, if notice_frost { 1.0 } else { 0.0 });
        let full = if overlay { -1.0 } else if self.liquid { 1.0 } else { 0.0 };
        p.set4(c"u_look", 0.0, full, self.look.sheen, self.look.rim_light);
        p.set3(c"u_tone", [self.look.saturate, self.look.brighten, self.look.tint]);
        p.set1(c"u_shadow_strength", self.look.glass_shadow);
        p.set2(c"u_bend", self.bend(), self.look.bezel);
        p.set4(c"u_shape", self.look.edge_shape, self.magnify(), self.look.frost, self.look.glow);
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

    pub fn picture(&self, picture: Tex, x: f32, y: f32, w: f32, h: f32, alpha: f32) {
        self.p.picture.bind(0, c"u_tex", picture.tex);
        self.p.picture.set4(c"u_box", x, y, w, h);
        self.p.picture.set1(c"u_alpha", alpha);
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
        self.gfx.quad(&self.p.picture, to[0], to[1], to[2], to[3]);
    }

    fn draw_blur_pass(&self, from: Tex, into: &Tex, step: (f32, f32), mul: f32) {
        self.gfx.stretched_over(into);
        self.p.blur.bind(0, c"u_tex", from.tex);
        self.p.blur.set2(c"u_step", step.0, step.1);
        self.p.blur.set1(c"u_mul", mul);
        self.gfx.quad(&self.p.blur, 0.0, 0.0, DESIGN_W, DESIGN_H);
    }

    pub(crate) fn soften_panel_scene(&self, (scene, uv): GlassScene, filter: &mut [Tex; 2]) -> Option<GlassScene> {
        let (w, h) = ((scene.w / 2).max(1), (scene.h / 2).max(1));
        self.soften_scene(scene, filter, panel_blur_steps(self.liquid, self.look.liquid_blur, w, h, uv))
            .map(|texture| (texture, uv))
    }

    pub(crate) fn soften_context_scene(&self, (scene, uv): GlassScene, filter: &mut [Tex; 2]) -> Option<GlassScene> {
        // In screen-space pixels, independent of the size of the GL crop or
        // the wallpaper's very small Liquid blur. Only the context card uses it.
        let reach = 10.0;
        self.soften_scene_passes(scene, filter, (reach * uv[0].abs() / DESIGN_W, reach * uv[1].abs() / DESIGN_H), 2)
            .map(|texture| (texture, uv))
    }

    fn soften_scene(&self, scene: Tex, filter: &mut [Tex; 2], steps: (f32, f32)) -> Option<Tex> {
        self.soften_scene_passes(scene, filter, steps, 1)
    }

    fn soften_scene_passes(&self, scene: Tex, filter: &mut [Tex; 2], (x_step, y_step): (f32, f32), passes: usize) -> Option<Tex> {
        if scene.tex == 0 {
            return None;
        }
        if x_step == 0.0 && y_step == 0.0 {
            return Some(scene);
        }
        let (w, h) = ((scene.w / 2).max(1), (scene.h / 2).max(1));
        for target in filter.iter_mut() {
            if target.tex == 0 || (target.w, target.h) != (w, h) {
                self.gfx.free(target);
                *target = self.gfx.blank(w, h);
            }
            if target.tex == 0 {
                return None;
            }
        }
        // Both passes preserve the crop's UV mapping and restore the main target.
        unsafe { glDisable(GL_BLEND) };
        for pass in 0..passes {
            // A second, differently spaced pass avoids showing a row of
            // duplicate edges when app logos sit directly under menu text.
            let (from, scale) = if pass == 0 { (scene, 1.0) } else { (filter[1], 0.61) };
            self.draw_blur_pass(from, &filter[0], (x_step * scale, 0.0), 1.0);
            self.draw_blur_pass(filter[0], &filter[1], (0.0, y_step * scale), 1.0);
        }
        self.gfx.into_screen();
        unsafe { glEnable(GL_BLEND) };
        Some(filter[1])
    }

    pub fn blurred(&self, from: Tex, halvings: i32, passes: i32, reach: f32, mul: f32) -> Tex {
        let mut current = Tex::default();
        let mut source = from;
        let mut made = 0;
        while made < halvings || current.tex == 0 {
            let shrink = if halvings > 0 { 2 } else { 1 };
            let next = self.gfx.blank(source.w / shrink, source.h / shrink);
            self.gfx.stretched_over(&next);
            self.copy_whole(source, 1.0, 1.0, 0.0, 0.0);
            self.gfx.free(&mut current);
            current = next;
            source = current;
            made += 1;
        }
        let mut other = self.gfx.blank(current.w, current.h);
        for pass in 0..passes {
            for (into, from, step, mul) in [(&other, &current, (reach / current.w as f32, 0.0), 1.0), (&current, &other, (0.0, reach / current.h as f32), if pass == passes - 1 { mul } else { 1.0 })] {
                self.draw_blur_pass(*from, into, step, mul);
            }
        }
        self.gfx.free(&mut other);
        current
    }
}

fn plate_picture(p: &Plate, margin: f32) -> Decoded {
    let (w, h) = ((2.0 * (p.radius + margin) + 2.0) as usize, (p.h + 2.0 * margin) as usize);
    let half = [(w as f32 - 2.0 * margin) / 2.0, p.h / 2.0];
    let r = p.radius.min(half[0]).min(half[1]);
    let sdf = |x: f32, y: f32| {
        let q = [x.abs() - (half[0] - r), y.abs() - (half[1] - r)];
        let outside = (q[0].max(0.0).powi(2) + q[1].max(0.0).powi(2)).sqrt();
        let normal = if q[0] > 0.0 && q[1] > 0.0 { [q[0].signum() * x.signum() * q[0] / outside, y.signum() * q[1] / outside] } else if q[0] > q[1] { [x.signum(), 0.0] } else { [0.0, y.signum()] };
        (outside + q[0].max(q[1]).min(0.0) - r, normal)
    };
    let mut rgba = vec![0u8; w * h * 4];
    for py in 0..h {
        for px in 0..w {
            let (cx, cy) = (px as f32 + 0.5 - w as f32 / 2.0, py as f32 + 0.5 - h as f32 / 2.0);
            let (d, n) = sdf(cx, cy);
            let cover = (0.5 - d).clamp(0.0, 1.0) - if p.ring > 0.0 { (0.5 - d - p.ring).clamp(0.0, 1.0) } else { 0.0 };
            let (sd, _) = sdf(cx, cy - p.shadow[0]);
            let blur = p.shadow[1].max(1.0);
            let shadow = p.shadow[2] * (1.0 - ((sd + 0.6 * blur) / (1.6 * blur)).clamp(0.0, 1.0)).powi(2);
            let edge = 1.0 - ((-d - 0.5) / 1.5).clamp(0.0, 1.0);
            let rim = p.rim * edge * (0.45 * (-n[1]).max(0.0) + 0.2 * (-n[0]).max(0.0));
            let fill_a = p.fill[3] + (1.0 - p.fill[3]) * rim;
            let fill_rgb: Vec<f32> = (0..3).map(|c| (p.fill[c] * p.fill[3] * (1.0 - rim) + rim) / fill_a.max(0.0001)).collect();
            let a_shape = fill_a * cover;
            let out_a = a_shape + (1.0 - a_shape) * shadow;
            let at = (py * w + px) * 4;
            for c in 0..3 {
                rgba[at + c] = ((fill_rgb[c] * a_shape).clamp(0.0, 1.0) * 255.0) as u8;
            }
            rgba[at + 3] = (out_a.clamp(0.0, 1.0) * 255.0) as u8;
        }
    }
    Decoded { rgba, w: w as i32, h: h as i32 }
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
    fn captured_liquid_glass_uses_the_wallpaper_blur_setting_instead_of_frosted_blur() {
        let look = Look::defaults();
        let (w, h) = (480, 540);
        let right_half = [2.0, -1.0, -1.0, 1.0];
        let liquid = panel_blur_steps(true, look.liquid_blur, w, h, right_half);
        let ordinary = panel_blur_steps(false, look.liquid_blur, w, h, right_half);
        // A right-half capture samples at the same pixel spacing as the full
        // wallpaper's half-resolution texture.
        assert_eq!(liquid, (0.1 / w as f32, 0.1 / h as f32));
        assert!(liquid.0 < ordinary.0 / 10.0 && liquid.1 < ordinary.1 / 10.0);
        assert_eq!(ordinary, (3.5 / (DESIGN_W * 0.5), 3.5 / DESIGN_H));
        assert_eq!(panel_blur_steps(true, 0.0, w, h, right_half), (0.0, 0.0));
        assert_eq!(panel_blur_steps(false, 0.0, w, h, right_half), ordinary);
    }

    #[test]
    fn ordinary_scene_blur_keeps_the_same_design_space_reach_across_crops() {
        let uv = [4.0, -3.0, -0.5, 1.5];
        let (x, y) = panel_blur_steps(false, 0.1, 240, 180, uv);
        assert_eq!(x * DESIGN_W / uv[0].abs(), 3.5);
        assert_eq!(y * DESIGN_H / uv[1].abs(), 3.5);
    }
}


#[cfg(test)]
mod scroll_fade_tests {
    use super::clipped_row_fades;

    #[test]
    fn only_cut_rows_fade_and_full_rows_at_the_scroll_stops_remain_clear() {
        // Three 70px rows and 30px gaps fill a 275px viewport, with more below.
        let ends = [0.0, 275.0];
        let check = |scroll: f32| clipped_row_fades(ends, -scroll, 100.0, 70.0, 10, 40.0);
        assert_eq!(check(0.0), [0.0, 0.0]);
        assert_eq!(check(12.0), [40.0, 0.0]);
        assert_eq!(check(35.0), [40.0, 40.0]);
        assert_eq!(check(80.0), [0.0, 40.0]);
        assert_eq!(check(695.0), [0.0, 0.0]);
        assert_eq!(clipped_row_fades(ends, 0.0, 100.0, 70.0, 0, 40.0), [0.0, 0.0]);
    }
}
