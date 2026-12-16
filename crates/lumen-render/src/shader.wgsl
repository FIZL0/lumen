// lumen-render: two passes.
// 1. convert: YUV planes (integer textures) -> R'G'B' in an Rgba16Float picture at stream size.
// 2. present: the picture -> the target's viewport rectangle, rotated and sampled nearest or linear.

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

// One triangle that covers the viewport; uv is 0..1 over it, y down.
@vertex
fn vs_full(@builtin(vertex_index) i: u32) -> VsOut {
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    var out: VsOut;
    out.pos = vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
    out.uv = vec2<f32>(x, y);
    return out;
}

struct ConvertParams {
    row_r: vec4<f32>,
    row_g: vec4<f32>,
    row_b: vec4<f32>,
    // x: right shift of a stored word, y: 1 when Cb,Cr are interleaved in one plane,
    // z: 1 when chroma is 4:2:0, w: unused.
    flags: vec4<u32>,
};

@group(0) @binding(0) var<uniform> cp: ConvertParams;
@group(0) @binding(1) var plane_y: texture_2d<u32>;
@group(0) @binding(2) var plane_c1: texture_2d<u32>;
@group(0) @binding(3) var plane_c2: texture_2d<u32>;

fn load_c(p: vec2<i32>) -> vec2<f32> {
    let s = cp.flags.x;
    if (cp.flags.y == 1u) {
        let v = textureLoad(plane_c1, p, 0);
        return vec2<f32>(f32(v.x >> s), f32(v.y >> s));
    }
    return vec2<f32>(f32(textureLoad(plane_c1, p, 0).x >> s), f32(textureLoad(plane_c2, p, 0).x >> s));
}

@fragment
fn fs_convert(in: VsOut) -> @location(0) vec4<f32> {
    let px = vec2<i32>(floor(in.pos.xy));
    let y = f32(textureLoad(plane_y, px, 0).x >> cp.flags.x);
    var c: vec2<f32>;
    if (cp.flags.z == 1u) {
        // 4:2:0 with chroma sited left and vertically between two luma rows (MPEG-2 / H.264 default):
        // chroma sample (i, j) sits at luma position (2i, 2j + 0.5). Bilinear between neighbours.
        let dims = vec2<i32>(textureDimensions(plane_c1));
        let pos = vec2<f32>(f32(px.x) * 0.5, (f32(px.y) - 0.5) * 0.5);
        let base = floor(pos);
        let f = pos - base;
        let b = vec2<i32>(base);
        let lo = vec2<i32>(0, 0);
        let hi = dims - vec2<i32>(1, 1);
        let c00 = load_c(clamp(b, lo, hi));
        let c10 = load_c(clamp(b + vec2<i32>(1, 0), lo, hi));
        let c01 = load_c(clamp(b + vec2<i32>(0, 1), lo, hi));
        let c11 = load_c(clamp(b + vec2<i32>(1, 1), lo, hi));
        c = mix(mix(c00, c10, f.x), mix(c01, c11, f.x), f.y);
    } else {
        c = load_c(px);
    }
    let v = vec4<f32>(y, c.x, c.y, 1.0);
    let rgb = clamp(vec3<f32>(dot(cp.row_r, v), dot(cp.row_g, v), dot(cp.row_b, v)), vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(rgb, 1.0);
}

struct PresentParams {
    // x: rotation (0 none, 1 cw90, 2 half, 3 ccw90), y: 1 when the target is an sRGB format.
    flags: vec4<u32>,
    // The part of the picture drawn (x, y, width, height), as fractions of its on-screen size: all of it
    // (0, 0, 1, 1) unless zoomed in.
    crop: vec4<f32>,
};

@group(0) @binding(0) var<uniform> pp: PresentParams;
@group(0) @binding(1) var picture: texture_2d<f32>;
@group(0) @binding(2) var picture_sampler: sampler;

fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    let lo = c / 12.92;
    let hi = pow((c + 0.055) / 1.055, vec3<f32>(2.4));
    return select(hi, lo, c <= vec3<f32>(0.04045));
}

@fragment
fn fs_present(in: VsOut) -> @location(0) vec4<f32> {
    // On-screen picture coordinates first (zoom crop), then turned back to the picture's own axes.
    let o = pp.crop.xy + in.uv * pp.crop.zw;
    var uv = o;
    switch pp.flags.x {
        case 1u: { uv = vec2<f32>(o.y, 1.0 - o.x); }
        case 2u: { uv = vec2<f32>(1.0 - o.x, 1.0 - o.y); }
        case 3u: { uv = vec2<f32>(1.0 - o.y, o.x); }
        default: {}
    }
    var rgb = textureSampleLevel(picture, picture_sampler, uv, 0.0).rgb;
    if (pp.flags.y == 1u) {
        // The picture already holds non-linear R'G'B'; an sRGB target would encode it again.
        rgb = srgb_to_linear(rgb);
    }
    return vec4<f32>(rgb, 1.0);
}
