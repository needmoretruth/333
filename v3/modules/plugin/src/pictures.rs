//! Pictures of a plugin, turned into plain pixels: the window then reads no
//! picture format of a stranger, only a width, a height and colours.

use n333_plugin::limits;
use std::io::Cursor;
use std::path::Path;

/// The folder of the plain pixels beside a plugin's files; no file of a plugin
/// can have its name.
pub(crate) const DIR: &str = ".px";

/// The longest side the window is given: more than it ever draws.
const SHOWN: u32 = 2048;

/// Whether `name` is a picture by its ending.
pub(crate) fn is_one(name: &str) -> bool {
    [".png", ".jpg", ".jpeg"].iter().any(|e| name.to_ascii_lowercase().ends_with(e))
}

/// Writes the pixels of the picture `file` into the folder `to`; prints where.
pub(crate) fn one(file: &Path, to: &Path) -> Result<String, String> {
    let name = file.file_name().and_then(|n| n.to_str()).ok_or("no name")?;
    std::fs::create_dir_all(to).and_then(|()| std::fs::copy(file, to.join(name))).map_err(|e| format!("{}: {e}", to.display()))?;
    turn(to, name)?;
    Ok(to.join(DIR).join(name).display().to_string())
}

/// The picture `name` in `dir`, read whole within its limits.
pub(crate) fn read(dir: &Path, name: &str) -> Result<image::DynamicImage, String> {
    let wrong = |e: String| format!("{name}: {e}");
    if !is_one(name) {
        return Err(wrong("a picture is a PNG or a JPEG".into()));
    }
    let bytes = std::fs::read(dir.join(name)).map_err(|e| wrong(e.to_string()))?;
    let mut r = image::ImageReader::new(Cursor::new(bytes)).with_guessed_format().map_err(|e| wrong(e.to_string()))?;
    let mut most = image::Limits::default();
    (most.max_image_width, most.max_image_height) = (Some(limits::PICTURE_SIDE), Some(limits::PICTURE_SIDE));
    most.max_alloc = Some(u64::from(limits::PICTURE_SIDE) * u64::from(limits::PICTURE_SIDE) * 8);
    r.limits(most);
    r.decode().map_err(|e| wrong(format!("{e} (a picture has at most {0} x {0} pixels)", limits::PICTURE_SIDE)))
}

/// Writes the pixels of the picture `name` in `dir`: its width and height, 4 bytes
/// each, the most significant first, then red, green, blue and alpha of each pixel.
pub(crate) fn turn(dir: &Path, name: &str) -> Result<(), String> {
    let mut p = read(dir, name)?;
    if p.width().max(p.height()) > SHOWN {
        p = p.resize(SHOWN, SHOWN, image::imageops::FilterType::Triangle);
    }
    let p = p.into_rgba8();
    let mut out = [p.width().to_be_bytes(), p.height().to_be_bytes()].concat();
    out.extend_from_slice(p.as_raw());
    let to = dir.join(DIR).join(name);
    let made = to.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(&to, out));
    made.map_err(|e| format!("{name}: {e}"))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_becomes_pixels_and_a_huge_one_is_refused() {
        let d = std::env::temp_dir().join(format!("333-plugin-px-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        image::RgbaImage::from_pixel(3, 2, image::Rgba([1, 2, 3, 255])).save(d.join("a.png")).unwrap();
        turn(&d, "a.png").unwrap();
        let px = std::fs::read(d.join(DIR).join("a.png")).unwrap();
        assert_eq!((px.len(), px.get(..12).unwrap()), (8 + 24, [0, 0, 0, 3, 0, 0, 0, 2, 1, 2, 3, 255].as_slice()));
        // The head of a PNG that says 60000 x 60000, as a file of a few bytes can.
        image::GrayImage::new(limits::PICTURE_SIDE + 1, 1).save(d.join("wide.png")).unwrap();
        assert!(turn(&d, "wide.png").unwrap_err().contains("at most"));
        std::fs::write(d.join("no.png"), b"not a picture").unwrap();
        assert!(turn(&d, "no.png").is_err() && turn(&d, "a.svg").is_err());
        let _ = std::fs::remove_dir_all(&d);
    }
}
