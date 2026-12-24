// The glass of the console: phosphor that fades slowly, bloom, a curved tube, scanlines, and
// whatever the game does to it.
//
// This is the only source. The build script turns it into Metal for macOS and HLSL for Windows, and
// Linux takes it as it is. `src/crt.rs` fills in the parameters.

struct Params {
    size: vec2<f32>,
    time: f32,
    // Device pixels in a logical one.
    scale: f32,
    // 1 for the whole effect, less for a calm picture.
    amount: f32,
    // 0 is off, 1 is on, and in between the tube warms up.
    power: f32,
    glitch: f32,
    // How far the colors come apart.
    shift: f32,
    // A red edge.
    danger: f32,
    // Slow motion.
    slow: f32,
    rush: f32,
    // 1 on the beat, falling to 0.
    beat: f32,
    // Left, top, right, bottom.
    map: vec4<f32>,
    // The color of the phosphor, and how much of it.
    tint: vec4<f32>,
    // Place, age from 0 to 1, strength.
    waves: array<vec4<f32>, 6>,
    paused: f32,
    // A green breath when points are safe.
    cheer: f32,
    // How thick the casing around the tube is, and how much thicker below it. 0 for none.
    casing: f32,
    chin: f32,
    // Where a replay closes in, how far from 0 to 1, and how much it looks like tape.
    zoom: vec4<f32>,
    // The color of the casing, and how far you can look into it.
    plastic: vec4<f32>,
    rest: array<vec4<f32>, 2>,
}

@group(0) @binding(0) var<uniform> p: Params;
@group(0) @binding(1) var<uniform> along: vec4<f32>;
@group(0) @binding(2) var linear_clamp: sampler;
@group(0) @binding(3) var texture_a: texture_2d<f32>;
@group(0) @binding(4) var texture_b: texture_2d<f32>;
@group(0) @binding(5) var texture_c: texture_2d<f32>;
@group(0) @binding(6) var texture_d: texture_2d<f32>;

struct Varyings {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn post_vertex(@builtin(vertex_index) index: u32) -> Varyings {
    let corner = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    var out: Varyings;
    out.position = vec4<f32>(corner * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0), 0.0, 1.0);
    out.uv = corner;
    return out;
}

fn hash(place: vec2<f32>) -> f32 {
    var q = fract(place * vec2<f32>(123.34, 456.21));
    q += dot(q, q + 45.32);
    return fract(q.x * q.y);
}

fn luma(color: vec3<f32>) -> f32 {
    return dot(color, vec3<f32>(0.299, 0.587, 0.114));
}

fn highest(color: vec3<f32>) -> f32 {
    return max(color.r, max(color.g, color.b));
}

fn lowest(color: vec3<f32>) -> f32 {
    return min(color.r, min(color.g, color.b));
}

@fragment
fn post_persist(in: Varyings) -> @location(0) vec4<f32> {
    let now = textureSampleLevel(texture_a, linear_clamp, in.uv, 0.0).rgb;
    let last = textureSampleLevel(texture_b, linear_clamp, in.uv, 0.0).rgb;
    // Blue phosphor dies first. Slow motion keeps it alight for longer.
    let keep = mix(vec3<f32>(0.86, 0.84, 0.80), vec3<f32>(0.94), p.slow * 0.8);
    let before = max(last * keep - 0.006, vec3<f32>(0.0));
    return vec4<f32>(max(now, before), 1.0);
}

@fragment
fn post_bright(in: Varyings) -> @location(0) vec4<f32> {
    let pixel = 1.0 / p.size;
    var sum = textureSampleLevel(texture_a, linear_clamp, in.uv + vec2<f32>(-1.0, -1.0) * pixel, 0.0).rgb;
    sum += textureSampleLevel(texture_a, linear_clamp, in.uv + vec2<f32>(1.0, -1.0) * pixel, 0.0).rgb;
    sum += textureSampleLevel(texture_a, linear_clamp, in.uv + vec2<f32>(-1.0, 1.0) * pixel, 0.0).rgb;
    sum += textureSampleLevel(texture_a, linear_clamp, in.uv + vec2<f32>(1.0, 1.0) * pixel, 0.0).rgb;
    sum *= 0.25;
    // Color glows more than paper does, or large white areas would drown the text on them.
    let high = highest(sum);
    let color = (high - lowest(sum)) / max(high, 0.001);
    return vec4<f32>(sum * smoothstep(0.12, 0.7, high) * mix(0.42, 1.25, color), 1.0);
}

@fragment
fn post_blur(in: Varyings) -> @location(0) vec4<f32> {
    let pixel = along.xy / vec2<f32>(textureDimensions(texture_a));
    var sum = textureSampleLevel(texture_a, linear_clamp, in.uv, 0.0).rgb * 0.227;
    let near = pixel * 1.3846;
    let far = pixel * 3.2308;
    sum += textureSampleLevel(texture_a, linear_clamp, in.uv + near, 0.0).rgb * 0.3162;
    sum += textureSampleLevel(texture_a, linear_clamp, in.uv - near, 0.0).rgb * 0.3162;
    sum += textureSampleLevel(texture_a, linear_clamp, in.uv + far, 0.0).rgb * 0.0703;
    sum += textureSampleLevel(texture_a, linear_clamp, in.uv - far, 0.0).rgb * 0.0703;
    return vec4<f32>(sum, 1.0);
}

struct Push {
    // Where the picture moves to, and how hard it is pushed.
    move_by: vec2<f32>,
    force: f32,
}

// A shock wave pushes the picture away from where something blew up.
fn push(at: vec2<f32>, wave: vec4<f32>) -> Push {
    var out: Push;
    let away = at - wave.xy;
    let distance = max(length(away), 1.0);
    let radius = wave.z * 460.0 * p.scale * (1.6 - 0.6 * wave.z);
    let width = (16.0 + 40.0 * wave.z) * p.scale;
    let front = (distance - radius) / width;
    out.force = exp(-front * front) * (1.0 - wave.z) * wave.w;
    out.move_by = away / distance * out.force * 26.0 * p.scale / p.size;
    return out;
}

// Whether a place is on the glass, where the sides are at 1.
fn on_glass(c: vec2<f32>) -> f32 {
    let edge = abs(c);
    let corner = max(edge - 0.965, vec2<f32>(0.0)) / 0.035;
    return (1.0 - smoothstep(0.92, 1.0, length(corner))) * step(max(edge.x, edge.y), 1.0);
}

@fragment
fn post_composite(in: Varyings) -> @location(0) vec4<f32> {
    let pixel = in.position.xy;
    let t = p.time;

    // The tube, which bulges.
    let low = vec2<f32>(p.casing) / p.size;
    let high_side = 1.0 - vec2<f32>(p.casing, p.casing + p.chin) / p.size;
    let center = (low + high_side) * 0.5;
    let half_size = (high_side - low) * 0.5;
    var c = (in.uv - center) / half_size;
    c += c * (c.yx * c.yx) * vec2<f32>(0.020, 0.028) * p.amount;
    let glass = c;

    // Switching on: a dot, a line, and then a picture.
    let across = smoothstep(0.0, 0.35, p.power);
    let down = smoothstep(0.3, 1.0, p.power);
    c /= vec2<f32>(max(across, 0.002), max(down * down, 0.003));
    var uv = center + c * half_size;
    let inside = on_glass(c);

    let target_uv = p.zoom.xy / p.size;
    uv = target_uv + (uv - target_uv) / (1.0 + 0.7 * p.zoom.z);
    let at = uv * p.size;
    var ring = 0.0;
    var moved = vec2<f32>(0.0);
    for (var i = 0; i < 6; i++) {
        let pushed = push(at, p.waves[i]);
        moved += pushed.move_by;
        ring += pushed.force;
    }
    uv -= moved;

    // Slow motion breathes at the edges.
    let middle = (p.map.xy + p.map.zw) * 0.5 / p.size;
    let off = uv - middle;
    uv -= off * p.slow * 0.016 * dot(off, off) * (1.0 + 0.3 * sin(t * 5.0));

    // Rows jump when the signal is bad.
    let row = floor(uv.y * 90.0);
    let torn = step(1.0 - p.glitch * 0.55, hash(vec2<f32>(row, floor(t * 24.0))));
    uv.x += torn * (hash(vec2<f32>(row, floor(t * 31.0))) - 0.5) * 0.09 * p.glitch;
    uv.x += p.glitch * 0.004 * sin(uv.y * 40.0 + t * 60.0);
    let roll = fract(uv.y * 0.9 - t * 0.35);
    let tape = max(p.paused, p.zoom.w);
    let tracking = tape * smoothstep(0.90, 0.97, roll) * (1.0 - smoothstep(0.98, 1.0, roll));
    uv.x += tracking * (hash(vec2<f32>(floor(uv.y * 200.0), floor(t * 20.0))) - 0.5) * 0.03;

    // The three beams never quite meet.
    let out = uv - 0.5;
    let apart = 0.0009 * p.amount + 0.010 * p.shift + 0.0016 * p.slow + 0.02 * p.glitch * torn
        + 0.008 * ring;
    let fringe = out * dot(out, out) * 4.0 * apart + vec2<f32>(apart * 0.12, 0.0);
    var color = vec3<f32>(
        textureSampleLevel(texture_a, linear_clamp, uv + fringe, 0.0).r,
        textureSampleLevel(texture_a, linear_clamp, uv, 0.0).g,
        textureSampleLevel(texture_a, linear_clamp, uv - fringe, 0.0).b,
    );
    let trail = textureSampleLevel(texture_b, linear_clamp, uv, 0.0).rgb;
    color = max(color, trail * mix(0.55, 0.85, p.slow) * p.amount);

    // Black is never black on a tube.
    let vignette = 1.0 - 0.42 * p.amount * smoothstep(0.5, 1.55, length(c));
    color += mix(vec3<f32>(0.016, 0.018, 0.028), p.tint.rgb * 0.035, p.tint.a) * p.amount;

    // Colored phosphor tints what has no color of its own, so that runways keep theirs.
    let high = highest(color);
    let plain = 1.0 - smoothstep(0.1, 0.4, (high - lowest(color)) / max(high, 0.001));
    color = mix(color, p.tint.rgb * luma(color) * 1.25, p.tint.a * plain);

    let glow = textureSampleLevel(texture_c, linear_clamp, uv, 0.0).rgb;
    let halo = textureSampleLevel(texture_d, linear_clamp, uv, 0.0).rgb;
    let lift = 1.0 + 0.35 * p.beat * (0.35 + p.rush);
    // Inside a large bright area the glow would only wash out what is written there.
    let flood = 1.0 - 0.8 * smoothstep(0.12, 0.5, luma(halo));
    color += (glow * 0.34 + halo * 0.8 * lift) * flood * p.amount;

    // Scanlines are thinner where the beam is strong.
    let line = 0.5 + 0.5 * cos(pixel.y * 6.2831853 / (2.0 * max(p.scale, 1.0)));
    color *= 1.0 - p.amount * 0.36 * line * (1.0 - 0.65 * saturate(luma(color)));
    let stripe = u32(pixel.x) % 3u;
    let grille = vec3<f32>(vec3<u32>(stripe) == vec3<u32>(0u, 1u, 2u));
    color *= mix(vec3<f32>(1.0), 0.80 + 0.45 * grille, p.amount * 0.45);
    color *= 1.0 + 0.16 * p.amount;

    // A slow bar of light, a little flicker, and noise.
    color *= 1.0 + 0.035 * p.amount * smoothstep(0.75, 1.0, fract(in.uv.y * 0.6 - t * 0.09));
    color *= 1.0 - 0.012 * p.amount * step(0.5, fract(t * 29.0));
    let noise = hash(pixel + fract(t) * 991.0) - 0.5;
    color += noise * (0.022 * p.amount + 0.16 * p.glitch + 0.5 * tracking) + tracking * 0.08;

    // What the game feels like.
    let border = smoothstep(0.55, 1.35, length(c));
    color += vec3<f32>(1.0, 0.12, 0.16) * border * p.danger * 0.42;
    color += vec3<f32>(0.96, 0.35, 0.75) * border * p.rush * (0.10 + 0.22 * p.beat);
    color += vec3<f32>(0.15, 0.95, 0.6) * border * p.cheer * 0.45;
    color = mix(color, luma(color) * vec3<f32>(0.62, 0.86, 1.25), p.slow * 0.2);
    color += vec3<f32>(0.2, 0.55, 1.0) * border * p.slow * 0.26;
    color += vec3<f32>(1.0, 0.75, 0.6) * ring * 0.30;
    color *= mix(1.0, 0.72, p.paused);
    // Old tape: washed out, and a little warm.
    color = mix(color, luma(color) * vec3<f32>(1.12, 1.0, 0.9), p.zoom.w * 0.35);
    color += noise * 0.05 * p.zoom.w;

    // The beam is hot while the tube opens.
    color = mix(color, vec3<f32>(1.19, 1.33, 1.4), (1.0 - down) * across);
    color *= vignette * inside;

    // A window somewhere behind you, on the glass.
    let glare = (in.uv * 2.0 - 1.0 - vec2<f32>(-0.62, -0.95)) * vec2<f32>(0.8, 1.5);
    let sheen = 1.0 - smoothstep(0.0, 0.9, length(glare));
    color += vec3<f32>(0.55, 0.65, 0.85) * sheen * 0.030 * p.amount;
    // The rim catches the light of the picture.
    let rim = textureSampleLevel(texture_d, linear_clamp, clamp(uv, center - half_size * 0.94, center + half_size * 0.94), 0.0);
    color += (1.0 - inside) * p.amount * down * down * rim.rgb * 0.30;
    if p.casing <= 0.0 {
        return vec4<f32>(saturate(color), 1.0);
    }

    // The casing fills the window. The system cuts its corners off, about this round.
    let round = 16.0 * p.scale;
    let q = abs(pixel - p.size * 0.5) - p.size * 0.5 + round;
    let outside = length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - round;
    // Matte plastic with light from above, or clear plastic with a board of copper behind it.
    var plastic = p.plastic.rgb * mix(1.27, 0.72, in.uv.y);
    let clear = p.plastic.a;
    let below = step(high_side.y + 2.0 * p.scale / p.size.y, in.uv.y);
    let cell = floor(pixel / (4.0 * p.scale));
    let place = fract(pixel / (4.0 * p.scale));
    let part = hash(floor(cell / vec2<f32>(9.0, 5.0)) + 3.0);
    let lane = hash(vec2<f32>(floor(cell.y / 2.0), floor(cell.x / 14.0)));
    let trace = step(0.35, lane) * step(0.62, place.y) * step(fract(cell.y * 0.5), 0.25);
    let pad = step(0.93, hash(cell + 11.0)) * step(length(place - 0.5), 0.42);
    var board = vec3<f32>(0.02, 0.13, 0.10) + vec3<f32>(0.42, 0.28, 0.10) * max(trace * 0.7, pad);
    board = mix(board, vec3<f32>(0.03, 0.03, 0.035), step(0.72, part));
    // It is darker under what is written.
    plastic = mix(plastic, board * mix(0.75, 0.2, below) + plastic * 0.45, clear);
    plastic += (hash(floor(pixel)) - 0.5) * 0.014;
    let brim = smoothstep(-2.5 * p.scale, -0.5 * p.scale, outside);
    plastic += brim * mix(0.20, 0.02 + 0.16 * clear, in.uv.y);
    // It slopes down to the glass: dark above it, lit below it, and it reflects the picture.
    let past = (abs(glass) - 1.0) * half_size * p.size;
    let slope = 1.0 - saturate(max(past.x, past.y) / (9.0 * p.scale));
    let lit = smoothstep(0.6, 1.0, glass.y) * step(past.x, past.y);
    plastic *= 1.0 - slope * mix(0.75, 0.25, lit);
    let feeling = vec3<f32>(1.0, 0.12, 0.16) * p.danger * 0.35
        + vec3<f32>(0.96, 0.35, 0.75) * p.rush * (0.05 + 0.12 * p.beat)
        + vec3<f32>(0.15, 0.95, 0.6) * p.cheer * 0.35
        + vec3<f32>(0.2, 0.55, 1.0) * p.slow * 0.2;
    // Clear plastic carries that light all the way out.
    plastic += (rim.rgb * 0.9 + feeling) * max(slope * slope, clear * 0.45) * down;
    // What is written on it below the glass, and its lamp.
    let print = textureSampleLevel(texture_a, linear_clamp, in.uv, 0.0).rgb;
    let gray = 1.0 - smoothstep(0.05, 0.2, highest(print) - lowest(print));
    let paint = mix(min(print * 1.5, vec3<f32>(1.0)), plastic * 0.3, gray * step(0.3, luma(p.plastic.rgb)));
    plastic = mix(plastic, paint, below * smoothstep(0.10, 0.28, highest(print)));
    color = mix(plastic, color, on_glass(glass));
    return vec4<f32>(saturate(color), 1.0);
}
