//! Los ficheros de una ciudad pueden venir comprimidos con zstd, con su nombre de siempre: se reconocen por la
//! marca del principio y se abren al leerlos, en el hilo de la lectura. Los modelos grandes ocupan así la quinta
//! parte. Los hace `tools/ciudades/comprime.py`.

use bevy::asset::io::{AssetReader, AssetReaderError, AssetSource, AssetSourceBuilder, ErasedAssetReader, PathStream, Reader, VecReader};
use std::io::Read;
use std::path::Path;

/// Con lo que empieza todo lo comprimido con zstd.
const MARK: [u8; 4] = [0x28, 0xb5, 0x2f, 0xfd];

/// Abre `bytes` si vienen comprimidos; si no, los devuelve igual.
pub fn unpack(bytes: Vec<u8>) -> std::io::Result<Vec<u8>> {
    if !bytes.starts_with(&MARK) {
        return Ok(bytes);
    }
    let mut open = Vec::with_capacity(bytes.len() * 5);
    ruzstd::decoding::StreamingDecoder::new(bytes.as_slice()).map_err(std::io::Error::other)?.read_to_end(&mut open)?;
    Ok(open)
}

/// La carpeta `path`, abriendo lo que venga comprimido.
pub fn source(path: &str) -> AssetSourceBuilder {
    let mut plain = AssetSource::get_default_reader(path.to_owned());
    let mut source = AssetSourceBuilder::platform_default(path, None);
    source.reader = Box::new(move || Box::new(Unpacking(plain())));
    source
}

struct Unpacking(Box<dyn ErasedAssetReader>);

impl AssetReader for Unpacking {
    async fn read<'a>(&'a self, path: &'a Path) -> Result<impl Reader + 'a, AssetReaderError> {
        let mut bytes = Vec::new();
        self.0.read(path).await?.read_to_end(&mut bytes).await?;
        Ok(VecReader::new(unpack(bytes)?))
    }

    async fn read_meta<'a>(&'a self, path: &'a Path) -> Result<impl Reader + 'a, AssetReaderError> {
        self.0.read_meta(path).await
    }

    async fn read_directory<'a>(&'a self, path: &'a Path) -> Result<Box<PathStream>, AssetReaderError> {
        self.0.read_directory(path).await
    }

    async fn is_directory<'a>(&'a self, path: &'a Path) -> Result<bool, AssetReaderError> {
        self.0.is_directory(path).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// «Calle Mayor, Calle Mayor, Calle Mayor» comprimido con la orden `zstd`.
    const PACKED: &[u8] = &[0x28, 0xb5, 0x2f, 0xfd, 0x20, 0x25, 0xa5, 0x00, 0x00, 0x70, 0x43, 0x61, 0x6c, 0x6c, 0x65, 0x20, 0x4d, 0x61, 0x79, 0x6f, 0x72, 0x2c, 0x20, 0x43, 0x01, 0x00, 0x50, 0x4f, 0x25];

    #[test]
    fn packed_files_are_opened_and_the_rest_left_alone() {
        assert_eq!(unpack(PACKED.to_vec()).unwrap(), b"Calle Mayor, Calle Mayor, Calle Mayor");
        assert_eq!(unpack(b"glTF y lo que sea".to_vec()).unwrap(), b"glTF y lo que sea");
        assert!(unpack(PACKED[..12].to_vec()).is_err(), "a medias, da error y no media malla");
    }

    /// Por donde los lee el juego: una carpeta con uno comprimido y otro sin comprimir.
    #[test]
    fn the_city_folder_opens_them_on_the_way() {
        let dir = std::env::temp_dir().join(format!("comprimidos-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.glb"), PACKED).unwrap();
        std::fs::write(dir.join("b.glb"), b"suelto").unwrap();
        let reader = (source(&dir.to_string_lossy()).reader)();
        let read = |name: &str| {
            bevy::tasks::block_on(async {
                let mut bytes = Vec::new();
                reader.read(Path::new(name)).await.unwrap().read_to_end(&mut bytes).await.unwrap();
                bytes
            })
        };
        assert_eq!((read("a.glb").len(), read("b.glb")), (37, b"suelto".to_vec()));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
