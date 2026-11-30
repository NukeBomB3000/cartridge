use std::sync::Mutex;

use crate::surface::GfxError;

const VERT_PREAMBLE: &str = "#version 330 core\n#define attribute in\n#define varying out\n";

const FRAG_PREAMBLE: &str = "#version 330 core\n#define varying in\n\
                             #define texture2D texture\nout vec4 FRAG_COLOR;\n";

const VERT_PREAMBLE_ES: &str = "";
const FRAG_PREAMBLE_ES: &str = "#define FRAG_COLOR gl_FragColor\n";

/// Every program's own `main` is renamed and called from one that then takes the point from the
/// upright composite to the screen it is drawn on: `u_screen_turn` turns it for a panel on its
/// side and `u_screen_shift` shakes it, both in the upright picture's clip space.
const VERT_SCREEN_HEAD: &str = "#define main cartridge_main\n";
const VERT_SCREEN_TAIL: &str = "
#undef main
uniform mat2 u_screen_turn;
uniform vec2 u_screen_shift;
void main() {
    cartridge_main();
    gl_Position.xy = u_screen_turn * (gl_Position.xy + u_screen_shift * gl_Position.w);
}
";

/// The fragment side: SCREEN_XY is the pixel of the upright composite this fragment is, where
/// a look or a dither once read gl_FragCoord, and every colour leaves through the blue-light
/// gain the blit to the panel used to give it.
const FRAG_SCREEN_HEAD: &str = "#ifdef GL_FRAGMENT_PRECISION_HIGH
#define SCREEN_P highp
#else
#define SCREEN_P mediump
#endif
uniform SCREEN_P vec4 u_screen_fturn;
uniform SCREEN_P vec2 u_screen_fshift;
#define SCREEN_XY (mat2(u_screen_fturn.xy, u_screen_fturn.zw) * gl_FragCoord.xy + u_screen_fshift)
#define main cartridge_main
";
const FRAG_SCREEN_TAIL: &str = "
#undef main
uniform SCREEN_P vec3 u_screen_gain;
void main() {
    cartridge_main();
    FRAG_COLOR.rgb *= u_screen_gain;
}
";

/// How the upright composite reaches the screen. Drawn into the composite's own framebuffer it is
/// nothing: no turn, no shift, no gain, the blit to the panel giving all three. Drawn straight
/// onto the panel it is the panel's turn, the shake, and the blue-light gain.
#[derive(Copy, Clone, PartialEq, Debug)]
pub struct Screen {
    /// Upright clip space to the screen's, column major.
    pub turn: [f32; 4],
    /// Clip-space shift of the upright picture, before the turn.
    pub shift: [f32; 2],
    /// Window pixel to upright composite pixel: `fturn * xy + fshift`, column major.
    pub fturn: [f32; 4],
    pub fshift: [f32; 2],
    pub gain: [f32; 3],
}

impl Screen {
    pub const NONE: Screen = Screen {
        turn: [1.0, 0.0, 0.0, 1.0],
        shift: [0.0, 0.0],
        fturn: [1.0, 0.0, 0.0, 1.0],
        fshift: [0.0, 0.0],
        gain: [1.0, 1.0, 1.0],
    };

    /// The window pixel an upright composite pixel `p` is drawn at: `fturn`'s inverse, which
    /// for a turn is its transpose.
    pub fn to_window(&self, p: [f32; 2]) -> [f32; 2] {
        let d = [p[0] - self.fshift[0], p[1] - self.fshift[1]];
        let m = self.fturn;
        [m[0] * d[0] + m[1] * d[1], m[2] * d[0] + m[3] * d[1]]
    }
}

struct Registry {
    screen: Screen,
    programs: Vec<(gl::types::GLuint, [gl::types::GLint; 5])>,
}

static REGISTRY: Mutex<Registry> = Mutex::new(Registry {
    screen: Screen::NONE,
    programs: Vec::new(),
});

unsafe fn apply(at: &[gl::types::GLint; 5], s: &Screen) {
    gl::UniformMatrix2fv(at[0], 1, gl::FALSE, s.turn.as_ptr());
    gl::Uniform2f(at[1], s.shift[0], s.shift[1]);
    gl::Uniform4f(at[2], s.fturn[0], s.fturn[1], s.fturn[2], s.fturn[3]);
    gl::Uniform2f(at[3], s.fshift[0], s.fshift[1]);
    gl::Uniform3f(at[4], s.gain[0], s.gain[1], s.gain[2]);
}

fn register(prog: gl::types::GLuint) {
    let at = [
        "u_screen_turn",
        "u_screen_shift",
        "u_screen_fturn",
        "u_screen_fshift",
        "u_screen_gain",
    ]
    .map(|n| crate::gl::uniform_location(prog, n));
    let mut r = REGISTRY.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        gl::UseProgram(prog);
        apply(&at, &r.screen);
    }
    r.programs.push((prog, at));
}

/// Forgets a program deleted, so a later screen is not set on its name.
pub fn forget(prog: gl::types::GLuint) {
    let mut r = REGISTRY.lock().unwrap_or_else(|e| e.into_inner());
    r.programs.retain(|(p, _)| *p != prog);
}

/// Sets how the composite reaches the screen, on every program; a screen like the last costs
/// nothing. Leaves whichever program it last touched in use.
pub fn set_screen(screen: Screen) {
    let mut r = REGISTRY.lock().unwrap_or_else(|e| e.into_inner());
    if r.screen == screen {
        return;
    }
    r.screen = screen;
    for (prog, at) in &r.programs {
        unsafe {
            gl::UseProgram(*prog);
            apply(at, &screen);
        }
    }
}

/// How the composite reaches the screen now.
pub fn screen() -> Screen {
    REGISTRY.lock().unwrap_or_else(|e| e.into_inner()).screen
}

/// Scissors the rect of the upright composite at `x, y` (from its bottom left), `w` by `h`
/// pixels, wherever on the screen that is drawn now.
pub fn scissor(x: f32, y: f32, w: f32, h: f32) {
    let s = screen();
    let a = s.to_window([x, y]);
    let b = s.to_window([x + w, y + h]);
    let (x0, x1) = (a[0].min(b[0]).round(), a[0].max(b[0]).round());
    let (y0, y1) = (a[1].min(b[1]).round(), a[1].max(b[1]).round());
    unsafe { gl::Scissor(x0 as i32, y0 as i32, (x1 - x0) as i32, (y1 - y0) as i32) };
}

fn sources(vert: &str, frag: &str) -> (String, String) {
    let (vp, fp) = match crate::gl::es() {
        true => (VERT_PREAMBLE_ES, FRAG_PREAMBLE_ES),
        false => (VERT_PREAMBLE, FRAG_PREAMBLE),
    };
    // a fragment shader may start with defines of its own (a look's number), which stay first
    (
        format!("{vp}{VERT_SCREEN_HEAD}{vert}{VERT_SCREEN_TAIL}"),
        format!("{fp}{FRAG_SCREEN_HEAD}{frag}{FRAG_SCREEN_TAIL}"),
    )
}

pub fn program(vert: &str, frag: &str) -> Result<gl::types::GLuint, GfxError> {
    let (v, f) = sources(vert, frag);
    let prog = crate::gl::program(&v, &f)?;
    register(prog);
    Ok(prog)
}

/// A program whose attributes sit at the given locations, with the preambles `program` adds.
pub fn program_with(
    vert: &str,
    frag: &str,
    attributes: &[(&str, gl::types::GLuint)],
) -> Result<gl::types::GLuint, GfxError> {
    let (v, f) = sources(vert, frag);
    let prog = crate::gl::program_with(&v, &f, attributes)?;
    register(prog);
    Ok(prog)
}

pub const RECT_VERT: &str = r#"
attribute vec2 a_pos;
uniform vec4 u_rect;
uniform vec2 u_target;
varying vec2 v_uv;
void main() {
    v_uv = a_pos;
    vec2 p = (u_rect.xy + a_pos * u_rect.zw) / u_target;
    gl_Position = vec4(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0);
}
"#;

pub const SPRITE_VERT: &str = r#"
attribute vec2 a_pos;
uniform vec4 u_rect;
uniform vec2 u_target;
uniform vec2 u_turn;
varying vec2 v_uv;
void main() {
    v_uv = a_pos;
    vec2 mid = u_rect.zw * 0.5;
    vec2 local = a_pos * u_rect.zw - mid;
    vec2 turned = vec2(u_turn.x * local.x - u_turn.y * local.y,
                       u_turn.y * local.x + u_turn.x * local.y);
    vec2 p = (u_rect.xy + a_pos * u_rect.zw + (turned - local)) / u_target;
    gl_Position = vec4(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0);
}
"#;

/// A sprite turned like `SPRITE_VERT`, then spun about its upright middle by `u_spin` (sin, cos,
/// depth) and seen from `u_focal` pixels away. Its own program, so the sprites that never turn
/// pay nothing for it. The spin is divided through on the vertex, so the clipper only ever sees
/// w = 1: some drivers drop a triangle that crosses the edge of the screen with any other w. For
/// the texture to keep true perspective, `v_uvq` carries uv/w and 1/w for `SPUN_FRAG` to divide.
pub const SPUN_VERT: &str = r#"
attribute vec2 a_pos;
uniform vec4 u_rect;
uniform vec2 u_target;
uniform vec2 u_turn;
uniform vec3 u_spin;
uniform float u_focal;
varying vec3 v_uvq;
void main() {
    vec2 mid = u_rect.zw * 0.5;
    vec2 local = a_pos * u_rect.zw - mid;
    vec2 turned = vec2(u_turn.x * local.x - u_turn.y * local.y,
                       u_turn.y * local.x + u_turn.x * local.y);
    float across = turned.x * u_spin.y - u_spin.z * u_spin.x;
    float w = (u_focal + turned.x * u_spin.x) / u_focal;
    v_uvq = vec3(a_pos, 1.0) / w;
    vec2 spun = vec2(across, turned.y) / w;
    vec2 p = (u_rect.xy + a_pos * u_rect.zw + (turned - local) + (spun - turned)) / u_target;
    gl_Position = vec4(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0);
}
"#;

/// A model, such as a cart with its sides, drawn the way a PlayStation drew 3D. `a_xyz` is a
/// point of it across and down `u_rect` as shares of its size, and back from its face in shares
/// of its width. It is turned in the canvas by `u_turn` and spun about its upright middle by
/// `u_spin` (sin, cos), seen from `u_focal` pixels in front of that middle, and every vertex lands
/// on the grid of `u_snap` canvas pixels, so the model shimmers a little as it turns. A polygon
/// turned away from the eye is folded to nothing. The rest are lit per vertex from a point light at
/// `u_light.xyz` (canvas pixels from the middle, towards the eye negative), `u_light.w` of the
/// light falling everywhere alike, a face square to the eye at full brightness. Textures are
/// mapped without perspective, as the PlayStation mapped them.
pub const MODEL_VERT: &str = r#"
attribute vec3 a_xyz;
attribute vec3 a_normal;
attribute vec3 a_uvs;
uniform vec4 u_rect;
uniform vec2 u_target;
uniform vec2 u_turn;
uniform vec3 u_spin;
uniform float u_focal;
uniform float u_snap;
uniform vec4 u_light;
varying vec2 v_uv;
varying float v_light;
void main() {
    vec2 mid = u_rect.zw * 0.5;
    vec2 local = a_xyz.xy * u_rect.zw - mid;
    float depth = a_xyz.z * u_rect.z;
    vec2 turned = vec2(u_turn.x * local.x - u_turn.y * local.y,
                       u_turn.y * local.x + u_turn.x * local.y);
    float across = turned.x * u_spin.y - depth * u_spin.x;
    float back = turned.x * u_spin.x + depth * u_spin.y;
    float w = (u_focal + back) / u_focal;
    vec2 p = u_rect.xy + mid + vec2(across, turned.y) / w;
    p = floor(p / u_snap + 0.5) * u_snap;
    vec2 nt = vec2(u_turn.x * a_normal.x - u_turn.y * a_normal.y,
                   u_turn.y * a_normal.x + u_turn.x * a_normal.y);
    vec3 n = vec3(nt.x * u_spin.y - a_normal.z * u_spin.x, nt.y,
                  nt.x * u_spin.x + a_normal.z * u_spin.y);
    float away = step(0.0, dot(n, vec3(across, turned.y, back + u_focal)));
    v_uv = a_uvs.xy;
    vec3 to_light = normalize(u_light.xyz - vec3(across, turned.y, back));
    float square = max(-normalize(u_light.xyz).z, 0.001);
    v_light = (u_light.w + (1.0 - u_light.w) * max(dot(n, to_light), 0.0) / square) * a_uvs.z;
    vec2 c = p / u_target;
    gl_Position = mix(vec4(c.x * 2.0 - 1.0, 1.0 - c.y * 2.0, 0.0, 1.0),
                      vec4(4.0, 4.0, 0.0, 1.0), away);
}
"#;

/// The model's pixels: its texture, lit, then cut to 15-bit colour through the PlayStation's
/// 4x4 ordered dither, a cell of it `u_dither` canvas pixels square. Its uniforms are its own,
/// none shared with the vertex stage: GLSL ES will not link a uniform declared at two precisions.
pub const MODEL_FRAG: &str = r#"
precision mediump float;
uniform sampler2D u_tex;
uniform vec4 u_colour;
uniform float u_dither;
varying vec2 v_uv;
varying float v_light;
void main() {
    vec4 c = texture2D(u_tex, v_uv) * u_colour;
    c.rgb *= v_light;
    vec2 p = mod(floor(SCREEN_XY / u_dither), 4.0);
    vec2 q = mod(p, 2.0);
    vec2 r = floor(p * 0.5);
    float b = 4.0 * mod(2.0 * q.x + 3.0 * q.y, 4.0) + mod(2.0 * r.x + 3.0 * r.y, 4.0);
    c.rgb = floor(clamp(c.rgb, 0.0, 1.0) * 31.0 + (b + 0.5) / 16.0) / 31.0;
    FRAG_COLOR = c;
}
"#;

pub const GAME_FRAG: &str = r#"
precision mediump float;
uniform sampler2D u_game;
uniform sampler2D u_mask;
uniform vec2 u_src;
uniform vec4 u_uv;
uniform float u_bright;
uniform float u_glow;
varying vec2 v_uv;
void main() {
    vec2 uv = u_uv.xy + v_uv * u_uv.zw;
    vec3 rgb = texture2D(u_game, uv).rgb * texture2D(u_mask, v_uv * u_src).rgb;
    FRAG_COLOR = vec4(mix(rgb * u_bright, vec3(1.0), u_glow), 1.0);
}
"#;

/// The game at a scale that is not a whole number: each game pixel stays a sharp square, and
/// only the one panel pixel where two meet is blended, so nothing shimmers as it scrolls.
pub const GAME_SHARP_FRAG: &str = r#"
#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#else
precision mediump float;
#endif
uniform sampler2D u_game;
uniform vec2 u_src;
uniform vec4 u_uv;
uniform vec2 u_scale;
uniform float u_bright;
uniform float u_glow;
varying vec2 v_uv;
void main() {
    vec2 texel = (u_uv.xy + v_uv * u_uv.zw) * u_src;
    vec2 from_centre = fract(texel) - 0.5;
    vec2 region = 0.5 - 0.5 / u_scale;
    vec2 f = (from_centre - clamp(from_centre, -region, region)) * u_scale + 0.5;
    vec3 rgb = texture2D(u_game, (floor(texel) + f) / u_src).rgb;
    FRAG_COLOR = vec4(mix(rgb * u_bright, vec3(1.0), u_glow), 1.0);
}
"#;

/// The sharp view with a screen look over it, chosen by `u_mode`: 1 an LCD's subpixel stripes,
/// 2 its pixel grid, 3 the GBA's round dots, 4 a television's scanlines and 5 a CRT's scanlines
/// through an aperture grille. The LCD looks follow the game's pixels, which they are drawn
/// over at whole scales; the scanlines follow the screen's own rows, laid over the picture once
/// it is scaled, so they stay even at 4:3 and stretched, and the CRT the game's own lines. The LCD, grid and dot looks are slot's ports from the libretro
/// shader collection (licenses/shaders.txt): LCD3x by Gigaherz and Dot by Themaister, both
/// public domain, and the grid of zfast_lcd_standard by Greg Hogan, GPL-2.0-or-later.
pub const GAME_LOOK_FRAG: &str = r#"
#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#else
precision mediump float;
#endif
uniform sampler2D u_game;
uniform vec2 u_src;
uniform vec4 u_uv;
uniform vec2 u_scale;
uniform float u_bright;
uniform float u_glow;
// each look is its own program, LOOK defined to its number: the branches of every other look
// fold away, which a GPU that keeps registers and code for all of them pays for at every pixel
#ifdef LOOK
const float u_mode = LOOK;
#else
uniform float u_mode;
#endif
// the composite's pixels to a canvas pixel: the scanlines are two canvas rows apart however
// many of the panel's those are
uniform float u_density;
varying vec2 v_uv;
const vec3 offsets = vec3(3.141592654) * vec3(1.0 / 2.0, 1.0 / 2.0 - 2.0 / 3.0, 1.0 / 2.0 - 4.0 / 3.0);
float simple_border(vec2 f) {
    vec2 d = abs(f - 0.5);
    float x2 = max(d.x, d.y);
    x2 *= x2;
    float x4 = x2 * x2;
    float w = 48.0 * (x4 - 8.0 / 3.0 * x4 * x2);
    return w * (w + (1.0 - w) * 0.65) * 0.65;
}
float dot_weight(vec2 f, vec2 o, float bloom) {
    return exp(-4.0 * length(f - (o + vec2(0.5))) * bloom);
}
float grain(vec2 p) {
    vec3 q = fract(vec3(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}
bool white(vec3 c) {
    return dot(c, vec3(0.2126, 0.7152, 0.0722)) > 0.9 && min(min(c.r, c.g), c.b) > 0.81;
}
float paper(vec2 p) {
    return 0.5 * grain(p) + 0.25 * grain(p * 2.0) + 0.25 * grain(p * 4.0);
}
vec3 field_row(float x, float y, float pair) {
    vec3 c = texture2D(u_game, vec2(x, y) / u_src).rgb;
    if (pair > 0.5) {
        c = 0.5 * (c + texture2D(u_game, vec2(x, y + 1.0) / u_src).rgb);
    }
    return c;
}
// A television's picture at `uv`, after the Trinitron look of crt-gdv-mini-ultra (guest(r),
// DariusG) at a fraction of its cost: one scanline to each of the game's lines, a picture of
// more than 300 lines shown as the fields a set drew it in, two of its lines to a scanline; each
// line soft across, as a beam is, and down a narrow beam that widens where the line is bright,
// the gap between lines nearly black; an aperture grille of one dark column in three, which
// the bright parts of the picture show through, where the screen has the pixels for one; a soft
// glow over the gaps, the colours a little brighter and fuller, and the corners shaded.
vec3 crt(vec2 uv) {
    vec2 vis = u_uv.zw * u_src;
    float pair = vis.y > 300.0 ? 1.0 : 0.0;
    float lines = vis.y / (1.0 + pair);
    float ly = uv.y * lines;
    float sy = u_uv.y * u_src.y + floor(ly) * (1.0 + pair) + 0.5;
    float tx = u_uv.x * u_src.x + uv.x * vis.x - 0.5;
    float ix = floor(tx);
    float fx = tx - ix;
    vec3 a = field_row(ix + 0.5, sy, pair);
    vec3 b = field_row(ix + 1.5, sy, pair);
    // sharp across as gdv's beam is: each texel holds most of its width
    // pow(x, 2.5) as x * x * sqrt(x): a pow a pixel is dear at the GKD's 2.3 million of them
    float gx = 1.0 - fx;
    float lx = fx * fx * sqrt(fx);
    float rx = gx * gx * sqrt(gx);
    vec3 c = (b * lx + a * rx) / (lx + rx);
    vec3 glow = 0.5 * (a + b);
    float lum = dot(c, vec3(0.3, 0.6, 0.1));
    float px_per_line = u_scale.y * (1.0 + pair);
    // the lines are as many screen rows as the scale rounds to, counted from the picture's top,
    // so at a scale of no whole number (stretched) the gaps are an even rhythm of the screen's
    // rows and not a beat against the game's lines
    float pitch = max(floor(px_per_line + 0.5), 1.0);
    float row_in = (mod(floor(uv.y * u_scale.y * u_uv.w * u_src.y), pitch) + 0.5) / pitch;
    float dy = abs(row_in - 0.5) * 2.0;
    // with under three screen rows to a line there is no room for a dark gap: the beam fills it
    float gap = clamp((pitch - 1.0) / 2.0, 0.0, 1.0);
    // gdv's pow(dy, 1.5 to 2.0 by brightness), as a mix of dy * sqrt(dy) and dy * dy
    float beam = exp2(-3.5 * mix(dy * sqrt(dy), dy * dy, lum));
    c *= mix(1.0, beam * 1.45, gap);
    // the aperture grille, only where the picture is three screen pixels to a texel or more
    float grille = clamp((u_scale.x - 2.0) / 1.5, 0.0, 1.0);
    float dark = mod(floor(SCREEN_XY.x), 3.0) < 1.0 ? 1.0 : 0.0;
    c *= mix(1.0, mix(0.15, 1.0, lum * 0.6), dark * grille) * (1.0 + 0.22 * grille);
    c += glow * glow * 0.18 * gap;
    c *= mix(1.0, 1.15, lum);
    vec3 grey = vec3(dot(c, vec3(0.3, 0.6, 0.1)));
    c = mix(grey, c, 1.15);
    vec2 v = uv * (1.0 - uv);
    // gdv's vignette, pow(x, 0.15), near enough as the fourth root and cheaper
    c *= sqrt(sqrt(clamp(v.x * v.y * 45.0, 0.0, 1.0)));
    return clamp(c, 0.0, 1.0);
}
void main() {
    // the curved tube bows the picture out from its middle, a little more down than across,
    // and leaves black past its edges, their corners rounded
    vec2 uv = v_uv;
    float tube = 1.0;
    if (u_mode > 8.5) {
        vec2 p = uv * 2.0 - 1.0;
        p *= 1.0 + vec2(0.035, 0.05) * p.yx * p.yx;
        vec2 room = 1.0 - abs(p);
        tube = smoothstep(0.0, 0.015, min(room.x, room.y));
        tube *= mix(0.72, 1.0, clamp(room.x * room.y * 6.0, 0.0, 1.0));
        uv = clamp(p * 0.5 + 0.5, 0.0, 1.0);
    }
    vec2 texel = (u_uv.xy + uv * u_uv.zw) * u_src;
    vec2 from_centre = fract(texel) - 0.5;
    vec2 region = 0.5 - 0.5 / u_scale;
    vec2 s = (from_centre - clamp(from_centre, -region, region)) * u_scale + 0.5;
    vec3 c = texture2D(u_game, (floor(texel) + s) / u_src).rgb;
    // the screen look is drawn in cells of whole screen pixels, as wide as the scale rounds to:
    // at a whole scale they are the game's pixels, at any other (fullscreen, stretched) an even
    // mesh of the screen's own, each grid line exactly one screen pixel, which the game's
    // 2 and 3 pixel wide pixels in turn could not give; `f` is where this screen pixel lies in
    // its cell, and `edge` marks the first screen pixel of a cell, the grid line
    vec2 out_px = u_scale * u_uv.zw * u_src;
    vec2 p = floor(uv * out_px);
    vec2 size = max(floor(u_scale + 0.5), 1.0);
    vec2 lo = p - mod(p, size);
    vec2 f = (p + 0.5 - lo) / size;
    float row = mod(floor(SCREEN_XY.y / u_density), 2.0);
    vec2 edge = 1.0 - step(0.5, p - lo);
    float line = max(edge.x, edge.y);
    float lum = dot(c, vec3(0.299, 0.587, 0.114));
    if (u_mode > 8.5) {
        c = crt(uv) * tube;
    } else if (u_mode > 7.5) {
        float shade = clamp(floor(lum * 3.0 + 0.5), 0.0, 3.0);
        vec3 p = shade < 0.5 ? vec3(0.06, 0.22, 0.06)
            : (shade < 1.5 ? vec3(0.19, 0.38, 0.19)
            : (shade < 2.5 ? vec3(0.55, 0.67, 0.06) : vec3(0.61, 0.74, 0.06)));
        c = mix(p, vec3(0.58, 0.70, 0.08), 0.3 * line);
    } else if (u_mode > 6.5) {
        // zfast_lcd by Greg Hogan under an unlit LCD after Pixel Transparency: bright pixels let
        // the grey backing through, tinted as the Pocket's, and all but white ones cast a soft
        // shadow on it down and right
        vec2 d = abs(f - 0.5);
        float y2 = max(d.x, d.y);
        y2 *= y2;
        float y4 = y2 * y2;
        // at a scale of no whole number the cells come out 2 and 3 pixels wide, so the
        // borders are drawn at under half their darkness to keep the unevenness faint
        vec2 off = abs(u_scale - floor(u_scale + 0.5));
        float border = max(off.x, off.y) > 0.01 ? 6.0 : 14.0;
        vec3 lcd = c * (1.0 - border * (y4 - 2.7 * y4 * y2));
        lcd *= 0.6 + 0.4 * lcd;
        float reach = sqrt(out_px.x * out_px.y / (640.0 * 480.0));
        vec2 shade_at = floor(texel - 3.0 * reach / u_scale) + 0.5;
        vec3 caster = texture2D(u_game, shade_at / u_src).rgb;
        float backing = 0.48 + 0.065 * (paper(SCREEN_XY) - 0.44);
        vec3 bg = vec3(backing);
        if (!white(caster)) {
            vec2 b = reach / u_scale;
            float dark = 0.0;
            for (int j = -1; j <= 1; j++) {
                for (int i = -1; i <= 1; i++) {
                    vec2 at = shade_at + vec2(float(i), float(j)) * b;
                    dark += 1.0 - dot(texture2D(u_game, at / u_src).rgb, vec3(0.2126, 0.7152, 0.0722));
                }
            }
            bg *= 1.0 - 0.4 * dark / 9.0;
        }
        bg = clamp(vec3(0.651, 0.675, 0.518) + 2.0 * bg - 1.0, 0.0, 1.0);
        float through = clamp(0.533 * dot(lcd, vec3(0.2126, 0.7152, 0.0722)), 0.0, 1.0);
        c = mix(lcd, bg, through);
    } else if (u_mode > 5.5) {
        // simpletex_lcd by jdgleaver, at its preset's grid; the paper drawn rather than a texture
        c = pow(c, vec3(1.05));
        float w = simple_border(f);
        float luma = dot(c, vec3(0.2126, 0.7152, 0.0722));
        w *= luma + (1.0 - luma) * 0.4;
        c = mix(c, vec3(1.0), w);
        vec3 bg = (0.86 + 0.14 * paper(SCREEN_XY)) * c;
        c = mix(c, bg, dot(c, vec3(0.2126, 0.7152, 0.0722)));
    } else if (u_mode > 4.5) {
        c = crt(uv);
    } else if (u_mode > 3.5) {
        c = min(c * (1.0 - 0.45 * row) * 1.12, vec3(1.0));
    } else if (u_mode > 2.5) {
        float bloom = mix(1.05, 0.95, dot(c, vec3(0.30, 0.59, 0.11)));
        float mid = dot_weight(f, vec2(0.0), bloom);
        float sum = 0.0;
        for (int j = -1; j <= 1; j++) {
            for (int i = -1; i <= 1; i++) {
                sum += dot_weight(f, vec2(float(i), float(j)), bloom);
            }
        }
        c = mix(c, mix(1.2 * c * mid, c * sum, 0.85), 0.85);
    } else if (u_mode > 1.5) {
        c *= 1.0 - 0.75 * line;
    } else if (u_mode > 0.5) {
        vec2 angle = f * 6.283185307;
        float yfactor = (16.0 + sin(angle.y)) / 17.0;
        vec3 xfactors = (4.0 + sin(angle.x + offsets)) / 5.0;
        c *= yfactor * xfactors;
    }
    FRAG_COLOR = vec4(mix(c * u_bright, vec3(1.0), u_glow), 1.0);
}
"#;

pub const SPRITE_FRAG: &str = r#"
precision mediump float;
uniform sampler2D u_tex;
uniform vec4 u_colour;
varying vec2 v_uv;
void main() {
    FRAG_COLOR = texture2D(u_tex, v_uv) * u_colour;
}
"#;

pub const SPUN_FRAG: &str = r#"
precision mediump float;
uniform sampler2D u_tex;
uniform vec4 u_colour;
varying vec3 v_uvq;
void main() {
    FRAG_COLOR = texture2D(u_tex, v_uvq.xy / v_uvq.z) * u_colour;
}
"#;

pub const BLIT_VERT: &str = r#"
attribute vec2 a_pos;
varying vec2 v_uv;
void main() {
    v_uv = a_pos;
    gl_Position = vec4(a_pos * 2.0 - 1.0, 0.0, 1.0);
}
"#;

/// The blit for a panel mounted on its side: `u_turn` takes each viewport point to the point
/// of the upright picture that belongs there.
pub const BLIT_VERT_TURNED: &str = r#"
attribute vec2 a_pos;
uniform mat2 u_turn;
varying vec2 v_uv;
void main() {
    v_uv = u_turn * (a_pos - 0.5) + 0.5;
    gl_Position = vec4(a_pos * 2.0 - 1.0, 0.0, 1.0);
}
"#;

pub const BLIT_FRAG: &str = r#"
precision mediump float;
uniform sampler2D u_tex;
uniform vec3 u_gain;
varying vec2 v_uv;
void main() {
    FRAG_COLOR = vec4(texture2D(u_tex, v_uv).rgb * u_gain, 1.0);
}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [(&str, &str); 13] = [
        ("RECT_VERT", RECT_VERT),
        ("SPRITE_VERT", SPRITE_VERT),
        ("SPUN_VERT", SPUN_VERT),
        ("MODEL_VERT", MODEL_VERT),
        ("MODEL_FRAG", MODEL_FRAG),
        ("GAME_FRAG", GAME_FRAG),
        ("GAME_SHARP_FRAG", GAME_SHARP_FRAG),
        ("GAME_LOOK_FRAG", GAME_LOOK_FRAG),
        ("SPRITE_FRAG", SPRITE_FRAG),
        ("SPUN_FRAG", SPUN_FRAG),
        ("BLIT_VERT", BLIT_VERT),
        ("BLIT_VERT_TURNED", BLIT_VERT_TURNED),
        ("BLIT_FRAG", BLIT_FRAG),
    ];

    /// The `u_` names in `src`, each once, in the order they come.
    fn uniform_names(src: &str) -> Vec<&str> {
        let mut out = Vec::new();
        for word in src.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')) {
            if word.starts_with("u_") && !out.contains(&word) {
                out.push(word);
            }
        }
        out
    }

    /// A shader that reads a uniform it never declares compiles on no GPU, and the frontend
    /// dies on the device before it draws: the look shader's curve was once pasted into the
    /// plain sharp shader this way, which the host's tests never compile.
    #[test]
    fn every_uniform_a_shader_reads_it_declares() {
        for (name, src) in ALL {
            let declared: Vec<&str> = src
                .lines()
                .map(str::trim)
                .filter(|l| l.starts_with("uniform "))
                .filter_map(|l| l.trim_end_matches(';').split_whitespace().last())
                .collect();
            for used in uniform_names(src) {
                assert!(
                    declared.contains(&used),
                    "{name} reads {used} but declares only {declared:?}"
                );
            }
        }
    }
}

#[cfg(test)]
mod es_check {
    /// Every program as the handhelds' GLES 2 driver is given it, preambles, screen and all, put
    /// through glslangValidator where it is installed: a shader that will not build on the
    /// device stops cartridge before it draws anything.
    #[test]
    fn every_program_builds_as_glsl_es_100() {
        use super::*;
        let tool = std::process::Command::new("glslangValidator").arg("--version").output();
        if tool.is_err() {
            eprintln!("glslangValidator is not installed: the shaders are not checked");
            return;
        }
        let dir = std::env::temp_dir().join(format!("cartridge-glsl-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut pairs = vec![
            ("rect-game", RECT_VERT, GAME_FRAG.to_string()),
            ("rect-sharp", RECT_VERT, GAME_SHARP_FRAG.to_string()),
            ("sprite", SPRITE_VERT, SPRITE_FRAG.to_string()),
            ("spun", SPUN_VERT, SPUN_FRAG.to_string()),
            ("model", MODEL_VERT, MODEL_FRAG.to_string()),
            ("blit", BLIT_VERT, BLIT_FRAG.to_string()),
            ("blit-turned", BLIT_VERT_TURNED, BLIT_FRAG.to_string()),
        ];
        for look in crate::Look::ALL.iter().filter(|l| **l != crate::Look::Off) {
            pairs.push(("look", RECT_VERT, format!("#define LOOK {:.1}\n{GAME_LOOK_FRAG}", look.mode())));
        }
        let mut failed = Vec::new();
        for (i, (name, vert, frag)) in pairs.iter().enumerate() {
            let sources = [
                ("vert", format!("{VERT_PREAMBLE_ES}{VERT_SCREEN_HEAD}{vert}{VERT_SCREEN_TAIL}")),
                ("frag", format!("{FRAG_PREAMBLE_ES}{FRAG_SCREEN_HEAD}{frag}{FRAG_SCREEN_TAIL}")),
            ];
            for (stage, source) in sources {
                let file = dir.join(format!("{i:02}-{name}.{stage}"));
                std::fs::write(&file, source).unwrap();
                let out = std::process::Command::new("glslangValidator").arg(&file).output().unwrap();
                if !out.status.success() {
                    failed.push(format!("{}: {}", file.display(), String::from_utf8_lossy(&out.stdout)));
                }
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
        assert!(failed.is_empty(), "{}", failed.join("\n"));
    }
}
