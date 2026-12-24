// Bindings of every draw shader. Three storage buffers in the vertex stage and one in the fragment stage, on top of Bevy's own.
import package::shaders::common::{Cat, Skin, Strand};
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<storage, read> cat: Cat;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var<storage, read> skin: array<Skin>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var<storage, read> strands: array<Strand>;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var noise_t: texture_3d<f32>;   // r: nearness to a strand, g: its length, b: its tint, a: smooth noise
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var noise_s: sampler;
