struct Item { rect: vec4<f32>, color: vec4<f32>, shape: vec4<f32> }
@group(0) @binding(0) var<storage, read> items: array<Item>;
struct V {
    @builtin(position) position: vec4<f32>,
    @location(0) local: vec2<f32>,
    @location(1) @interpolate(flat) half_size: vec2<f32>,
    @location(2) @interpolate(flat) color: vec4<f32>,
    @location(3) @interpolate(flat) radius: f32,
}
@vertex fn vs(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> V {
    let item = items[i];
    let corner = vec2<f32>(f32((v & 1u)), f32((v >> 1u) & 1u));
    let p = item.rect.xy + corner * item.rect.zw;
    var out: V;
    out.position = vec4<f32>(p.x / 1024.0 * 2.0 - 1.0, 1.0 - p.y / 2304.0 * 2.0, 0.0, 1.0);
    out.half_size = item.rect.zw * 0.5;
    out.local = (corner - 0.5) * item.rect.zw;
    out.color = item.color;
    out.radius = item.shape.x;
    return out;
}
@fragment fn fs(in: V) -> @location(0) vec4<f32> {
    let q = abs(in.local) - in.half_size + in.radius;
    let d = length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - in.radius;
    let a = in.color.a * clamp(0.5 - d, 0.0, 1.0);
    return vec4<f32>(in.color.rgb * a, a);
}
