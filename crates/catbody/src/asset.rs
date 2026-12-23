//! The mesh file: a u32 length, a JSON table of arrays, then the raw arrays, all little-endian.
//! Array types carry their JavaScript names because the first version of the game read this file too.
use glam::{Vec3, vec3};

#[derive(Clone, Debug, PartialEq)]
pub enum Array { F32(Vec<f32>), U32(Vec<u32>), U16(Vec<u16>), U8(Vec<u8>), I8(Vec<i8>) }
#[derive(Clone, Debug, Default)]
pub struct Pack { pub arrays: Vec<(String, Array)> }

impl Array {
    fn kind(&self) -> &'static str { match self { Array::F32(_) => "Float32Array", Array::U32(_) => "Uint32Array", Array::U16(_) => "Uint16Array", Array::U8(_) => "Uint8Array", Array::I8(_) => "Int8Array" } }
    fn bytes(&self) -> (usize, Vec<u8>) {
        match self {
            Array::F32(v) => (v.len(), v.iter().flat_map(|x| x.to_le_bytes()).collect()),
            Array::U32(v) => (v.len(), v.iter().flat_map(|x| x.to_le_bytes()).collect()),
            Array::U16(v) => (v.len(), v.iter().flat_map(|x| x.to_le_bytes()).collect()),
            Array::U8(v) => (v.len(), v.clone()),
            Array::I8(v) => (v.len(), v.iter().map(|x| *x as u8).collect()),
        }
    }
}
impl Pack {
    pub fn put(&mut self, name: &str, a: Array) { self.arrays.push((name.into(), a)); }
    pub fn get(&self, name: &str) -> Option<&Array> { self.arrays.iter().find(|a| a.0 == name).map(|a| &a.1) }
    pub fn to_bytes(&self) -> Vec<u8> {
        let (mut json, mut body) = (String::from("{"), Vec::new());
        for (i, (name, a)) in self.arrays.iter().enumerate() {
            let (len, b) = a.bytes();
            if i > 0 { json.push(','); }
            json += &format!("\"{name}\":{{\"type\":\"{}\",\"off\":{},\"len\":{len}}}", a.kind(), body.len());
            body.extend(b); body.resize(body.len().next_multiple_of(4), 0);
        }
        json.push('}');
        while json.len() % 4 != 0 { json.push(' '); }
        let mut out = (json.len() as u32).to_le_bytes().to_vec();
        out.extend(json.as_bytes()); out.extend(body); out
    }
    /// Reads a file written by the baker. `None` when it is damaged.
    pub fn from_bytes(b: &[u8]) -> Option<Pack> {
        let n = u32::from_le_bytes(b.get(..4)?.try_into().ok()?) as usize;
        let json = std::str::from_utf8(b.get(4..4 + n)?).ok()?;
        let body = &b[4 + n..];
        let mut p = Pack::default();
        // Our own flat format: {"name":{"type":"T","off":N,"len":N},...}
        for item in json.trim().trim_matches(['{', '}']).split("},") {
            let (name, rest) = item.split_once(":{")?;
            let field = |k: &str| rest.split(',').find_map(|f| f.split_once(':').filter(|f| f.0.trim().trim_matches('"') == k)).map(|f| f.1.trim().trim_matches(['"', '}']));
            let (off, len): (usize, usize) = (field("off")?.parse().ok()?, field("len")?.parse().ok()?);
            let raw = |size: usize| body.get(off..off.checked_add(len.checked_mul(size)?)?);
            macro_rules! read { ($t:ty) => { raw(size_of::<$t>())?.chunks_exact(size_of::<$t>()).map(|c| <$t>::from_le_bytes(c.try_into().unwrap())).collect() } }
            let a = match field("type")? { "Float32Array" => Array::F32(read!(f32)), "Uint32Array" => Array::U32(read!(u32)), "Uint16Array" => Array::U16(read!(u16)), "Uint8Array" => Array::U8(read!(u8)), "Int8Array" => Array::I8(read!(i8)), _ => return None };
            p.put(name.trim().trim_matches('"'), a);
        }
        Some(p)
    }
}

/// One level of detail of the skin.
#[derive(Clone, Debug, Default)]
pub struct SkinMesh {
    pub pos: Vec<Vec3>,
    pub nrm: Vec<Vec3>,
    /// Direction the coat lies, in the skin's plane.
    pub flow: Vec<Vec3>,
    /// Hair length (1 = 30 mm), bare skin, inside of the ear, ambient light.
    pub fur: Vec<[f32; 4]>,
    pub bones: Vec<[u8; 4]>,
    pub weights: Vec<[f32; 4]>,
    /// Two muscles under this point, and how strongly each moves it.
    pub muscles: Vec<[u8; 2]>,
    pub muscle_weights: Vec<[f32; 2]>,
    pub idx: Vec<u32>,
}
/// Teeth, tongue and claws, or bone surfaces: each vertex rides one bone.
#[derive(Clone, Debug, Default)]
pub struct RigidMesh { pub pos: Vec<Vec3>, pub nrm: Vec<Vec3>, pub bone: Vec<u8>, /// 0 enamel or bone, 1 tongue, 2 claw.
    pub mat: Vec<u8>, pub idx: Vec<u32> }

fn vec3s(a: &Array) -> Option<Vec<Vec3>> {
    match a { Array::F32(v) => Some(v.chunks_exact(3).map(Vec3::from_slice).collect()), Array::I8(v) => Some(v.chunks_exact(4).map(|c| vec3(c[0] as f32, c[1] as f32, c[2] as f32).normalize_or_zero()).collect()), _ => None }
}
fn quads(a: &Array) -> Option<Vec<[u8; 4]>> { match a { Array::U8(v) => Some(v.as_chunks::<4>().0.to_vec()), _ => None } }
fn index(a: &Array) -> Option<Vec<u32>> { match a { Array::U32(v) => Some(v.clone()), Array::U16(v) => Some(v.iter().map(|i| *i as u32).collect()), _ => None } }

impl Pack {
    /// Level 0 is the finest, 3 the coarsest.
    pub fn skin(&self, lod: usize) -> Option<SkinMesh> {
        let g = |k: &str| self.get(&format!("lod{lod}.{k}"));
        let mu = quads(g("mu")?)?;
        let unit = |v: Vec<[u8; 4]>| v.into_iter().map(|q| q.map(|x| x as f32 / 255.0)).collect();
        Some(SkinMesh { pos: vec3s(g("pos")?)?, nrm: vec3s(g("nrm")?)?, flow: vec3s(g("flow")?)?, fur: unit(quads(g("fur")?)?), bones: quads(g("si")?)?, weights: unit(quads(g("sw")?)?), muscles: mu.iter().map(|m| [m[0], m[1]]).collect(), muscle_weights: mu.iter().map(|m| [m[2] as f32 / 255.0, m[3] as f32 / 255.0]).collect(), idx: index(g("idx")?)? })
    }
    /// `"hard"` in cat.bin, `"bones"` in skeleton.bin.
    pub fn rigid(&self, name: &str) -> Option<RigidMesh> {
        let g = |k: &str| self.get(&format!("{name}.{k}"));
        let b = quads(g("bone")?)?;
        Some(RigidMesh { pos: vec3s(g("pos")?)?, nrm: vec3s(g("nrm")?)?, bone: b.iter().map(|b| b[0]).collect(), mat: b.iter().map(|b| b[1]).collect(), idx: index(g("idx")?)? })
    }
}
