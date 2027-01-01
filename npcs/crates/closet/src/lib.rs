//! Garments that were made elsewhere, one folder for each: `garment.toml` says
//! where it goes and who wears it, and `garment.glb` is its light model, made
//! by `tools/import_garment.py`. See `docs/prendas.md`.
//!
//! ```no_run
//! let closet = closet::Closet::open()?;
//! let bag = closet.find("leather-handbag")?;
//! println!("{} has {} triangles", bag.name, bag.shape.indices.len() / 3);
//! # Ok::<(), String>(())
//! ```

mod model;
mod sheet;

use std::path::{Path, PathBuf};

use body_core::Garment;

/// All garments that there are, by name.
#[derive(Default)]
pub struct Closet {
    garments: Vec<Garment>,
}

impl Closet {
    /// The garments of the project, and those that are only on this computer.
    pub fn open() -> Result<Self, String> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        Self::in_folders(&["garments", "garments-local"].map(|name| root.join(name)))
    }

    /// Folders with a folder for each garment. Those that do not exist are
    /// empty, and so are garments that have not been imported yet.
    pub fn in_folders(folders: &[PathBuf]) -> Result<Self, String> {
        let mut garments: Vec<Garment> = Vec::new();
        for folder in folders {
            let Ok(entries) = std::fs::read_dir(folder) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.join("garment.toml").is_file() && path.join("garment.glb").is_file() {
                    garments.push(load(&path)?);
                }
            }
        }
        garments.sort_by(|a, b| a.id.cmp(&b.id));
        if let Some(pair) = garments.windows(2).find(|pair| pair[0].id == pair[1].id) {
            return Err(format!("there are two garments called {}", pair[0].id));
        }
        Ok(Self { garments })
    }

    pub fn garments(&self) -> &[Garment] {
        &self.garments
    }

    pub fn find(&self, id: &str) -> Result<&Garment, String> {
        let found = self.garments.iter().find(|garment| garment.id == id);
        found.ok_or_else(|| {
            let all: Vec<&str> = self.garments.iter().map(|g| g.id.as_str()).collect();
            format!("no garment called {id}; there are: {}", all.join(", "))
        })
    }

    /// The garment with this name, or all those of the uniform with this name.
    /// Some of them may be for men and others for women: see [`Garment::suits`].
    pub fn named(&self, name: &str) -> Result<Vec<&Garment>, String> {
        let part = |own: &&Garment| own.uniform.as_deref() == Some(name);
        let uniform: Vec<&Garment> = self.garments.iter().filter(part).collect();
        match uniform.is_empty() {
            true => self.find(name).map(|own| vec![own]),
            false => Ok(uniform),
        }
    }
}

fn load(folder: &Path) -> Result<Garment, String> {
    let read = |name: &str| {
        let path = folder.join(name);
        std::fs::read(&path).map_err(|error| format!("cannot read {}: {error}", path.display()))
    };
    let own = |error: String| format!("{}: {error}", folder.display());
    let id = folder.file_name().unwrap_or_default().to_string_lossy();
    let text = String::from_utf8(read("garment.toml")?).map_err(|error| own(error.to_string()))?;
    let mut garment = sheet::parse(&id, &text).map_err(own)?;
    let (shape, sheet, arms) = model::parse(&read("garment.glb")?).map_err(own)?;
    garment.shape = shape;
    garment.arms = arms;
    garment.sheet = sheet.into();
    Ok(garment)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_garments_can_be_worn() {
        let closet = Closet::open().unwrap();
        assert!(!closet.garments().is_empty());
        for garment in closet.garments() {
            let shape = &garment.shape;
            assert_eq!(shape.positions.len(), shape.uvs.len(), "{}", garment.id);
            let count = shape.indices.len() / 3;
            assert!((500..=8000).contains(&count), "{}: {count}", garment.id);
            assert!(garment.sheet.side.is_power_of_two() && garment.sheet.side <= 1024);
            assert!(garment.ages.0 >= face_core::ADULT, "{}", garment.id);
        }
    }

    #[test]
    fn a_uniform_has_a_name_of_its_own() {
        let closet = Closet::open().unwrap();
        let uniform = closet.named("guardia-civil").unwrap();
        assert_eq!(uniform.len(), 7);
        assert_eq!(closet.named("leather-handbag").unwrap().len(), 1);
        assert!(closet.named("space-suit").is_err());
        for garment in closet.garments() {
            // Whoever reads the name elsewhere counts on it.
            let plain = |name: &str| name.chars().all(|c| c.is_ascii_lowercase() || c == '-');
            assert!(
                garment.uniform.as_deref().is_none_or(plain),
                "{}",
                garment.id
            );
            assert!(
                closet
                    .find(garment.uniform.as_deref().unwrap_or(""))
                    .is_err()
            );
        }
    }

    #[test]
    fn unknown_names_say_what_there_is() {
        let error = Closet::open().unwrap().find("space-suit").unwrap_err();
        assert!(error.contains("leather-handbag"), "{error}");
    }
}
