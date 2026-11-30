// The game turned a quarter for a panel on its side: PPSSPP draws it stretched over the whole
// window, the panel's own way round, and each of the panel's pixels is read from where it falls
// in the game turned upright, the game letterboxed there in the PSP's 480x272.
#ifdef GL_ES
precision highp float;
#endif

uniform sampler2D sampler0;
varying vec2 v_texcoord0;
uniform vec2 u_pixelDelta;
uniform vec4 u_setting;

void main() {
	vec2 out_px = 1.0 / u_pixelDelta;
	vec2 p = v_texcoord0;
	// the panel's point in the upright picture, which is as wide as the panel is tall
	vec2 up = u_setting.x > 0.5 ? vec2(p.y, 1.0 - p.x) : vec2(1.0 - p.y, p.x);
	float room = out_px.y / out_px.x;
	float game = 480.0 / 272.0;
	vec2 fill = room < game ? vec2(1.0, room / game) : vec2(game / room, 1.0);
	vec2 t = (up - 0.5 * (1.0 - fill)) / fill;
	if (any(lessThan(t, vec2(0.0))) || any(greaterThan(t, vec2(1.0)))) {
		gl_FragColor = vec4(0.0, 0.0, 0.0, 1.0);
	} else {
		gl_FragColor = vec4(texture2D(sampler0, t).rgb, 1.0);
	}
}
