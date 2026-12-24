shader_type spatial;
render_mode unshaded, cull_disabled, depth_draw_never, shadows_disabled;
varying float mist;
varying float brightness;
varying float curtain;

void vertex() {
	vec3 v = mat3(VIEW_MATRIX)*mat3(MODEL_MATRIX)*INSTANCE_CUSTOM.xyz;
	vec2 axis = normalize(v.xy+vec2(.0001));
	vec2 cross_axis = vec2(axis.y,-axis.x);
	mist = step(2.5,INSTANCE_CUSTOM.w);
	curtain = float(INSTANCE_CUSTOM.w==1.);
	float w = mix(.016+curtain*.006,.011,mist)*(.62+.52*fract(float(INSTANCE_ID)*.419));
	float l = w+min(.105,.014*length(v.xy));
	vec2 shift = VERTEX.x*w*cross_axis+VERTEX.y*l*axis;
	vec4 centre = MODELVIEW_MATRIX[3];
	centre.xy += shift;
	POSITION = PROJECTION_MATRIX*centre;
	brightness = .66+.32*fract(float(INSTANCE_ID)*.618);
}

void fragment() {
	vec2 p = UV*2.-1.;
	float disk = 1.-dot(p,p);
	if(disk<=0.) discard;
	ALBEDO = mix(vec3(.04,.39,.61),vec3(.76,.97,1.),.44+mist*.56-curtain*.23)*brightness;
	ALPHA = smoothstep(0.,.92,disk)*(.74-.32*curtain);
}
