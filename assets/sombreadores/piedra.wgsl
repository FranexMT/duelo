// Piedra de la cripta y del coliseo: desgaste, musgo, charcos, arena y marcas del suelo.
// Todo sale de la posición en el mundo: las piezas repetidas dejan de parecer iguales.
#import bevy_pbr::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::globals,
}

struct Lugar {
    // x: 1 en el coliseo; y: sala de la cripta; z: latido de la música; w: su energía.
    datos: vec4<f32>,
    runa: vec4<f32>,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> lugar: Lugar;

const AZUL = vec3<f32>(0.03, 0.34, 0.95);
const ROJO = vec3<f32>(0.90, 0.05, 0.03);

fn azar(p: vec2<f32>) -> f32 {
    var q = fract(p * vec2<f32>(0.1031, 0.1030));
    q += dot(q, q.yx + 33.33);
    return fract((q.x + q.y) * q.x);
}

fn ruido(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(azar(i), azar(i + vec2(1.0, 0.0)), u.x), mix(azar(i + vec2(0.0, 1.0)), azar(i + vec2(1.0, 1.0)), u.x), u.y);
}

// Línea suave de grosor `g` alrededor de cero.
fn linea(d: f32, g: f32) -> f32 {
    let s = fwidth(d) + 0.012;
    return 1.0 - smoothstep(g - s, g + s, abs(d));
}

fn tramo(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let d = b - a;
    return length(p - a - d * clamp(dot(p - a, d) / dot(d, d), 0.0, 1.0));
}

// Un signo inventado por casilla, con trazos entre seis puntos.
fn signo(p: vec2<f32>, n: f32) -> f32 {
    var d = tramo(p, vec2(0.0, -0.32), vec2(0.0, 0.32));
    let k = vec3(azar(vec2(n, 3.0)), azar(vec2(n, 7.0)), azar(vec2(n, 11.0)));
    let lado = select(-0.2, 0.2, k.x > 0.5);
    d = min(d, tramo(p, vec2(0.0, 0.32 - k.y * 0.3), vec2(lado, 0.1 - k.y * 0.2)));
    d = min(d, tramo(p, vec2(0.0, -0.05 - k.z * 0.2), vec2(select(lado, -lado, k.z > 0.4), -0.28 + k.x * 0.3)));
    return 1.0 - smoothstep(0.022, 0.05, d);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);
    let p = in.world_position.xyz;
    var c = pbr.material.base_color.rgb;
    var brillo = vec3(0.0);
    let coliseo = lugar.datos.x > 0.5;
    let late = lugar.datos.z;
    let r = length(p.xz);

    if in.world_normal.y > 0.6 && abs(p.y) < 0.6 {
        let ancho = ruido(p.xz * 0.33 + 5.0);
        let medio = ruido(p.xz * 1.4);
        let fino = ruido(p.xz * 7.0);
        if coliseo {
            // Arena barrida por el viento sobre las losas.
            let capa = smoothstep(0.10, 0.42, ancho * 0.55 + medio * 0.3 + smoothstep(7.0, 15.0, r) * 0.25);
            let ondas = 0.5 + 0.5 * sin(p.x * 5.0 + p.z * 2.0 + ancho * 9.0 + medio * 3.0);
            let arena = vec3(0.40, 0.335, 0.26) * (0.74 + 0.22 * medio + 0.16 * fino + 0.07 * ondas);
            c = mix(c * vec3(0.86, 0.80, 0.76), arena, 0.35 + 0.6 * capa);
            // Cada luchador tiene su mitad, su color y su marca de salida.
            let lado = mix(AZUL, ROJO, smoothstep(-0.05, 0.05, p.x));
            c = mix(c, lado * 0.42 * (0.7 + 0.6 * medio), 0.34 * (1.0 - smoothstep(6.9, 7.1, r)));
            let gasto = 0.45 + 0.55 * smoothstep(0.25, 0.6, medio * 0.6 + fino * 0.4);
            var cal = max(linea(r - 7.2, 0.11), linea(r - 1.5, 0.06));
            cal = max(cal, linea(p.x, 0.05) * step(1.5, r) * step(r, 7.2));
            c = mix(c, vec3(0.86, 0.80, 0.70), cal * gasto * 0.85);
            let salida = length(p.xz - vec2(sign(p.x) * 3.0, 0.0));
            c = mix(c, lado, linea(salida - 0.8, 0.07) * gasto);
            brillo = lado * linea(r - 7.55, 0.05) * (0.25 + 1.6 * late);
        } else {
            c *= 0.62 + 0.42 * ancho + 0.22 * medio + 0.12 * fino;
            // Musgo: más junto a los muros y en la segunda sala.
            let orilla = smoothstep(6.0, 15.5, max(abs(p.x), abs(p.z)));
            let musgo = smoothstep(0.62, 0.82, ruido(p.xz * 0.6 + 20.0) * 0.6 + medio * 0.25 + orilla * 0.28 + lugar.datos.y * 0.08);
            c = mix(c, vec3(0.10, 0.17, 0.06) * (0.6 + 0.9 * fino), musgo * 0.85);
            // Charcos: oscuros y pulidos, devuelven la luz de las antorchas.
            let agua = smoothstep(0.66, 0.72, ruido(p.xz * 0.38 + 41.0) * 0.85 + medio * 0.15) * (1.0 - musgo);
            c *= 1.0 - 0.45 * agua;
            pbr.material.perceptual_roughness = mix(pbr.material.perceptual_roughness, 0.16, agua);
            pbr.material.reflectance = mix(pbr.material.reflectance, vec3(0.8), agua);
            // Ondas en el agua.
            let t = globals.time;
            pbr.N = normalize(pbr.N + agua * 0.025 * vec3(sin(p.x * 9.0 + t * 1.3), 0.0, cos(p.z * 8.0 - t * 1.1)));
            // Círculo de runas grabado, que se enciende a compás.
            let a = atan2(p.z, p.x) / 6.283185 * 36.0;
            let q = vec2((fract(a) - 0.5) * r * 6.283185 / 36.0, r - 6.75);
            let talla = max(max(linea(r - 6.2, 0.035), linea(r - 7.3, 0.035)), signo(q, floor(a)));
            c *= 1.0 - 0.6 * talla;
            brillo = lugar.runa.rgb * talla * (0.22 + 1.9 * late) * (0.75 + 0.5 * medio);
            // Niebla rasante que se arrastra junto a los muros.
            let bruma = ruido(p.xz * 0.35 + vec2(t * 0.12, -t * 0.07)) * ruido(p.xz * 0.9 - vec2(t * 0.1, t * 0.05));
            brillo += vec3(0.05, 0.055, 0.10) * bruma * orilla;
        }
    } else {
        // Muros y columnas: humedad que sube del suelo y chorretones que bajan.
        let lateral = p.x + p.z;
        let mancha = ruido(vec2(lateral * 0.5, p.y * 0.35));
        let chorro = ruido(vec2(lateral * 2.4, p.y * 0.22 + 9.0));
        if coliseo {
            c *= vec3(1.0, 0.91, 0.84) * (0.80 + 0.34 * mancha);
            let arena = 1.0 - smoothstep(0.0, 0.5 + mancha * 0.7, p.y);
            c = mix(c, vec3(0.40, 0.33, 0.25), arena * 0.7);
            // En la mitad izquierda, las telas rojas son azules.
            if p.x < 0.0 && c.r > c.g * 3.0 {
                c = vec3(c.g * 0.8, c.r * 0.30, c.r * 0.95);
            }
        } else if c.r < c.g * 3.0 {
            c *= 0.70 + 0.42 * mancha + 0.10 * chorro;
            c *= 1.0 - 0.32 * smoothstep(0.62, 0.85, chorro);
            let verde = (1.0 - smoothstep(0.1, 1.5 + mancha * 1.6, p.y)) * smoothstep(0.35, 0.65, ruido(vec2(lateral * 1.6, p.y * 1.5)) + lugar.datos.y * 0.1);
            c = mix(c, vec3(0.09, 0.16, 0.06), verde * 0.7);
        }
    }

    pbr.material.base_color = alpha_discard(pbr.material, vec4(c, pbr.material.base_color.a));
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr);
    out.color = vec4(out.color.rgb + brillo, out.color.a);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
