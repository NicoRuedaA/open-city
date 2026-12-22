//! Perfilador por sistema (solo con `--features perfil`, que activa `bevy/trace`).
//!
//! Bevy abre un *span* por cada sistema que ejecuta; aquí se suma cuánto dura
//! cada uno, sin Tracy ni archivos de gigas. Los tiempos son **inclusivos**: un
//! sistema que lanza otros (p. ej. `run_physics_schedule`) contiene a los suyos,
//! y varios sistemas pueden correr a la vez en hilos distintos, así que la suma
//! de la tabla puede superar el tiempo de fotograma.

use bevy::log::tracing::{self, field::{Field, Visit}, span};
use bevy::log::tracing_subscriber::{layer::Context, registry::LookupSpan, Layer};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

#[derive(Default)]
struct Suma {
    ns: AtomicU64,
    veces: AtomicU64,
    max_ns: AtomicU64,
    /// Solo del fotograma en curso, para explicar los tirones.
    fot_ns: AtomicU64,
}

fn tabla() -> &'static Mutex<HashMap<String, Arc<Suma>>> {
    static T: OnceLock<Mutex<HashMap<String, Arc<Suma>>>> = OnceLock::new();
    T.get_or_init(Default::default)
}

/// Nombre del span: `nombre_del_span: valor` si trae campo `name` o mensaje.
#[derive(Default)]
struct Nombre(String);
impl Visit for Nombre {
    fn record_str(&mut self, f: &Field, v: &str) {
        if matches!(f.name(), "name" | "message") {
            self.0 = v.to_string();
        }
    }
    fn record_debug(&mut self, f: &Field, v: &dyn std::fmt::Debug) {
        if matches!(f.name(), "name" | "message") {
            self.0 = format!("{v:?}");
        }
    }
}

pub struct Perfilador;

thread_local! {
    static PILA: RefCell<Vec<(u64, Instant)>> = const { RefCell::new(Vec::new()) };
}

impl<S: tracing::Subscriber + for<'a> LookupSpan<'a>> Layer<S> for Perfilador {
    fn on_new_span(&self, attrs: &span::Attributes<'_>, id: &span::Id, ctx: Context<'_, S>) {
        let mut n = Nombre::default();
        attrs.record(&mut n);
        let base = attrs.metadata().name();
        let clave = match (base, n.0.is_empty()) {
            (_, true) => base.to_string(),
            ("system", _) => n.0,
            (_, false) => format!("{base} {}", n.0),
        };
        let suma = tabla().lock().unwrap().entry(clave).or_default().clone();
        if let Some(s) = ctx.span(id) {
            s.extensions_mut().insert(suma);
        }
    }
    fn on_enter(&self, id: &span::Id, _: Context<'_, S>) {
        PILA.with_borrow_mut(|p| p.push((id.into_u64(), Instant::now())));
    }
    fn on_exit(&self, id: &span::Id, ctx: Context<'_, S>) {
        let fin = Instant::now();
        let ini = PILA.with_borrow_mut(|p| {
            let i = p.iter().rposition(|(x, _)| *x == id.into_u64())?;
            Some(p.remove(i).1)
        });
        let (Some(ini), Some(s)) = (ini, ctx.span(id)) else { return };
        if let Some(suma) = s.extensions().get::<Arc<Suma>>() {
            let ns = (fin - ini).as_nanos() as u64;
            suma.ns.fetch_add(ns, Relaxed);
            suma.fot_ns.fetch_add(ns, Relaxed);
            suma.veces.fetch_add(1, Relaxed);
            suma.max_ns.fetch_max(ns, Relaxed);
        }
    }
}

/// Pone los contadores a cero (al empezar una fase de medición).
pub fn reiniciar() {
    for s in tabla().lock().unwrap().values() {
        s.ns.store(0, Relaxed);
        s.veces.store(0, Relaxed);
        s.max_ns.store(0, Relaxed);
    }
}

/// Cierra el fotograma. Si ha sido un tirón, devuelve lo que más ha tardado.
pub fn fotograma(ms: f64, tiron_ms: f64) -> Option<String> {
    let t = tabla().lock().unwrap();
    let mut v: Vec<(&String, f64)> = t.iter().map(|(k, s)| (k, s.fot_ns.swap(0, Relaxed) as f64 / 1e6)).collect();
    if ms < tiron_ms {
        return None;
    }
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    let v: Vec<String> = v.iter().take(28).map(|(k, ms)| format!("    {ms:6.1} {}", k.replace("bevy_", ""))).collect();
    Some(format!("TIRON {ms:.0} ms\n{}", v.join("\n")))
}

/// Los `n` spans más caros desde el último [`reiniciar`], en ms por fotograma.
pub fn informe(fotogramas: usize, n: usize) -> String {
    let t = tabla().lock().unwrap();
    let mut v: Vec<(&String, f64, f64, f64)> = t
        .iter()
        .filter(|(_, s)| s.veces.load(Relaxed) > 0)
        .map(|(k, s)| {
            let f = fotogramas.max(1) as f64;
            (k, s.ns.load(Relaxed) as f64 / 1e6 / f, s.veces.load(Relaxed) as f64 / f, s.max_ns.load(Relaxed) as f64 / 1e6)
        })
        .collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut out = String::from("ms/fotograma | veces/fotograma | peor ms | sistema\n");
    for (k, ms, veces, peor) in v.into_iter().take(n) {
        out += &format!("{ms:12.3} | {veces:15.2} | {peor:7.2} | {k}\n");
    }
    out
}
