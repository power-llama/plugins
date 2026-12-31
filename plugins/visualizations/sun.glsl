// The spectrum around a circle, whose rays spread.

float fade() { return 0.965; }

vec2 origin(vec2 p) {
    float angle = atan(p.y, p.x);
    float bend = 0.01 * sin(angle * 3.0 + travel);
    return turn(bend) * p * (0.98 - 0.012 * pulse);
}

vec3 paint(vec2 p) {
    float away = length(p);
    float angle = atan(p.y, p.x) / (2.0 * PI) + travel * 0.02;
    // Both halves are the same, so that the ends meet.
    float x = abs(fract(angle) - 0.5) * 2.0;
    float count = 48.0;
    float ray = (floor(x * count) + 0.5) / count;
    float strength = level(ray);
    float radius = 0.22 + 0.06 * bass;
    float end = radius + 0.55 * strength * strength;
    float edge = abs(fract(x * count) - 0.5);
    float light = smoothstep(0.38, 0.28, edge) * step(radius, away) * smoothstep(end, end - 0.03, away);
    float disc = glow(away - radius, 3.0 * line);
    return color(ray * 0.7 + travel * 0.05) * light * 0.55 * strength
        + color(0.1 + travel * 0.05) * disc * 0.5;
}
