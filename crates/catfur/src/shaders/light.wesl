// Lighting for fur, skin and eyes from Bevy's own lights, shadows, environment and fog.
import bevy_pbr::render::{
    mesh_view_bindings as vb,
    mesh_view_types,
    pbr_types,
    pbr_functions,
    pbr_lighting as lighting,
    pbr_lighting::LAYER_BASE,
    pbr_ambient,
    clustered_forward as clustering,
    shadows,
};
@if(ENVIRONMENT_MAP) import bevy_pbr::light_probe::environment_map;

const PI: f32 = 3.14159265;

struct Surf {
    P: vec3<f32>,
    /// Where shadows are looked up: the outside of the coat, so that a hair is not shadowed by its own fur twice.
    Sp: vec3<f32>,
    N: vec3<f32>,
    T: vec3<f32>,       // hair direction
    V: vec3<f32>,
    albedo: vec3<f32>,
    /// 0 bare skin, 1 hair.
    fur: f32,
    /// Hair between this point and open air, 0 at the tips to 1 at the skin.
    depth: f32,
    rough: f32,
    spec: f32,
    ao: f32,
    /// Light let through from behind: thin ears.
    through: vec3<f32>,
    frag: vec4<f32>,
}

fn gauss(b: f32, x: f32) -> f32 { return exp(-0.5 * x * x / (b * b)) / (2.5066 * b); }
fn schlick(c: f32) -> f32 { let f = 0.0465; return f + (1.0 - f) * pow(1.0 - saturate(c), 5.0); }

/// d'Eon / Marschner lobes in Karis' real-time form: R (white, towards the root), TT (through), TRT (tinted, towards the tip).
fn strand_lobes(s: Surf, L: vec3<f32>, back: f32) -> vec3<f32> {
    let sl = clamp(dot(s.T, L), -1.0, 1.0); let sv = clamp(dot(s.T, s.V), -1.0, 1.0); let vl = dot(s.V, L);
    let cd = max(0.2, cos(0.5 * abs(asin(sv) - asin(sl))));
    let lp = L - sl * s.T; let vp = s.V - sv * s.T;
    let cp = dot(lp, vp) * inverseSqrt(dot(lp, lp) * dot(vp, vp) + 1e-4);
    let ch = sqrt(saturate(0.5 + 0.5 * cp));
    let b = s.rough * s.rough; let sum = sl + sv; let c = max(s.albedo, vec3(0.004));
    var o = vec3(0.0);
    o += vec3(gauss(max(b * 1.4142 * ch, 0.05), sum + 0.07 * ch * sqrt(1.0 - sv * sv)) * 0.25 * ch * schlick(sqrt(saturate(0.5 + 0.5 * vl)))) * s.spec;
    let a = 1.0 / (1.19 / cd + 0.36 * cd);
    let h = ch * (1.0 + a * (0.6 - 0.8 * cp)); let f = schlick(cd * sqrt(saturate(1.0 - h * h)));
    o += gauss(max(b * 0.6, 0.08), sum - 0.035) * exp(-3.65 * cp - 3.98) * (1.0 - f) * (1.0 - f) * pow(c, vec3(0.5 * sqrt(max(0.0, 1.0 - h * h * a * a)) / cd)) * back;
    let f2 = schlick(cd * 0.5);
    o += gauss(b * 2.0, sum - 0.14) * exp(17.0 * cp - 16.78) * (1.0 - f2) * (1.0 - f2) * f2 * 2.0 * pow(c, vec3(0.8 / cd)) * s.spec;
    return o;
}

fn ggx(s: Surf, L: vec3<f32>) -> f32 {
    let H = normalize(L + s.V); let nh = saturate(dot(s.N, H)); let nl = saturate(dot(s.N, L)); let nv = max(dot(s.N, s.V), 0.05);
    let a = max(s.rough * s.rough, 0.003); let d = nh * nh * (a * a - 1.0) + 1.0; let D = a * a / (PI * d * d);
    let vis = 0.5 / max(mix(2.0 * nl * nv, nl + nv, a), 1e-3);
    let fr = 0.04 + 0.96 * pow(1.0 - saturate(dot(L, H)), 5.0);
    return D * vis * fr * nl;
}

/// One light, already attenuated. `shade` is its cast shadow.
fn lit(s: Surf, L: vec3<f32>, shade: f32) -> vec3<f32> {
    let nl = dot(s.N, L);
    // Fur seen as a volume: light dies away with the hair it has to cross; pale hair passes much more of it on.
    let path = s.depth / (max(nl, 0.0) * 0.75 + 0.3);
    let pass_ = exp(-path * mix(vec3(1.35), vec3(0.35), sqrt(s.albedo)));
    let tl = dot(s.T, L); let sin_tl = sqrt(max(0.0, 1.0 - tl * tl));
    let wrap = saturate((nl + 0.35) / 1.35);
    let soft = wrap * wrap * mix(0.7, 1.0, sin_tl) * 1.12;
    var hair = s.albedo / PI * soft * pass_;
    let rim = pow(1.0 - abs(dot(s.N, s.V)), 2.0);
    hair += strand_lobes(s, L, (1.0 - s.depth) * mix(0.25, 1.0, rim)) * pass_ * smoothstep(-0.35, 0.3, nl + rim * 0.35);
    let skin = s.albedo / PI * mix(max(nl, 0.0), saturate((nl + 0.25) / 1.5625), 0.6) + vec3(ggx(s, L) * s.spec);
    let through = s.through * saturate(-nl * 0.8 + 0.2) / PI;
    return mix(skin, hair, s.fur) * shade + through * mix(shade, 1.0, 0.75);
}

fn light_surface(s: Surf) -> vec3<f32> {
    let P4 = vec4(s.Sp, 1.0);
    let view_z = dot(vec4(vb::view.view_from_world[0].z, vb::view.view_from_world[1].z, vb::view.view_from_world[2].z, vb::view.view_from_world[3].z), vec4(s.P, 1.0));
    let ortho = vb::view.clip_from_view[3].w == 1.0;
    let cluster = clustering::view_fragment_cluster_index(s.frag.xy, view_z, ortho);
    var ranges = clustering::unpack_clusterable_object_index_ranges(cluster);
    var o = vec3(0.0);
    for (var i = ranges.first_point_light_index_offset; i < ranges.first_rect_light_index_offset; i++) {
        let id = clustering::get_clusterable_object_id(i);
        let l = &vb::clustered_lights.data[id];
        let d = (*l).position_radius.xyz - s.P; let d2 = dot(d, d); let L = d / sqrt(max(d2, 1e-8));
        var k = lighting::getDistanceAttenuation(d2, (*l).color_inverse_square_range.w);
        let spot = i >= ranges.first_spot_light_index_offset;
        let shadowed = ((*l).flags & mesh_view_types::POINT_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u;
        var shade = 1.0;
        if (spot) {
            var dir = vec3((*l).light_custom_data.x, 0.0, (*l).light_custom_data.y);
            dir.y = sqrt(max(0.0, 1.0 - dir.x * dir.x - dir.z * dir.z));
            if (((*l).flags & mesh_view_types::POINT_LIGHT_FLAGS_SPOT_LIGHT_Y_NEGATIVE) != 0u) { dir.y = -dir.y; }
            let a = saturate(dot(-dir, L) * (*l).light_custom_data.z + (*l).light_custom_data.w); k *= a * a;
            if (shadowed) { shade = shadows::fetch_spot_shadow(id, P4, s.N, (*l).shadow_map_near_z, s.frag.xy); }
        } else if (shadowed) { shade = shadows::fetch_point_shadow(id, P4, s.N, s.frag.xy); }
        o += lit(s, L, shade) * (*l).color_inverse_square_range.rgb * k;
    }
    for (var i = 0u; i < vb::lights.n_directional_lights; i++) {
        let l = &vb::lights.directional_lights[i];
        var shade = 1.0;
        if (((*l).flags & mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u) { shade = shadows::fetch_directional_shadow(i, P4, s.N, view_z, s.frag.xy); }
        o += lit(s, (*l).direction_to_light.xyz, shade) * (*l).color.rgb;
    }
    // Sky and surroundings.
    let nv = max(dot(s.N, s.V), 0.02);
    let deep = mix(1.0, exp(-0.85 * s.depth * (1.0 - 0.55 * dot(s.albedo, vec3(0.333)))), s.fur);
    let occ = s.ao * deep;
    var li: lighting::LightingInput;
    li.P = s.P; li.V = s.V; li.diffuse_color = s.albedo * (1.0 + s.fur * 0.15); li.metallic = 0.0;
    // Hair mirrors the sky around its own direction rather than about the skin's normal.
    let hn = normalize(mix(s.N, normalize(s.V - s.T * dot(s.V, s.T)), 0.35 * s.fur));
    let rough = mix(s.rough, max(s.rough, 0.42), s.fur);
    li.F0_dielectric = vec3(0.04 * min(s.spec, 1.0) * mix(1.0, 0.4, s.fur)); li.F0_metallic = li.F0_dielectric;
    li.F_ab = lighting::F_AB(rough, nv);
    li.layers[LAYER_BASE].N = s.N; li.layers[LAYER_BASE].R = reflect(-s.V, hn); li.layers[LAYER_BASE].NdotV = nv;
    li.layers[LAYER_BASE].perceptual_roughness = rough; li.layers[LAYER_BASE].roughness = rough * rough;
@if(ENVIRONMENT_MAP) {
    let e = environment_map::environment_map_light(&li, &ranges, false);
    // A coat is far too rough to mirror a blue sky: what comes back is mostly plain brightness.
    let sheen = mix(e.specular, vec3(dot(e.specular, vec3(0.2126, 0.7152, 0.0722))), 0.75 * s.fur);
    o += e.diffuse * occ + sheen * occ * occ;
}
    o += pbr_ambient::ambient_light(vec4(s.P, 1.0), s.N, s.V, nv, s.albedo, vec3(0.03 * s.spec), rough, vec3(occ));
    o += s.through * vb::lights.ambient_color.rgb * 0.3;
    return o * vb::view.exposure;
}

/// Fog, tone mapping and dithering, as for any other Bevy surface.
fn finish(raw: vec3<f32>, alpha: f32, P: vec3<f32>, frag: vec4<f32>) -> vec4<f32> {
    // A hair without a direction has no number for a colour, and bloom or a blurred lens would spread that into a black square.
    let c = select(vec3(0.0), min(raw, vec3(120.0)), raw.r + raw.g + raw.b >= 0.0);
    var i = pbr_types::pbr_input_new();
    i.material.flags |= pbr_types::STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT;
    i.world_position = vec4(P, 1.0); i.frag_coord = frag;
    return vec4(pbr_functions::main_pass_post_lighting_processing(i, vec4(c, 1.0)).rgb, alpha);
}
