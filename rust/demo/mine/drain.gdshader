shader_type spatial;
render_mode cull_disabled, depth_prepass_alpha;
uniform sampler2D levels : filter_linear, repeat_disable;
uniform sampler2D bubbles : hint_default_black, filter_linear, repeat_disable;
uniform float seconds;
varying vec2 point;

float noise2(vec2 p) {
	vec2 f = fract(p);
	f = f*f*(3.-2.*f);
	vec2 i = floor(p);
	vec4 k = dot(i,vec2(1.,57.))+vec4(0.,1.,57.,58.);
	vec4 h = fract(sin(k)*437.13);
	return mix(mix(h.x,h.y,f.x),mix(h.z,h.w,f.x),f.y);
}

void vertex() {
	point = VERTEX.xz;
	vec4 cell = textureLod(levels,UV,0.);
	float wave = sin(point.y*4.-seconds*4.)*cos(point.x*5.+seconds);
	VERTEX.y = cell.r + min(cell.g*.18,.022) * (1.+wave*.7);
}

void fragment() {
	vec4 cell = texture(levels,UV);
	if(cell.g<.009) discard;
	vec2 flow = cell.ba;
	float speed = length(flow);
	vec2 dir = flow/max(speed,.35);
	float phase = seconds*(.48+.12*min(speed,3.));
	vec2 q = point*vec2(5.1,8.6);
	q += vec2(sin(point.y*3.+seconds*.6),cos(point.x*5.-seconds*.8))*.58;
	float a = noise2(q-dir*fract(phase)*1.8);
	float b = noise2(q-dir*fract(phase+.5)*1.8);
	float w = mix(a,b,abs(fract(phase)*2.-1.));
	vec2 d = 1./vec2(textureSize(levels,0));
	vec2 grad = vec2(texture(levels,UV+vec2(d.x,0)).r-texture(levels,UV-vec2(d.x,0)).r,
		texture(levels,UV+vec2(0,d.y)).r-texture(levels,UV-vec2(0,d.y)).r);
	float turbulence = clamp(length(grad)*1.25+speed*.19,.0,1.);
	float foam = .69*smoothstep(.64,.99,w)*turbulence;
	foam += .42*(1.-smoothstep(.012,.13,cell.g))*(.36+w);
	foam = clamp(foam+texture(bubbles,UV).r*(.17+.37*w)*smoothstep(.19,.64,w),0.,1.);
	float ripple = sin(q.y*1.95+q.x*.72-seconds*3.+w*3.);
	vec3 n = normalize(vec3(-grad.x+.16*(w-.5),1.,-grad.y+.045*ripple));
	NORMAL = normalize((VIEW_MATRIX*vec4((MODEL_MATRIX*vec4(n,0.)).xyz,0.)).xyz);
	float rim = pow(1.-clamp(abs(dot(NORMAL,VIEW)),0.,1.),3.);
	vec3 deep = mix(vec3(.006,.105,.132),vec3(.002,.03,.063),smoothstep(.15,1.35,cell.g));
	ALBEDO = mix(deep+rim*vec3(.01,.08,.14),vec3(.3,.56,.67),foam);
	ROUGHNESS = .245+.32*foam;
	SPECULAR = .19;
	EMISSION = vec3(.005,.072,.10)*(.39+rim+.38*w)+foam*vec3(.15,.36,.48);
	ALPHA = clamp(.25+cell.g*1.1+foam+rim*.36,.3,.935);
}
