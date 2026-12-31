// Slices of the picture that mirror one another.

float fade() { return 0.972; }

vec2 fold(vec2 p) {
    float slice = PI / 3.0;
    float angle = atan(p.y, p.x);
    angle = abs(mod(angle, 2.0 * slice) - slice);
    return length(p) * vec2(cos(angle), sin(angle));
}

vec2 origin(vec2 p) {
    return turn(0.006) * p * (0.977 - 0.012 * sin(length(p) * 4.0 - travel) - 0.01 * pulse);
}

vec3 paint(vec2 p) {
    vec2 q = turn(travel * 0.15) * fold(turn(travel * 0.05) * p);
    q.x -= 0.6 + 0.3 * sin(travel * 0.4);
    float x = q.x * 0.45 + 0.5;
    float inside = smoothstep(0.0, 0.1, x) * smoothstep(1.0, 0.9, x);
    float light = glow(q.y - 0.5 * wave(clamp(x, 0.0, 1.0)), 2.5 * line) * inside;
    float dot_light = glow(length(q - vec2(0.0, 0.25)) - 0.06 * bass, 3.0 * line);
    return color(length(p) * 0.6 - travel * 0.1) * light
        + color(length(p) * 0.6 + 0.4) * dot_light * 0.6 * pulse;
}
