// Only the group experiment uses these modes. Mode 1 runs the pair oracle.
const uint INDIVIDUAL = 2u, GROUPED = 3u, DUST = 4u;
const float JOINED = -64.0; // Outside the spin range of a loose shard.

uint release_tick(uint i) {
    return pairs < INDIVIDUAL ? 0u : (i/(count/sites)%2u)*36u;
}

bool joined(uint i) {
    return pairs >= GROUPED && (tick == release_tick(i) || src[i].velocity.w == JOINED);
}

// One proxy at the centre of four wedges. Only the leader enters the grid.
vec3 centre(uint i, float pitch) {
    vec3 p = src[i].position.xyz;
    if (joined(i)) p.z += pitch*(2.0/3.0);
    return p;
}

void store_group(uint i, vec3 shift, vec3 v, bool split) {
    for (uint j=i; j<i+4u; j++) {
        Fragment child = src[j];
        child.position.xyz += shift;
        child.velocity = vec4(v,split ? (random01(j+13u)-0.5)*12.0 : JOINED);
        dst[j] = child;
        publish(j,child,float(pitch_mm)*0.001);
    }
}
