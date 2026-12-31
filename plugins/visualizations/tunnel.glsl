// A ring of sound that moves away in all directions.

float fade() { return 0.972; }

vec2 origin(vec2 p) {
    vec2 center = 0.25 * vec2(sin(travel * 0.31), cos(travel * 0.23));
    float zoom = 0.978 - 0.012 * pulse;
    return center + turn(0.012 * sin(travel * 0.2)) * (p - center) * zoom;
}

vec3 paint(vec2 p) {
    p -= 0.25 * vec2(sin(travel * 0.31), cos(travel * 0.23));
    float angle = atan(p.y, p.x) / (2.0 * PI) + 0.5;
    float radius = 0.28 + 0.08 * bass + 0.35 * ring(angle);
    float light = glow(length(p) - radius, 2.5 * line);
    return color(angle * 2.0 + travel * 0.1) * light * 0.9;
}
