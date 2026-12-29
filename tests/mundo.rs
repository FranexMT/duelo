use bevy::{prelude::*, state::app::StatesPlugin};
use duelo3d::{actor::*, mundo::*, objetos::Cofre, partida::*};

#[test]
fn los_tres_sellos_abren_el_trono_en_cualquier_orden() {
    for orden in [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ] {
        let mut viaje = Viaje::default();
        for i in orden {
            assert_eq!(viaje.actualizar(SITIOS[3].1, 0, 0.), Evento::Nada);
            assert_eq!(viaje.actualizar(SITIOS[i].1, 0, 0.), Evento::Guardia(i));
            assert_eq!(viaje.actualizar(SITIOS[i].1, 1, 0.), Evento::Nada);
            assert_eq!(viaje.actualizar(SITIOS[i].1, 0, 0.), Evento::Sello(i));
            assert_eq!(viaje.actualizar(SITIOS[i].1, 0, 0.), Evento::Nada);
        }
        assert_eq!(viaje.actualizar(SITIOS[3].1, 0, 0.), Evento::Guardia(3));
        assert_eq!(viaje.actualizar(SITIOS[3].1, 0, 0.), Evento::Victoria);
    }
}

#[test]
fn explorar_fuera_de_la_cripta_obtener_cofres_y_terminar() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, Reglas))
        .insert_resource(Partida {
            modo: Modo::Mundo,
            ..default()
        });
    let w = app.world_mut();
    w.resource_mut::<NextState<Pantalla>>().set(Pantalla::Juego);
    w.run_system_cached(empezar).unwrap();
    let jugador = w
        .query_filtered::<Entity, With<Jugador>>()
        .single(w)
        .unwrap();
    app.update();
    for (i, (_, pos)) in SITIOS.into_iter().enumerate() {
        app.world_mut()
            .get_mut::<Transform>(jugador)
            .unwrap()
            .translation = pos + Vec3::X * 6.;
        app.update();
        let w = app.world_mut();
        assert_eq!(w.resource::<Partida>().viaje.activo, Some(i));
        let enemigos: Vec<_> = w
            .query_filtered::<Entity, (With<Actor>, Without<Jugador>)>()
            .iter(w)
            .collect();
        assert_eq!(enemigos.len(), GUARDIAS[i].len());
        for e in enemigos {
            w.despawn(e);
        }
        app.update();
    }
    let w = app.world_mut();
    assert_eq!(w.query::<&Cofre>().iter(w).count(), 3);
    assert!(w.resource::<Partida>().victoria);
    w.run_system_cached(empezar).unwrap();
    assert_eq!(w.resource::<Partida>().viaje.sellos(), 0);
}
