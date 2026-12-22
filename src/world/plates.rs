//! Pictures from the optional pak: the painted sky and the sheet of effect sprites.
//!
//! `sky/panorama.png` holds four panoramas of the upper sky, stacked top to bottom: dusk, night,
//! dawn and storm, each a full turn of azimuth by ninety degrees of elevation with the zenith at
//! the top and the sun's azimuth (at night, the afterglow's) in the middle. The sky shader blends
//! them over the procedural sky by the same night, dawn and storm amounts that drive it, and tints
//! the horizon (and so the fog and the ambient light) towards each panorama's horizon.
//!
//! `fx/sprites.png` is a sheet of flipbooks, [`SPRITE_COLUMNS`] frames across and one effect per
//! row: smoke, splash, flash. The particle shader draws a frame of the row in place of the
//! procedural smoke, spray and muzzle flash.
//!
//! Either picture that is missing, of the wrong size, or not a PNG leaves its effect procedural.
use glam::Vec4;

/// A picture to upload as sRGB with alpha.
#[derive(Debug)]
pub struct Plate {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

pub const SKY: &str = "sky/panorama.png";
pub const SPRITES: &str = "fx/sprites.png";
/// The four panoramas of the sky, in the order they are stacked.
pub const SKIES: usize = 4;
/// Frames across the sprite sheet, and effects down it.
pub const SPRITE_COLUMNS: u32 = 8;
pub const SPRITE_ROWS: u32 = 4;

/// Reads an 8-bit RGB or RGBA PNG of exactly `width` × `height`.
pub fn decode(bytes: &[u8], width: u32, height: u32, alpha: bool) -> Result<Plate, String> {
    let mut d = png::Decoder::new(std::io::Cursor::new(bytes));
    d.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = d.read_info().map_err(|e| e.to_string())?;
    let info = reader.info();
    if (info.width, info.height) != (width, height) {
        return Err(format!(
            "{}x{}, the game reads {width}x{height}",
            info.width, info.height
        ));
    }
    let mut buf = vec![0; reader.output_buffer_size().ok_or("too large")?];
    let frame = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    let pixels = (width * height) as usize;
    let rgba = match (frame.color_type, frame.bit_depth) {
        (png::ColorType::Rgba, png::BitDepth::Eight) => buf[..pixels * 4].to_vec(),
        (png::ColorType::Rgb, png::BitDepth::Eight) if alpha => {
            return Err("no alpha; effects need their transparent edges".into());
        }
        (png::ColorType::Rgb, png::BitDepth::Eight) => buf[..pixels * 3]
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|[r, g, b]| [*r, *g, *b, 255])
            .collect(),
        other => return Err(format!("{other:?} pixels")),
    };
    Ok(Plate {
        width,
        height,
        rgba,
    })
}

fn linear(c: u8) -> f32 {
    let c = c as f32 / 255.;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// The mean linear colour of each panorama's lowest twentieth, its horizon.
pub fn horizons(sky: &Plate) -> [Vec4; SKIES] {
    let panel = sky.height / SKIES as u32;
    std::array::from_fn(|i| {
        let rows = (panel / 20).max(1);
        let first = (i as u32 + 1) * panel - rows;
        let mut sum = Vec4::ZERO;
        for y in first..first + rows {
            for x in 0..sky.width {
                let at = ((y * sky.width + x) * 4) as usize;
                let p = &sky.rgba[at..at + 3];
                sum += Vec4::new(linear(p[0]), linear(p[1]), linear(p[2]), 0.);
            }
        }
        (sum / (rows * sky.width) as f32).truncate().extend(1.)
    })
}

/// The pictures of a pak, and the reasons for any it refused.
#[derive(Default)]
pub struct Plates {
    pub sky: Option<Plate>,
    pub sprites: Option<Plate>,
    pub refused: Vec<String>,
}

/// Size of each picture the game reads.
pub const SKY_SIZE: (u32, u32) = (2048, 2048);
pub const SPRITES_SIZE: (u32, u32) = (2048, 1024);

pub fn unpack(bytes: &[u8]) -> Plates {
    let mut out = Plates::default();
    let Ok(pak) = pak::Pak::parse(bytes) else {
        return out;
    };
    let mut read = |name: &str, (w, h): (u32, u32), alpha: bool| {
        let entry = pak.find(name)?;
        match pak.read(entry).and_then(|b| decode(&b, w, h, alpha)) {
            Ok(p) => Some(p),
            Err(e) => {
                out.refused.push(format!("{name}: {e}"));
                None
            }
        }
    };
    let sky = read(SKY, SKY_SIZE, false);
    let sprites = read(SPRITES, SPRITES_SIZE, true);
    out.sky = sky;
    out.sprites = sprites;
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(w: u32, h: u32, rgb: [u8; 3]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut e = png::Encoder::new(&mut out, w, h);
        e.set_color(png::ColorType::Rgb);
        e.set_depth(png::BitDepth::Eight);
        let mut writer = e.write_header().unwrap();
        let data: Vec<u8> = (0..w * h).flat_map(|_| rgb).collect();
        writer.write_image_data(&data).unwrap();
        writer.finish().unwrap();
        out
    }

    #[test]
    fn pictures_are_read_at_their_size_only() {
        let p = decode(&png(8, 4, [255, 128, 0]), 8, 4, false).unwrap();
        assert_eq!(p.rgba.len(), 8 * 4 * 4);
        assert_eq!(&p.rgba[..4], &[255, 128, 0, 255]);
        assert!(
            decode(&png(8, 4, [0; 3]), 8, 8, false)
                .unwrap_err()
                .contains("8x4")
        );
        assert!(decode(b"not a png", 8, 4, false).is_err());
        assert!(
            decode(&png(8, 4, [255, 128, 0]), 8, 4, true).is_err(),
            "effects need alpha"
        );
    }

    #[test]
    fn each_panorama_has_its_own_horizon() {
        let mut sky = decode(&png(4, 80, [0; 3]), 4, 80, false).unwrap();
        // Paint the last row of the second panorama white.
        for x in 0..4 {
            let at = ((39 * 4 + x) * 4) as usize;
            sky.rgba[at..at + 3].copy_from_slice(&[255; 3]);
        }
        let h = horizons(&sky);
        assert_eq!(h[0], Vec4::new(0., 0., 0., 1.));
        assert!((h[1].x - 1.).abs() < 1e-6 && h[1].w == 1.);
    }

    #[test]
    fn a_pak_without_pictures_has_none() {
        let pak = pak::build(&[("sfx/x-01.ogg", b"x")], 3).unwrap();
        let p = unpack(&pak);
        assert!(p.sky.is_none() && p.sprites.is_none() && p.refused.is_empty());
        let small = png(16, 16, [9; 3]);
        let pak = pak::build(&[(SKY, small.as_slice())], 3).unwrap();
        let p = unpack(&pak);
        assert!(p.sky.is_none() && p.refused.len() == 1);
    }
}
