shader_type spatial;
render_mode cull_disabled, depth_prepass_alpha;
uniform float seconds;
uniform float elapsed;
uniform float stopped;
uniform float bottom;
varying float fall;
varying float along;
void vertex() {
	fall = UV.y;
	along = VERTEX.x;
	float t = fall*sqrt(max(0.,2.*(2.65-bottom)/9.81));
	VERTEX.y = 2.65-4.905*t*t;
	VERTEX.z = 6.29+1.85*t+.038*sin(11.*along+8.*t-seconds*6.);
	VERTEX.x *= 1.+.075*fall;
}
void fragment() {
	float t = fall*sqrt(max(0.,2.*(2.65-bottom)/9.81));
	if(t>elapsed || t<stopped) discard;
	float phase = sin(along*29.+sin(along*13.)*2.+t*9.-seconds*5.);
	float stripe = .5+.5*sin(along*63.+phase*2.+(t-seconds)*13.);
	float crest = smoothstep(.72,1.,fall);
	ALBEDO = mix(vec3(.004,.078,.115),vec3(.16,.42,.55),stripe*.47+crest*.47);
	EMISSION = vec3(.005,.086,.14)*(.65+stripe*.55)+vec3(.12,.22,.28)*crest;
	ROUGHNESS = .25;
	ALPHA = .71+.13*phase;
}
