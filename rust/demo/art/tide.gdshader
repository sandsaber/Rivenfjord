shader_type spatial;
render_mode unshaded, cull_disabled, depth_draw_always;
uniform sampler2D depth_map : hint_depth_texture, repeat_disable, filter_nearest;
uniform sampler2D grain : repeat_enable, filter_linear_mipmap;
varying vec3 world;
void vertex() {
	world = (MODEL_MATRIX*vec4(VERTEX,1.)).xyz;
	VERTEX.y += .065*sin(world.x*.66+world.z*.41 + TIME*1.2) + .045*sin(world.z*.89 - TIME);
}
void fragment() {
	float depth = textureLod(depth_map,SCREEN_UV,0.).x;
	vec4 under = INV_PROJECTION_MATRIX * vec4(SCREEN_UV*2.-1.,depth,1.);
	float dz = max(0.,VERTEX.z - under.z / under.w);
	vec2 uv = world.xz;
	float t = TIME * .023;
	float swell = texture(grain,uv*.021 + vec2(t*.3,t*.66)).r;
	float crest = texture(grain,uv*vec2(.035,.16)+vec2(-t,t)*.84+swell*.045).r;
	float ripple = texture(grain,uv*vec2(.074,.41)+vec2(t,-t*.7)+crest*.019).r;
	vec3 eye = normalize(CAMERA_POSITION_WORLD-world);
	vec3 deep = vec3(.012,.148,.234);
	vec3 shallow = vec3(.045,.6,.57);
	vec3 water = mix(shallow,deep,smoothstep(0.,15.,dz));
	float glancing = pow(1.-clamp(abs(eye.y),0.,1.),3.);
	water = mix(water, vec3(.5,.76,.82), .84*glancing*(.8+crest*.4));
	water += vec3(.025,.088,.084)*(crest*1.3+swell-.99);
	float froth = smoothstep(.51,.61,crest*.4 + ripple*.5 + .21 - .24*dz);
	float line = 1.-smoothstep(.06,.32,abs(dz-.62-.22*sin(TIME*1.5+uv.x*.34)-swell*.4));
	water = mix(water,vec3(.82,.99,.92),clamp(froth+line*.85,0.,1.));
	float sun = pow(max(0.,dot(normalize(-eye.xz), normalize(vec2(.38,-1.)))),15.);
	water += vec3(1.0,.95,.76) * smoothstep(.68,.77,ripple*.48+crest*.52) * (.44+sun*1.9);
	water = mix(water,vec3(.67,.84,.86),smoothstep(98.,275.,length(uv-CAMERA_POSITION_WORLD.xz)));
	ALBEDO = water;
	ALPHA = mix(.55,1.,smoothstep(0.,2.2,dz));
}
