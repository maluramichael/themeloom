use crate::{PeError, ResId, Resource, ResourceSet};

/// Header facts about a PE image, used for diagnostics and to detect
/// signatures appended after the last section.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageInfo {
    pub machine: u16,
    pub characteristics: u16,
    pub is_pe32_plus: bool,
    pub image_base: u64,
    pub entry_point: u32,
    pub checksum: u32,
    /// File offset of the checksum field.
    pub checksum_offset: usize,
    pub timestamp: u32,
    pub section_names: Vec<String>,
    /// Bytes after the end of the last section's raw data. Microsoft-signed
    /// XP visual styles carry their signature here.
    pub overlay_len: usize,
}

pub(crate) struct Section {
    pub va: u32,
    pub vsize: u32,
    pub raw_ptr: u32,
    pub raw_size: u32,
}

pub(crate) struct Image<'a> {
    data: &'a [u8],
    pub sections: Vec<Section>,
    pub rsrc_rva: u32,
    rsrc_size: u32,
    /// File offsets of the optional header and the section table.
    pub optional_header: usize,
    pub section_table: usize,
    pub info: ImageInfo,
}

fn u16_at(d: &[u8], off: usize, what: &'static str) -> Result<u16, PeError> {
    d.get(off..off + 2)
        .map(|b| u16::from_le_bytes([b[0], b[1]]))
        .ok_or(PeError::Truncated(what))
}

fn u32_at(d: &[u8], off: usize, what: &'static str) -> Result<u32, PeError> {
    d.get(off..off + 4)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .ok_or(PeError::Truncated(what))
}

fn u64_at(d: &[u8], off: usize, what: &'static str) -> Result<u64, PeError> {
    d.get(off..off + 8)
        .map(|b| u64::from_le_bytes(b.try_into().unwrap()))
        .ok_or(PeError::Truncated(what))
}

impl<'a> Image<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, PeError> {
        if data.len() < 0x40 || &data[0..2] != b"MZ" {
            return Err(PeError::NotPe("missing MZ header"));
        }
        let pe = u32_at(data, 0x3c, "e_lfanew")? as usize;
        if data.get(pe..pe + 4) != Some(b"PE\0\0".as_slice()) {
            return Err(PeError::NotPe("missing PE signature"));
        }
        let coff = pe + 4;
        let machine = u16_at(data, coff, "machine")?;
        let nsections = u16_at(data, coff + 2, "section count")? as usize;
        let timestamp = u32_at(data, coff + 4, "timestamp")?;
        let opt_size = u16_at(data, coff + 16, "optional header size")? as usize;
        let characteristics = u16_at(data, coff + 18, "characteristics")?;
        let opt = coff + 20;
        let magic = u16_at(data, opt, "optional header magic")?;
        let is_pe32_plus = match magic {
            0x10b => false,
            0x20b => true,
            _ => return Err(PeError::NotPe("unknown optional header magic")),
        };
        let entry_point = u32_at(data, opt + 16, "entry point")?;
        let image_base = if is_pe32_plus {
            u64_at(data, opt + 24, "image base")?
        } else {
            u32_at(data, opt + 28, "image base")? as u64
        };
        let checksum_offset = opt + 64;
        let checksum = u32_at(data, checksum_offset, "checksum")?;
        let dd = opt + if is_pe32_plus { 112 } else { 96 };
        let ndirs = u32_at(data, dd - 4, "data directory count")? as usize;
        let (rsrc_rva, rsrc_size) = if ndirs > 2 {
            (
                u32_at(data, dd + 16, "resource dir")?,
                u32_at(data, dd + 20, "resource dir")?,
            )
        } else {
            (0, 0)
        };

        let sh = opt + opt_size;
        let mut sections = Vec::with_capacity(nsections);
        let mut section_names = Vec::with_capacity(nsections);
        let mut end_of_raw = 0usize;
        for i in 0..nsections {
            let s = sh + 40 * i;
            let name_bytes = data
                .get(s..s + 8)
                .ok_or(PeError::Truncated("section table"))?;
            let name: String = name_bytes
                .iter()
                .take_while(|&&b| b != 0)
                .map(|&b| b as char)
                .collect();
            let sec = Section {
                vsize: u32_at(data, s + 8, "section")?,
                va: u32_at(data, s + 12, "section")?,
                raw_size: u32_at(data, s + 16, "section")?,
                raw_ptr: u32_at(data, s + 20, "section")?,
            };
            if sec.raw_size > 0 {
                end_of_raw = end_of_raw.max(sec.raw_ptr as usize + sec.raw_size as usize);
            }
            section_names.push(name);
            sections.push(sec);
        }
        // Signed images list their Authenticode blob in the security directory;
        // it is not an overlay in our sense but is equally not part of a section.
        let overlay_len = data.len().saturating_sub(end_of_raw);

        Ok(Image {
            data,
            sections,
            rsrc_rva,
            rsrc_size,
            optional_header: opt,
            section_table: sh,
            info: ImageInfo {
                machine,
                characteristics,
                is_pe32_plus,
                image_base,
                entry_point,
                checksum,
                checksum_offset,
                timestamp,
                section_names,
                overlay_len,
            },
        })
    }

    fn rva_to_offset(&self, rva: u32) -> Result<usize, PeError> {
        for s in &self.sections {
            let span = s.vsize.max(s.raw_size);
            if rva >= s.va && rva < s.va.saturating_add(span) {
                let delta = rva - s.va;
                if delta >= s.raw_size {
                    return Err(PeError::BadRva(rva));
                }
                return Ok(s.raw_ptr as usize + delta as usize);
            }
        }
        Err(PeError::BadRva(rva))
    }

    fn slice_at_rva(&self, rva: u32, len: usize) -> Result<&'a [u8], PeError> {
        let off = self.rva_to_offset(rva)?;
        self.data
            .get(off..off + len)
            .ok_or(PeError::Truncated("resource data"))
    }
}

/// Reads header facts of a PE image.
pub fn read_image_info(data: &[u8]) -> Result<ImageInfo, PeError> {
    Image::parse(data).map(|img| img.info)
}

/// Reads every resource of a PE image (PE32 or PE32+).
pub fn read_resources(data: &[u8]) -> Result<ResourceSet, PeError> {
    let img = Image::parse(data)?;
    let mut set = ResourceSet::new();
    if img.rsrc_rva == 0 || img.rsrc_size == 0 {
        return Ok(set);
    }
    let base = img.rva_to_offset(img.rsrc_rva)?;
    let mut reader = DirReader {
        img: &img,
        base,
        visited: 0,
    };
    reader.walk(0, 0, &mut Vec::new(), &mut set)?;
    Ok(set)
}

struct DirReader<'i, 'a> {
    img: &'i Image<'a>,
    base: usize,
    visited: usize,
}

impl DirReader<'_, '_> {
    fn name(&self, raw: u32) -> Result<ResId, PeError> {
        if raw & 0x8000_0000 != 0 {
            let off = self.base + (raw & 0x7fff_ffff) as usize;
            let len = u16_at(self.img.data, off, "resource name")? as usize;
            let bytes = self
                .img
                .data
                .get(off + 2..off + 2 + len * 2)
                .ok_or(PeError::Truncated("resource name"))?;
            let units: Vec<u16> = bytes
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            Ok(ResId::Name(String::from_utf16_lossy(&units)))
        } else {
            Ok(ResId::Id((raw & 0xffff) as u16))
        }
    }

    fn walk(
        &mut self,
        dir_off: usize,
        depth: usize,
        path: &mut Vec<ResId>,
        out: &mut ResourceSet,
    ) -> Result<(), PeError> {
        if depth > 2 {
            return Err(PeError::Malformed(
                "resource tree deeper than three levels".into(),
            ));
        }
        // Guard against loops in hostile files.
        self.visited += 1;
        if self.visited > 1_000_000 {
            return Err(PeError::Malformed("resource tree too large".into()));
        }
        let d = self.img.data;
        let at = self.base + dir_off;
        let named = u16_at(d, at + 12, "resource directory")? as usize;
        let ids = u16_at(d, at + 14, "resource directory")? as usize;
        for i in 0..named + ids {
            let e = at + 16 + 8 * i;
            let name_raw = u32_at(d, e, "resource entry")?;
            let off_raw = u32_at(d, e + 4, "resource entry")?;
            let id = self.name(name_raw)?;
            if off_raw & 0x8000_0000 != 0 {
                path.push(id);
                self.walk((off_raw & 0x7fff_ffff) as usize, depth + 1, path, out)?;
                path.pop();
            } else {
                if depth != 2 {
                    return Err(PeError::Malformed(format!(
                        "data entry at depth {depth}, expected 2"
                    )));
                }
                let de = self.base + off_raw as usize;
                let rva = u32_at(d, de, "data entry")?;
                let size = u32_at(d, de + 4, "data entry")? as usize;
                let codepage = u32_at(d, de + 8, "data entry")?;
                let data = self.img.slice_at_rva(rva, size)?.to_vec();
                let lang = match id {
                    ResId::Id(l) => l,
                    ResId::Name(_) => {
                        return Err(PeError::Malformed("named language entry".into()))
                    }
                };
                out.resources.push(Resource {
                    kind: path[0].clone(),
                    name: path[1].clone(),
                    lang,
                    codepage,
                    data,
                });
            }
        }
        Ok(())
    }
}
