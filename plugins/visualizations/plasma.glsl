// Slow clouds, that the sound stirs.

float fade() { return 0.93; }

vec2 origin(vec2 p) {
    float speed = 0.004 + 0.006 * bass;
    vec2 current = vec2(
        noise(p * 2.0 + travel * 0.2) - 0.5,
        noise(p * 2.0 - travel * 0.2 + 17.0) - 0.5);
    return p + current * speed * 4.0;
}

vec3 paint(vec2 p) {
    vec2 q = p * 1.3;
    float t = travel * 0.35;
    q += 0.6 * vec2(sin(q.y * 1.7 + t), cos(q.x * 1.5 - t * 0.8));
    q += 0.35 * vec2(sin(q.y * 3.1 - t * 1.3), cos(q.x * 2.7 + t));
    float height = sin(q.x * 2.0 + t) + sin(q.y * 2.3 - t) + sin(length(q) * 3.0 - t * 2.0);
    // Bright veins between the clouds.
    float vein = glow(height * 0.25, 0.05 + 0.03 * mids);
    float light = 0.02 + 0.13 * vein * (0.5 + 0.5 * mids) * (1.0 + pulse);
    return color(height * 0.18 + 0.1 * length(p)) * light;
}
