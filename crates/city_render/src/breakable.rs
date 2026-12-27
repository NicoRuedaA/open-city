//! Objetos que reaccionan a las explosiones (mobiliario urbano, árboles,
//! estatuas y muebles). Aquí solo se describen: vida, masa y cajas de
//! choque. La física y el daño los pone `city_app::blast`.
//!
//! La entidad con [`Breakable`] es la raíz del objeto: sus mallas son hijas,
//! así que mover, tumbar o borrar la raíz mueve el objeto entero.

use bevy::prelude::*;

/// Clase de objeto: decide vida, masa y qué le pasa al romperse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PropKind {
    /// Árbol o palmera: se parte por la base y cae entero.
    Tree,
    /// Farola o mástil: se tumba.
    Lamp,
    /// Estatua: aguanta mucho; al vencer, cae del pedestal.
    Statue,
    /// Bloque de piedra: no se mueve, se rompe; si pierde el apoyo, cae.
    Stone,
    /// Reloj de pie.
    Clock,
    Bench,
    Bin,
    Bollard,
    /// Macetero.
    Planter,
    /// Seto o mata con raíz: no se mueve, se deshace.
    Hedge,
    /// Marquesina, quiosco o caseta: no se mueve, se rompe.
    Shelter,
    /// Mueble: se desplaza y se rompe.
    Furniture,
    /// Silla: ligera, sale despedida suelta.
    Chair,
    /// Sombrilla de terraza: se vence por el pie.
    Parasol,
    /// Tabique o panel de interior: no se mueve, se rompe.
    Panel,
    /// Paño de fachada: se rompe; si pierde el de abajo, cae.
    Facade,
    /// Tramo de cubierta: cae cuando pierde lo que lo sostiene.
    Roof,
    /// Luna de escaparate con su marco.
    Glass,
    /// Toldo: se desprende y se queda tendido.
    Awning,
    /// Poste de marquesina: se tumba.
    Post,
}

impl PropKind {
    /// Puntos de vida. Referencia: un paño de fachada tiene 400 y un misil
    /// hace 1.100 en el centro.
    pub fn max_hp(self) -> f32 {
        match self {
            Self::Tree => 450.0,
            Self::Lamp => 220.0,
            Self::Statue => 1500.0,
            Self::Stone => 650.0,
            Self::Clock => 300.0,
            Self::Bench => 200.0,
            Self::Bin => 90.0,
            Self::Bollard => 300.0,
            Self::Planter => 260.0,
            Self::Hedge => 160.0,
            Self::Shelter => 600.0,
            Self::Furniture => 140.0,
            Self::Chair => 70.0,
            Self::Parasol => 90.0,
            Self::Panel => 200.0,
            Self::Facade => 400.0,
            Self::Roof => 420.0,
            Self::Glass => 45.0,
            Self::Awning => 70.0,
            Self::Post => 200.0,
        }
    }

    pub fn mass_kg(self) -> f32 {
        match self {
            Self::Tree => 900.0,
            Self::Lamp => 160.0,
            Self::Statue => 1800.0,
            Self::Stone => 3000.0,
            Self::Clock => 250.0,
            Self::Bench => 90.0,
            Self::Bin => 25.0,
            Self::Bollard => 60.0,
            Self::Planter | Self::Hedge => 300.0,
            Self::Shelter => 2500.0,
            Self::Furniture => 45.0,
            Self::Chair => 5.0,
            Self::Parasol => 14.0,
            Self::Panel => 200.0,
            Self::Facade => 2200.0,
            Self::Roof => 1600.0,
            Self::Glass => 70.0,
            Self::Awning => 35.0,
            Self::Post => 120.0,
        }
    }

    /// Al quedarse sin vida se tumba entero en vez de romperse en trozos.
    pub fn topples(self) -> bool {
        matches!(self, Self::Tree | Self::Lamp | Self::Statue | Self::Clock | Self::Parasol | Self::Awning | Self::Post)
    }

    /// Velocidad (m/s) a la que un coche se lo lleva por delante; `None`, lo para.
    pub fn ram_ms(self) -> Option<f32> {
        match self {
            Self::Chair | Self::Bin | Self::Parasol | Self::Furniture => Some(2.0),
            Self::Hedge | Self::Glass => Some(3.5),
            Self::Bench | Self::Planter => Some(5.0),
            Self::Bollard | Self::Post => Some(7.0),
            Self::Lamp | Self::Clock => Some(9.0),
            Self::Shelter => Some(14.0),
            Self::Tree | Self::Statue | Self::Stone | Self::Panel | Self::Facade | Self::Roof | Self::Awning => None,
        }
    }

    /// Un golpe que no lo rompe lo desplaza.
    pub fn slides(self) -> bool {
        matches!(self, Self::Bench | Self::Bin | Self::Planter | Self::Furniture | Self::Chair)
    }

    /// Color de los trozos.
    pub fn color(self) -> [f32; 3] {
        match self {
            Self::Tree => [0.36, 0.28, 0.20],
            Self::Lamp | Self::Bin | Self::Bollard => [0.24, 0.25, 0.26],
            Self::Statue => [0.22, 0.32, 0.32],
            Self::Stone => [0.62, 0.54, 0.47],
            Self::Clock => [0.68, 0.57, 0.47],
            Self::Bench | Self::Furniture => [0.45, 0.32, 0.21],
            Self::Chair => [0.55, 0.56, 0.57],
            Self::Parasol => [0.80, 0.77, 0.70],
            // Barro y tierra: el verde sale en hojas.
            Self::Planter => [0.30, 0.22, 0.16],
            Self::Hedge => [0.16, 0.25, 0.10],
            Self::Shelter => [0.62, 0.60, 0.55],
            Self::Panel => [0.70, 0.68, 0.63],
            Self::Facade => [0.80, 0.71, 0.57],
            Self::Roof => [0.58, 0.32, 0.22],
            Self::Glass => [0.30, 0.42, 0.46],
            Self::Awning => [0.50, 0.24, 0.20],
            Self::Post => [0.24, 0.25, 0.26],
        }
    }
}

/// Caja de choque local a la raíz.
#[derive(Debug, Clone, Copy)]
pub struct PropBox {
    pub center: Vec3,
    pub size: Vec3,
    pub rot: Quat,
}

/// Vida común de objetos, muebles y personas. Los paños de edificio la
/// llevan en su nodo (se guarda con la partida) y los coches en
/// `VehicleDamage`, que además controla su deformación.
#[derive(Component, Debug, Clone, Copy)]
pub struct Vida {
    pub hp: f32,
    pub max: f32,
}

impl Vida {
    pub fn new(max: f32) -> Self {
        Self { hp: max, max }
    }
}

/// Objetos que lo sostienen y cuánto carga en cada uno. Cuando queda en pie
/// menos de `need` (de 0 a 1) del apoyo, cae.
#[derive(Component, Debug, Clone)]
pub struct RestsOn {
    pub on: Vec<(Entity, f32)>,
    pub need: f32,
}

impl RestsOn {
    /// Aguanta con la mitad de sus apoyos.
    pub fn half(on: Vec<(Entity, f32)>) -> Self {
        Self { on, need: 0.5 }
    }

    /// Los necesita todos.
    pub fn all(on: Vec<(Entity, f32)>) -> Self {
        Self { on, need: 0.99 }
    }

    pub fn holds(&self, standing: impl Fn(Entity) -> bool) -> bool {
        let all: f32 = self.on.iter().map(|x| x.1).sum();
        let left: f32 = self.on.iter().filter(|x| standing(x.0)).map(|x| x.1).sum();
        left >= all * self.need
    }
}

/// Sitio de un paño en su frente. Decide qué se sostiene y qué cae.
#[derive(Component, Debug, Clone, Copy)]
pub struct FacadeSlot {
    pub front: u32,
    pub col: u16,
    pub row: u16,
}

/// Vano (en paños) que un muro salva sin apoyo debajo, si tiene muro firme a
/// los dos lados.
const ARCH_PANELS: usize = 3;

/// Paños de un frente que se han quedado sin apoyo. `standing[fila][columna]`.
pub fn unsupported(standing: &[Vec<bool>]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut below: Vec<bool> = Vec::new();
    for (r, row) in standing.iter().enumerate() {
        let firm: Vec<bool> = row.iter().enumerate().map(|(c, s)| *s && (r == 0 || below.get(c) == Some(&true))).collect();
        let mut held = firm.clone();
        let mut c = 0;
        while c < row.len() {
            let start = c;
            while c < row.len() && row[c] && !firm[c] {
                c += 1;
            }
            let arch = c > start && c - start <= ARCH_PANELS && start > 0 && firm[start - 1] && firm.get(c) == Some(&true);
            held[start..c].fill(arch);
            if !arch {
                out.extend((start..c).map(|c| (r, c)));
            }
            c = c.max(start + 1);
        }
        below = held;
    }
    out
}

/// Objeto ya tumbado: el siguiente golpe que lo venza lo rompe en trozos.
#[derive(Component)]
pub struct Fallen;

#[derive(Component, Debug, Clone)]
pub struct Breakable {
    pub kind: PropKind,
    /// Alto total (m): brazo con el que cae lo que se tumba.
    pub height_m: f32,
    pub boxes: Vec<PropBox>,
    /// `false`: adorno sin colisión hasta que algo lo mueve.
    pub solid: bool,
    /// Color de los trozos.
    pub color: [f32; 3],
}

/// Mueble puesto a mano en una planta alta de un edificio: sigue a su interior y
/// cae si se queda sin suelo (`city_app::furniture`).
#[derive(Component)]
pub struct Upstairs;

impl Breakable {
    pub fn new(kind: PropKind, height_m: f32, boxes: Vec<PropBox>) -> Self {
        Self { kind, height_m, boxes, solid: true, color: kind.color() }
    }

    /// Mueble de una sola caja apoyada en el origen.
    pub fn furniture(size: Vec3, solid: bool) -> Self {
        Self {
            solid,
            ..Self::new(
                PropKind::Furniture,
                size.y,
                vec![PropBox { center: Vec3::Y * size.y / 2.0, size, rot: Quat::IDENTITY }],
            )
        }
    }

    /// Punto del objeto más cercano a `p` (mundo), con la raíz en `tf`.
    pub fn closest_point(&self, tf: &Transform, p: Vec3) -> Vec3 {
        let local = tf.compute_affine().inverse().transform_point3(p);
        self.boxes
            .iter()
            .map(|b| {
                let q = b.rot.inverse() * (local - b.center);
                let h = b.size / 2.0;
                tf.transform_point(b.center + b.rot * q.clamp(-h, h))
            })
            .min_by(|a, b| a.distance_squared(p).total_cmp(&b.distance_squared(p)))
            .unwrap_or(tf.translation)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn falls_when_less_than_half_the_support_is_left() {
        let [a, b, c] = [1, 2, 3].map(|i| Entity::from_raw_u32(i).unwrap());
        let r = RestsOn::half(vec![(a, 2.0), (b, 1.0), (c, 1.0)]);
        assert!(r.holds(|_| true));
        assert!(r.holds(|e| e == a));
        assert!(!r.holds(|e| e == b));
        assert!(!r.holds(|_| false));
        assert!(!RestsOn::all(r.on).holds(|e| e != c), "un dintel no se queda cogido por un lado");
    }

    /// Un hueco pequeño no derriba lo de encima; uno ancho, sí.
    #[test]
    fn walls_arch_over_small_gaps_only() {
        let wall = |gap: std::ops::Range<usize>| -> Vec<Vec<bool>> {
            (0..4).map(|r| (0..8).map(|c| r != 1 || !gap.contains(&c)).collect()).collect()
        };
        assert!(unsupported(&wall(0..0)).is_empty());
        assert!(unsupported(&wall(2..5)).is_empty());
        assert_eq!(unsupported(&wall(2..6)).len(), 8);
        // En la esquina no hay muro al otro lado que sujete.
        assert_eq!(unsupported(&wall(0..1)), vec![(2, 0), (3, 0)]);
    }

    #[test]
    fn closest_point_uses_the_surface_not_the_center() {
        let b = Breakable::furniture(Vec3::new(2.0, 1.0, 1.0), true);
        let tf = Transform::from_xyz(10.0, 0.0, 0.0);
        // A 1 m del canto, aunque el centro esté a 2 m.
        assert!((b.closest_point(&tf, Vec3::new(12.0, 0.5, 0.0)) - Vec3::new(11.0, 0.5, 0.0)).length() < 1e-4);
        // Girado 90°: ahora el lado largo va en Z.
        let tf = tf.with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2));
        assert!((b.closest_point(&tf, Vec3::new(12.0, 0.5, 0.0)) - Vec3::new(10.5, 0.5, 0.0)).length() < 1e-4);
        // Dentro: distancia cero.
        let inside = Vec3::new(10.0, 0.5, 0.3);
        assert!(b.closest_point(&tf, inside).distance(inside) < 1e-4);
    }
}
