// Two waves, one for each side, over pale stars. Only their slow part is drawn: pure lines, even when the
// music is full of details.

// Short trails: longer ones would turn the stars into a fog.
float fade() { return 0.945; }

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
    // Each point of the sound, without leaving any out: the lines would have teeth.
    float point = 1.0 / float(textureSize(sound, 0).x);
    for (int i = -20; i <= 20; i++) {
        float away = float(i) / 8.0;
        float weight = exp(-0.5 * away * away);
        sum += sides(x + float(i) * point) * weight;
        weights += weight;
    }
    // What is left is lower: raise it.
    return sum / weights * 1.3;
}

// Almost white and weak, for the lines to stay the only colors.
vec3 stars(vec2 p) {
    vec3 light = vec3(0.0);
    p = turn(travel * 0.015) * p;
    for (int i = 0; i < 5; i++) {
        float trip = float(i) / 5.0 + travel * 0.05;
        float near = fract(trip);
        // Each time a layer comes back, it has other stars.
        vec2 q = p * mix(8.0, 1.2, near) + float(i) * 31.7 + floor(trip) * 7.3;
        vec2 cell = floor(q);
        vec2 place = vec2(hash(cell), hash(cell + 5.1)) * 0.7 + 0.15;
        float away = length(fract(q) - place);
        float star = glow(away, 0.012 + 0.012 * near) * step(0.5, hash(cell + 9.7));
        star *= smoothstep(0.4, 0.05, away);
        float shown = smoothstep(0.0, 0.3, near) * smoothstep(1.0, 0.8, near);
        light += mix(vec3(1.0), color(hash(cell + 3.3)), 0.2) * star * shown;
    }
    return light * (0.16 + 0.1 * pulse);
}

vec3 paint(vec2 p) {
    float x = p.x / aspect * 0.5 + 0.5;
    vec2 both = smooth_sides(x);
    // They cross one another.
    float gap = 0.18 * sin(travel * 0.37);
    float ends = smoothstep(0.0, 0.15, x) * smoothstep(1.0, 0.85, x);
    float left = glow(p.y - gap - 0.6 * both.x * ends, 2.2 * line);
    float right = glow(p.y + gap - 0.6 * both.y * ends, 2.2 * line);
    // Nothing behind the lines themselves.
    float free = 1.0 - clamp(2.0 * (left + right), 0.0, 1.0);
    return stars(p) * free
        + color(x * 0.5 + travel * 0.05) * left * 0.8
        + color(x * 0.5 + 0.45 + travel * 0.05) * right * 0.8;
}
