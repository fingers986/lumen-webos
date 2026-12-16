use crate::ffi::*;
use crate::note;
use crate::shaders::{FRAGMENT_HEAD, VERTEX};
use std::cell::{Cell, RefCell};
use std::ffi::{c_char, c_void, CStr};
use std::ptr;

pub const DESIGN_W: f32 = 1920.0;
pub const DESIGN_H: f32 = 1080.0;

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Tex {
    pub tex: GLuint,
    pub w: i32,
    pub h: i32,
}

pub struct Program {
    id: GLuint,
    known: RefCell<Vec<(*const c_char, GLint)>>,
    // Only screen-space UI programs opt into the scroll mask.
    vertical_fade: Option<Cell<[f32; 4]>>,
}

pub struct Gfx {
    pub screen_w: i32,
    pub screen_h: i32,
    flip: Cell<f32>,
    drawing_target: GLuint,
    layer: Cell<Option<Tex>>,
    in_scene: Cell<bool>,
    vertical_fade: Cell<[f32; 4]>,
}

impl Tex {
    pub fn bytes(&self) -> usize {
        (self.w.max(0) * self.h.max(0) * 4) as usize
    }
}

fn info_log(read: unsafe extern "C" fn(GLuint, GLsizei, *mut GLsizei, *mut c_char), object: GLuint) -> String {
    let mut why = [0 as c_char; 1024];
    unsafe {
        read(object, why.len() as GLsizei, ptr::null_mut(), why.as_mut_ptr());
        CStr::from_ptr(why.as_ptr()).to_string_lossy().into_owned()
    }
}

fn compile(kind: GLenum, name: &str, parts: &[&str]) -> GLuint {
    let strings: Vec<*const c_char> = parts.iter().map(|p| p.as_ptr().cast()).collect();
    let lengths: Vec<GLint> = parts.iter().map(|p| p.len() as GLint).collect();
    unsafe {
        let shader = glCreateShader(kind);
        glShaderSource(shader, parts.len() as GLsizei, strings.as_ptr(), lengths.as_ptr());
        glCompileShader(shader);
        let mut ok = 0;
        glGetShaderiv(shader, GL_COMPILE_STATUS, &mut ok);
        if ok == 0 {
            note!("shader {}: {}", name, info_log(glGetShaderInfoLog, shader));
        }
        shader
    }
}

fn screen_sample(rect: [f32; 4], fw: i32, fh: i32, top_first: bool) -> Option<([i32; 4], [f32; 4])> {
    if fw <= 0 || fh <= 0 {
        return None;
    }
    let [x, y, w, h] = rect;
    let (sx, sy) = (fw as f32 / DESIGN_W, fh as f32 / DESIGN_H);
    let l = ((x * sx).floor() as i32).clamp(0, fw);
    let r = (((x + w) * sx).ceil() as i32).clamp(0, fw);
    let t = ((y * sy).floor() as i32).clamp(0, fh);
    let b = (((y + h) * sy).ceil() as i32).clamp(0, fh);
    let (w, h) = (r - l, b - t);
    if w <= 0 || h <= 0 {
        return None;
    }
    let (src_y, uv_y_scale, uv_y_offset) = if top_first { (t, fh, -t) } else { (fh - b, -fh, b) };
    Some(([l, src_y, w, h], [fw as f32 / w as f32, uv_y_scale as f32 / h as f32, -l as f32 / w as f32, uv_y_offset as f32 / h as f32]))
}

fn new_texture(w: i32, h: i32, pixels: *const c_void) -> GLuint {
    let mut tex = 0;
    unsafe {
        glGenTextures(1, &mut tex);
        glBindTexture(GL_TEXTURE_2D, tex);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
        glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA as GLint, w, h, 0, GL_RGBA, GL_UNSIGNED_BYTE, pixels);
    }
    tex
}

type ProgramBinary = unsafe extern "C" fn(GLuint, GLenum, *const c_void, GLsizei);
type GetProgramBinary = unsafe extern "C" fn(GLuint, GLsizei, *mut GLsizei, *mut GLenum, *mut c_void);

fn gl_proc<T>(names: &[&CStr]) -> Option<T> {
    names.iter().find_map(|name| {
        let found = unsafe { SDL_GL_GetProcAddress(name.as_ptr()) };
        (!found.is_null()).then(|| unsafe { std::mem::transmute_copy::<*mut c_void, T>(&found) })
    })
}

pub fn shader_key(renderer: &str, parts: &[&str]) -> String {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    renderer.hash(&mut hasher);
    parts.hash(&mut hasher);
    format!("shader-{:016x}.bin", hasher.finish())
}

fn from_kept(file: &str) -> Option<GLuint> {
    let load: ProgramBinary = gl_proc(&[c"glProgramBinary", c"glProgramBinaryOES"])?;
    let bytes = std::fs::read(crate::store::path(file)).ok().filter(|b| b.len() > 4)?;
    let format = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    unsafe {
        let id = glCreateProgram();
        load(id, format, bytes[4..].as_ptr().cast(), (bytes.len() - 4) as GLsizei);
        let mut ok = 0;
        glGetProgramiv(id, GL_LINK_STATUS, &mut ok);
        if ok == 0 {
            glDeleteProgram(id);
            return None;
        }
        Some(id)
    }
}

fn keep_binary(id: GLuint, file: &str) {
    let Some(read) = gl_proc::<GetProgramBinary>(&[c"glGetProgramBinary", c"glGetProgramBinaryOES"]) else { return };
    unsafe {
        let mut length = 0;
        glGetProgramiv(id, GL_PROGRAM_BINARY_LENGTH, &mut length);
        if length <= 0 {
            return;
        }
        let (mut written, mut format) = (0, 0);
        let mut bytes = vec![0u8; 4 + length as usize];
        read(id, length, &mut written, &mut format, bytes[4..].as_mut_ptr().cast());
        if written <= 0 {
            return;
        }
        bytes[..4].copy_from_slice(&format.to_le_bytes());
        bytes.truncate(4 + written as usize);
        crate::store::write(file, &bytes);
    }
}

impl Program {
    pub fn new(name: &str, fragment: &str) -> Program {
        Self::build(name, fragment, false)
    }

    pub fn fadable(name: &str, fragment: &str) -> Program {
        Self::build(name, fragment, true)
    }

    fn build(name: &str, fragment: &str, fadable: bool) -> Program {
        const MASK: &str = r#"
uniform vec4 u_vertical_fade;
void main() {
  draw_colour();
  float a = 1.0;
  if (u_vertical_fade.z > 0.0) {
    a *= smoothstep(u_vertical_fade.x, u_vertical_fade.x + u_vertical_fade.z, v_px.y);
  }
  if (u_vertical_fade.w > 0.0) {
    a *= 1.0 - smoothstep(u_vertical_fade.y - u_vertical_fade.w, u_vertical_fade.y, v_px.y);
  }
  gl_FragColor = sprite_colour * a;
}
"#;
        let body;
        let (fragment, footer) = if fadable {
            // Run the original shader as a subroutine so early returns are masked too.
            body = format!("vec4 sprite_colour;\n{}", fragment.replacen("void main()", "void draw_colour()", 1).replace("gl_FragColor", "sprite_colour"));
            (&*body, MASK)
        } else {
            (fragment, "")
        };
        let make = |id| Program { id, known: RefCell::new(Vec::new()), vertical_fade: fadable.then(|| Cell::new([0.0; 4])) };
        let renderer = unsafe { glGetString(GL_RENDERER) };
        let renderer = if renderer.is_null() { String::new() } else { unsafe { CStr::from_ptr(renderer.cast()) }.to_string_lossy().into_owned() };
        let file = if fadable { shader_key(&renderer, &[VERTEX, FRAGMENT_HEAD, fragment, footer]) }
            else { shader_key(&renderer, &[VERTEX, FRAGMENT_HEAD, fragment]) };
        if let Some(id) = from_kept(&file) {
            return make(id);
        }
        unsafe {
            let id = glCreateProgram();
            glAttachShader(id, compile(GL_VERTEX_SHADER, name, &[VERTEX]));
            glAttachShader(id, compile(GL_FRAGMENT_SHADER, name, &[FRAGMENT_HEAD, fragment, footer]));
            glBindAttribLocation(id, 0, c"a_pos".as_ptr());
            glLinkProgram(id);
            let mut ok = 0;
            glGetProgramiv(id, GL_LINK_STATUS, &mut ok);
            if ok == 0 {
                note!("program {}: {}", name, info_log(glGetProgramInfoLog, id));
            } else {
                keep_binary(id, &file);
            }
            make(id)
        }
    }

    fn loc(&self, name: &'static CStr) -> GLint {
        let mut known = self.known.borrow_mut();
        if let Some(&(_, at)) = known.iter().find(|(n, _)| *n == name.as_ptr()) {
            return at;
        }
        let at = unsafe { glGetUniformLocation(self.id, name.as_ptr()) };
        known.push((name.as_ptr(), at));
        at
    }

    pub fn activate(&self) {
        unsafe { glUseProgram(self.id) }
    }

    pub fn bind(&self, unit: u32, name: &'static CStr, tex: GLuint) {
        unsafe {
            glUseProgram(self.id);
            glActiveTexture(GL_TEXTURE0 + unit);
            glBindTexture(GL_TEXTURE_2D, tex);
            glUniform1i(self.loc(name), unit as GLint);
        }
    }

    pub fn set1(&self, name: &'static CStr, x: f32) {
        unsafe { glUniform1f(self.loc(name), x) }
    }

    pub fn set2(&self, name: &'static CStr, x: f32, y: f32) {
        unsafe { glUniform2f(self.loc(name), x, y) }
    }

    pub fn set3(&self, name: &'static CStr, v: [f32; 3]) {
        unsafe { glUniform3f(self.loc(name), v[0], v[1], v[2]) }
    }

    pub fn set4(&self, name: &'static CStr, x: f32, y: f32, z: f32, w: f32) {
        unsafe { glUniform4f(self.loc(name), x, y, z, w) }
    }

    pub fn set4v(&self, name: &'static CStr, values: &[[f32; 4]]) {
        unsafe { glUniform4fv(self.loc(name), values.len() as GLsizei, values.as_ptr().cast()) }
    }
}

impl Gfx {
    pub fn new(screen_w: i32, screen_h: i32) -> Gfx {
        const CORNERS: [GLfloat; 8] = [0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 1.0];
        let (mut quad_buffer, mut drawing_target) = (0, 0);
        unsafe {
            glGenFramebuffers(1, &mut drawing_target);
            glGenBuffers(1, &mut quad_buffer);
            glBindBuffer(GL_ARRAY_BUFFER, quad_buffer);
            glBufferData(GL_ARRAY_BUFFER, size_of_val(&CORNERS) as isize, CORNERS.as_ptr().cast(), GL_STATIC_DRAW);
            glEnableVertexAttribArray(0);
            glVertexAttribPointer(0, 2, GL_FLOAT, 0, 0, ptr::null());
            glDisable(GL_DEPTH_TEST);
            glClearColor(0.0, 0.0, 0.0, 1.0);
            glPixelStorei(GL_UNPACK_ALIGNMENT, 1);
            glPixelStorei(GL_PACK_ALIGNMENT, 1);
        }
        Gfx { screen_w, screen_h, flip: Cell::new(-1.0), drawing_target, layer: Cell::new(None), in_scene: Cell::new(true), vertical_fade: Cell::new([0.0; 4]) }
    }

    pub fn upload_rgba(&self, pixels: &[u8], w: i32, h: i32) -> Tex {
        if w <= 0 || h <= 0 || pixels.len() < (w * h * 4) as usize {
            return Tex::default();
        }
        Tex { tex: new_texture(w, h, pixels.as_ptr().cast()), w, h }
    }

    pub fn free(&self, t: &mut Tex) {
        if t.tex != 0 {
            unsafe { glDeleteTextures(1, &t.tex) }
        }
        t.tex = 0;
    }

    pub fn free_all(&self, pictures: Vec<Tex>) {
        for mut picture in pictures {
            self.free(&mut picture);
        }
    }

    pub fn blank(&self, w: i32, h: i32) -> Tex {
        Tex { tex: new_texture(w, h, ptr::null()), w, h }
    }

    /// Copy the visible background into a separate GPU texture without reading it onto the CPU.
    /// Call while drawing to the screen target, before adding the glass that samples this copy.
    pub fn capture_screen(&self, picture: &mut Tex, rect: [f32; 4]) -> Option<[f32; 4]> {
        let top_first = self.drawing_layer();
        let (fw, fh) = if top_first { (DESIGN_W as i32, DESIGN_H as i32) } else { (self.screen_w, self.screen_h) };
        let ([x, y, w, h], uv) = screen_sample(rect, fw, fh, top_first)?;
        if picture.tex == 0 || picture.w != w || picture.h != h {
            self.free(picture);
            *picture = self.blank(w, h);
        }
        if picture.tex == 0 {
            return None;
        }
        unsafe {
            glActiveTexture(GL_TEXTURE0);
            glBindTexture(GL_TEXTURE_2D, picture.tex);
            glCopyTexSubImage2D(GL_TEXTURE_2D, 0, 0, 0, x, y, w, h);
        }
        Some(uv)
    }

    pub fn drawing_layer(&self) -> bool {
        self.layer.get().is_some()
    }

    pub fn screen_is(&self, layer: Option<Tex>) {
        self.layer.set(layer);
        self.into_screen();
    }

    pub fn into_screen(&self) {
        if let Some(layer) = self.layer.get() {
            self.at_design_scale_into(&layer);
            self.in_scene.set(true);
            return;
        }
        unsafe {
            glBindFramebuffer(GL_FRAMEBUFFER, 0);
            glViewport(0, 0, self.screen_w, self.screen_h);
        }
        self.flip.set(-1.0);
        self.in_scene.set(true);
    }

    fn into_texture(&self, picture: &Tex, w: i32, h: i32) {
        unsafe {
            glBindFramebuffer(GL_FRAMEBUFFER, self.drawing_target);
            glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, picture.tex, 0);
            if glCheckFramebufferStatus(GL_FRAMEBUFFER) != GL_FRAMEBUFFER_COMPLETE {
                note!("picture {}x{}: cannot be drawn into", picture.w, picture.h);
            }
            glViewport(0, 0, w, h);
        }
        self.flip.set(1.0);
        self.in_scene.set(false);
    }

    pub fn stretched_over(&self, picture: &Tex) {
        self.into_texture(picture, picture.w, picture.h);
    }

    pub fn at_design_scale_into(&self, picture: &Tex) {
        self.into_texture(picture, DESIGN_W as i32, DESIGN_H as i32);
    }

    pub fn scissor(&self, x: f32, y: f32, w: f32, h: f32) {
        if self.layer.get().is_some() {
            return unsafe { glScissor(x as i32, y as i32, w.ceil() as i32, h.ceil() as i32) };
        }
        let (sx, sy) = (self.screen_w as f32 / DESIGN_W, self.screen_h as f32 / DESIGN_H);
        unsafe { glScissor((x * sx) as i32, (self.screen_h as f32 - (y + h) * sy) as i32, (w * sx).ceil() as i32, (h * sy).ceil() as i32) }
    }

    pub(crate) fn set_vertical_fade(&self, fade: [f32; 4]) {
        self.vertical_fade.set(fade);
    }

    pub fn quad(&self, program: &Program, x: f32, y: f32, w: f32, h: f32) {
        program.activate();
        if let Some(last) = program.vertical_fade.as_ref() {
            let fade = if self.in_scene.get() { self.vertical_fade.get() } else { [0.0; 4] };
            if last.replace(fade) != fade {
                program.set4(c"u_vertical_fade", fade[0], fade[1], fade[2], fade[3]);
            }
        }
        program.set4(c"u_quad", x, y, w, h);
        program.set1(c"u_flip", self.flip.get());
        unsafe { glDrawArrays(GL_TRIANGLE_STRIP, 0, 4) }
    }

    pub fn read_screen(&self) -> *mut SDL_Surface {
        let (w, h) = (self.screen_w as usize, self.screen_h as usize);
        unsafe {
            let shot = SDL_CreateRGBSurfaceWithFormat(0, self.screen_w, self.screen_h, 32, SDL_PIXELFORMAT_RGBA32);
            if shot.is_null() {
                return shot;
            }
            let mut pixels = vec![0u8; w * h * 4];
            glReadPixels(0, 0, self.screen_w, self.screen_h, GL_RGBA, GL_UNSIGNED_BYTE, pixels.as_mut_ptr().cast());
            let pitch = (*shot).pitch as usize;
            for y in 0..h {
                ptr::copy_nonoverlapping(pixels.as_ptr().add((h - 1 - y) * w * 4), (*shot).pixels.cast::<u8>().add(y * pitch), w * 4);
            }
            shot
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_maps_display_and_offscreen_layers_without_inverting_glass() {
        let rect = [480.0, 270.0, 960.0, 270.0];
        assert_eq!(screen_sample(rect, 3840, 2160, false), Some(([960, 1080, 1920, 540], [2.0, -4.0, -0.5, 2.0])));
        assert_eq!(screen_sample(rect, 1920, 1080, true), Some(([480, 270, 960, 270], [2.0, 4.0, -0.5, -1.0])));
    }

    #[test]
    fn capture_clips_the_sample_rectangle_at_the_screen_edges() {
        assert_eq!(screen_sample([-10.0, 900.0, 106.0, 250.0], 1920, 1080, false).unwrap().0, [0, 0, 96, 180]);
        assert_eq!(screen_sample([1980.0, 1050.0, 50.0, 40.0], 1920, 1080, false), None);
    }

    #[test]
    fn a_kept_shader_is_found_again_only_for_the_same_source_on_the_same_chip() {
        let key = shader_key("PowerVR B-Series BXE-4-32", &["vertex", "fragment"]);
        assert_eq!(key, shader_key("PowerVR B-Series BXE-4-32", &["vertex", "fragment"]));
        assert_ne!(key, shader_key("PowerVR B-Series BXE-4-32", &["vertex", "fragment changed"]));
        assert_ne!(key, shader_key("llvmpipe", &["vertex", "fragment"]));
        assert!(key.starts_with("shader-") && key.ends_with(".bin"));
    }
}
