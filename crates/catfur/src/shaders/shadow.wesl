// Shadow pass: the skin pushed out to where the coat is dense enough to stop light.
import bevy_pbr::render::view_transformations::position_world_to_clip;
import package::shaders::{common::curve, bind::{cat, skin}};

struct Out {
    @builtin(position) position: vec4<f32>,
    @if(UNCLIPPED_DEPTH_ORTHO_EMULATION) @location(0) depth: f32,
}
@vertex
fn vertex(@location(0) rest: vec3<f32>, @location(1) id: u32) -> Out {
    let s = skin[id & 0xffffu]; var o: Out;
    o.position = position_world_to_clip(s.pos + curve(s.c1, s.c2, s.c3, 0.55) * 0.9 + cat.origin.xyz);
    @if(UNCLIPPED_DEPTH_ORTHO_EMULATION) { o.depth = o.position.z; o.position.z = min(o.position.z, 1.0); }
    return o;
}
@if(UNCLIPPED_DEPTH_ORTHO_EMULATION)
@fragment
fn fragment(i: Out) -> @builtin(frag_depth) f32 { return i.depth; }
