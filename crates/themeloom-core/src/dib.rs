//! Device-independent bitmaps as stored in `RT_BITMAP` resources: a
//! `BITMAPINFOHEADER`, an optional palette and bottom-up pixel rows, without
//! the `BITMAPFILEHEADER` of a `.bmp` file.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DibError {
    Truncated,
    Unsupported(String),
}

impl fmt::Display for DibError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DibError::Truncated => f.write_str("bitmap data is truncated"),
            DibError::Unsupported(why) => write!(f, "unsupported bitmap: {why}"),
        }
    }
}

impl std::error::Error for DibError {}

/// A decoded bitmap. Pixels are straight (not premultiplied) RGBA, top-down.
///
/// The original encoding is remembered so a bitmap can be written back in the
/// same format, which keeps palettized and masked images exact.
#[derive(Clone, PartialEq, Eq)]
pub struct Dib {
    pub width: u32,
    pub height: u32,
    /// Bits per pixel of the source: 1, 4, 8, 24 or 32.
    pub bpp: u16,
    /// Palette for 1/4/8 bpp images, as RGBA with alpha 255.
    pub palette: Vec<[u8; 4]>,
    /// Palette indices (top-down) for palettized images, empty otherwise.
    pub indices: Vec<u8>,
    /// RGBA pixels, top-down, `width * height * 4` bytes.
    pub rgba: Vec<u8>,
}

impl fmt::Debug for Dib {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Dib({}x{}, {}bpp)", self.width, self.height, self.bpp)
    }
}

fn rd16(d: &[u8], o: usize) -> Result<u16, DibError> {
    d.get(o..o + 2)
        .map(|b| u16::from_le_bytes([b[0], b[1]]))
        .ok_or(DibError::Truncated)
}

fn rd32(d: &[u8], o: usize) -> Result<u32, DibError> {
    d.get(o..o + 4)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .ok_or(DibError::Truncated)
}

fn row_stride(width: u32, bpp: u16) -> usize {
    (width as usize * bpp as usize).div_ceil(32) * 4
}

const MAX_SIDE: i64 = 16384;

impl Dib {
    /// New 32bpp image filled with transparent black.
    pub fn new_rgba(width: u32, height: u32) -> Self {
        Dib {
            width,
            height,
            bpp: 32,
            palette: Vec::new(),
            indices: Vec::new(),
            rgba: vec![0; width as usize * height as usize * 4],
        }
    }

    pub fn is_palettized(&self) -> bool {
        self.bpp <= 8
    }

    /// Decodes an `RT_BITMAP` resource (also accepts a full `.bmp` file).
    pub fn decode(data: &[u8]) -> Result<Self, DibError> {
        let data = if data.starts_with(b"BM") && data.len() > 14 {
            &data[14..]
        } else {
            data
        };
        let header_size = rd32(data, 0)? as usize;
        if header_size < 40 {
            return Err(DibError::Unsupported(format!("header size {header_size}")));
        }
        let width = rd32(data, 4)? as i32 as i64;
        let raw_height = rd32(data, 8)? as i32 as i64;
        let bpp = rd16(data, 14)?;
        let compression = rd32(data, 16)?;
        let clr_used = rd32(data, 32)? as usize;
        if width <= 0 || raw_height == 0 || width > MAX_SIDE || raw_height.abs() > MAX_SIDE {
            return Err(DibError::Unsupported(format!("size {width}x{raw_height}")));
        }
        // BI_RGB, or BI_BITFIELDS with the standard 32bpp masks.
        let mut masks_len = 0;
        let rle = matches!((compression, bpp), (1, 8) | (2, 4));
        match (compression, bpp) {
            (0, _) | (1, 8) | (2, 4) => {}
            (3, 32) | (3, 16) => {
                masks_len = if header_size == 40 { 12 } else { 0 };
            }
            _ => {
                return Err(DibError::Unsupported(format!(
                    "compression {compression} at {bpp}bpp"
                )))
            }
        }
        if !matches!(bpp, 1 | 4 | 8 | 24 | 32) {
            return Err(DibError::Unsupported(format!("{bpp} bits per pixel")));
        }
        let top_down = raw_height < 0;
        let height = raw_height.unsigned_abs() as u32;
        let width = width as u32;

        let palette_len = if bpp <= 8 {
            if clr_used == 0 {
                1usize << bpp
            } else {
                clr_used.min(1 << bpp)
            }
        } else {
            0
        };
        let pal_off = header_size + masks_len;
        let mut palette = Vec::with_capacity(palette_len);
        for i in 0..palette_len {
            let o = pal_off + 4 * i;
            let p = data.get(o..o + 4).ok_or(DibError::Truncated)?;
            palette.push([p[2], p[1], p[0], 255]);
        }
        let pix_off = pal_off + 4 * palette_len;
        if rle {
            let src = data.get(pix_off..).ok_or(DibError::Truncated)?;
            let idx = decode_rle(src, width as usize, height as usize, bpp)?;
            let mut dib = Dib {
                width,
                height,
                bpp,
                palette,
                indices: Vec::with_capacity(idx.len()),
                rgba: vec![0u8; width as usize * height as usize * 4],
            };
            // RLE rows are bottom-up.
            for y in 0..height as usize {
                let src_row = if top_down { y } else { height as usize - 1 - y };
                dib.indices.extend_from_slice(
                    &idx[src_row * width as usize..(src_row + 1) * width as usize],
                );
            }
            dib.refresh_from_palette();
            return Ok(dib);
        }
        let stride = row_stride(width, bpp);
        let need = pix_off + stride * height as usize;
        if data.len() < need {
            return Err(DibError::Truncated);
        }

        let mut rgba = vec![0u8; width as usize * height as usize * 4];
        let mut indices = if bpp <= 8 {
            vec![0u8; width as usize * height as usize]
        } else {
            Vec::new()
        };
        for y in 0..height as usize {
            let src_row = if top_down { y } else { height as usize - 1 - y };
            let row = &data[pix_off + src_row * stride..pix_off + (src_row + 1) * stride];
            for x in 0..width as usize {
                let dst = (y * width as usize + x) * 4;
                let px: [u8; 4] = match bpp {
                    32 => [row[x * 4 + 2], row[x * 4 + 1], row[x * 4], row[x * 4 + 3]],
                    24 => [row[x * 3 + 2], row[x * 3 + 1], row[x * 3], 255],
                    _ => {
                        let per_byte = 8 / bpp as usize;
                        let byte = row[x / per_byte];
                        let shift = 8 - bpp as usize * (x % per_byte + 1);
                        let idx = (byte >> shift) & ((1u16 << bpp) - 1) as u8;
                        indices[y * width as usize + x] = idx;
                        *palette.get(idx as usize).unwrap_or(&[0, 0, 0, 255])
                    }
                };
                rgba[dst..dst + 4].copy_from_slice(&px);
            }
        }
        Ok(Dib {
            width,
            height,
            bpp,
            palette,
            indices,
            rgba,
        })
    }

    /// Recomputes RGBA from palette and indices (after a palette change).
    pub fn refresh_from_palette(&mut self) {
        if !self.is_palettized() {
            return;
        }
        for (i, &idx) in self.indices.iter().enumerate() {
            let p = *self.palette.get(idx as usize).unwrap_or(&[0, 0, 0, 255]);
            self.rgba[i * 4..i * 4 + 4].copy_from_slice(&p);
        }
    }

    /// Encodes as an `RT_BITMAP` resource in the image's own format.
    /// Palettized images keep their palette and indices; 24bpp drops alpha.
    pub fn encode(&self) -> Vec<u8> {
        self.encode_as(self.bpp)
    }

    /// Encodes with a chosen bit depth. Converting to a palettized depth is
    /// only possible if the image already carries a palette of that size.
    pub fn encode_as(&self, bpp: u16) -> Vec<u8> {
        let bpp = if bpp <= 8 && (!self.is_palettized() || self.bpp != bpp) {
            32
        } else {
            bpp
        };
        let w = self.width as usize;
        let h = self.height as usize;
        let stride = row_stride(self.width, bpp);
        let pal_len = if bpp <= 8 { self.palette.len() } else { 0 };
        let mut out = vec![0u8; 40 + 4 * pal_len + stride * h];
        out[0..4].copy_from_slice(&40u32.to_le_bytes());
        out[4..8].copy_from_slice(&(self.width as i32).to_le_bytes());
        out[8..12].copy_from_slice(&(self.height as i32).to_le_bytes());
        out[12..14].copy_from_slice(&1u16.to_le_bytes());
        out[14..16].copy_from_slice(&bpp.to_le_bytes());
        out[20..24].copy_from_slice(&((stride * h) as u32).to_le_bytes());
        if bpp <= 8 {
            out[32..36].copy_from_slice(&(pal_len as u32).to_le_bytes());
            for (i, p) in self.palette.iter().enumerate() {
                let o = 40 + 4 * i;
                out[o..o + 4].copy_from_slice(&[p[2], p[1], p[0], 0]);
            }
        }
        let pix = 40 + 4 * pal_len;
        for y in 0..h {
            let dst_row = pix + (h - 1 - y) * stride;
            for x in 0..w {
                let s = (y * w + x) * 4;
                let px = &self.rgba[s..s + 4];
                match bpp {
                    32 => {
                        let o = dst_row + x * 4;
                        out[o..o + 4].copy_from_slice(&[px[2], px[1], px[0], px[3]]);
                    }
                    24 => {
                        let o = dst_row + x * 3;
                        out[o..o + 3].copy_from_slice(&[px[2], px[1], px[0]]);
                    }
                    _ => {
                        let per_byte = 8 / bpp as usize;
                        let idx = self.indices[y * w + x];
                        let shift = 8 - bpp as usize * (x % per_byte + 1);
                        out[dst_row + x / per_byte] |= idx << shift;
                    }
                }
            }
        }
        out
    }

    /// Writes a standalone `.bmp` file.
    pub fn to_bmp_file(&self) -> Vec<u8> {
        let dib = self.encode();
        let pal = if self.bpp <= 8 {
            self.palette.len() * 4
        } else {
            0
        };
        let mut out = Vec::with_capacity(14 + dib.len());
        out.extend_from_slice(b"BM");
        out.extend_from_slice(&((14 + dib.len()) as u32).to_le_bytes());
        out.extend_from_slice(&[0; 4]);
        out.extend_from_slice(&((14 + 40 + pal) as u32).to_le_bytes());
        out.extend_from_slice(&dib);
        out
    }

    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let o = (y as usize * self.width as usize + x as usize) * 4;
        [
            self.rgba[o],
            self.rgba[o + 1],
            self.rgba[o + 2],
            self.rgba[o + 3],
        ]
    }

    pub fn set_pixel(&mut self, x: u32, y: u32, px: [u8; 4]) {
        let o = (y as usize * self.width as usize + x as usize) * 4;
        self.rgba[o..o + 4].copy_from_slice(&px);
    }
}

/// Decodes BI_RLE8 / BI_RLE4 data into palette indices, in file row order
/// (row 0 = first row in the stream).
fn decode_rle(src: &[u8], width: usize, height: usize, bpp: u16) -> Result<Vec<u8>, DibError> {
    let mut out = vec![0u8; width * height];
    let (mut x, mut y) = (0usize, 0usize);
    let mut i = 0usize;
    let put = |x: usize, y: usize, v: u8, out: &mut Vec<u8>| {
        if x < width && y < height {
            out[y * width + x] = v;
        }
    };
    while i + 1 < src.len() {
        let (count, value) = (src[i] as usize, src[i + 1]);
        i += 2;
        if count > 0 {
            for k in 0..count {
                let v = if bpp == 4 {
                    if k % 2 == 0 {
                        value >> 4
                    } else {
                        value & 0x0f
                    }
                } else {
                    value
                };
                put(x, y, v, &mut out);
                x += 1;
            }
            continue;
        }
        match value {
            0 => {
                x = 0;
                y += 1;
            }
            1 => break,
            2 => {
                let d = src.get(i..i + 2).ok_or(DibError::Truncated)?;
                x += d[0] as usize;
                y += d[1] as usize;
                i += 2;
            }
            n => {
                let n = n as usize;
                let bytes = if bpp == 4 { n.div_ceil(2) } else { n };
                let run = src.get(i..i + bytes).ok_or(DibError::Truncated)?;
                for k in 0..n {
                    let v = if bpp == 4 {
                        let b = run[k / 2];
                        if k % 2 == 0 {
                            b >> 4
                        } else {
                            b & 0x0f
                        }
                    } else {
                        run[k]
                    };
                    put(x, y, v, &mut out);
                    x += 1;
                }
                i += bytes + (bytes % 2);
            }
        }
        if y > height {
            break;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn rle8_decodes() {
        // 4x2 image: row0 (bottom) = 5 5 5 7, row1 = absolute 1 2 3, then EOB
        let src = [3, 5, 1, 7, 0, 0, 0, 3, 1, 2, 3, 0, 0, 1];
        let idx = super::decode_rle(&src, 4, 2, 8).unwrap();
        assert_eq!(idx, vec![5, 5, 5, 7, 1, 2, 3, 0]);
    }

    #[test]
    fn rle4_decodes() {
        let src = [4, 0x12, 0, 1];
        let idx = super::decode_rle(&src, 4, 1, 4).unwrap();
        assert_eq!(idx, vec![1, 2, 1, 2]);
    }

    use super::*;

    #[test]
    fn rgba_roundtrip_32bpp() {
        let mut d = Dib::new_rgba(3, 2);
        d.set_pixel(0, 0, [255, 0, 0, 128]);
        d.set_pixel(2, 1, [1, 2, 3, 4]);
        let back = Dib::decode(&d.encode()).unwrap();
        assert_eq!(back, d);
    }

    #[test]
    fn rgb_roundtrip_24bpp_has_row_padding() {
        let mut d = Dib::new_rgba(5, 3);
        for y in 0..3 {
            for x in 0..5 {
                d.set_pixel(x, y, [x as u8 * 40, y as u8 * 80, 7, 255]);
            }
        }
        d.bpp = 24;
        let enc = d.encode();
        assert_eq!(enc.len(), 40 + 16 * 3); // 5*3=15 bytes padded to 16
        assert_eq!(Dib::decode(&enc).unwrap().rgba, d.rgba);
    }

    #[test]
    fn palettized_4bpp_roundtrip() {
        let mut d = Dib {
            width: 3,
            height: 2,
            bpp: 4,
            palette: (0..16).map(|i| [i * 10, 0, 0, 255]).collect(),
            indices: vec![1, 2, 15, 0, 7, 3],
            rgba: vec![0; 24],
        };
        d.refresh_from_palette();
        let back = Dib::decode(&d.encode()).unwrap();
        assert_eq!(back.indices, d.indices);
        assert_eq!(back.rgba, d.rgba);
        assert_eq!(back.pixel(2, 0), [150, 0, 0, 255]);
    }

    #[test]
    fn one_bpp_mask() {
        let d = Dib {
            width: 9,
            height: 1,
            bpp: 1,
            palette: vec![[0, 0, 0, 255], [255, 255, 255, 255]],
            indices: vec![1, 0, 1, 0, 1, 0, 1, 0, 1],
            rgba: vec![0; 36],
        };
        let back = Dib::decode(&d.encode()).unwrap();
        assert_eq!(back.indices, d.indices);
    }

    #[test]
    fn rejects_garbage() {
        assert!(Dib::decode(&[0; 10]).is_err());
        let mut hdr = Dib::new_rgba(1, 1).encode();
        hdr[4..8].copy_from_slice(&100000i32.to_le_bytes());
        assert!(Dib::decode(&hdr).is_err());
    }

    #[test]
    fn bmp_file_wrapper_decodes() {
        let mut d = Dib::new_rgba(2, 2);
        d.set_pixel(1, 1, [9, 8, 7, 255]);
        let f = d.to_bmp_file();
        assert!(f.starts_with(b"BM"));
        assert_eq!(Dib::decode(&f).unwrap(), d);
    }
}
