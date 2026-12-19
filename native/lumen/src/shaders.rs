pub const VERTEX: &str = r#"attribute vec2 a_pos;
uniform vec4 u_quad;
uniform float u_flip;
varying vec2 v_px;
varying vec2 v_uv;
void main() {
  v_px = u_quad.xy + a_pos * u_quad.zw;
  v_uv = v_px / vec2(1920.0, 1080.0);
  vec2 c = v_uv * 2.0 - 1.0;
  gl_Position = vec4(c.x, c.y * u_flip, 0.0, 1.0);
}
"#;

pub const FRAGMENT_HEAD: &str = r#"#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#else
precision mediump float;
#endif
varying vec2 v_px;
varying vec2 v_uv;
float rr(vec2 p, vec2 half_size, float r) {
  vec2 q = abs(p) - half_size + r;
  return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
}
vec2 rr_normal(vec2 p, vec2 half_size, float r) {
  vec2 q = abs(p) - half_size + r;
  vec2 n = (q.x > 0.0 && q.y > 0.0) ? normalize(q) : (q.x > q.y ? vec2(1.0, 0.0) : vec2(0.0, 1.0));
  return n * vec2(p.x < 0.0 ? -1.0 : 1.0, p.y < 0.0 ? -1.0 : 1.0);
}
// The same narrow rim as the Dock. Keep in sync with the capture padding.
const float GLASS_RIM_WIDTH = 9.0;
const float GLASS_RIM_GAIN = 0.35;
float glass_rim_boost(float inset) {
  return 1.0 + GLASS_RIM_GAIN * (1.0 - smoothstep(0.0, GLASS_RIM_WIDTH, max(0.0, inset)));
}
// The original dark Frost over premultiplied tint. This coats the
// material only; it never changes the sampled texture or blur radius.
vec4 dark_frost(vec4 base) {
  const float opacity = 0.24;
  const vec3 matte = vec3(0.032);
  return vec4(matte * opacity, opacity) + base * (1.0 - opacity);
}
// When webOS owns the background, composite the same finish without sampling it.
vec4 live_tint(float opacity, vec4 edge) {
  return dark_frost(vec4(0.0, 0.0, 0.0, opacity)) * (1.0 - edge.a) + edge;
}
"#;

macro_rules! print_look_glsl {
    () => { r#"vec3 print_look(vec3 c, float coverage) {
  float t = length((v_px - vec2(460.8, 64.8)) / vec2(1632.0, 1026.0));
  vec4 light = t < 0.38 ? mix(vec4(vec3(1.0, 0.957, 0.871) * 0.07, 0.07), vec4(0.0), t / 0.38) : vec4(0.0, 0.0, 0.0, 0.36 * min((t - 0.38) / 0.62, 1.0));
  c = light.rgb * coverage + c * (1.0 - light.a);
  c = mix(c, vec3(0.925, 0.894, 0.831) * coverage, 0.09);
  c *= 0.86;
  return c;
}
"# };
}

pub const COPY_FRAGMENT: &str = concat!(r#"uniform sampler2D u_tex;
uniform vec4 u_uvx;
uniform float u_mul;
uniform float u_print;
uniform float u_keep_alpha;
uniform float u_layer_opacity;
"#, print_look_glsl!(), r#"void main() {
  vec4 rgba = texture2D(u_tex, v_uv * u_uvx.xy + u_uvx.zw);
  float coverage = mix(1.0, rgba.a, u_keep_alpha);
  vec3 c = rgba.rgb;
  if (u_print > 0.5) {
    c = print_look(c, coverage);
  }
  gl_FragColor = vec4(c * u_mul, coverage) * u_layer_opacity;
}
"#);

/// The scene carries the actual RGB plus foreground coverage in alpha.
/// Apply the affine Print Look to the scene, then swap the wallpaper's
/// contribution for the preprinted/dimmed ambient version.
pub const IDLE_PRINT_FRAGMENT: &str = concat!(r#"uniform sampler2D u_scene;
uniform sampler2D u_home_wall;
uniform sampler2D u_home_veil;
uniform sampler2D u_old_wall;
uniform sampler2D u_old_veil;
uniform sampler2D u_idle_wall;
uniform sampler2D u_old_idle_wall;
uniform vec3 u_amounts; // wallpaper fade, veil, Idle transition
"#, print_look_glsl!(), r#"
void main() {
  vec4 scene = texture2D(u_scene, v_uv);
  vec3 home = texture2D(u_home_wall, v_uv).rgb;
  vec3 ambient = texture2D(u_idle_wall, v_uv).rgb;
  if (u_amounts.y > 0.0) {
    home = mix(home, texture2D(u_home_veil, v_uv).rgb, u_amounts.y);
  }
  if (u_amounts.x < 1.0) {
    vec3 old = texture2D(u_old_wall, v_uv).rgb;
    if (u_amounts.y > 0.0) {
      old = mix(old, texture2D(u_old_veil, v_uv).rgb, u_amounts.y);
    }
    home = mix(old, home, u_amounts.x);
    ambient = mix(texture2D(u_old_idle_wall, v_uv).rgb, ambient, u_amounts.x);
  }
  vec3 printed = print_look(scene.rgb, 1.0)
      + (ambient - print_look(home, 1.0)) * (1.0 - scene.a);
  gl_FragColor = vec4(mix(scene.rgb, printed, u_amounts.z), 1.0);
}
"#);

pub const BLUR_FRAGMENT: &str = r#"uniform sampler2D u_tex;
uniform vec2 u_step;
uniform float u_mul;
void main() {
  vec3 c = texture2D(u_tex, v_uv).rgb * 0.2042;
  c += (texture2D(u_tex, v_uv + u_step * 1.4073).rgb + texture2D(u_tex, v_uv - u_step * 1.4073).rgb) * 0.3040;
  c += (texture2D(u_tex, v_uv + u_step * 3.2940).rgb + texture2D(u_tex, v_uv - u_step * 3.2940).rgb) * 0.0939;
  gl_FragColor = vec4(c * u_mul, 1.0);
}
"#;

// ceil(3 * 1.8 * max_reach) = 22 texels; two adjacent texels per pair.
pub const LIQUID_BLUR_PAIRS: usize = 11;

pub const LIQUID_BLUR_FRAGMENT: &str = r#"uniform sampler2D u_tex;
uniform vec2 u_texel;
uniform vec2 u_kernel; // centre weight and active pair count
uniform vec4 u_pairs[11];
void main() {
  vec3 col = texture2D(u_tex, v_uv).rgb * u_kernel.x;
  for (int i = 0; i < 11; ++i) {
    if (float(i) >= u_kernel.y) break;
    vec2 offset = u_texel * u_pairs[i].x;
    col += (texture2D(u_tex, v_uv + offset).rgb + texture2D(u_tex, v_uv - offset).rgb) * u_pairs[i].y;
  }
  gl_FragColor = vec4(col, 1.0);
}
"#;

pub const BACKDROP_FRAGMENT: &str = r#"uniform sampler2D u_wall;
uniform sampler2D u_veil;
uniform sampler2D u_old_wall;
uniform sampler2D u_old_veil;
uniform vec2 u_mix;
uniform float u_opacity;
void main() {
  vec3 current;
  if (u_mix.y <= 0.0) current = texture2D(u_wall, v_uv).rgb;
  else if (u_mix.y >= 1.0) current = texture2D(u_veil, v_uv).rgb;
  else current = mix(texture2D(u_wall, v_uv).rgb, texture2D(u_veil, v_uv).rgb, u_mix.y);
  if (u_mix.x < 1.0) {
    vec3 old;
    if (u_mix.y <= 0.0) old = texture2D(u_old_wall, v_uv).rgb;
    else if (u_mix.y >= 1.0) old = texture2D(u_old_veil, v_uv).rgb;
    else old = mix(texture2D(u_old_wall, v_uv).rgb, texture2D(u_old_veil, v_uv).rgb, u_mix.y);
    current = mix(old, current, u_mix.x);
  }
  gl_FragColor = vec4(current * u_opacity, u_opacity);
}
"#;

// Baked at low resolution, once per wallpaper. A four-corner colour wash
// gives the dark base its hue; a little heavily blurred art gives it texture.
pub const SETTINGS_AMBIENT_FRAGMENT: &str = r#"uniform sampler2D u_tex;
uniform vec3 u_base;
vec3 grade(vec3 c) {
  return mix(u_base, c, 0.28);
}
void main() {
  vec3 tl = grade(texture2D(u_tex, vec2(0.16, 0.16)).rgb);
  vec3 tr = grade(texture2D(u_tex, vec2(0.84, 0.16)).rgb);
  vec3 bl = grade(texture2D(u_tex, vec2(0.16, 0.84)).rgb);
  vec3 br = grade(texture2D(u_tex, vec2(0.84, 0.84)).rgb);
  vec3 field = mix(mix(tl, tr, v_uv.x), mix(bl, br, v_uv.x), v_uv.y);
  vec3 wallpaper = grade(texture2D(u_tex, v_uv).rgb);
  gl_FragColor = vec4(mix(field, wallpaper, 0.28), 1.0);
}
"#;

pub const LENS_FRAGMENT: &str = r#"uniform vec4 u_bar;
uniform vec2 u_radii;
uniform float u_bezel;
uniform float u_edge_shape;
uniform vec2 u_side;
void main() {
  vec2 hs = u_bar.zw * 0.5;
  vec2 p = v_px - (u_bar.xy + hs);
  float radius = p.x < 0.0 ? u_radii.x : u_radii.y;
  float d = rr(p, hs, radius);
  float shadow = 0.28 * (1.0 - smoothstep(-26.0, 44.0, rr(p - vec2(0.0, 20.0), hs, radius)));
  vec2 n = rr_normal(p, hs, radius);
  float side = abs(n.x);
  float e = clamp(1.0 + d / (u_bezel * mix(1.0, u_side.x, side)), 0.0, 1.0);
  vec2 off = -n * mix(1.0, u_side.y, side) * (1.0 - pow(max(1.0 - pow(e, u_edge_shape), 0.0), 1.0 / u_edge_shape));
  gl_FragColor = vec4((off * 127.0 + 128.0) / 255.0, clamp(0.5 - d, 0.0, 1.0), shadow);
}
"#;

pub const GLOSS_FRAGMENT: &str = r#"uniform vec4 u_bar;
uniform vec2 u_radii;
uniform vec3 u_light;
uniform vec3 u_finish;
uniform float u_glow_reach;
vec4 over(vec4 under, vec3 c, float a) { return vec4(under.rgb * (1.0 - a) + c * a, under.a * (1.0 - a) + a); }
void main() {
  vec2 hs = u_bar.zw * 0.5;
  vec2 p = v_px - (u_bar.xy + hs);
  float radius = p.x < 0.0 ? u_radii.x : u_radii.y;
  float d = rr(p, hs, radius);
  vec2 n = rr_normal(p, hs, radius);
  float s = dot(p + hs, vec2(0.7071));
  float span = (u_bar.z + u_bar.w) * 0.7071;
  float sheen = u_finish.y * (mix(0.13, 0.03, clamp(s / 200.0, 0.0, 1.0)) + 0.05 * clamp((s - span + 200.0) / 200.0, 0.0, 1.0));
  float facing = dot(n, u_light.xy);
  float tl = smoothstep(0.0, 0.5, facing);
  float br = smoothstep(0.0, 0.5, -facing);
  float line = smoothstep(-2.5, -0.5, d);
  vec4 g = vec4(1.0, 1.0, 1.0, 1.0) * clamp(sheen, 0.0, 1.0);
  g = over(g, vec3(1.0), clamp(line * (0.55 * tl + 0.2 * br) * u_finish.x, 0.0, 1.0));
  g = over(g, vec3(1.0), clamp(0.05 * u_finish.z * smoothstep(-u_glow_reach, 0.0, d), 0.0, 1.0));
  float spark = pow(max(facing, 0.0), 6.0) * (smoothstep(-4.0, -0.5, d) + 0.35 * smoothstep(-16.0, 0.0, d)) + 0.5 * pow(max(-facing, 0.0), 6.0) * smoothstep(-4.0, -0.5, d);
  g = over(g, vec3(1.0), clamp(u_light.z * spark, 0.0, 1.0));
  gl_FragColor = g;
}
"#;

pub const BAR_MIDDLE_FRAGMENT: &str = r#"uniform sampler2D u_glass;
uniform sampler2D u_veil;
uniform sampler2D u_gloss;
uniform sampler2D u_prev_glass;
uniform sampler2D u_prev_veil;
uniform float u_t;
uniform float u_wall_fade;
uniform vec4 u_plate;
uniform vec3 u_tone;
vec3 behind(vec2 uv) {
  vec3 current = u_t >= 1.0 ? texture2D(u_veil, uv).rgb : texture2D(u_glass, uv).rgb;
  if (u_t > 0.0 && u_t < 1.0) current = mix(current, texture2D(u_veil, uv).rgb, u_t);
  if (u_wall_fade >= 1.0) return current;
  vec3 old = u_t >= 1.0 ? texture2D(u_prev_veil, uv).rgb : texture2D(u_prev_glass, uv).rgb;
  if (u_t > 0.0 && u_t < 1.0) old = mix(old, texture2D(u_prev_veil, uv).rgb, u_t);
  return mix(old, current, u_wall_fade);
}
uniform vec3 u_mag;
uniform float u_clear;
vec4 glazed(vec3 col, vec2 q) {
  col = clamp(mix(vec3(dot(col, vec3(0.2126, 0.7152, 0.0722))), col, u_tone.x) * u_tone.y, 0.0, 1.0) * (1.0 - u_tone.z);
  vec4 g = texture2D(u_gloss, q);
  return dark_frost(vec4(col, 1.0)) * (1.0 - g.a) + g;
}
void main() {
  vec2 q = (v_px - u_plate.xy) / u_plate.zw;
  if (u_clear > 0.0) { gl_FragColor = live_tint(u_tone.z, texture2D(u_gloss, q) * 0.48); return; }
  gl_FragColor = glazed(behind(v_uv + (u_mag.xy - v_px) * u_mag.z / vec2(1920.0, 1080.0)), q);
}
"#;

pub const BAR_RIM_FRAGMENT: &str = r#"uniform sampler2D u_glass;
uniform sampler2D u_veil;
uniform sampler2D u_gloss;
uniform sampler2D u_prev_glass;
uniform sampler2D u_prev_veil;
uniform float u_t;
uniform float u_wall_fade;
uniform vec4 u_plate;
uniform vec3 u_tone;
vec3 behind(vec2 uv) {
  vec3 current = u_t >= 1.0 ? texture2D(u_veil, uv).rgb : texture2D(u_glass, uv).rgb;
  if (u_t > 0.0 && u_t < 1.0) current = mix(current, texture2D(u_veil, uv).rgb, u_t);
  if (u_wall_fade >= 1.0) return current;
  vec3 old = u_t >= 1.0 ? texture2D(u_prev_veil, uv).rgb : texture2D(u_prev_glass, uv).rgb;
  if (u_t > 0.0 && u_t < 1.0) old = mix(old, texture2D(u_prev_veil, uv).rgb, u_t);
  return mix(old, current, u_wall_fade);
}
uniform vec3 u_mag;
uniform float u_clear;
vec4 glazed(vec3 col, vec2 q) {
  col = clamp(mix(vec3(dot(col, vec3(0.2126, 0.7152, 0.0722))), col, u_tone.x) * u_tone.y, 0.0, 1.0) * (1.0 - u_tone.z);
  vec4 g = texture2D(u_gloss, q);
  return dark_frost(vec4(col, 1.0)) * (1.0 - g.a) + g;
}
uniform sampler2D u_lens;
uniform float u_bend;
uniform float u_plate_margin;
// Left and right expansion, followed by the two corner radii.
uniform vec4 u_dock_ends;
void main() {
  vec2 q = (v_px - u_plate.xy) / u_plate.zw;
  vec4 lens = texture2D(u_lens, q);
  if (lens.b <= 0.0) { gl_FragColor = vec4(0.0, 0.0, 0.0, lens.a); return; }
  vec2 half_bar = u_plate.zw * 0.5 - vec2(u_plate_margin);
  half_bar.x += (u_dock_ends.x + u_dock_ends.y) * 0.5;
  vec2 at = v_px - (u_plate.xy + u_plate.zw * 0.5);
  at.x -= (u_dock_ends.y - u_dock_ends.x) * 0.5;
  float radius = at.x < 0.0 ? u_dock_ends.z : u_dock_ends.w;
  float signed_inset = -rr(at, half_bar, radius);
  if (u_clear > 0.0) {
    float inset = signed_inset;
    // Shape the tint just inside the edge without changing
    // either the glass silhouette or the separate directional gloss.
    float bevel = smoothstep(1.5, 4.0, inset) * (1.0 - smoothstep(4.0, 12.0, inset));
    vec4 coat = live_tint(u_tone.z, vec4(0.0));
    coat.a += 0.09 * bevel * coat.a * (1.0 - coat.a);
    vec4 gloss = texture2D(u_gloss, q) * 0.48;
    vec4 c = coat * (1.0 - gloss.a) + gloss;
    gl_FragColor = vec4(c.rgb * lens.b, c.a * lens.b + (1.0 - lens.b) * lens.a);
    return;
  }
  // Keep the lens profile everywhere, adding refraction only right
  // inside the contour. Finish and background sampling stay unchanged.
  vec2 off = (lens.rg * 255.0 - 128.0) / 127.0 * u_bend / vec2(1920.0, 1080.0);
  off *= glass_rim_boost(signed_inset);
  vec2 uv = v_uv + (u_mag.xy - v_px) * u_mag.z / vec2(1920.0, 1080.0);
  vec4 c = glazed(behind(uv + off), q);
  gl_FragColor = vec4(c.rgb * lens.b, c.a * lens.b + (1.0 - lens.b) * lens.a);
}
"#;

pub const SHINE_FRAGMENT: &str = r#"uniform vec4 u_box;
uniform float u_alpha;
void main() {
  vec2 r = v_px - u_box.xy;
  float fall = 1.0 - abs(r.x / u_box.z * 2.0 - 1.0);
  gl_FragColor = vec4(u_alpha * fall * (0.9 * (1.0 - smoothstep(0.5, 2.0, r.y)) + 0.2 * fall * max(0.0, 1.0 - r.y / u_box.w)));
}
"#;

pub const TILE_FRAGMENT: &str = r#"uniform sampler2D u_icon;
uniform vec4 u_box;
uniform float u_radius;
uniform vec4 u_bg;
uniform vec4 u_gradient_top;
uniform vec3 u_gradient_bottom;
uniform vec3 u_shadow;
uniform float u_focus;
uniform float u_tile_opacity;
uniform float u_cache_face;
uniform float u_wide;
uniform vec2 u_icon_fit;
uniform float u_turn;
uniform vec4 u_tilt;
uniform float u_reflect;
uniform float u_pointer_light;
uniform float u_directional_light;
// Add the coat light without washing the underlying art in white, and
// keep the result premultiplied for tiles with translucent backgrounds.
float tile_bayer2(vec2 cell) {
  return 2.0 * mod(cell.x + cell.y, 2.0) + cell.y;
}
float tile_reflection_dither() {
  // Screen-space 4x4 Bayer, centered on zero. No frame or cursor input.
  vec2 cell = mod(floor(gl_FragCoord.xy), 4.0);
  float rank = 4.0 * tile_bayer2(mod(cell, 2.0)) + tile_bayer2(floor(cell * 0.5));
  return ((rank + 0.5) / 16.0 - 0.5) * (2.0 / 255.0);
}
vec4 tile_coat_light(vec4 base, vec3 tint, float amount) {
  vec3 added = clamp(tint * amount, 0.0, 1.0);
  float opacity = max(added.r, max(added.g, added.b));
  return vec4(base.rgb + (1.0 - base.rgb) * added,
              base.a + (1.0 - base.a) * opacity);
}
void main() {
  vec2 hs = u_box.zw * 0.5;
  vec2 p = v_px - (u_box.xy + hs);
  if (u_tilt.x > 0.0) {
    // Inverse of perspective(900px) rotateX(...) rotateY(...).
    // The CPU supplies sines and cosines once per pointer sample.
    vec2 z = vec2(-u_tilt.x * u_tilt.w, u_tilt.z) / 900.0;
    vec2 row_x = vec2(u_tilt.y, 0.0) + p.x * z;
    vec2 row_y = vec2(u_tilt.z * u_tilt.w, u_tilt.x) + p.y * z;
    float det = row_x.x * row_y.y - row_x.y * row_y.x;
    p = vec2(row_y.y * p.x - row_x.y * p.y, row_x.x * p.y - row_y.x * p.x) / det;
  }
  float cs = cos(u_turn), sn = sin(u_turn);
  p = vec2(cs * p.x + sn * p.y, -sn * p.x + cs * p.y);
  float d = rr(p, hs, u_radius);
  bool cache_face = u_cache_face > 0.5;
  float a = clamp(0.5 - d, 0.0, 1.0);
  // Cache only the unmasked face, with enough pigment beyond its edge
  // for bilinear filtering. Do not bake the coverage or rim.
  if (cache_face && d > 3.0) { gl_FragColor = vec4(0.0); return; }
  float shadow = 0.0;
  if (!cache_face) {
    shadow = u_shadow.z * (1.0 - smoothstep(-0.6 * u_shadow.y, u_shadow.y, rr(p - vec2(0.0, u_shadow.x), hs, u_radius)));
    if (a <= 0.0) { gl_FragColor = vec4(0.0, 0.0, 0.0, shadow * u_tile_opacity); return; }
  }
  vec4 face = vec4(u_bg.rgb * u_bg.a, u_bg.a);
  if (u_gradient_top.a > 0.5) {
    float height = u_icon_fit.y > 0.0 ? u_icon_fit.y : u_box.w;
    float v = clamp(p.y / height + 0.5, 0.0, 1.0);
    face = vec4(mix(u_gradient_top.rgb, u_gradient_bottom, v), 1.0);
  }
  if (u_wide > 0.5) {
    vec4 icon = texture2D(u_icon, p / u_box.zw + 0.5);
    // Wide channel art remains opaque. A folder uses the same wide
    // coordinates, but its mini-tile atlas has a transparent background.
    face = u_wide > 1.5 ? vec4(icon.rgb * icon.a, icon.a) + face * (1.0 - icon.a)
                        : vec4(icon.rgb, 1.0);
  } else if (u_icon_fit.x > 0.0) {
    if (all(lessThan(abs(p), u_icon_fit * 0.5))) {
      vec4 icon = texture2D(u_icon, p / u_icon_fit + 0.5);
      face = vec4(icon.rgb * icon.a, icon.a) + face * (1.0 - icon.a);
    }
  } else if (abs(p.x) < hs.y) {
    vec4 icon = texture2D(u_icon, p / u_box.w + 0.5);
    face = vec4(icon.rgb * icon.a, icon.a) + face * (1.0 - icon.a);
  }
  vec2 n = rr_normal(p, hs, u_radius);
  float edge = 1.0 - smoothstep(0.5, 2.0, -d);
  if (u_reflect > 0.0) {
    // Settled focus keeps its photographed pose; unfocused uses the
    // straight-on source. During a key handoff, blend the lighting normal
    // (not two highlights) toward the actual tilt used by cursor lighting.
    float follow = clamp(u_pointer_light, 0.0, 1.0);
    float directional = clamp(u_directional_light, 0.0, 1.0);
    vec2 reference_light_sines = vec2(-0.137925, 0.047030) * clamp(u_focus, 0.0, 1.0);
    vec2 light_sines = follow > 0.0 ? u_tilt.zw * follow
                                  : mix(reference_light_sines, u_tilt.zw, directional);
    float sin_x = light_sines.x, sin_y = light_sines.y;
    float cos_x = sqrt(max(0.0, 1.0 - sin_x * sin_x));
    float cos_y = sqrt(max(0.0, 1.0 - sin_y * sin_y));
    vec2 plane = vec2(cs * p.x - sn * p.y, sn * p.x + cs * p.y);
    vec3 basis_x = vec3(cos_y, sin_x * sin_y, -cos_x * sin_y);
    vec3 basis_y = vec3(0.0, cos_x, sin_x);
    vec3 surface = basis_x * plane.x + basis_y * plane.y;
    vec3 normal = normalize(cross(basis_x, basis_y));

    // A fixed, round area light faces the tile. Integrate its soft angular
    // footprint with a broad and a narrow specular lobe in view space, not
    // by translating a disk painted onto the tile. There is no hard cutoff.
    vec3 eye = normalize(vec3(0.0, 0.0, 900.0) - surface);
    vec3 halfway_light = normalize(eye + vec3(0.0, 0.0, 1.0));
    float alignment = max(0.0, dot(normal, halfway_light));
    float spread = pow(alignment, 24.0);
    float core = pow(alignment, 112.0);
    // The same fixed source still lights glass that is not focused.
    float strength = mix(0.05, 0.11, clamp(u_focus, 0.0, 1.0));
    // Keep about 30% of the original focused specular area.
    // Inverse-area scaling narrows both lobes without changing their peak.
    // Unfocused tiles and the rim still use the original spread.
    float focus_lobe = mix(1.0, 1.0 / 0.30, clamp(u_focus, 0.0, 1.0));
    float reflection = strength * (0.68 * pow(spread, focus_lobe) + 0.32 * pow(core, focus_lobe));
    vec2 near = vec2(basis_x.z, basis_y.z);
    near = vec2(cs * near.x + sn * near.y, -sn * near.x + cs * near.y);
    float inclination = min(1.0, length(near) / 0.17364818); // sin(10 degrees)
    float geometric_inclination = min(1.0, max(follow, directional) * length(u_tilt.zw) / 0.17364818);
    // The pigment colors both the face and the bevel. A small neutral
    // floor appears with tilt only while idle. Focus uses neutral light,
    // transitioning along with the existing focus animation.
    vec3 dye = clamp(1.35 * u_bg.rgb, 0.0, 1.0);
    vec3 idle_tint = mix(dye, vec3(1.0), 0.18 * geometric_inclination);
    vec3 tint = mix(idle_tint, vec3(1.0), clamp(u_focus, 0.0, 1.0));
    // Vary only the last quantization step of the focused face sheen.
    // Leave the base tile, artwork, and its separate rim pass untouched.
    float dither_weight = smoothstep(0.0, 0.15, u_focus) * smoothstep(0.0, 0.004, reflection);
    float smooth_reflection = max(0.0, reflection + tile_reflection_dither() * dither_weight);
    face = tile_coat_light(face, tint, smooth_reflection);
    if (cache_face) { gl_FragColor = face; return; }
    vec2 direction = near / max(0.00001, length(near));
    vec2 uv = p / hs;
    // The two quiet horizontal reflections fade at their ends only when
    // flat. Tilt replaces them with one continuous response around the rim
    // using the curved rim normal, so a facing corner cannot go dark just
    // because it happens to be the end of both straight edges.
    float dye_max = max(dye.r, max(dye.g, dye.b));
    float chroma = dye_max - min(dye.r, min(dye.g, dye.b));
    float colored_idle = smoothstep(0.035, 0.35, chroma) * (1.0 - clamp(u_focus, 0.0, 1.0));
    float at_rest = (0.32 + 0.18 * colored_idle) * abs(n.y)
                  * (1.0 - smoothstep(0.0, 1.0, abs(uv.x)));
    float facing = dot(n, direction);
    float forward = clamp(dot(uv, direction), 0.0, 1.0);
    float rim_light = min(0.70, 0.36 * pow(max(facing, 0.0), 1.6) + 0.45 * forward * forward);
    rim_light *= 0.77 + 0.23 * spread;
    float recess = 0.14 * inclination * pow(max(-facing, 0.0), 1.35);
    face = mix(face, vec4(0.0, 0.0, 0.0, 1.0), edge * recess);
    // A small lift toward this color's own peak helps saturated rims
    // remain readable without introducing a white outline on dark tiles.
    vec3 rim_tint = mix(tint, vec3(dye_max), 0.12 * colored_idle * (1.0 - inclination));
    face = tile_coat_light(face, rim_tint, edge * mix(at_rest, 0.75 * rim_light, inclination));
  } else {
    float g = dot(p, vec2(0.342, 0.940)) / (u_box.z * 0.342 + u_box.w * 0.940) + 0.5;
    float light = g < 0.3 ? mix(0.20, 0.06, g / 0.3) : mix(0.06, 0.0, clamp((g - 0.3) / 0.25, 0.0, 1.0));
    face = mix(face, vec4(1.0), light);
    face = mix(face, vec4(0.0, 0.0, 0.0, 1.0), 0.08 * clamp((g - 0.55) / 0.45, 0.0, 1.0));
    float f = dot(p, vec2(0.906, 0.423)) / (u_box.z * 0.906 + u_box.w * 0.423) + 0.5;
    float lift = f < 0.28 ? mix(0.36, 0.10, f / 0.28) : mix(0.10, 0.0, clamp((f - 0.28) / 0.18, 0.0, 1.0));
    face = mix(face, vec4(1.0), lift * u_focus);
    face = mix(face, vec4(1.0), edge * (0.55 * max(-n.y, 0.0) + 0.28 * max(-n.x, 0.0)));
    face = mix(face, vec4(0.0, 0.0, 0.0, 1.0), 0.18 * edge * max(n.y, 0.0));
  }
  // Keep the outer shadow outside the face, even when the face is translucent.
  gl_FragColor = (face * a + vec4(0.0, 0.0, 0.0, (1.0 - a) * shadow)) * u_tile_opacity;
}
"#;

// Translation-only tiles reuse the face. AA, the narrow rim and the
// cheap outer shadow follow the exact fractional pose of the destination.
pub const CACHED_TILE_FRAGMENT: &str = r#"uniform sampler2D u_tex;
uniform vec4 u_box;
uniform vec4 u_cache_box;
uniform vec2 u_pixel;
uniform float u_radius;
uniform vec3 u_dye;
uniform vec3 u_shadow;
uniform float u_alpha;
void main() {
  vec2 hs = u_box.zw * 0.5;
  vec2 p = v_px - (u_box.xy + hs);
  float d = rr(p, hs, u_radius);
  vec2 uv = (v_px - u_cache_box.xy) / u_cache_box.zw;
  if (d < -max(2.0, max(u_pixel.x, u_pixel.y))) {
    gl_FragColor = texture2D(u_tex, uv) * u_alpha;
    return;
  }
  vec2 n = rr_normal(p, hs, u_radius);
  float px = max(0.0001, dot(abs(n), u_pixel));
  float cover = clamp(0.5 - d / px, 0.0, 1.0);
  float shadow = u_shadow.z * (1.0 - smoothstep(-0.6 * u_shadow.y, u_shadow.y,
      rr(p - vec2(0.0, u_shadow.x), hs, u_radius)));
  if (cover <= 0.0) {
    gl_FragColor = vec4(0.0, 0.0, 0.0, shadow * u_alpha);
    return;
  }
  vec4 face = texture2D(u_tex, uv);
  float dye_max = max(u_dye.r, max(u_dye.g, u_dye.b));
  float chroma = dye_max - min(u_dye.r, min(u_dye.g, u_dye.b));
  float colored = smoothstep(0.035, 0.35, chroma);
  float rim = (0.32 + 0.18 * colored) * abs(n.y)
              * (1.0 - smoothstep(0.0, 1.0, abs(p.x / hs.x)))
              * (1.0 - smoothstep(0.0, 2.0, -d));
  vec3 add = clamp(mix(u_dye, vec3(dye_max), 0.12 * colored) * rim, 0.0, 1.0);
  float added_alpha = max(add.r, max(add.g, add.b));
  face += (1.0 - face) * vec4(add, added_alpha);
  gl_FragColor = (face * cover + vec4(0.0, 0.0, 0.0, (1.0 - cover) * shadow)) * u_alpha;
}
"#;

pub const PICTURE_FRAGMENT: &str = concat!(r#"uniform sampler2D u_tex;
uniform vec4 u_box;
uniform float u_alpha;
uniform vec2 u_photo_print; // strength, photo (rather than shadowed ink)
"#, print_look_glsl!(), r#"void main() {
  vec4 c = texture2D(u_tex, (v_px - u_box.xy) / u_box.zw);
  if (u_photo_print.x > 0.0) {
    // Text is premultiplied with its shadow. Pure black shadow pixels stay black.
    float ink = min(c.a, max(c.r, max(c.g, c.b)));
    float coverage = mix(ink, c.a, u_photo_print.y);
    c.rgb = mix(c.rgb, print_look(c.rgb, coverage), u_photo_print.x);
  }
  gl_FragColor = c * u_alpha;
}
"#);

pub const GLASS_PICTURE_FRAGMENT: &str = r#"uniform sampler2D u_tex;
uniform vec4 u_box;
uniform float u_radius;
uniform float u_alpha;
void main() {
  vec2 hs = u_box.zw * 0.5;
  float d = rr(v_px - (u_box.xy + hs), hs, min(u_radius, min(hs.x, hs.y)));
  float coverage = clamp(0.5 - d, 0.0, 1.0);
  gl_FragColor = texture2D(u_tex, (v_px - u_box.xy) / u_box.zw) * (coverage * u_alpha);
}
"#;

// Evaluate coverage in the destination framebuffer, not in a cached plate.
pub const PLATE_FRAGMENT: &str = r#"uniform vec4 u_box;
uniform vec2 u_inverse_scale;
uniform vec2 u_pixel;
uniform vec4 u_style; // radius, rim, ring, Settings finish
uniform vec4 u_fill;
uniform vec3 u_shadow;
uniform float u_alpha;
void main() {
  vec2 hs = u_box.zw * u_inverse_scale * 0.5;
  vec2 p = (v_px - (u_box.xy + u_box.zw * 0.5)) * u_inverse_scale;
  float r = min(u_style.x, min(hs.x, hs.y));
  float d = rr(p, hs, r);
  vec2 n = rr_normal(p, hs, r);
  float pixel = max(0.0001, dot(abs(n), u_pixel * u_inverse_scale));
  float cover = clamp(0.5 - d / pixel, 0.0, 1.0);
  if (u_style.z > 0.0) cover -= clamp(0.5 - (d + u_style.z) / pixel, 0.0, 1.0);
  float shadow = 0.0;
  if (u_shadow.z > 0.0) {
    float sd = rr(p - vec2(0.0, u_shadow.x), hs, r);
    float blur = max(1.0, u_shadow.y);
    float falloff = 1.0 - clamp((sd + 0.6 * blur) / (1.6 * blur), 0.0, 1.0);
    shadow = u_shadow.z * (u_style.w > 0.5 ? 1.0 - smoothstep(-blur * 0.5, blur * 0.5, sd) : falloff * falloff);
  }
  float edge = u_style.w > 0.5 ? 1.0 - smoothstep(0.0, 2.0, -d) : 1.0 - clamp((-d - 0.5) / 1.5, 0.0, 1.0);
  float rim = u_style.y * edge * (0.45 * max(-n.y, 0.0) + 0.2 * max(-n.x, 0.0));
  vec4 face = vec4(u_fill.rgb * u_fill.a, u_fill.a);
  if (u_style.w > 0.5) {
    vec4 base = face * cover;
    base.a += shadow * (1.0 - base.a);
    gl_FragColor = mix(base, vec4(1.0), clamp(rim * cover, 0.0, 1.0)) * u_alpha;
  } else {
    face = mix(face, vec4(1.0), rim) * cover;
    face.a += shadow * (1.0 - face.a);
    gl_FragColor = face * u_alpha;
  }
}
"#;

pub const ROUNDED_ART_FRAGMENT: &str = r#"uniform sampler2D u_tex;
uniform vec4 u_box;
uniform vec2 u_pixel;
uniform float u_radius;
uniform float u_alpha;
void main() {
  vec2 hs = u_box.zw * 0.5;
  vec2 p = v_px - (u_box.xy + hs);
  float r = min(u_radius, min(hs.x, hs.y));
  float d = rr(p, hs, r);
  vec2 n = rr_normal(p, hs, r);
  float pixel = max(0.0001, dot(abs(n), u_pixel));
  float cover = clamp(0.5 - d / pixel, 0.0, 1.0);
  gl_FragColor = texture2D(u_tex, (v_px - u_box.xy) / u_box.zw) * (cover * u_alpha);
}
"#;

pub const INK_FRAGMENT: &str = concat!(r#"uniform sampler2D u_tex;
uniform vec4 u_box;
uniform vec4 u_ink;
uniform float u_home_print;
"#, print_look_glsl!(), r#"void main() {
  vec3 ink = u_ink.rgb;
  if (u_home_print > 0.0 && dot(ink, vec3(1.0)) > 0.0) {
    ink = mix(ink, print_look(ink, 1.0), u_home_print);
  }
  gl_FragColor = vec4(ink, 1.0) * texture2D(u_tex, (v_px - u_box.xy) / u_box.zw).a * u_ink.a;
}
"#);

pub const GLASS_FRAGMENT: &str = r#"uniform sampler2D u_glass;
uniform sampler2D u_prev_glass;
uniform sampler2D u_home_veil;
uniform sampler2D u_prev_home_veil;
uniform float u_home_veil_mix;
uniform float u_live_tint;
uniform float u_liquid_finish;
uniform float u_wall_fade;
uniform float u_shadow_strength;
uniform vec4 u_box;
uniform vec4 u_look;
uniform vec3 u_tone;
uniform float u_alpha;
uniform vec2 u_bend;
uniform vec3 u_shape;
uniform vec3 u_light;
uniform vec2 u_side;
uniform vec2 u_depth;
uniform float u_grid_control_glass;
uniform vec4 u_glass_uv;
vec3 glass_sample(vec2 uv) {
  vec2 at = uv * u_glass_uv.xy + u_glass_uv.zw;
  if (u_wall_fade <= 0.0) {
    if (u_home_veil_mix >= 1.0) return texture2D(u_prev_home_veil, at).rgb;
    vec3 old = texture2D(u_prev_glass, at).rgb;
    if (u_home_veil_mix <= 0.0) return old;
    return mix(old, texture2D(u_prev_home_veil, at).rgb, u_home_veil_mix);
  }
  vec3 current = u_home_veil_mix >= 1.0 ? texture2D(u_home_veil, at).rgb : texture2D(u_glass, at).rgb;
  if (u_home_veil_mix > 0.0 && u_home_veil_mix < 1.0) {
    current = mix(current, texture2D(u_home_veil, at).rgb, u_home_veil_mix);
  }
  if (u_wall_fade >= 1.0) return current;
  vec3 old = u_home_veil_mix >= 1.0 ? texture2D(u_prev_home_veil, at).rgb : texture2D(u_prev_glass, at).rgb;
  if (u_home_veil_mix > 0.0 && u_home_veil_mix < 1.0) {
    old = mix(old, texture2D(u_prev_home_veil, at).rgb, u_home_veil_mix);
  }
  return mix(old, current, u_wall_fade);
}
void main() {
  vec2 hs = u_box.zw * 0.5;
  vec2 p = v_px - (u_box.xy + hs);
  float r = min(u_look.x, min(hs.x, hs.y));
  float d = rr(p, hs, r);
  float a = clamp(0.5 - d, 0.0, 1.0);
  float shadow = u_shadow_strength * (1.0 - smoothstep(-10.0, 18.0, rr(p - vec2(0.0, 8.0), hs, r)));
  if (a <= 0.0) { gl_FragColor = vec4(0.0, 0.0, 0.0, shadow * u_alpha); return; }
  vec2 n = rr_normal(p, hs, r);
  if (u_live_tint > 0.0) {
    float light_edge = 1.0 - smoothstep(0.0, 1.6, -d);
    float line = light_edge * mix(0.12, 0.29, clamp(0.5 + 0.5 * dot(n, u_light.xy), 0.0, 1.0));
    vec4 c = live_tint(u_tone.z, vec4(line));
    gl_FragColor = vec4(c.rgb * a, c.a * a + (1.0 - c.a * a) * shadow) * u_alpha;
    return;
  }
  vec3 seen;
  if (u_bend.x == 0.0 && u_shape.y == 0.0) seen = glass_sample(v_uv);
  else {
    float bezel = min(u_bend.y, u_depth.x * min(hs.x, hs.y));
    float side = abs(n.x);
    float bevel = bezel * mix(1.0, u_side.x, side);
    vec2 off;
    if (u_grid_control_glass > 0.5) {
      // Keep sampling in order along the normal: smoothstep's slope is at
      // most 1.5, so 0.55 of the band leaves headroom even with magnification.
      // The bend must also reach zero before a rounded cap's normal reverses.
      float band = max(0.0001, min(bevel, r));
      float e = clamp(1.0 + d / band, 0.0, 1.0);
      float bend_px = mix(1.0, u_side.y, side) * u_bend.x * u_depth.y * bezel / u_bend.y;
      float slope_budget = 1.0 - max(0.0, u_shape.y);
      float max_bend = 0.55 * band * slope_budget;
      float base = clamp(bend_px, -max_bend, max_bend);
      // The small rim boost shares the grid's displacement budget instead
      // of multiplying the capped lens. For q=inset/rim, rim<=band/3,
      // the combined outward slope is at most
      // (0.90 + 0.20*q - (11.0/30.0)*q*q) * slope_budget < slope_budget.
      float rim = min(GLASS_RIM_WIDTH, band / 3.0);
      float q = clamp(-d / rim, 0.0, 1.0);
      float near_edge = 1.0 - q;
      float extra = min(GLASS_RIM_GAIN * abs(base), 0.45 * rim * slope_budget);
      float travel = smoothstep(0.0, 1.0, e) * base + sign(base) * extra * near_edge * near_edge;
      off = (-n * travel - p * u_shape.y) / vec2(1920.0, 1080.0);
    } else {
      float e = clamp(1.0 + d / bevel, 0.0, 1.0);
      float lift = 1.0 - pow(max(1.0 - pow(e, u_shape.x), 0.0), 1.0 / u_shape.x);
      float travel = lift * mix(1.0, u_side.y, side) * u_bend.x * u_depth.y * bezel / u_bend.y;
      off = (-n * travel * glass_rim_boost(-d) - p * u_shape.y) / vec2(1920.0, 1080.0);
    }
    seen = glass_sample(v_uv + off);
  }
  float grey = dot(seen, vec3(0.299, 0.587, 0.114));
  seen = clamp(mix(vec3(grey), seen, u_tone.x) * u_tone.y, 0.0, 1.0);
  float blur = u_look.y;
  vec3 col = seen * (1.0 - u_tone.z) * blur;
  float alpha = mix(u_tone.z, 1.0, blur);
  if (u_liquid_finish > 0.5) {
    vec4 material = dark_frost(vec4(col, alpha));
    col = material.rgb;
    alpha = material.a;
  }
  float g = dot(p / max(hs, vec2(1.0)), vec2(0.574, 0.819)) * 0.5 + 0.5;
  float sheen = u_look.z * (g < 0.42 ? mix(0.13, 0.03, g / 0.42) : mix(0.03, 0.08, (g - 0.42) / 0.58));
  col = col * (1.0 - sheen) + sheen;
  alpha = alpha + (1.0 - alpha) * sheen;
  float facing = dot(n, u_light.xy);
  float edge = 1.0 - smoothstep(0.0, 2.0, -d);
  float glow = 1.0 - smoothstep(0.0, 14.0, -d);
  float rim = clamp(u_look.w * (edge * (0.55 * max(facing, 0.0) + 0.25 * max(-facing, 0.0)) + 0.05 * u_shape.z * glow), 0.0, 1.0);
  col = col * (1.0 - rim) + rim;
  alpha = alpha + (1.0 - alpha) * rim;
  float spark = clamp(u_light.z * (pow(max(facing, 0.0), 6.0) * (smoothstep(-4.0, -0.5, d) + 0.35 * glow) + 0.5 * pow(max(-facing, 0.0), 6.0) * smoothstep(-4.0, -0.5, d)), 0.0, 1.0);
  col = col * (1.0 - spark) + spark;
  alpha = alpha + (1.0 - alpha) * spark;
  gl_FragColor = vec4(col * a, alpha * a + (1.0 - alpha * a) * shadow) * u_alpha;
}
"#;

pub const DIM_FRAGMENT: &str = r#"uniform float u_alpha;
void main() { gl_FragColor = vec4(0.0, 0.0, 0.0, u_alpha); }
"#;

// Cut the painted source tile out of the context-menu dim layer.
pub const MENU_DIM_FRAGMENT: &str = r#"uniform float u_alpha;
uniform vec4 u_box;
uniform float u_radius;
uniform float u_turn;
uniform vec4 u_tilt;
uniform vec2 u_keep_y;
void main() {
  float keep = 0.0;
  if (u_box.z > 0.0 && u_box.w > 0.0 && v_px.y >= u_keep_y.x && v_px.y <= u_keep_y.y) {
    vec2 hs = u_box.zw * 0.5;
    vec2 p = v_px - (u_box.xy + hs);
    // Match the tile shader's inverse pose before evaluating its edge.
    if (u_tilt.x > 0.0) {
      vec2 z = vec2(-u_tilt.x * u_tilt.w, u_tilt.z) / 900.0;
      vec2 row_x = vec2(u_tilt.y, 0.0) + p.x * z;
      vec2 row_y = vec2(u_tilt.z * u_tilt.w, u_tilt.x) + p.y * z;
      float det = row_x.x * row_y.y - row_x.y * row_y.x;
      if (abs(det) > 0.0001) {
        p = vec2(row_y.y * p.x - row_x.y * p.y, row_x.x * p.y - row_y.x * p.x) / det;
      }
    }
    float cs = cos(u_turn), sn = sin(u_turn);
    p = vec2(cs * p.x + sn * p.y, -sn * p.x + cs * p.y);
    keep = clamp(0.5 - rr(p, hs, u_radius), 0.0, 1.0);
  }
  gl_FragColor = vec4(0.0, 0.0, 0.0, u_alpha * (1.0 - keep));
}
"#;

pub const FILL_FRAGMENT: &str = concat!(r#"uniform vec4 u_box;
uniform float u_radius;
uniform vec4 u_ink;
uniform float u_home_print;
"#, print_look_glsl!(), r#"void main() {
  vec2 hs = u_box.zw * 0.5;
  float a = clamp(0.5 - rr(v_px - (u_box.xy + hs), hs, min(u_radius, min(hs.x, hs.y))), 0.0, 1.0);
  vec3 ink = u_ink.rgb;
  if (u_home_print > 0.0) {
    ink = mix(ink, print_look(ink, 1.0), u_home_print);
  }
  gl_FragColor = vec4(ink, 1.0) * u_ink.a * a;
}
"#);

pub const SPIN_FRAGMENT: &str = r#"uniform vec4 u_box;
uniform float u_width;
uniform float u_turn;
void main() {
  vec2 p = v_px - (u_box.xy + u_box.zw * 0.5);
  float mid = u_box.z * 0.5 - u_width * 0.5;
  float a = clamp(u_width * 0.5 + 0.5 - abs(length(p) - mid), 0.0, 1.0);
  float angle = atan(p.y, p.x) + 1.5708 - u_turn;
  angle = mod(angle + 3.14159, 6.28318) - 3.14159;
  float lit = mix(0.25, 1.0, clamp((0.7854 - abs(angle)) * mid + 0.5, 0.0, 1.0));
  gl_FragColor = vec4(a * lit);
}
"#;

pub const LIQUID_SHAPES: usize = 8;

pub const LIQUID_FRAGMENT: &str = r#"#define N 8
uniform sampler2D u_glass;
uniform sampler2D u_prev_glass;
uniform vec4 u_glass_uv;
uniform float u_wall_fade;
vec3 glass_sample(vec2 uv) {
  vec2 at = uv * u_glass_uv.xy + u_glass_uv.zw;
  vec3 current = texture2D(u_glass, at).rgb;
  if (u_wall_fade >= 1.0) return current;
  return mix(texture2D(u_prev_glass, at).rgb, current, u_wall_fade);
}
uniform float u_shadow_strength;
uniform vec4 u_box[N];
uniform vec4 u_drop[N];
uniform vec4 u_kind[N];
uniform vec4 u_blob[2];
uniform float u_count;
uniform vec4 u_join;
uniform vec4 u_look;
uniform vec3 u_tone;
uniform vec2 u_bend;
uniform vec3 u_shape;
uniform vec3 u_light;
uniform vec2 u_side;
float uneven(vec2 p, float r1, float r2, float h) {
  if (h <= abs(r1 - r2) + 0.01) return min(length(p) - r1, length(p - vec2(0.0, h)) - r2);
  p.x = abs(p.x);
  float b = (r1 - r2) / h;
  float a = sqrt(1.0 - b * b);
  float k = dot(p, vec2(-b, a));
  if (k < 0.0) return length(p) - r1;
  if (k > a * h) return length(p - vec2(0.0, h)) - r2;
  return dot(p, vec2(a, b)) - r1;
}
float smin(float a, float b, float k) {
  float h = clamp(0.5 + 0.5 * (b - a) / k, 0.0, 1.0);
  return mix(b, a, h) - k * h * (1.0 - h);
}
float lump(vec2 q, vec2 hb, float r, float ang, float tl, float pointy) {
  vec2 e = vec2(cos(ang), sin(ang));
  float ext = abs(e.x) * hb.x + abs(e.y) * hb.y;
  vec2 qq = q - e * max(ext - r, 0.0);
  vec2 qt = vec2(dot(qq, vec2(e.y, -e.x)), dot(qq, e));
  if (pointy > 0.5) {
    float r1 = r * (1.0 - 0.1 * clamp(tl / r, 0.0, 1.0));
    float r2 = max(r * (1.0 - u_join.z * clamp(tl / (0.6 * r), 0.0, 1.0)), 2.5);
    return uneven(qt, r1, r2, tl * 1.8);
  }
  return uneven(qt, r * (1.0 - 0.05 * clamp(tl / r, 0.0, 1.0)), r * (1.0 + 0.14 * clamp(tl / r, 0.0, 1.5)), tl);
}
float one(vec2 p, int i) {
  vec4 b = u_box[i];
  vec4 dr = u_drop[i];
  vec2 q = p - b.xy;
  float rr0 = min(b.z, b.w);
  float d = rr(q, b.zw, u_kind[i].w > 0.0 ? min(u_kind[i].w, rr0) : rr0);
  if (dr.y > 0.05) d = smin(d, lump(q, b.zw, rr0, dr.x, dr.y, 1.0), 5.0);
  if (dr.w > 0.05) d = smin(d, lump(q, b.zw, rr0, dr.z, dr.w, 0.0), 5.0);
  return d;
}
float field(vec2 p) {
  float other = 1e5;
  float list = 1e5;
  for (int i = 0; i < N; i++) {
    if (float(i) >= u_count) break;
    float d = one(p, i);
    if (u_kind[i].z > 0.5) list = smin(list, d, u_join.y); else other = min(other, d);
  }
  float d = min(other, list);
  if (u_blob[0].z > 0.05) d = smin(d, length(p - u_blob[0].xy) - u_blob[0].z, u_join.x);
  if (u_blob[1].z > 0.05) d = smin(d, length(p - u_blob[1].xy) - u_blob[1].z, u_join.x);
  return d;
}
void main() {
  float d = field(v_px);
  float ws = 1e-4;
  float fs = 0.0;
  float as = 0.0;
  vec2 centre = u_box[0].xy;
  vec2 hs = u_box[0].zw;
  float best = 1e5;
  for (int i = 0; i < N; i++) {
    if (float(i) >= u_count) break;
    vec4 b = u_box[i];
    float di = rr(v_px - b.xy, b.zw, min(b.z, b.w));
    float w = exp(-max(di, 0.0) / 6.0);
    ws += w; fs += w * u_kind[i].x; as += w * u_kind[i].y;
    if (di < best) { best = di; centre = b.xy; hs = b.zw; }
  }
  float f = fs / ws;
  float fade = as / ws;
  float a = clamp(0.5 - d, 0.0, 1.0);
  float shadow = u_shadow_strength * (1.0 - smoothstep(-10.0, 18.0, field(v_px - vec2(0.0, 8.0))));
  if (a <= 0.0) { gl_FragColor = vec4(0.0, 0.0, 0.0, shadow * fade); return; }
  float e = 0.75;
  vec2 n = normalize(vec2(field(v_px + vec2(e, 0.0)) - field(v_px - vec2(e, 0.0)), field(v_px + vec2(0.0, e)) - field(v_px - vec2(0.0, e))) + 1e-5);
  vec2 p = v_px - centre;
  if (u_join.w > 0.5) {
    float edge = 1.0 - smoothstep(0.0, 1.6, -d);
    float line = edge * mix(0.12, 0.29, clamp(0.5 + 0.5 * dot(n, u_light.xy), 0.0, 1.0));
    vec4 c = live_tint(u_tone.z, vec4(line));
    gl_FragColor = vec4(c.rgb * a, c.a * a + (1.0 - c.a * a) * shadow) * fade;
    return;
  }
  vec3 seen;
  if (u_bend.x == 0.0 && u_shape.y == 0.0) seen = glass_sample(v_uv);
  else {
    float bezel = min(u_bend.y, 0.5 * min(hs.x, hs.y));
    float side = abs(n.x);
    float edge_in = clamp(1.0 + d / (bezel * mix(1.0, u_side.x, side)), 0.0, 1.0);
    float lift = 1.0 - pow(max(1.0 - pow(edge_in, u_shape.x), 0.0), 1.0 / u_shape.x);
    float travel = lift * mix(1.0, u_side.y, side) * u_bend.x * bezel / u_bend.y;
    vec2 off = (-n * travel * glass_rim_boost(-d) - p * u_shape.y) / vec2(1920.0, 1080.0);
    seen = glass_sample(v_uv + off);
  }
  float grey = dot(seen, vec3(0.299, 0.587, 0.114));
  seen = clamp(mix(vec3(grey), seen, u_tone.x) * u_tone.y, 0.0, 1.0);
  float blur = u_look.y > 0.5 ? 1.0 : (u_look.y < -0.5 ? 0.0 : f);
  vec3 col = seen * (1.0 - u_tone.z) * blur;
  float alpha = mix(u_tone.z, 1.0, blur);
  if (u_look.y > 0.5) {
    vec4 material = dark_frost(vec4(col, alpha));
    col = material.rgb;
    alpha = material.a;
  }
  float g = dot(p / max(hs, vec2(1.0)), vec2(0.574, 0.819)) * 0.5 + 0.5;
  float sheen = u_look.z * (1.0 + 1.6 * f) * (g < 0.42 ? mix(0.13, 0.03, g / 0.42) : mix(0.03, 0.08, (g - 0.42) / 0.58));
  col = col * (1.0 - sheen) + sheen;
  alpha = alpha + (1.0 - alpha) * sheen;
  float facing = dot(n, u_light.xy);
  float edge = 1.0 - smoothstep(0.0, 2.0, -d);
  float glow = 1.0 - smoothstep(0.0, 14.0, -d);
  float rim = clamp(u_look.w * (1.0 + 0.6 * f) * (edge * (0.55 * max(facing, 0.0) + 0.25 * max(-facing, 0.0)) + 0.05 * u_shape.z * glow), 0.0, 1.0);
  col = col * (1.0 - rim) + rim;
  alpha = alpha + (1.0 - alpha) * rim;
  float spark = clamp(u_light.z * (pow(max(facing, 0.0), 6.0) * (smoothstep(-4.0, -0.5, d) + 0.35 * glow) + 0.5 * pow(max(-facing, 0.0), 6.0) * smoothstep(-4.0, -0.5, d)), 0.0, 1.0);
  col = col * (1.0 - spark) + spark;
  alpha = alpha + (1.0 - alpha) * spark;
  gl_FragColor = vec4(col * a, alpha * a + (1.0 - alpha * a) * shadow) * fade;
}
"#;
