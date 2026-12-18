//! Candidatas A y B de la prueba de NavMesh (documento 02 §4), por región (planta):
//! - A: `vleue_navigator` 0.17 → su generación es la triangulación 2D de `polyanya` 0.18
//!   (contorno + obstáculos); rutas con `polyanya`.
//! - B: generación con `rerecast` 0.5.1 (núcleo de `bevy_rerecast`) + rutas con `polyanya`.
//! Ejecutar: `cargo run --release`.

mod geom;
use geom::*;
use glam::{Vec2, Vec3};

/// A: obstáculos = proyección XZ de cada pieza de colisión que ocupa la franja del cuerpo
/// ([cota + 0,2, cota + 1,9] m). Huecos del forjado = celdas de 0,25 m sin forjado bajo los pies.
fn build_a(t: &Tris, floor_y: f32, outer: &[Vec2]) -> polyanya::Mesh {
    let mut tri = polyanya::Triangulation::from_outer_edges(outer);
    tri.set_agent_radius(AGENT_RADIUS);
    let boxes = &t.boxes;
    for (lo, hi) in boxes {
        if hi[1] > floor_y + 0.2 && lo[1] < floor_y + 1.9 {
            tri.add_obstacle([Vec2::new(lo[0], lo[2]), Vec2::new(hi[0], lo[2]), Vec2::new(hi[0], hi[2]), Vec2::new(lo[0], hi[2])]);
        }
    }
    if floor_y > 0.0 {
        // Celdas de 0,25 m sin forjado (cara superior a la cota) dentro de la huella; cada
        // componente conexa se añade como un obstáculo rectangular (su caja).
        let floor_at = |x: f32, z: f32| boxes.iter().any(|(lo, hi)| (hi[1] - floor_y).abs() < 0.05 && x >= lo[0] && x <= hi[0] && z >= lo[2] && z <= hi[2]);
        let (step, n) = (0.25_f32, 96usize);
        let c = |i: usize| -12.0 + step * (i as f32 + 0.5);
        let mut hole = vec![false; n * n];
        for j in 0..n {
            for i in 0..n {
                hole[j * n + i] = !floor_at(c(i), c(j));
            }
        }
        let mut seen = vec![false; n * n];
        for start in 0..n * n {
            if !hole[start] || seen[start] {
                continue;
            }
            let (mut lo, mut hi) = ((n, n), (0, 0));
            let mut stack = vec![start];
            seen[start] = true;
            while let Some(k) = stack.pop() {
                let (i, j) = (k % n, k / n);
                lo = (lo.0.min(i), lo.1.min(j));
                hi = (hi.0.max(i), hi.1.max(j));
                for (di, dj) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                    let (ni, nj) = (i as i32 + di, j as i32 + dj);
                    if ni >= 0 && nj >= 0 && (ni as usize) < n && (nj as usize) < n {
                        let q = nj as usize * n + ni as usize;
                        if hole[q] && !seen[q] {
                            seen[q] = true;
                            stack.push(q);
                        }
                    }
                }
            }
            let (x0, z0, x1, z1) = (c(lo.0) - step / 2.0, c(lo.1) - step / 2.0, c(hi.0) + step / 2.0, c(hi.1) + step / 2.0);
            tri.add_obstacle([Vec2::new(x0, z0), Vec2::new(x1, z0), Vec2::new(x1, z1), Vec2::new(x0, z1)]);
        }
    }
    let mut mesh = tri.as_navmesh();
    mesh.bake();
    mesh
}

fn outer(region: usize) -> Vec<Vec2> {
    if region == 0 {
        vec![Vec2::new(-16.0, -20.0), Vec2::new(16.0, -20.0), Vec2::new(16.0, 16.0), Vec2::new(-16.0, 16.0)]
    } else {
        vec![Vec2::new(-12.0, -12.0), Vec2::new(12.0, -12.0), Vec2::new(12.0, 12.0), Vec2::new(-12.0, 12.0)]
    }
}

fn report(label: &str, ms: f64, start: [f32; 3], p: Option<Vec<[f32; 3]>>) {
    match p {
        Some(p) => println!("    {label}: {ms:.4} ms, {} tramos, {:.2} m", p.len(), path_len(start, &p)),
        None => println!("    {label}: {ms:.4} ms, SIN RUTA"),
    }
}

fn main() {
    if std::env::var("DEBUG_A").is_ok() { debug_a(); return; }
    let intact = load(&excluded(true, &[]));
    let broken = load(&excluded(true, &CASCADE_FROM_100));
    println!("geometría: {} triángulos; tras WallBreached 100: {}", intact.indices.len(), broken.indices.len());

    for (name, is_a) in [("A vleue_navigator (triangulación polyanya)", true), ("B rerecast + polyanya", false)] {
        println!("{name}");
        let generate = |t: &Tris, r: usize| -> polyanya::Mesh {
            if is_a {
                build_a(t, FLOORS[r], &outer(r))
            } else {
                let (p, d) = build_region(t, FLOORS[r]);
                polyanya::Mesh::try_from(polyanya::RecastFullMesh::new(p, d)).expect("importación")
            }
        };
        let (ms, meshes) = median_ms(11, || (0..3).map(|r| generate(&intact, r)).collect::<Vec<_>>());
        println!("  generación 3 regiones: {ms:.2} ms");
        let (ms, _) = median_ms(11, || (1..3).map(|r| generate(&broken, r)).collect::<Vec<_>>());
        println!("  regeneración tras WallBreached 100 (regiones P1 y P2): {ms:.2} ms");
        for (label, r, a, b) in QUERIES {
            let m = &meshes[r];
            let (ms, p) = median_ms(1001, || {
                if is_a {
                    m.path(Vec2::new(a[0], a[2]), Vec2::new(b[0], b[2])).map(|p| p.path.iter().map(|v| [v.x, a[1], v.y]).collect::<Vec<_>>())
                } else {
                    m.path_3d(Vec3::from_array(a), Vec3::from_array(b)).map(|p| p.iter().map(|v| v.to_array()).collect())
                }
            });
            report(label, ms, a, p);
        }
    }
}

#[allow(dead_code)]
fn debug_a() {
    let intact = load(&excluded(true, &[]));
    for (r, (label, _, a, b)) in [(0usize, QUERIES[0]), (2, QUERIES[3])] {
        let mut t0 = polyanya::Triangulation::from_outer_edges(&outer(r));
        let m0 = t0.as_navmesh();
        t0.set_agent_radius(AGENT_RADIUS);
        let m1 = build_a(&intact, FLOORS[r], &outer(r));
        for (n, m) in [("sin obstáculos", &m0), ("completa", &m1)] {
            let pa = Vec2::new(a[0], a[2]);
            let pb = Vec2::new(b[0], b[2]);
            println!(
                "{label} [{n}]: capas {} polígonos {} a∈malla {} b∈malla {} ruta {:?}",
                m.layers.len(),
                m.layers.iter().map(|l| l.polygons.len()).sum::<usize>(),
                m.point_in_mesh(pa),
                m.point_in_mesh(pb),
                m.path(pa, pb).map(|p| p.length)
            );
        }
    }
}
