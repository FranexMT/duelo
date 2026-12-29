// Suelo del valle: al color de los vértices le suma pinceladas de hierba o de tierra.
// `uv.x` dice cuánto detalle lleva y `uv.y`, cuánta tierra hay.
#import bevy_pbr::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
    forward_io::{VertexOutput, FragmentOutput},
}

@group(#{MATERIAL_BIND_GROUP}) @binding(100) var detalle: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(101) var muestreo: sampler;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);
    let p = in.world_position.xz;
    // Dos escalas giradas entre sí: la repetición no se nota.
    let a = textureSample(detalle, muestreo, p / 4.0).rg;
    let b = textureSample(detalle, muestreo, vec2<f32>(p.x * 0.8 - p.y * 0.6, p.x * 0.6 + p.y * 0.8) / 13.0).rg;
    let d = a * 0.65 + b * 0.35;
    let tono = mix(d.r, d.g, in.uv.y);
    let fuerza = in.uv.x * mix(1.25, 0.95, in.uv.y);
    let color = pbr.material.base_color.rgb * (1.0 + (tono - 0.5) * fuerza);
    pbr.material.base_color = alpha_discard(pbr.material, vec4<f32>(color, 1.0));

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
