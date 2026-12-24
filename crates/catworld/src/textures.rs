//! Decodes the shared texture layers and builds their mip levels. The files are made by tools/mktex.py.
use bevy::{asset::RenderAssetUsages, image::{CompressedImageFormats, ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor, ImageType}, prelude::*, render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension}};

pub const BRICK: u32 = 0; pub const PLASTER: u32 = 1; pub const CLAY: u32 = 2; pub const WOOD: u32 = 3;
pub const BARK: u32 = 9; pub const BIRCH: u32 = 10; pub const LEAF_APPLE: u32 = 11; pub const LEAF_BIRCH: u32 = 12; pub const LEAF_PRIVET: u32 = 13; pub const LEAF_IVY: u32 = 14; pub const LITTER: u32 = 15;
// Not textures of their own: the shader builds these from the layers above.
pub const MOSS: u32 = 5; pub const CAR: u32 = 27; pub const RUSTY: u32 = 28; pub const CARD: u32 = 29; pub const GLASS: u32 = 20; pub const METAL: u32 = 21; pub const LAMP: u32 = 22; pub const ROOF: u32 = 23; pub const PAINT: u32 = 24; pub const FELT: u32 = 25; pub const FLAP: u32 = 26;

const N: usize = 512;
const LAYERS: usize = 16;
const CUT: f32 = 0.42;

fn decode(b: &[u8]) -> Vec<u8> {
    let i = Image::from_buffer(b, ImageType::Extension("jpg"), CompressedImageFormats::NONE, false, ImageSampler::Default, RenderAssetUsages::MAIN_WORLD).expect("texture layer");
    let i = i.convert(TextureFormat::Rgba8UnormSrgb).unwrap_or(i); i.data.expect("pixels")
}

/// Colour + height (or leaf opacity), and normal + roughness + occlusion.
pub fn load(quality: u8) -> (Image, Image) {
    let col = decode(include_bytes!("../../../assets/world/col.jpg")); let nrm = decode(include_bytes!("../../../assets/world/nrm.jpg")); let ext = decode(include_bytes!("../../../assets/world/ext.jpg"));
    let to: Vec<f32> = (0..256).map(|i| { let c = i as f32 / 255.0; if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) } }).collect();
    let back: Vec<u8> = (0..4096).map(|i| { let c = i as f32 / 4095.0; ((if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }) * 255.0 + 0.5) as u8 }).collect();
    let (mut a, mut b) = (Vec::with_capacity(N * N * 4 * LAYERS * 4 / 3), Vec::with_capacity(N * N * 4 * LAYERS * 4 / 3));
    for l in 0..LAYERS {
        let o = l * N * N * 4; let leaf = l >= 11;
        let mut ca: Vec<[f32; 4]> = (0..N * N).map(|i| { let k = o + i * 4; [to[col[k] as usize], to[col[k + 1] as usize], to[col[k + 2] as usize], ext[k] as f32 / 255.0] }).collect();
        let mut cb: Vec<[f32; 4]> = (0..N * N).map(|i| { let k = o + i * 4; [nrm[k] as f32 / 255.0, nrm[k + 1] as f32 / 255.0, nrm[k + 2] as f32 / 255.0, ext[k + 1] as f32 / 255.0] }).collect();
        let cover = |v: &[[f32; 4]], s: f32| v.iter().filter(|p| p[3] * s >= CUT).count() as f32 / v.len() as f32; let want = cover(&ca, 1.0); let mut n = N;
        loop {
            // Small mips lose thin leaves; scale the opacity until the covered area matches the full picture.
            let s = if leaf && n < N && n > 4 { let (mut lo, mut hi) = (0.5, 4.0); for _ in 0..9 { let m = (lo + hi) * 0.5; if cover(&ca, m) < want { lo = m } else { hi = m } } hi } else { 1.0 };
            for p in &ca { a.extend([back[(p[0] * 4095.0) as usize], back[(p[1] * 4095.0) as usize], back[(p[2] * 4095.0) as usize], ((p[3] * s).min(1.0) * 255.0 + 0.5) as u8]); }
            for p in &cb { b.extend(p.map(|x| (x * 255.0 + 0.5) as u8)); }
            if n == 1 { break; }
            let h = n / 2; let half = |v: &[[f32; 4]]| -> Vec<[f32; 4]> { (0..h * h).map(|i| { let (x, y) = (i % h * 2, i / h * 2); let (p, q, r, s) = (v[y * n + x], v[y * n + x + 1], v[(y + 1) * n + x], v[(y + 1) * n + x + 1]); std::array::from_fn(|k| (p[k] + q[k] + r[k] + s[k]) * 0.25) }).collect() };
            ca = half(&ca); cb = half(&cb); n = h;
        }
    }
    let make = |d: Vec<u8>, f: TextureFormat| {
        let mut i = Image::new_uninit(Extent3d { width: N as u32, height: N as u32, depth_or_array_layers: LAYERS as u32 }, TextureDimension::D2, f, RenderAssetUsages::RENDER_WORLD); i.data = Some(d); i.texture_descriptor.mip_level_count = N.ilog2() + 1;
        i.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor { address_mode_u: ImageAddressMode::Repeat, address_mode_v: ImageAddressMode::Repeat, mag_filter: ImageFilterMode::Linear, min_filter: ImageFilterMode::Linear, mipmap_filter: ImageFilterMode::Linear, anisotropy_clamp: [2, 8, 16][quality.min(2) as usize], ..default() });
        i.texture_view_descriptor = Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::D2Array), ..default() }); i
    };
    (make(a, TextureFormat::Rgba8UnormSrgb), make(b, TextureFormat::Rgba8Unorm))
}
