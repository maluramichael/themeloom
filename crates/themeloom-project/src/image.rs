//! PNG files that keep the pixel format of the bitmap they stand for:
//! palettized bitmaps become indexed PNGs, 24-bit ones RGB, 32-bit ones RGBA.

use std::collections::HashMap;

use png::{BitDepth, ColorType, Decoder, Encoder, Transformations};
use themeloom_core::Dib;

/// Encodes a bitmap in the PNG color type that matches its own format.
pub fn encode_png(dib: &Dib) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut enc = Encoder::new(&mut out, dib.width, dib.height);
    let data = match dib.bpp {
        1 | 4 | 8 => {
            // PNG has no pixels outside the palette. Windows shows those as
            // black, and so does `Dib`.
            let used = dib.indices.iter().max().map_or(1, |&m| m as usize + 1);
            let mut palette: Vec<u8> = dib
                .palette
                .iter()
                .flat_map(|p| [p[0], p[1], p[2]])
                .collect();
            if palette.len() < used * 3 {
                palette.resize(used * 3, 0);
            }
            enc.set_color(ColorType::Indexed);
            enc.set_depth(match dib.bpp {
                1 => BitDepth::One,
                4 => BitDepth::Four,
                _ => BitDepth::Eight,
            });
            enc.set_palette(palette);
            pack_indices(dib)
        }
        24 => {
            enc.set_color(ColorType::Rgb);
            dib.rgba
                .chunks_exact(4)
                .flat_map(|p| [p[0], p[1], p[2]])
                .collect()
        }
        _ => {
            enc.set_color(ColorType::Rgba);
            dib.rgba.clone()
        }
    };
    let mut w = enc.write_header().map_err(|e| e.to_string())?;
    w.write_image_data(&data).map_err(|e| e.to_string())?;
    w.finish().map_err(|e| e.to_string())?;
    Ok(out)
}

fn pack_indices(dib: &Dib) -> Vec<u8> {
    let bpp = dib.bpp as usize;
    let per_byte = 8 / bpp;
    let mut out = Vec::new();
    for row in dib.indices.chunks_exact(dib.width as usize) {
        for px in row.chunks(per_byte) {
            let mut b = 0u8;
            for (i, &v) in px.iter().enumerate() {
                b |= v << (8 - bpp * (i + 1));
            }
            out.push(b);
        }
    }
    out
}

/// Decodes any PNG. Indexed images without transparency keep their palette;
/// everything else becomes 24 bpp (no alpha channel) or 32 bpp.
pub fn decode_png(bytes: &[u8]) -> Result<Dib, String> {
    let open = |t: Transformations| {
        let mut dec = Decoder::new(std::io::Cursor::new(bytes));
        dec.set_transformations(t);
        dec.read_info().map_err(|e| e.to_string())
    };
    let raw = open(Transformations::IDENTITY)?;
    let info = raw.info();
    if info.color_type == ColorType::Indexed && info.trns.is_none() {
        return decode_indexed(raw);
    }
    drop(raw);
    let mut reader = open(Transformations::EXPAND | Transformations::STRIP_16)?;
    let mut buf = vec![0; reader.output_buffer_size().ok_or("image too large")?];
    let info = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    let px = &buf[..info.buffer_size()];
    let mut dib = Dib::new_rgba(info.width, info.height);
    let (step, alpha) = match info.color_type {
        ColorType::Rgba => (4, true),
        ColorType::Rgb => (3, false),
        ColorType::GrayscaleAlpha => (2, true),
        ColorType::Grayscale => (1, false),
        ColorType::Indexed => return Err("unexpected indexed PNG".into()),
    };
    for (d, s) in dib.rgba.chunks_exact_mut(4).zip(px.chunks_exact(step)) {
        let (r, g, b) = if step >= 3 {
            (s[0], s[1], s[2])
        } else {
            (s[0], s[0], s[0])
        };
        d.copy_from_slice(&[r, g, b, if alpha { s[step - 1] } else { 255 }]);
    }
    dib.bpp = if alpha { 32 } else { 24 };
    Ok(dib)
}

fn decode_indexed(mut reader: png::Reader<std::io::Cursor<&[u8]>>) -> Result<Dib, String> {
    let palette: Vec<[u8; 4]> = reader
        .info()
        .palette
        .as_ref()
        .ok_or("indexed PNG without a palette")?
        .chunks_exact(3)
        .map(|c| [c[0], c[1], c[2], 255])
        .collect();
    let mut buf = vec![0; reader.output_buffer_size().ok_or("image too large")?];
    let info = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    let bits = info.bit_depth as usize;
    let per_byte = 8 / bits;
    let mask = ((1u16 << bits) - 1) as u8;
    let mut dib = Dib::new_rgba(info.width, info.height);
    // Windows has no 2-bit bitmaps.
    dib.bpp = if bits == 2 { 4 } else { bits as u16 };
    dib.palette = palette;
    for row in buf[..info.buffer_size()].chunks_exact(info.line_size) {
        for x in 0..info.width as usize {
            let shift = 8 - bits * (x % per_byte + 1);
            dib.indices.push((row[x / per_byte] >> shift) & mask);
        }
    }
    dib.refresh_from_palette();
    Ok(dib)
}

/// Brings a decoded PNG to the bit depth the style uses for it, because image
/// editors rarely keep it. A palettized bitmap that gained too many colors
/// becomes a 24-bit one, which XP handles the same way.
pub fn fit_depth(mut dib: Dib, depth: u16) -> Result<Dib, String> {
    if !matches!(depth, 1 | 4 | 8 | 24 | 32) {
        return Err(format!(
            "{depth} is not a bitmap depth, use 1, 4, 8, 24 or 32"
        ));
    }
    if dib.bpp == depth {
        return Ok(dib);
    }
    if depth == 32 {
        return Ok(true_color(dib, 32));
    }
    if dib.rgba.chunks_exact(4).any(|p| p[3] != 255) {
        return Err(format!(
            "a {depth}-bit bitmap has no alpha channel, paint the transparent key color instead"
        ));
    }
    if depth == 24 {
        return Ok(true_color(dib, 24));
    }
    let max = 1usize << depth;
    if dib.is_palettized() && dib.palette.len() <= max {
        dib.bpp = depth;
        return Ok(dib);
    }
    if reduce_to_palette(&mut dib, max) {
        dib.bpp = depth;
        return Ok(dib);
    }
    if depth == 1 {
        return Err("a 1-bit mask can only have two colors".into());
    }
    Ok(true_color(dib, 24))
}

fn true_color(mut dib: Dib, bpp: u16) -> Dib {
    dib.bpp = bpp;
    dib.palette.clear();
    dib.indices.clear();
    dib
}

/// Builds a sorted palette if the image has at most `max` colors.
fn reduce_to_palette(dib: &mut Dib, max: usize) -> bool {
    let mut colors: Vec<[u8; 4]> = Vec::new();
    let mut seen: HashMap<[u8; 4], u8> = HashMap::new();
    for p in dib.rgba.chunks_exact(4) {
        let c = [p[0], p[1], p[2], p[3]];
        if seen.insert(c, 0).is_none() {
            if colors.len() == max {
                return false;
            }
            colors.push(c);
        }
    }
    colors.sort_unstable();
    for (i, c) in colors.iter().enumerate() {
        seen.insert(*c, i as u8);
    }
    dib.indices = dib
        .rgba
        .chunks_exact(4)
        .map(|p| seen[&[p[0], p[1], p[2], p[3]]])
        .collect();
    dib.palette = colors;
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn indexed(bpp: u16, width: u32, indices: Vec<u8>, colors: u8) -> Dib {
        let height = indices.len() as u32 / width;
        let mut d = Dib::new_rgba(width, height);
        d.bpp = bpp;
        d.palette = (0..colors).map(|i| [i * 3, 7, 255 - i, 255]).collect();
        d.indices = indices;
        d.refresh_from_palette();
        d
    }

    #[test]
    fn every_depth_survives_png() {
        let mut rgb = Dib::new_rgba(2, 1);
        rgb.bpp = 24;
        rgb.set_pixel(0, 0, [255, 0, 255, 255]);
        rgb.set_pixel(1, 0, [1, 2, 3, 255]);
        let mut rgba = Dib::new_rgba(2, 1);
        // Color under zero alpha counts: some styles rely on it.
        rgba.set_pixel(0, 0, [9, 8, 7, 0]);
        rgba.set_pixel(1, 0, [1, 2, 3, 128]);
        for d in [
            indexed(1, 9, vec![1, 0, 1, 0, 1, 0, 1, 0, 1], 2),
            indexed(4, 3, vec![1, 2, 5, 0, 4, 3], 6),
            indexed(8, 2, vec![0, 77], 78),
            rgb,
            rgba,
        ] {
            assert_eq!(decode_png(&encode_png(&d).unwrap()).unwrap(), d, "{d:?}");
        }
    }

    #[test]
    fn index_outside_the_palette_stays_black() {
        let d = indexed(4, 2, vec![0, 9], 2);
        let back = decode_png(&encode_png(&d).unwrap()).unwrap();
        assert_eq!(back.rgba, d.rgba);
        assert_eq!(back.pixel(1, 0), [0, 0, 0, 255]);
    }

    #[test]
    fn editor_output_returns_to_the_old_depth() {
        let d = indexed(4, 3, vec![1, 2, 5, 0, 4, 3], 6);
        let as_rgba = true_color(d.clone(), 32);
        let back = fit_depth(as_rgba, 4).unwrap();
        assert_eq!((back.bpp, back.rgba), (4, d.rgba));
    }

    #[test]
    fn too_many_colors_become_24_bit_but_not_for_masks() {
        let mut d = Dib::new_rgba(20, 1);
        for x in 0..20 {
            d.set_pixel(x, 0, [x as u8, 0, 0, 255]);
        }
        assert_eq!(fit_depth(d.clone(), 4).unwrap().bpp, 24);
        assert!(fit_depth(d, 1).is_err());
    }

    #[test]
    fn alpha_is_refused_where_the_style_has_none() {
        assert!(fit_depth(Dib::new_rgba(1, 1), 24).is_err());
        assert!(fit_depth(Dib::new_rgba(1, 1), 8).is_err());
        assert!(fit_depth(Dib::new_rgba(1, 1), 7).is_err());
    }
}
