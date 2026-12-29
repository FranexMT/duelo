// Hierba del valle: cada brizna se mece con el viento y se aparta de quien la pisa.
// En `uv.y` viene la altura dentro de la brizna, de 0 en la raíz a 1 en la punta.
#import bevy_pbr::{
    mesh_functions,
    forward_io::{Vertex, VertexOutput},
    view_transformations::position_world_to_clip,
}

struct Viento {
    // Dónde está el héroe y, en `w`, los segundos transcurridos.
    heroe: vec4<f32>,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> viento: Viento;

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let mundo = mesh_functions::get_world_from_local(v.instance_index);
    var p = mesh_functions::mesh_position_local_to_world(mundo, vec4<f32>(v.position, 1.0));
    let alto = v.uv.y * v.uv.y;
    let t = viento.heroe.w;

    // Rachas anchas que cruzan el prado y un temblor propio de cada brizna.
    let racha = sin(p.x * 0.22 + p.z * 0.16 - t * 1.5) * 0.5 + 0.5;
    let temblor = sin(t * 4.2 + v.uv.x * 6.283);
    let mece = alto * (0.05 + 0.20 * racha + 0.035 * temblor);
    p.x += mece;
    p.z += mece * 0.6;
    p.y -= mece * 0.35;

    // Bajo los pies se abre y se aplasta.
    let d = p.xz - viento.heroe.xz;
    let cerca = (1.0 - smoothstep(0.25, 1.15, length(d))) * (1.0 - smoothstep(0.2, 1.4, viento.heroe.y));
    let aparta = normalize(d + vec2<f32>(0.001, 0.0)) * cerca * alto * 0.42;
    p.x += aparta.x;
    p.z += aparta.y;
    p.y -= cerca * alto * 0.24;

    out.world_position = p;
    out.position = position_world_to_clip(p.xyz);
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
#ifdef VISIBILITY_RANGE_DITHER
    out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(v.instance_index, mundo[3]);
#endif
    return out;
}
