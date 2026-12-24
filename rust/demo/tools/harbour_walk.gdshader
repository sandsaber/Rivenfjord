shader_type spatial;
// UV.x identifies a rigid part. Model space is metres, facing +Z.
uniform float seconds;
uniform bool walking = true;

mat2 turn(float a) {
	float c = cos(a), s = sin(a);
	return mat2(vec2(c,s),vec2(-s,c));
}

void vertex() {
	// TownArt authors vertex colours in sRGB, matching the houses.
	COLOR.rgb = mix(COLOR.rgb/12.92, pow((COLOR.rgb+0.055)/1.055,vec3(2.4)),
		step(vec3(0.04045),COLOR.rgb));
	int part = int(round(UV.x));
	// Optional destination colours for the evacuation study only.
	if (INSTANCE_CUSTOM.w > 1.5 && (part==0 || part==4 || part==5)) {
		vec3 dye = INSTANCE_CUSTOM.w<2.5 ? vec3(.79,.09,.04) :
			(INSTANCE_CUSTOM.w<3.5 ? vec3(.025,.25,.42) : vec3(.9,.49,.038));
		COLOR.rgb = dye*(.61+COLOR.r*.43);
	}
	float side = UV.y;
	float cycle = seconds * INSTANCE_CUSTOM.x + INSTANCE_CUSTOM.y;
	float phase = fract(cycle + (side < 0.0 ? 0.5 : 0.0));
	float wave = cos(TAU * phase);
	float bob = -0.055 - 0.022*cos(2.0*TAU*cycle);
	if (walking) {
		if (part >= 1 && part <= 3) {
			// Hold the boot still against a 1.2 m stride, then lift it on return.
			float swing = clamp(2.0*phase-1.0,0.0,1.0);
			float lift = sin(PI*swing);
			float z = phase<0.5 ? 0.30-1.20*phase : mix(-0.30,0.30,smoothstep(0.0,1.0,swing));
			vec2 hip = vec2(0.96+bob,0.0);
			vec2 ankle = vec2(0.14+0.145*lift,z);
			vec2 delta = ankle-hip;
			float line = atan(-delta.y,-delta.x);
			float bend = acos(clamp(length(delta)/0.82,0.0,1.0));
			mat2 thigh = turn(line-bend);
			vec2 knee = hip + thigh*vec2(-0.41,0.0);
			mat2 joint = part==1 ? thigh : turn(line+bend);
			vec2 origin = part==1 ? hip : knee;
			if (part==3) {
				joint = turn(-0.23*sin(TAU*swing));
				origin = ankle;
			}
			VERTEX.yz = origin + joint*(VERTEX.yz-vec2(0.96-0.41*float(part-1),0.0));
			NORMAL.yz = joint*NORMAL.yz;
		} else {
			if (part==4 || part==5) {
				// Arms oppose the legs, with an independent elbow below the sleeve.
				mat2 shoulder = turn(0.42*wave);
				mat2 elbow = turn(-0.31+0.12*wave);
				if (part==5) {
					VERTEX.yz = vec2(1.11,0.0)+elbow*(VERTEX.yz-vec2(1.11,0.0));
					NORMAL.yz = elbow*NORMAL.yz;
				}
				VERTEX.yz = vec2(1.41,0.0)+shoulder*(VERTEX.yz-vec2(1.41,0.0));
				NORMAL.yz = shoulder*NORMAL.yz;
			}
			float yaw = part==6 ? 0.18*sin(seconds*1.6+INSTANCE_CUSTOM.z) : 0.105*cos(TAU*cycle);
			VERTEX.xz = turn(yaw)*VERTEX.xz;
			NORMAL.xz = turn(yaw)*NORMAL.xz;
			VERTEX.y += bob;
		}
	}
}

void fragment() {
	ALBEDO = COLOR.rgb;
	ROUGHNESS = 0.86;
}
