// Two waves, one for each side, on moving water. Only their slow part is drawn: pure lines, even when the
// music is full of details.

float fade() { return 0.976; }

vec2 origin(vec2 p) {
    float away = length(p) + 0.001;
    float ripple = sin(away * 11.0 - travel * 4.0) * (0.004 + 0.008 * pulse);
    vec2 q = p + p / away * ripple;
    return q * vec2(0.998, 0.982 - 0.004 * bass);
}

// The mean of the sound around `x`, where what is near counts more.
vec2 smooth_sides(float x) {
    vec2 sum = vec2(0.0);
    float weights = 0.0;
    for (int i = -8; i <= 8; i++) {
        float away = float(i) / 8.0 * 2.5;
        float weight = exp(-0.5 * away * away);
        sum += sides(x + away * 0.016) * weight;
        weights += weight;
    }
    // What is left is lower: raise it.
    return sum / weights * 1.3;
}

vec3 paint(vec2 p) {
    float x = p.x / aspect * 0.5 + 0.5;
    vec2 both = smooth_sides(x);
    // They cross one another.
    float gap = 0.18 * sin(travel * 0.37);
    float ends = smoothstep(0.0, 0.15, x) * smoothstep(1.0, 0.85, x);
    float left = glow(p.y - gap - 0.6 * both.x * ends, 2.2 * line);
    float right = glow(p.y + gap - 0.6 * both.y * ends, 2.2 * line);
    return color(x * 0.5 + travel * 0.05) * left * 0.8
        + color(x * 0.5 + 0.45 + travel * 0.05) * right * 0.8;
}
