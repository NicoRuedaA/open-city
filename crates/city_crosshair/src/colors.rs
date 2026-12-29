//! Los ocho colores de mira disponibles; el color guardado en `ajustes.json` es su clave.

/// Un color de la paleta de la mira. Valores sRGB, como en el shader original.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReticleColorPreset {
    pub name: &'static str,
    pub key: &'static str,
    pub rgba: [f32; 4],
}

pub const PRESETS: [ReticleColorPreset; 8] = [
    ReticleColorPreset {
        name: "LIGHT BLUE",
        key: "light_blue",
        rgba: [0.729, 0.902, 0.992, 0.95],
    },
    ReticleColorPreset {
        name: "WHITE",
        key: "white",
        rgba: [1.0, 1.0, 1.0, 0.97],
    },
    ReticleColorPreset {
        name: "MINT GREEN",
        key: "mint_green",
        rgba: [0.60, 1.0, 0.78, 0.97],
    },
    ReticleColorPreset {
        name: "SUN YELLOW",
        key: "sun_yellow",
        rgba: [1.0, 0.93, 0.45, 0.97],
    },
    ReticleColorPreset {
        name: "TANGERINE",
        key: "tangerine",
        rgba: [1.0, 0.66, 0.27, 0.97],
    },
    ReticleColorPreset {
        name: "ROSE PINK",
        key: "rose_pink",
        rgba: [1.0, 0.60, 0.80, 0.97],
    },
    ReticleColorPreset {
        name: "CHERRY RED",
        key: "cherry_red",
        rgba: [1.0, 0.36, 0.36, 0.97],
    },
    ReticleColorPreset {
        name: "AQUA",
        key: "aqua",
        rgba: [0.42, 0.95, 1.0, 0.97],
    },
];

pub struct ReticleColors;

impl ReticleColors {
    pub const COUNT: usize = PRESETS.len();
    pub const DEFAULT_INDEX: usize = 0;
    pub const DEFAULT_NAME: &'static str = PRESETS[0].name;

    pub fn name(index: usize) -> &'static str {
        PRESETS[index.min(Self::COUNT - 1)].name
    }

    pub fn key(index: usize) -> &'static str {
        PRESETS[index.min(Self::COUNT - 1)].key
    }

    pub fn rgba(index: usize) -> [f32; 4] {
        PRESETS[index.min(Self::COUNT - 1)].rgba
    }

    /// Nombre para el menú de ajustes en español.
    pub fn label(index: usize) -> &'static str {
        match index.min(Self::COUNT - 1) {
            0 => "Azul claro",
            1 => "Blanco",
            2 => "Verde menta",
            3 => "Amarillo sol",
            4 => "Mandarina",
            5 => "Rosa",
            6 => "Rojo cereza",
            _ => "Agua",
        }
    }

    /// Posición de un color por su nombre (`WHITE`, `white`) o su clave (`sun_yellow`,
    /// `SUN-YELLOW`). `None` si no es ninguno de la paleta.
    pub fn index_from_key(key: &str) -> Option<usize> {
        let want = normalize(key);
        PRESETS
            .iter()
            .position(|p| normalize(p.key) == want || normalize(p.name) == want)
    }

    /// Color por nombre; si no existe, el primero (azul claro).
    pub fn from_name(name: &str) -> [f32; 4] {
        Self::index_from_key(name).map_or(PRESETS[0].rgba, |i| PRESETS[i].rgba)
    }

    /// Color por posición; fuera de la lista, el último (como `ReticleColors.FromIndex`).
    pub fn from_index(index: usize) -> [f32; 4] {
        Self::rgba(index)
    }

    /// Siguiente color de la paleta (tecla `O`).
    pub fn next_index(index: usize) -> usize {
        (index.min(Self::COUNT - 1) + 1) % Self::COUNT
    }

    /// Color anterior de la paleta (flecha izquierda en Ajustes).
    pub fn previous_index(index: usize) -> usize {
        (index.min(Self::COUNT - 1) + Self::COUNT - 1) % Self::COUNT
    }
}

fn normalize(s: &str) -> String {
    s.trim().to_ascii_uppercase().replace(['_', '-'], " ")
}
