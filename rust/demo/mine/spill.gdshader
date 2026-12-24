shader_type spatial;
render_mode cull_disabled;
uniform float seconds;
uniform float head;
uniform float tail;
varying vec2 source;

void vertex() {
	source = VERTEX.xy;
	float t = UV.y;
	float y = VERTEX.y;
	float h = max(0.,min(head,y)-tail);
	float speed = sqrt(19.62*max(0.,head-max(y,tail)));
	float flutter = sin(t*26.-seconds*12.+VERTEX.x*19.+y*4.);
	VERTEX.z = -.08+t*(.21+speed*.65*sqrt(h/4.905));
	VERTEX.y = y-h*t*t+.052*t*flutter;
	VERTEX.x += .048*t*sin(t*19.-seconds*15.+y*7.);
}

void fragment() {
	if(tail>=head || UV.x<tail || UV.x>head) discard;
	float s = UV.y;
	float line = sin(source.x*43.+sin(source.x*27.+s*14.-seconds*6.));
	float broken = sin(s*29.-seconds*14.+UV.x*3.+source.x*11.+line*2.);
	float spray = .4*smoothstep(.71,1.,s)+.3*smoothstep(.63,1.,line*broken);
	ALBEDO = mix(vec3(.009,.12,.19),vec3(.35,.65,.76),spray);
	EMISSION = vec3(.008,.08,.13)+spray*vec3(.11,.23,.27);
	ROUGHNESS = .48;
	SPECULAR = .19;
}
