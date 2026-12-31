// Two waves, one for each side, on moving water.

float fade() { return 0.976; }

vec2 origin(vec2 p) {
    float away = length(p) + 0.001;
    float ripple = sin(away * 11.0 - travel * 4.0) * (0.004 + 0.008 * pulse);
    vec2 q = p + p / away * ripple;
    return q * vec2(0.998, 0.982 - 0.004 * bass);
}

vec3 paint(vec2 p) {
    float x = p.x / aspect * 0.5 + 0.5;
    vec2 both = sides(x);
    // They cross one another.
    float gap = 0.18 * sin(travel * 0.37);
    float ends = smoothstep(0.0, 0.15, x) * smoothstep(1.0, 0.85, x);
    float left = glow(p.y - gap - 0.6 * both.x * ends, 2.2 * line);
    float right = glow(p.y + gap - 0.6 * both.y * ends, 2.2 * line);
    return color(x * 0.5 + travel * 0.05) * left * 0.8
        + color(x * 0.5 + 0.45 + travel * 0.05) * right * 0.8;
}
