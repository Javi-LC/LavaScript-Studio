struct Camera { view_projection: mat4x4<f32>, right:vec4<f32>, up:vec4<f32> }
@group(0) @binding(0) var<uniform> camera: Camera;
struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) uv: vec2<f32>,
}
@vertex fn vs_main(@location(0) position: vec3<f32>, @location(1) color: vec4<f32>, @location(2) uv: vec2<f32>) -> VertexOutput {
    var out: VertexOutput;
    out.position = camera.view_projection * vec4<f32>(position, 1.0);
    out.color = color;
    out.uv = uv;
    return out;
}
@vertex fn vs_particles(@builtin(vertex_index) id:u32, @location(0) position:vec3<f32>, @location(1) color:vec4<f32>, @location(2) size:f32)->VertexOutput {
    let corners=array<vec2<f32>,6>(vec2(-1.,-1.),vec2(1.,-1.),vec2(1.,1.),vec2(-1.,-1.),vec2(1.,1.),vec2(-1.,1.));
    let corner=corners[id];var out:VertexOutput;
    let p=position+(camera.right.xyz*corner.x+camera.up.xyz*corner.y)*size;
    out.position=camera.view_projection*vec4(p,1.);out.color=color;out.uv=(corner+vec2(1.))*0.5;return out;
}
@fragment fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    var alpha = in.color.a;
    if in.uv.x >= 0.0 {
        let d = length(in.uv * 2.0 - 1.0);
        if d > 1.0 { discard; }
        alpha *= 1.0 - smoothstep(0.15, 1.0, d);
    }
    return vec4<f32>(in.color.rgb, alpha);
}
