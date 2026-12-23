//! The compute pre-pass in the render world: deform, simulate, dress. Runs before any camera or shadow map is drawn.
use crate::{CatDraw, gpu::{CatGpu, FLAG_RESET, FLAG_SIM}};
use bevy::{
    core_pipeline::schedule::camera_driver, ecs::entity::hash_map::EntityHashMap, prelude::*,
    render::{
        Extract, ExtractSchedule, Render, RenderApp, RenderStartup, RenderSystems, render_asset::RenderAssets,
        render_resource::{*, binding_types::{storage_buffer_read_only_sized, storage_buffer_sized}},
        renderer::{RenderContext, RenderDevice, RenderGraph, RenderQueue}, storage::{GpuShaderBuffer, ShaderBuffer},
    },
};

pub fn install(app: &mut App) {
    let Some(r) = app.get_sub_app_mut(RenderApp) else { return };
    r.init_resource::<Jobs>().init_resource::<Seen>()
        .add_systems(RenderStartup, init)
        .add_systems(ExtractSchedule, extract)
        .add_systems(Render, prepare.in_set(RenderSystems::PrepareBindGroups))
        .add_systems(RenderGraph, run.before(camera_driver));
}

#[derive(Resource)]
struct Kernels { layout: BindGroupLayoutDescriptor, deform: CachedComputePipelineId, simulate: CachedComputePipelineId, dress: CachedComputePipelineId }

/// Handles of one cat's buffers.
#[derive(Clone, PartialEq)]
pub struct Buffers { pub cat: Handle<ShaderBuffer>, pub pose: Handle<ShaderBuffer>, pub verts: Handle<ShaderBuffer>, pub guides: Handle<ShaderBuffer>, pub skin: Handle<ShaderBuffer> }

struct Job { cat: Entity, gpu: Box<CatGpu>, pose: Vec<[f32; 4]>, buf: Buffers, bind: Option<BindGroup> }
#[derive(Resource, Default)]
struct Jobs(Vec<Job>);
/// Where each cat was when its fur last ran. A cat that was out of sight starts again from rest.
#[derive(Resource, Default)]
struct Seen { last: EntityHashMap<(Vec3, AssetId<ShaderBuffer>, u32)>, frame: u32 }

fn init(mut c: Commands, assets: Res<AssetServer>, cache: Res<PipelineCache>) {
    let ro = || storage_buffer_read_only_sized(false, None);
    let layout = BindGroupLayoutDescriptor::new("catfur compute", &BindGroupLayoutEntries::sequential(ShaderStages::COMPUTE, (ro(), ro(), ro(), storage_buffer_sized(false, None), storage_buffer_sized(false, None))));
    let shader = assets.load("embedded://catfur/shaders/sim.wesl");
    let k = |e: &'static str| cache.queue_compute_pipeline(ComputePipelineDescriptor { label: Some(format!("catfur {e}").into()), layout: vec![layout.clone()], shader: shader.clone(), entry_point: Some(e.into()), ..default() });
    let (deform, simulate, dress) = (k("deform"), k("simulate"), k("dress"));
    c.insert_resource(Kernels { layout, deform, simulate, dress });
}

fn extract(mut jobs: ResMut<Jobs>, cats: Extract<Query<(Entity, &CatDraw)>>, vis: Extract<Query<&ViewVisibility>>) {
    jobs.0.clear();
    for (e, d) in &cats {
        if !vis.get(d.body).is_ok_and(|v| v.get()) { continue; }
        jobs.0.push(Job { cat: e, gpu: d.gpu.clone(), pose: d.pose.clone(), buf: d.buf.clone(), bind: None });
    }
}

fn prepare(mut jobs: ResMut<Jobs>, mut seen: ResMut<Seen>, k: Option<Res<Kernels>>, cache: Res<PipelineCache>, bufs: Res<RenderAssets<GpuShaderBuffer>>, dev: Res<RenderDevice>, queue: Res<RenderQueue>) {
    let Some(k) = k else { return };
    if [k.deform, k.simulate, k.dress].iter().any(|&p| cache.get_compute_pipeline(p).is_none()) { return; }
    seen.frame = seen.frame.wrapping_add(1);
    let now = seen.frame;
    let layout = cache.get_bind_group_layout(&k.layout);
    for j in &mut jobs.0 {
        let b = &j.buf;
        let Some([cat, pose, verts, guides, skin]) = [&b.cat, &b.pose, &b.verts, &b.guides, &b.skin].map(|h| bufs.get(h)).into_iter().collect::<Option<Vec<_>>>().and_then(|v| <[_; 5]>::try_from(v).ok()) else { continue };
        let at = Vec3::from_slice(&j.gpu.origin);
        match seen.last.get(&j.cat) {
            Some((o, id, f)) if *id == b.guides.id() && now.wrapping_sub(*f) <= 2 => { let s = *o - at; j.gpu.shift[..3].copy_from_slice(&s.to_array()); }
            _ => { j.gpu.shift[..3].fill(0.0); j.gpu.mode[0] |= FLAG_RESET; }
        }
        seen.last.insert(j.cat, (at, b.guides.id(), now));
        queue.write_buffer(&cat.buffer, 0, bytemuck::bytes_of(&*j.gpu));
        queue.write_buffer(&pose.buffer, 0, bytemuck::cast_slice(&j.pose));
        j.bind = Some(dev.create_bind_group("catfur compute", &layout, &BindGroupEntries::sequential((cat.buffer.as_entire_binding(), pose.buffer.as_entire_binding(), verts.buffer.as_entire_binding(), guides.buffer.as_entire_binding(), skin.buffer.as_entire_binding()))));
    }
    seen.last.retain(|_, v| now.wrapping_sub(v.2) < 600);
}

fn run(mut ctx: RenderContext, jobs: Res<Jobs>, k: Option<Res<Kernels>>, cache: Res<PipelineCache>) {
    let Some(k) = k else { return };
    let (Some(deform), Some(simulate), Some(dress)) = (cache.get_compute_pipeline(k.deform), cache.get_compute_pipeline(k.simulate), cache.get_compute_pipeline(k.dress)) else { return };
    if jobs.0.iter().all(|j| j.bind.is_none()) { return; }
    let mut pass = ctx.command_encoder().begin_compute_pass(&ComputePassDescriptor { label: Some("catfur"), ..default() });
    for j in &jobs.0 {
        let Some(b) = &j.bind else { continue };
        pass.set_bind_group(0, b, &[]);
        pass.set_pipeline(deform); pass.dispatch_workgroups(j.gpu.count[2].div_ceil(64), 1, 1);
        if j.gpu.mode[0] & FLAG_SIM != 0 { pass.set_pipeline(simulate); pass.dispatch_workgroups(j.gpu.count[1].div_ceil(64), 1, 1); }
        pass.set_pipeline(dress); pass.dispatch_workgroups(j.gpu.count[0].div_ceil(64), 1, 1);
    }
}
