// Público del coliseo: encapuchados que se balancean y saltan con la música.
// `uv.x` es propio de cada uno; `uv.y` vale 1 en los ojos, que brillan.
#import bevy_pbr::{
    mesh_functions,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    forward_io::{Vertex, VertexOutput, FragmentOutput},
    mesh_view_bindings::globals,
    view_transformations::position_world_to_clip,
}

struct Animo {
    // x: latido; y: energía de la música.
    datos: vec4<f32>,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> animo: Animo;

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let mundo = mesh_functions::get_world_from_local(v.instance_index);
    var p = v.position;
    let f = v.uv.x;
    let t = globals.time;
    // Unos saltan mucho y otros casi nada.
    let gana = fract(f * 7.31);
    p.y += animo.datos.x * gana * gana * (0.18 + 0.4 * animo.datos.y);
    p.x += sin(t * (1.1 + gana) + f * 40.0) * 0.05;
    let w = mesh_functions::mesh_position_local_to_world(mundo, vec4<f32>(p, 1.0));
    out.world_position = w;
    out.position = position_world_to_clip(w.xyz);
    out.world_normal = mesh_functions::mesh_normal_local_to_world(v.normal, v.instance_index);
#ifdef VERTEX_UVS_A
    out.uv = v.uv;
#endif
#ifdef VERTEX_COLORS
    out.color = v.color;
#endif
#ifdef VERTEX_OUTPUT_INSTANCE_INDEX
    out.instance_index = v.instance_index;
#endif
    return out;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);
    var out: FragmentOutput;
    if in.uv.y > 0.5 {
        out.color = vec4(pbr.material.base_color.rgb * (0.8 + animo.datos.x), 1.0);
    } else {
        out.color = apply_pbr_lighting(pbr);
    }
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
