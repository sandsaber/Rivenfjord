shader_type sky;
uniform sampler2D grain : repeat_enable, filter_linear;
void sky() {
	vec3 d = EYEDIR;
	vec3 s = normalize(vec3(.42,.34,-1.0));
	float sun = max(dot(d,s),0.);
	float altitude = max(d.y,0.);
	vec3 col = mix(vec3(.62,.72,.72), vec3(.065,.35,.63),smoothstep(0.,.42,altitude));
	col = mix(col,vec3(.045,.21,.53),smoothstep(.23,1.,altitude));
	vec2 uv = d.xz / (altitude+.085);
	vec2 coord = uv*vec2(.088,.13) + vec2(.0,.13);
	float cover = texture(grain,coord).r*.68 + texture(grain,coord*2.7).r*.22 + texture(grain,coord*6.7).r*.1;
	float cloud = smoothstep(.52,.56,cover)*smoothstep(.015,.16,altitude);
	vec3 shade = mix(vec3(.77,.74,.72),vec3(1.21,1.17,1.07),smoothstep(.54,.65,cover));
	col = mix(col,shade,cloud*.86);
	col += vec3(1.0,.63,.24)*(.28*pow(sun,8.)+.7*pow(sun,130.));
	col += vec3(2.6,2.,1.1)*smoothstep(.9986,.9989,sun);
	COLOR = col;
}
