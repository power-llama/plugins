// Arms that turn, one for each part of the spectrum.

float fade() { return 0.972; }

vec2 origin(vec2 p) {
    float away = length(p);
    return turn(-0.03 / (0.4 + away) - 0.02 * pulse) * p * (0.988 - 0.006 * bass);
}

vec3 paint(vec2 p) {
    float away = length(p);
    float angle = atan(p.y, p.x) / (2.0 * PI);
    float arms = 5.0;
    float turned = angle * arms + log(away + 0.02) * 1.2 - travel * 0.5;
    float arm = abs(fract(turned) - 0.5) * 2.0;
    float strength = level(clamp(away * 0.75, 0.0, 1.0));
    float light = smoothstep(0.95 - 0.35 * strength, 1.0, arm) * strength * strength;
    light *= smoothstep(0.03, 0.12, away);
    return color(away * 0.5 + floor(turned) / arms) * light * 0.85;
}
