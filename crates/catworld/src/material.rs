//! The materials of the world. They share one uniform block, two texture arrays and the ground map.
use bevy::{asset::{embedded_asset, load_embedded_asset}, mesh::MeshVertexBufferLayoutRef, pbr::{MaterialPipeline, MaterialPipelineKey}, prelude::*, render::render_resource::*, shader::{ShaderDefVal, ShaderRef}};

pub const MAX_CATS: usize = 16;
pub const MAX_RIPPLES: usize = 24;

/// Everything that changes from frame to frame. See `World` in shaders/common.wesl for the meaning of each slot.
#[derive(ShaderType, Clone, Copy, Debug, Default, PartialEq)]
pub struct WorldUniform {
    pub map: Vec4, pub wind: Vec4, pub weather: Vec4, pub sun: Vec4, pub moon: Vec4, pub ambient: Vec4, pub water: Vec4, pub time: Vec4,
    pub cats: [Vec4; MAX_CATS],
    pub ripples: [Vec4; MAX_RIPPLES],
}

/// The latest block; copied into every material once per frame.
#[derive(Resource, Clone, Copy, Default)]
pub struct WorldState(pub WorldUniform);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Kind { #[default] Solid, Bark, Leaf, Grass, Ground }

#[derive(Asset, TypePath, AsBindGroup, Clone)]
#[bind_group_data(Kind)]
pub struct SurfaceMaterial {
    #[uniform(0)] pub world: WorldUniform,
    #[texture(1, dimension = "2d_array")] #[sampler(3)] pub col: Handle<Image>,
    #[texture(2, dimension = "2d_array")] pub nrm: Handle<Image>,
    #[texture(4, dimension = "2d_array", visibility(vertex, fragment))] #[sampler(5, visibility(vertex, fragment))] pub map: Handle<Image>,
    pub kind: Kind,
}
impl From<&SurfaceMaterial> for Kind { fn from(m: &SurfaceMaterial) -> Self { m.kind } }

fn shader(name: &str) -> ShaderRef { ShaderRef::Path(bevy::asset::AssetPath::from(format!("embedded://catworld/shaders/{name}.wesl"))) }

fn layout(d: &mut RenderPipelineDescriptor, l: &MeshVertexBufferLayoutRef) -> Result<(), SpecializedMeshPipelineError> {
    d.vertex.buffers = vec![l.0.get_layout(&[Mesh::ATTRIBUTE_POSITION.at_shader_location(0), Mesh::ATTRIBUTE_NORMAL.at_shader_location(1), Mesh::ATTRIBUTE_UV_0.at_shader_location(2), Mesh::ATTRIBUTE_UV_1.at_shader_location(3), Mesh::ATTRIBUTE_COLOR.at_shader_location(4)])?];
    Ok(())
}
fn define(d: &mut RenderPipelineDescriptor, defs: &[&'static str]) {
    for k in defs { let v: ShaderDefVal = (*k).into(); d.vertex.shader_defs.push(v.clone()); if let Some(f) = d.fragment.as_mut() { f.shader_defs.push(v); } }
}

impl Material for SurfaceMaterial {
    fn vertex_shader() -> ShaderRef { shader("surface") }
    fn fragment_shader() -> ShaderRef { shader("surface") }
    fn prepass_vertex_shader() -> ShaderRef { shader("surface") }
    fn prepass_fragment_shader() -> ShaderRef { shader("surface") }
    fn alpha_mode(&self) -> AlphaMode { if self.kind == Kind::Leaf { AlphaMode::Mask(0.42) } else { AlphaMode::Opaque } }
    fn specialize(_: &MaterialPipeline, d: &mut RenderPipelineDescriptor, l: &MeshVertexBufferLayoutRef, key: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        layout(d, l)?;
        match key.bind_group_data {
            Kind::Solid => define(d, &["STANDARD_MATERIAL_CLEARCOAT"]),
            Kind::Bark => define(d, &["WINDY"]),
            Kind::Leaf => define(d, &["LEAF", "STANDARD_MATERIAL_DIFFUSE_TRANSMISSION", "STANDARD_MATERIAL_DIFFUSE_OR_SPECULAR_TRANSMISSION"]),
            Kind::Grass => define(d, &["GRASS", "STANDARD_MATERIAL_DIFFUSE_TRANSMISSION", "STANDARD_MATERIAL_DIFFUSE_OR_SPECULAR_TRANSMISSION"]),
            Kind::Ground => define(d, &["GROUND"]),
        }
        if matches!(key.bind_group_data, Kind::Leaf | Kind::Grass) { d.primitive.cull_mode = None; }
        Ok(())
    }
}

/// Sky dome: scattering, clouds, sun, moon and stars.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct SkyMaterial { #[uniform(0)] pub world: WorldUniform }
impl Material for SkyMaterial {
    fn vertex_shader() -> ShaderRef { shader("sky") }
    fn fragment_shader() -> ShaderRef { shader("sky") }
    fn enable_prepass() -> bool { false }
    fn enable_shadows() -> bool { false }
    fn specialize(_: &MaterialPipeline, d: &mut RenderPipelineDescriptor, l: &MeshVertexBufferLayoutRef, _: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> { d.primitive.cull_mode = None; layout(d, l) }
}

/// Falling rain and the small crowns where drops land. All motion happens in the vertex shader.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct RainMaterial {
    #[uniform(0)] pub world: WorldUniform,
    #[texture(4, dimension = "2d_array", visibility(vertex, fragment))] #[sampler(5, visibility(vertex, fragment))] pub map: Handle<Image>,
}
impl Material for RainMaterial {
    fn vertex_shader() -> ShaderRef { shader("rain") }
    fn fragment_shader() -> ShaderRef { shader("rain") }
    fn alpha_mode(&self) -> AlphaMode { AlphaMode::Blend }
    fn enable_prepass() -> bool { false }
    fn enable_shadows() -> bool { false }
    fn specialize(_: &MaterialPipeline, d: &mut RenderPipelineDescriptor, l: &MeshVertexBufferLayoutRef, _: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> { d.primitive.cull_mode = None; layout(d, l) }
}

/// The pond: refraction of what lies below, reflections, foam at the edge and moving rings.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct WaterMaterial {
    #[uniform(0)] pub world: WorldUniform,
    #[texture(4, dimension = "2d_array", visibility(vertex, fragment))] #[sampler(5, visibility(vertex, fragment))] pub map: Handle<Image>,
}
impl Material for WaterMaterial {
    fn vertex_shader() -> ShaderRef { shader("water") }
    fn fragment_shader() -> ShaderRef { shader("water") }
    fn reads_view_transmission_texture(&self) -> bool { true }
    fn enable_prepass() -> bool { false }
    fn enable_shadows() -> bool { false }
    fn specialize(_: &MaterialPipeline, d: &mut RenderPipelineDescriptor, l: &MeshVertexBufferLayoutRef, _: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> { layout(d, l) }
}

#[derive(Resource)]
struct Keep(#[allow(dead_code)] Vec<Handle<Shader>>);

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "shaders/common.wesl"); embedded_asset!(app, "shaders/surface.wesl"); embedded_asset!(app, "shaders/sky.wesl"); embedded_asset!(app, "shaders/rain.wesl"); embedded_asset!(app, "shaders/water.wesl");
    let keep = vec![load_embedded_asset!(app, "shaders/common.wesl"), load_embedded_asset!(app, "shaders/surface.wesl"), load_embedded_asset!(app, "shaders/sky.wesl"), load_embedded_asset!(app, "shaders/rain.wesl"), load_embedded_asset!(app, "shaders/water.wesl")];
    app.insert_resource(Keep(keep));
    app.add_plugins((MaterialPlugin::<SurfaceMaterial>::default(), MaterialPlugin::<SkyMaterial>::default(), MaterialPlugin::<RainMaterial>::default(), MaterialPlugin::<WaterMaterial>::default()));
    app.init_resource::<WorldState>().add_systems(PostUpdate, push);
}

fn push(s: Res<WorldState>, mut a: ResMut<Assets<SurfaceMaterial>>, mut b: ResMut<Assets<SkyMaterial>>, mut c: ResMut<Assets<RainMaterial>>, mut d: ResMut<Assets<WaterMaterial>>) {
    for (_, m) in a.iter_mut() { m.world = s.0; } for (_, m) in b.iter_mut() { m.world = s.0; } for (_, m) in c.iter_mut() { m.world = s.0; } for (_, m) in d.iter_mut() { m.world = s.0; }
}
