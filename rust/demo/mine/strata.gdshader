shader_type spatial;
instance uniform vec3 offset;
varying vec3 rock;
void vertex() {
	rock = VERTEX+offset;
}
void fragment() {
	vec3 p = floor(rock*18.);
	float grit = fract(sin(dot(p,vec3(5.3,1.7,3.67)))*117.3);
	float bedding = rock.y*4.4+dot(rock.xz,vec2(.72,.3))+.11*sin(rock.x*6.)+.1*grit;
	float layer = fract(.618*floor(bedding));
	float seam = smoothstep(.02,.12,abs(fract(bedding)-.5));
	ALBEDO = pow(COLOR.rgb,vec3(2.2))*(.5+.7*layer+.21*grit)*(.65+.35*seam);
	ROUGHNESS = .87;
}
