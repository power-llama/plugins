// Stars that come closer, faster on the beats.

float fade() { return 0.9; }

vec2 origin(vec2 p) {
    return turn(0.002 * sin(travel * 0.3)) * p * (0.985 - 0.015 * pulse);
}

vec3 paint(vec2 p) {
    vec3 light = vec3(0.0);
    p = turn(travel * 0.03) * p;
    for (int i = 0; i < 6; i++) {
        float layer = float(i);
        float near = fract(layer / 6.0 + travel * 0.12);
        // Each time a layer comes back, it has other stars.
        float round_trip = floor(layer / 6.0 + travel * 0.12);
        vec2 q = p * mix(9.0, 0.6, near) + layer * 31.7 + round_trip * 7.3;
        vec2 cell = floor(q);
        vec2 place = vec2(hash(cell), hash(cell + 5.1)) * 0.7 + 0.15;
        float size = 0.012 + 0.02 * near;
        float star = glow(length(fract(q) - place), size) * step(0.45, hash(cell + 9.7));
        star *= smoothstep(0.45, 0.1, length(fract(q) - place));
        float shown = smoothstep(0.0, 0.3, near) * smoothstep(1.0, 0.85, near);
        light += mix(vec3(1.0), color(hash(cell + 3.3)), 0.6) * star * shown;
    }
    // A cloud behind them.
    float cloud = noise(p * 1.5 + travel * 0.05) * noise(p * 3.1 - travel * 0.07);
    light += color(cloud + 0.3) * cloud * 0.035 * (0.4 + bass);
    return light * (0.7 + 0.3 * trebles);
}
