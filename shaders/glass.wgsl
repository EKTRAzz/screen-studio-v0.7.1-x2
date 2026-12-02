// Experimental offscreen glass compositor, not connected to Slint.
// Supply a permitted app-owned background texture; never sample other apps
// or the desktop implicitly. Render this quad behind the UI controls.
struct Params {
    texel: vec2<f32>,
    refraction: f32,
    blur: f32,
    tint: vec4<f32>,
};
@group(0) @binding(0) var backdrop: texture_2d<f32>;
@group(0) @binding(1) var linear_sampler: sampler;
@group(0) @binding(2) var<uniform> params: Params;
struct VertexOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex fn vs_main(@builtin(vertex_index) index: u32) -> VertexOut {
    var p = array<vec2<f32>,3>(vec2<f32>(-1.0,-1.0),vec2<f32>(3.0,-1.0),vec2<f32>(-1.0,3.0));
    var out: VertexOut;
    out.pos = vec4<f32>(p[index],0.0,1.0);
    out.uv = vec2<f32>(p[index].x * 0.5 + 0.5, 0.5 - p[index].y * 0.5);
    return out;
}
@fragment fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let q = in.uv - vec2<f32>(0.5);
    let edge = smoothstep(0.25,0.5,max(abs(q.x),abs(q.y)));
    let half_texel = clamp(params.texel * 0.5, vec2<f32>(0.0), vec2<f32>(0.5));
    let lo = half_texel;
    let hi = vec2<f32>(1.0) - half_texel;
    let uv = clamp(in.uv - q * edge * params.refraction, lo, hi);
    let d = params.texel * params.blur;
    var c = textureSample(backdrop,linear_sampler,uv).rgb * 0.4;
    c += textureSample(backdrop,linear_sampler,clamp(uv + vec2<f32>(d.x,0.0), lo, hi)).rgb * 0.15;
    c += textureSample(backdrop,linear_sampler,clamp(uv - vec2<f32>(d.x,0.0), lo, hi)).rgb * 0.15;
    c += textureSample(backdrop,linear_sampler,clamp(uv + vec2<f32>(0.0,d.y), lo, hi)).rgb * 0.15;
    c += textureSample(backdrop,linear_sampler,clamp(uv - vec2<f32>(0.0,d.y), lo, hi)).rgb * 0.15;
    let rim = smoothstep(0.485,0.5,max(abs(q.x),abs(q.y))) * 0.12;
    return vec4<f32>(clamp(mix(c,params.tint.rgb,params.tint.a)+vec3<f32>(rim),vec3<f32>(0.0),vec3<f32>(1.0)),1.0);
}
