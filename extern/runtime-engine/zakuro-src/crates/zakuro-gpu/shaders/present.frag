#version 450
// compiled twice, as is and w/ STEREO defined, which draws the top screen's two pictures in one for 3D
//   glslc present.frag -o present.frag.spv
//   glslc -DSTEREO present.frag -o present_stereo.frag.spv
layout(location = 0) in vec2 uv;
layout(location = 0) out vec4 colour;
layout(set = 0, binding = 0) uniform sampler2D screen;
#ifdef STEREO
layout(set = 0, binding = 1) uniform sampler2D right_eye;
#endif
// where the screen lies in the image, its corner and size as texture coords,
// then the corners inset by half a texel, which samples stay inside so filtering takes nothing from around it
// the whole image when it holds just the screen
// then how a screen drawn bigger than its pixels gets filtered, 0 smooth, 1 pixels, 2 sharp
layout(push_constant) uniform Crop {
    layout(offset = 16) vec4 area;
    vec4 bounds;
    int mode;
#ifdef STEREO
    // how the eyes are shown, 1 in red and cyan, 2 on alternate rows, if they swap, then where the right eye's picture lies
    int stereo;
    int swap;
    int unused;
    vec4 right_area;
    vec4 right_bounds;
#else
    // single-screen fusion controls: opacity (1.0 = opaque), chroma_key (1.0 = smart dark transparency for HUD)
    float opacity;
    float chroma_key;
#endif
} crop;

// a screen drawn bigger than the window shows it gets averaged over every texel a window pixel covers,
// smoothing its edges like drawing at a higher res should
// one drawn smaller gets filtered as asked
// a bit over a texel a pixel still counts as one, at 1 to 1 the derivatives land on either side of it
vec3 shown(sampler2D image, vec4 area, vec4 bounds) {
    vec2 at = area.xy + uv * area.zw;
    vec2 size = vec2(textureSize(image, 0));
    vec2 covered = fwidth(at) * size;
    if (max(covered.x, covered.y) <= 1.001) {
        vec2 texel = at * size;
        if (crop.mode == 1) {
            // the nearest texel, its middle sampled
            at = (floor(texel) + 0.5) / size;
        } else if (crop.mode == 2) {
            // bilinear between texel centers, its blend squeezed into the one window pixel each texel's edge falls in, at any scale
            vec2 scale = 1.0 / max(covered, vec2(1e-6));
            vec2 centred = texel - 0.5;
            vec2 blend = clamp((fract(centred) - 0.5) * scale + 0.5, 0.0, 1.0);
            at = (floor(centred) + 0.5 + blend) / size;
        }
        return texture(image, clamp(at, bounds.xy, bounds.zw)).rgb;
    }
    // each sample is bilinear, so it already averages its four texels
    ivec2 taps = ivec2(clamp(ceil(covered), 1.0, 4.0));
    vec3 sum = vec3(0.0);
    for (int y = 0; y < taps.y; y++) {
        for (int x = 0; x < taps.x; x++) {
            vec2 offset = ((vec2(x, y) + 0.5) / vec2(taps) - 0.5) * covered / size;
            sum += texture(image, clamp(at + offset, bounds.xy, bounds.zw)).rgb;
        }
    }
    return sum / float(taps.x * taps.y);
}

void main() {
#ifdef STEREO
    vec3 left = shown(screen, crop.area, crop.bounds);
    vec3 right = shown(right_eye, crop.right_area, crop.right_bounds);
    if (crop.swap != 0) {
        vec3 other = left;
        left = right;
        right = other;
    }
    if (crop.stereo == 1) {
        // Dubois' red and cyan projection, least squares over what the glasses let thru, less ghosting than the plain split
        vec3 red = vec3(dot(left, vec3(0.437, 0.449, 0.164)), dot(left, vec3(-0.062, -0.062, -0.024)), dot(left, vec3(-0.048, -0.050, -0.017)));
        vec3 cyan = vec3(dot(right, vec3(-0.011, -0.032, -0.007)), dot(right, vec3(0.377, 0.761, 0.009)), dot(right, vec3(-0.026, -0.093, 1.234)));
        colour = vec4(clamp(red + cyan, 0.0, 1.0), 1.0);
    } else {
        // window rows from the top, even ones the left eye's
        colour = vec4((int(gl_FragCoord.y) & 1) == 0 ? left : right, 1.0);
    }
#else
    vec3 rgb = shown(screen, crop.area, crop.bounds);
    float alpha = 1.0;
    if (crop.opacity < 0.999 || crop.chroma_key > 0.5) {
        if (crop.chroma_key > 3.5) {
            // Custom PC framed panels (Combat / Items / Digivice): already gated by 64x48 debounced BottomMode
            // and wrapped cleanly by the native original-texture Digivice frame -> crisp, zero pixel holes!
            alpha = clamp(max(crop.opacity, 0.94), 0.0, 1.0);
        } else if (crop.chroma_key > 1.5) {
            // Custom PC Exploration Mini-Radar (key_mode = 2.0): already gated by debounced BottomMode::Exploration
            vec2 edge = min(uv, vec2(1.0) - uv);
            float border = step(min(edge.x, edge.y), 0.010);
            rgb = mix(rgb, vec3(0.35, 0.85, 1.0), border * 0.55);
            alpha = max(min(crop.opacity, 0.82), border * 0.90);
        } else if (crop.chroma_key > 0.5) {
            // Whole-screen 5x5 anti-empty/dialogue detector for SmartFull / Other / WidgetsSplit
            float ui_hits = 0.0;
            for (int sy = 0; sy < 5; sy++) {
                for (int sx = 0; sx < 5; sx++) {
                    vec2 su = (vec2(float(sx), float(sy)) + 0.5) / 5.0;
                    vec2 sat = mix(crop.bounds.xy, crop.bounds.zw, su);
                    vec3 s = texture(screen, sat).rgb;
                    float smax = max(s.r, max(s.g, s.b));
                    bool is_black = smax < 0.06;
                    bool is_blue_bg = (s.b - s.r) > 0.11 && (s.b - s.g) > 0.025 && s.r <= s.g + 0.08;
                    if (!is_black && !is_blue_bg) {
                        ui_hits += 1.0;
                    }
                }
            }
            float has_ui = smoothstep(2.0, 4.0, ui_hits);
            vec2 edge = min(uv, vec2(1.0) - uv);
            float border = step(min(edge.x, edge.y), 0.008);
            rgb = mix(rgb, vec3(0.70, 0.84, 1.0), border * 0.45);
            alpha = has_ui * max(crop.opacity, border * 0.92);
        } else {
            // Solid/focused menu overlay (MergedFocus or auto-hide disabled)
            vec2 edge = min(uv, vec2(1.0) - uv);
            float border = step(min(edge.x, edge.y), 0.008);
            alpha = crop.opacity;
            rgb = mix(rgb, vec3(0.85, 0.90, 1.0), border * 0.40);
            alpha = max(alpha, border * 0.98);
        }
    }
    colour = vec4(rgb, alpha);
#endif
}
