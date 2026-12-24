//! One material type for every part of the cat; the parts differ in shader definitions only.
use bevy::{
    asset::{Asset, AssetPath, embedded_path},
    image::Image, mesh::{Mesh, MeshVertexAttribute, MeshVertexBufferLayoutRef}, pbr::{Material, MaterialPipeline, MaterialPipelineKey},
    prelude::{AlphaMode, Handle}, reflect::TypePath,
    render::{render_resource::{AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError, VertexFormat}, storage::ShaderBuffer},
    shader::{ShaderDefVal, ShaderRef},
};

/// Which vertex of the shared buffers a mesh vertex stands for, with the layer, segment or side packed in.
pub const ATTRIBUTE_ID: MeshVertexAttribute = MeshVertexAttribute::new("FurId", 0x0CA7_F0E1, VertexFormat::Uint32);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Part { Skin, Shell, Strand, Whisker, Hard, Eye, Lid }
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct FurKey { pub part: Part, pub segments: u32 }

#[derive(Asset, TypePath, AsBindGroup, Clone)]
#[bind_group_data(FurKey)]
pub struct FurMaterial {
    #[storage(0, read_only)] pub cat: Handle<ShaderBuffer>,
    #[storage(1, read_only, visibility(vertex))] pub skin: Handle<ShaderBuffer>,
    #[storage(2, read_only, visibility(vertex))] pub strands: Handle<ShaderBuffer>,
    #[texture(3, dimension = "3d")] #[sampler(4)] pub noise: Handle<Image>,
    pub key: FurKey,
}
impl From<&FurMaterial> for FurKey { fn from(m: &FurMaterial) -> Self { m.key } }

fn shader(p: &str) -> ShaderRef { ShaderRef::Path(AssetPath::from(format!("embedded://catfur/shaders/{p}"))) }

impl Material for FurMaterial {
    fn vertex_shader() -> ShaderRef { let _ = embedded_path!("shaders/fur.wesl"); shader("fur.wesl") }
    fn fragment_shader() -> ShaderRef { shader("fur.wesl") }
    fn prepass_vertex_shader() -> ShaderRef { shader("shadow.wesl") }
    fn prepass_fragment_shader() -> ShaderRef { shader("shadow.wesl") }
    /// The camera's depth prepass would see the wrong surface; only shadows use the prepass shaders.
    fn enable_prepass() -> bool { false }
    /// Partly covered pixels are resolved with the sample mask, so everything is drawn as opaque.
    fn alpha_mode(&self) -> AlphaMode { AlphaMode::Opaque }

    fn specialize(p: &MaterialPipeline, d: &mut RenderPipelineDescriptor, layout: &MeshVertexBufferLayoutRef, key: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        let k = key.bind_group_data; let _ = p;
        let shadow = d.vertex.shader_defs.iter().any(|x| matches!(x, ShaderDefVal::Bool(n, true) if n == "PREPASS_PIPELINE"));
        d.vertex.buffers = vec![match k.part {
            Part::Strand | Part::Whisker => layout.0.get_layout(&[ATTRIBUTE_ID.at_shader_location(0)])?,
            _ => layout.0.get_layout(&[Mesh::ATTRIBUTE_POSITION.at_shader_location(0), ATTRIBUTE_ID.at_shader_location(1)])?,
        }];
        d.primitive.cull_mode = match k.part { Part::Shell | Part::Eye | Part::Hard => Some(bevy::render::render_resource::Face::Back), _ => None };
        if shadow { return Ok(()); }
        let mut defs = vec![ShaderDefVal::from(match k.part {
            Part::Skin => "PART_SKIN", Part::Shell => "PART_SHELL", Part::Strand => "PART_STRAND", Part::Whisker => "PART_WHISKER", Part::Hard => "PART_HARD", Part::Eye => "PART_EYE", Part::Lid => "PART_LID",
        })];
        if k.part == Part::Strand { defs.push(ShaderDefVal::UInt("STRAND_SEGMENTS".into(), k.segments)); }
        if d.multisample.count == 1 { defs.push("NO_MSAA".into()); }
        // Eyes have a shader file of their own.
        let eyes = matches!(k.part, Part::Eye | Part::Lid).then(|| EYE_SHADER.get().cloned()).flatten();
        d.vertex.shader_defs.extend(defs.iter().cloned());
        if let Some(e) = &eyes { d.vertex.shader = e.clone(); }
        if let Some(f) = &mut d.fragment { f.shader_defs.extend(defs); if let Some(e) = eyes { f.shader = e; } }
        Ok(())
    }
}
/// Set once when the plugin is built.
pub static EYE_SHADER: std::sync::OnceLock<Handle<bevy::shader::Shader>> = std::sync::OnceLock::new();
