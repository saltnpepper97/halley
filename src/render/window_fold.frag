// Halley's own `unfold` and `fold`: the window opens from a line across its
// middle, or closes into one. Its contents stay where they are.

vec4 folded(vec2 at, vec2 size, float shown) {
    if (at.x < 0.0 || at.y < 0.0 || at.x >= 1.0 || at.y >= 1.0)
        return vec4(0.0);
    float pixel = 1.0 / max(size.y, 1.0);
    float reach = max(0.5 * shown, pixel);
    float edge = 1.0 - smoothstep(reach - pixel, reach, abs(at.y - 0.5));
    // Nothing is cut off once it is open.
    edge = max(edge, step(1.0, shown));
    vec4 color = texture2D(tex, at * halley_tex_scale + halley_tex_offset);
    return color * edge * smoothstep(0.0, 0.12, shown);
}

vec4 open_color(vec3 coords_geo, vec3 size_geo) {
    return folded(coords_geo.xy, size_geo.xy, halley_clamped_progress);
}

vec4 close_color(vec3 coords_geo, vec3 size_geo) {
    return folded(coords_geo.xy, size_geo.xy, 1.0 - halley_clamped_progress);
}
