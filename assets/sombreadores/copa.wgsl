// Copas de los árboles: enteras a la vista, pero con huecos en la sombra que echan.
// Los huecos se colocan según se ve desde el sol, así la luz atraviesa la copa entera.
#import bevy_pbr::{
    prepass_io,
    mesh_view_bindings::view,
}
#import bevy_render::globals::Globals

@group(0) @binding(1) var<uniform> globales: Globals;

fn azar(c: vec2<f32>) -> vec3<f32> {
    let q = vec3<f32>(dot(c, vec2<f32>(127.1, 311.7)), dot(c, vec2<f32>(269.5, 183.3)), dot(c, vec2<f32>(419.2, 371.9)));
    return fract(sin(q) * 43758.547);
}

fn agujerear(in: prepass_io::VertexOutput) {
    // Solo el sol mira sin perspectiva; las hojas ocupan el primer cuarto de la textura.
    if view.clip_from_view[3][3] != 1.0 || in.uv.y > 0.25 {
        return;
    }
    // En el tramo de sombra más lejano y en las laderas solo se verían manchas.
    let p = in.world_position.xyz;
    if view.clip_from_view[0][0] < 0.02 || max(abs(p.x), abs(p.z)) > 88.0 {
        return;
    }
    let t = globales.time;
    var q = vec2<f32>(dot(p, view.world_from_view[0].xyz), dot(p, view.world_from_view[1].xyz));
    q += vec2<f32>(sin(t * 0.9 + q.y * 0.6), cos(t * 0.7 + q.x * 0.5)) * 0.05;
    q /= 0.40;
    // Contorno quebrado: círculos perfectos parecerían lunares.
    q += sin(q.yx * vec2<f32>(5.3, 6.1)) * 0.13 + sin(q.yx * vec2<f32>(13.0, 11.0) + 1.7) * 0.06;
    let c = floor(q);
    for (var i = -1; i <= 1; i++) {
        for (var j = -1; j <= 1; j++) {
            let v = c + vec2<f32>(f32(i), f32(j));
            let r = azar(v);
            let giro = r.x * 6.283;
            let e = q - v - 0.15 - r.xy * 0.7;
            let d = vec2<f32>(e.x * cos(giro) + e.y * sin(giro), (e.y * cos(giro) - e.x * sin(giro)) * 1.8);
            if length(d) < 0.18 + r.z * 0.36 {
                discard;
            }
        }
    }
}

#ifdef PREPASS_FRAGMENT
@fragment
fn fragment(in: prepass_io::VertexOutput) -> prepass_io::FragmentOutput {
    agujerear(in);
    var out: prepass_io::FragmentOutput;
#ifdef UNCLIPPED_DEPTH_ORTHO_EMULATION
    out.frag_depth = in.unclipped_depth;
#endif
#ifdef NORMAL_PREPASS
    out.normal = vec4<f32>(normalize(in.world_normal) * 0.5 + 0.5, 1.0);
#endif
    return out;
}
#else
@fragment
fn fragment(in: prepass_io::VertexOutput) {
    agujerear(in);
}
#endif
