// The spectrum burns at the bottom.

float fade() { return 0.965; }

vec2 origin(vec2 p) {
    float height = p.y * 0.5 + 0.5;
    vec2 q = vec2(p.x * 3.0, p.y * 2.0 - travel * 2.2);
    float side = noise(q) + 0.5 * noise(q * 2.3 + 9.0) - 0.75;
    return p + vec2(side * 0.03 * (0.3 + height), -0.014 - 0.008 * bass);
}

vec3 paint(vec2 p) {
    float x = abs(p.x) / aspect;
    float strength = level(x);
    float top = -0.95 + 0.4 * strength * strength;
    float light = smoothstep(top, top - 0.15, p.y) * strength;
    // Tongues, not a wall.
    float tongue = noise(vec2(p.x * 7.0, travel * 3.0)) * noise(vec2(p.x * 17.0 + 5.0, travel * 5.0));
    light *= 0.1 + 1.6 * tongue;
    // Red first, and yellow only where light adds up.
    vec3 fire = vec3(0.55, 0.13, 0.012);
    // Now and then, flames of another color.
    vec3 other = color(x * 0.3);
    fire = mix(fire, other * other * 0.4, smoothstep(0.6, 1.0, sin(time * 0.09)));
    vec2 cell = floor(p / line * 0.35);
    float spark = step(0.9994 - 0.0004 * trebles, hash(cell + fract(time) * 91.0));
    return fire * light * 0.55 + fire * 1.6 * spark * smoothstep(0.2, -1.0, p.y) * min(mids, 1.0);
}
