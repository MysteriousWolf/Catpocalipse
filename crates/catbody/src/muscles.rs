//! The superficial muscles that shape the outline. The baker builds the skin over their bellies;
//! at run time the animator measures each one's length and thickens or thins it.
//! Attachments follow standard feline myology; radii are estimates tuned by eye.
use crate::anatomy::{SIDES, bone};
use glam::Vec3;
use std::sync::LazyLock;

#[derive(Clone, Debug)]
pub struct Muscle {
    pub name: String,
    /// Origin and insertion: bone and rest-pose point.
    pub origin: (usize, Vec3),
    pub insertion: (usize, Vec3),
    /// Bone under the belly.
    pub mid: usize,
    /// Belly radius, sideways flattening, and where along its length the belly peaks.
    pub r: f32,
    pub flat: f32,
    pub peak: f32,
    /// Limb whose load tenses it: left fore, right fore, left hind, right hind.
    pub limb: usize,
    pub rest_len: f32,
}
type Row = (&'static str, &'static str, [f32; 3], &'static str, [f32; 3], &'static str, f32, f32, f32);
// '*' stands for the side.
#[rustfmt::skip]
const ROWS: [Row; 20] = [
    ("supraspinatus", "scapula*", [0.0215, 0.2420, 0.1010], "humerus*", [0.0410, 0.2091, 0.1409], "scapula*", 0.0125, 0.7, 0.55),
    ("infraspinatus", "scapula*", [0.0225, 0.2390, 0.0790], "humerus*", [0.0425, 0.2039, 0.1301], "scapula*", 0.0135, 0.62, 0.5),
    ("deltoideus", "scapula*", [0.0320, 0.2280, 0.1000], "humerus*", [0.0445, 0.1755, 0.1034], "humerus*", 0.0092, 0.7, 0.5),
    ("triceps longus", "scapula*", [0.0300, 0.2270, 0.0780], "radius*", [0.0405, 0.1475, 0.0591], "humerus*", 0.019, 0.6, 0.45),
    ("triceps lateralis", "humerus*", [0.0445, 0.1968, 0.1215], "radius*", [0.0425, 0.1474, 0.0611], "humerus*", 0.0125, 0.72, 0.5),
    ("biceps brachii", "scapula*", [0.0390, 0.2030, 0.1390], "radius*", [0.0385, 0.1300, 0.0738], "humerus*", 0.0088, 0.9, 0.5),
    ("carpal extensors", "humerus*", [0.0440, 0.1471, 0.0757], "carpus*", [0.0360, 0.0460, 0.0847], "radius*", 0.0088, 0.85, 0.24),
    ("carpal flexors", "humerus*", [0.0375, 0.1419, 0.0640], "carpus*", [0.0340, 0.0512, 0.0736], "radius*", 0.0096, 0.85, 0.26),
    ("pectoralis", "T4", [0.0080, 0.1480, 0.0980], "humerus*", [0.0360, 0.1740, 0.1000], "T3", 0.0120, 1.0, 0.36),
    ("latissimus dorsi", "T13", [0.0220, 0.2340, 0.0000], "humerus*", [0.0360, 0.1875, 0.1069], "T8", 0.021, 0.42, 0.55),
    ("trapezius", "C6", [0.0100, 0.2340, 0.1360], "scapula*", [0.0210, 0.2400, 0.0950], "T1", 0.0140, 0.7, 0.5),
    ("brachiocephalicus", "C2", [0.0190, 0.2450, 0.1620], "humerus*", [0.0410, 0.1919, 0.1246], "C6", 0.0150, 0.7, 0.5),
    ("gluteus medius", "sacrum", [0.0185, 0.2435, -0.1160], "femur*", [0.0354, 0.2197, -0.1486], "sacrum", 0.0175, 0.75, 0.48),
    ("biceps femoris", "sacrum", [0.0225, 0.2170, -0.1670], "tibia*", [0.0445, 0.1179, -0.1010], "femur*", 0.0225, 0.5, 0.48),
    ("semitendinosus", "sacrum", [0.0185, 0.2140, -0.1725], "tibia*", [0.0385, 0.1064, -0.1185], "femur*", 0.0135, 0.72, 0.4),
    ("semimembranosus", "sacrum", [0.0130, 0.2080, -0.1600], "femur*", [0.0329, 0.1385, -0.0964], "femur*", 0.0195, 0.72, 0.45),
    ("quadriceps", "femur*", [0.0338, 0.2157, -0.1269], "tibia*", [0.0432, 0.1265, -0.0826], "femur*", 0.0195, 0.72, 0.42),
    ("sartorius", "sacrum", [0.0220, 0.2380, -0.1080], "tibia*", [0.0395, 0.1284, -0.0847], "femur*", 0.0125, 0.6, 0.45),
    ("gastrocnemius", "femur*", [0.0414, 0.1358, -0.0990], "tarsus*", [0.0350, 0.0731, -0.1806], "tibia*", 0.0132, 0.85, 0.27),
    ("tibialis cranialis", "tibia*", [0.0415, 0.1233, -0.0897], "tarsus*", [0.0345, 0.0571, -0.1649], "tibia*", 0.0078, 0.9, 0.28),
];
pub static MUSCLES: LazyLock<Vec<Muscle>> = LazyLock::new(|| {
    let mut out = Vec::new();
    for (k, (s, n)) in SIDES.iter().enumerate() {
        for (i, (name, o, op, ins, ip, mid, r, flat, peak)) in ROWS.iter().enumerate() {
            let b = |q: &str| bone(&q.replace('*', &n.to_string()));
            let m = |p: &[f32; 3]| Vec3::new(s * p[0], p[1], p[2]);
            let (a, c) = (m(op), m(ip));
            out.push(Muscle { name: format!("{name} {n}"), origin: (b(o), a), insertion: (b(ins), c), mid: b(mid), r: *r, flat: *flat, peak: *peak, limb: if i < 12 { k } else { 2 + k }, rest_len: a.distance(c) });
        }
    }
    out
});
/// Spindle shape of a belly: 0 at the tendons, 1 at the peak.
pub fn profile(t: f32, peak: f32) -> f32 {
    let u = if t < peak { t / peak * 0.5 } else { 0.5 + (t - peak) / (1.0 - peak) * 0.5 };
    (std::f32::consts::PI * u.clamp(0.0, 1.0)).sin().max(0.0).powf(0.8)
}
