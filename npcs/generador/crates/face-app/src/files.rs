//! Portrait files.

use std::io;
use std::path::Path;

use bevy_face::Profile;

/// File name of a face: its code without the characters file systems reject.
pub fn file_name(profile: &Profile) -> String {
    let name: String = profile
        .to_string()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    format!("{name}.png")
}

/// Write RGBA pixels as an opaque PNG.
pub fn save_png(path: &Path, width: u32, height: u32, rgba: &[u8]) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let rgb: Vec<u8> = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|pixel| &pixel[..3])
        .copied()
        .collect();
    let file = io::BufWriter::new(std::fs::File::create(path)?);
    let mut encoder = png::Encoder::new(file, width, height);
    encoder.set_color(png::ColorType::Rgb);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&rgb)?;
    writer.finish()?;
    Ok(())
}

/// Profiles from text with one code per line, and the lines that are not codes.
pub fn parse_codes(text: &str) -> (Vec<Profile>, Vec<String>) {
    let (mut profiles, mut errors) = (Vec::new(), Vec::new());
    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        match line.parse() {
            Ok(profile) => profiles.push(profile),
            Err(error) => errors.push(format!("line {}: {error}", index + 1)),
        }
    }
    (profiles, errors)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_face::{Extra, Presentation};

    #[test]
    fn reads_codes_and_reports_bad_lines() {
        let profile = Profile::new(7, 30, Presentation::Neutral);
        let (profiles, errors) = parse_codes(&format!("\n {profile} \nnonsense\n"));
        assert_eq!(profiles, [profile]);
        assert_eq!(errors.len(), 1);
        assert!(errors[0].starts_with("line 3:"));
    }

    #[test]
    fn the_longest_file_names_fit() {
        // Every option of a goalkeeper or captain, and a body of their own.
        let mut longest = Profile::new(u32::MAX, 60, Presentation::Neutral);
        for &item in Extra::ALL {
            longest = longest.with_extra(item, u8::MAX);
        }
        longest = longest.with_physique(longest.physique());
        assert!(file_name(&longest).len() <= 255);
        let mut longest = Profile::citizen(u32::MAX, 60, Presentation::Neutral);
        for &item in Extra::ALL {
            longest = longest.with_extra(item, u8::MAX);
        }
        longest = longest.with_physique(longest.physique());
        assert!(file_name(&longest).len() <= 255);
    }

    #[test]
    fn file_names_are_plain() {
        let name = file_name(&Profile::new(7, 30, Presentation::Neutral));
        assert!(
            name.strip_suffix(".png")
                .unwrap()
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-')
        );
    }
}
