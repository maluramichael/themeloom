use crate::read::Image;
use crate::{pe_checksum, PeError, ResId, Resource, ResourceSet};

/// Options for [`write_resource_dll`]. The defaults match the layout of the
/// visual styles Microsoft shipped with Windows XP.
#[derive(Clone, Debug)]
pub struct WriteOptions {
    pub image_base: u32,
    pub file_alignment: u32,
    pub section_alignment: u32,
    /// COFF timestamp. 0 keeps builds reproducible.
    pub timestamp: u32,
    /// Emit the small `.reloc` section the original styles carry.
    pub with_reloc: bool,
}

impl Default for WriteOptions {
    fn default() -> Self {
        Self {
            image_base: 0x1000_0000,
            file_alignment: 0x200,
            section_alignment: 0x1000,
            timestamp: 0,
            with_reloc: true,
        }
    }
}

const DOS_STUB: [u8; 64] = [
    0x0e, 0x1f, 0xba, 0x0e, 0x00, 0xb4, 0x09, 0xcd, 0x21, 0xb8, 0x01, 0x4c, 0xcd, 0x21, 0x54, 0x68,
    0x69, 0x73, 0x20, 0x70, 0x72, 0x6f, 0x67, 0x72, 0x61, 0x6d, 0x20, 0x63, 0x61, 0x6e, 0x6e, 0x6f,
    0x74, 0x20, 0x62, 0x65, 0x20, 0x72, 0x75, 0x6e, 0x20, 0x69, 0x6e, 0x20, 0x44, 0x4f, 0x53, 0x20,
    0x6d, 0x6f, 0x64, 0x65, 0x2e, 0x0d, 0x0d, 0x0a, 0x24, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];

const E_LFANEW: usize = 0x80;
const OPT_HEADER_SIZE: usize = 224;
const IMAGE_FILE_MACHINE_I386: u16 = 0x14c;
/// EXECUTABLE_IMAGE | LINE_NUMS_STRIPPED | LOCAL_SYMS_STRIPPED | 32BIT_MACHINE | DLL
const CHARACTERISTICS: u16 = 0x210e;
/// IMAGE_DLLCHARACTERISTICS_NO_SEH, as in the XP styles.
const DLL_CHARACTERISTICS: u16 = 0x0400;
const SCN_RSRC: u32 = 0x4000_0040; // INITIALIZED_DATA | MEM_READ
const SCN_RELOC: u32 = 0x4200_0040; // INITIALIZED_DATA | MEM_DISCARDABLE | MEM_READ

fn align(v: usize, a: usize) -> usize {
    v.div_ceil(a) * a
}

fn put16(b: &mut [u8], off: usize, v: u16) {
    b[off..off + 2].copy_from_slice(&v.to_le_bytes());
}

fn put32(b: &mut [u8], off: usize, v: u32) {
    b[off..off + 4].copy_from_slice(&v.to_le_bytes());
}

type NameGroup<'a> = (ResId, Vec<&'a Resource>);
type TypeGroup<'a> = (ResId, Vec<NameGroup<'a>>);

/// Builds the raw `.rsrc` section for a given section RVA.
fn build_rsrc(set: &ResourceSet, section_rva: u32) -> Vec<u8> {
    // Group sorted resources into type -> name -> lang.
    let sorted = set.sorted();
    let mut types: Vec<TypeGroup> = Vec::new();
    for r in sorted {
        if types.last().map(|t| &t.0) != Some(&r.kind) {
            types.push((r.kind.clone(), Vec::new()));
        }
        let names = &mut types.last_mut().unwrap().1;
        if names.last().map(|n| &n.0) != Some(&r.name) {
            names.push((r.name.clone(), Vec::new()));
        }
        names.last_mut().unwrap().1.push(r);
    }

    // Pass 1: sizes and offsets of all directory tables.
    let table_size = |entries: usize| 16 + 8 * entries;
    let mut dir_bytes = table_size(types.len());
    let mut type_dir_off = Vec::with_capacity(types.len());
    for (_, names) in &types {
        type_dir_off.push(dir_bytes);
        dir_bytes += table_size(names.len());
    }
    let mut name_dir_off: Vec<Vec<usize>> = Vec::with_capacity(types.len());
    for (_, names) in &types {
        let mut offs = Vec::with_capacity(names.len());
        for (_, langs) in names {
            offs.push(dir_bytes);
            dir_bytes += table_size(langs.len());
        }
        name_dir_off.push(offs);
    }

    // Directory strings: one copy per distinct string.
    let mut strings: Vec<(String, usize)> = Vec::new();
    let mut str_bytes = 0usize;
    let mut string_offset = |s: &str, strings: &mut Vec<(String, usize)>| -> usize {
        if let Some((_, off)) = strings.iter().find(|(x, _)| x == s) {
            return *off;
        }
        let off = dir_bytes + str_bytes;
        str_bytes += 2 + 2 * s.encode_utf16().count();
        strings.push((s.to_string(), off));
        off
    };
    for (t, names) in &types {
        if let ResId::Name(s) = t {
            string_offset(s, &mut strings);
        }
        for (n, _) in names {
            if let ResId::Name(s) = n {
                string_offset(s, &mut strings);
            }
        }
    }
    let data_entries_off = align(dir_bytes + str_bytes, 8);
    let leaf_count: usize = types
        .iter()
        .map(|(_, names)| names.iter().map(|(_, l)| l.len()).sum::<usize>())
        .sum();
    let mut blob_off = align(data_entries_off + 16 * leaf_count, 8);

    let mut out = vec![0u8; blob_off];
    // Root table
    let write_table_header = |out: &mut Vec<u8>, at: usize, named: usize, ids: usize| {
        put16(out, at + 12, named as u16);
        put16(out, at + 14, ids as u16);
    };
    let name_field = |id: &ResId, strings: &Vec<(String, usize)>| -> u32 {
        match id {
            ResId::Id(i) => *i as u32,
            ResId::Name(s) => {
                let off = strings.iter().find(|(x, _)| x == s).unwrap().1;
                0x8000_0000 | off as u32
            }
        }
    };
    let count_named = |ids: &mut dyn Iterator<Item = &ResId>| -> (usize, usize) {
        let mut named = 0;
        let mut total = 0;
        for id in ids {
            total += 1;
            if matches!(id, ResId::Name(_)) {
                named += 1;
            }
        }
        (named, total - named)
    };

    let (n, i) = count_named(&mut types.iter().map(|t| &t.0));
    write_table_header(&mut out, 0, n, i);
    for (ti, (t, _)) in types.iter().enumerate() {
        let e = 16 + 8 * ti;
        put32(&mut out, e, name_field(t, &strings));
        put32(&mut out, e + 4, 0x8000_0000 | type_dir_off[ti] as u32);
    }

    let mut leaf = 0usize;
    let mut blobs: Vec<(usize, &[u8])> = Vec::new();
    for (ti, (_, names)) in types.iter().enumerate() {
        let at = type_dir_off[ti];
        let (n, i) = count_named(&mut names.iter().map(|x| &x.0));
        write_table_header(&mut out, at, n, i);
        for (ni, (name, langs)) in names.iter().enumerate() {
            let e = at + 16 + 8 * ni;
            put32(&mut out, e, name_field(name, &strings));
            put32(&mut out, e + 4, 0x8000_0000 | name_dir_off[ti][ni] as u32);

            let lat = name_dir_off[ti][ni];
            write_table_header(&mut out, lat, 0, langs.len());
            for (li, r) in langs.iter().enumerate() {
                let le = lat + 16 + 8 * li;
                let de = data_entries_off + 16 * leaf;
                put32(&mut out, le, r.lang as u32);
                put32(&mut out, le + 4, de as u32);
                put32(&mut out, de, section_rva + blob_off as u32);
                put32(&mut out, de + 4, r.data.len() as u32);
                put32(&mut out, de + 8, r.codepage);
                blobs.push((blob_off, &r.data));
                blob_off = align(blob_off + r.data.len(), 8);
                leaf += 1;
            }
        }
    }
    for (s, off) in &strings {
        let units: Vec<u16> = s.encode_utf16().collect();
        put16(&mut out, *off, units.len() as u16);
        for (k, u) in units.iter().enumerate() {
            put16(&mut out, off + 2 + 2 * k, *u);
        }
    }
    out.resize(blob_off, 0);
    for (off, data) in blobs {
        out[off..off + data.len()].copy_from_slice(data);
    }
    out
}

/// Writes a resource-only PE32 DLL (i386) containing `set`.
pub fn write_resource_dll(set: &ResourceSet, opts: &WriteOptions) -> Vec<u8> {
    let fa = opts.file_alignment as usize;
    let sa = opts.section_alignment as usize;
    let nsections = if opts.with_reloc { 2 } else { 1 };
    let headers_len = E_LFANEW + 4 + 20 + OPT_HEADER_SIZE + 40 * nsections;
    let size_of_headers = align(headers_len, fa);

    let rsrc_rva = align(size_of_headers, sa);
    let rsrc = build_rsrc(set, rsrc_rva as u32);
    let rsrc_raw = align(rsrc.len(), fa);
    let rsrc_ptr = size_of_headers;

    let reloc: Vec<u8> = vec![0, 0, 0, 0, 8, 0, 0, 0]; // one empty block
    let reloc_rva = align(rsrc_rva + rsrc.len().max(1), sa);
    let reloc_ptr = rsrc_ptr + rsrc_raw;
    let reloc_raw = if opts.with_reloc {
        align(reloc.len(), fa)
    } else {
        0
    };

    let size_of_image = if opts.with_reloc {
        align(reloc_rva + reloc.len(), sa)
    } else {
        align(rsrc_rva + rsrc.len().max(1), sa)
    };
    let total = reloc_ptr + reloc_raw;
    let mut b = vec![0u8; total];

    // DOS header
    b[0] = b'M';
    b[1] = b'Z';
    put16(&mut b, 0x02, 0x90);
    put16(&mut b, 0x04, 3);
    put16(&mut b, 0x08, 4);
    put16(&mut b, 0x0c, 0xffff);
    put16(&mut b, 0x10, 0xb8);
    put16(&mut b, 0x18, 0x40);
    put32(&mut b, 0x3c, E_LFANEW as u32);
    b[0x40..0x80].copy_from_slice(&DOS_STUB);

    // PE signature + COFF header
    let pe = E_LFANEW;
    b[pe..pe + 4].copy_from_slice(b"PE\0\0");
    let coff = pe + 4;
    put16(&mut b, coff, IMAGE_FILE_MACHINE_I386);
    put16(&mut b, coff + 2, nsections as u16);
    put32(&mut b, coff + 4, opts.timestamp);
    put16(&mut b, coff + 16, OPT_HEADER_SIZE as u16);
    put16(&mut b, coff + 18, CHARACTERISTICS);

    // Optional header (PE32)
    let opt = coff + 20;
    put16(&mut b, opt, 0x10b);
    b[opt + 2] = 7; // linker major
    b[opt + 3] = 10; // linker minor
    put32(&mut b, opt + 4, 0); // SizeOfCode
    put32(&mut b, opt + 8, (rsrc_raw + reloc_raw) as u32); // SizeOfInitializedData
    put32(&mut b, opt + 16, 0); // AddressOfEntryPoint
    put32(&mut b, opt + 20, rsrc_rva as u32); // BaseOfCode
    put32(&mut b, opt + 24, rsrc_rva as u32); // BaseOfData
    put32(&mut b, opt + 28, opts.image_base);
    put32(&mut b, opt + 32, opts.section_alignment);
    put32(&mut b, opt + 36, opts.file_alignment);
    put16(&mut b, opt + 40, 4); // OS major
    put16(&mut b, opt + 48, 4); // subsystem major
    put32(&mut b, opt + 56, size_of_image as u32);
    put32(&mut b, opt + 60, size_of_headers as u32);
    put16(&mut b, opt + 68, 2); // IMAGE_SUBSYSTEM_WINDOWS_GUI
    put16(&mut b, opt + 70, DLL_CHARACTERISTICS);
    put32(&mut b, opt + 72, 0x10_0000); // stack reserve
    put32(&mut b, opt + 76, 0x1000); // stack commit
    put32(&mut b, opt + 80, 0x10_0000); // heap reserve
    put32(&mut b, opt + 84, 0x1000); // heap commit
    put32(&mut b, opt + 92, 16); // NumberOfRvaAndSizes
    let dd = opt + 96;
    put32(&mut b, dd + 16, rsrc_rva as u32);
    put32(&mut b, dd + 20, rsrc.len() as u32);
    if opts.with_reloc {
        put32(&mut b, dd + 40, reloc_rva as u32);
        put32(&mut b, dd + 44, reloc.len() as u32);
    }

    // Section table
    let sh = opt + OPT_HEADER_SIZE;
    let mut section =
        |i: usize, name: &[u8], vsize: usize, va: usize, raw: usize, ptr: usize, ch: u32| {
            let s = sh + 40 * i;
            b[s..s + name.len()].copy_from_slice(name);
            put32(&mut b, s + 8, vsize as u32);
            put32(&mut b, s + 12, va as u32);
            put32(&mut b, s + 16, raw as u32);
            put32(&mut b, s + 20, ptr as u32);
            put32(&mut b, s + 36, ch);
        };
    section(
        0,
        b".rsrc",
        rsrc.len(),
        rsrc_rva,
        rsrc_raw,
        rsrc_ptr,
        SCN_RSRC,
    );
    if opts.with_reloc {
        section(
            1,
            b".reloc",
            reloc.len(),
            reloc_rva,
            reloc_raw,
            reloc_ptr,
            SCN_RELOC,
        );
    }

    b[rsrc_ptr..rsrc_ptr + rsrc.len()].copy_from_slice(&rsrc);
    if opts.with_reloc {
        b[reloc_ptr..reloc_ptr + reloc.len()].copy_from_slice(&reloc);
    }

    let checksum_offset = opt + 64;
    let sum = pe_checksum(&b, checksum_offset);
    put32(&mut b, checksum_offset, sum);
    b
}

/// Copy of a 32-bit program or DLL with `set` as its resources. Code, data and
/// all other headers stay byte for byte. A signature at the end is dropped, it
/// would no longer be valid.
///
/// The resources have to be the last section, so that it can grow without
/// moving anything the code refers to.
pub fn replace_resources(data: &[u8], set: &ResourceSet) -> Result<Vec<u8>, PeError> {
    let bad = |why: &str| PeError::Malformed(why.into());
    let img = Image::parse(data)?;
    if img.info.is_pe32_plus {
        return Err(bad("only 32-bit images are supported"));
    }
    let index = img
        .sections
        .iter()
        .position(|s| s.va == img.rsrc_rva && img.rsrc_rva != 0)
        .ok_or_else(|| bad("the resources have no section of their own"))?;
    let old = &img.sections[index];
    let others = img.sections.iter().enumerate().filter(|(i, _)| *i != index);
    if others
        .into_iter()
        .any(|(_, s)| s.va > old.va || s.raw_ptr > old.raw_ptr)
    {
        return Err(bad("the resources are not the last section"));
    }
    let opt = img.optional_header;
    let field = |at: usize| {
        let b = data.get(at..at + 4).ok_or(PeError::Truncated("header"))?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    let alignment = |at: usize| match field(at)? as usize {
        a if a.is_power_of_two() => Ok(a),
        _ => Err(bad("section alignment is not a power of two")),
    };
    let (sa, fa) = (alignment(opt + 32)?, alignment(opt + 36)?);

    let rsrc = build_rsrc(set, old.va);
    let raw = align(rsrc.len(), fa);
    let start = old.raw_ptr as usize;
    let mut out = data
        .get(..start)
        .ok_or(PeError::Truncated("sections"))?
        .to_vec();
    out.extend_from_slice(&rsrc);
    out.resize(start + raw, 0);

    let initialized = field(opt + 8)?
        .wrapping_sub(old.raw_size)
        .wrapping_add(raw as u32);
    put32(&mut out, opt + 8, initialized);
    let size_of_image = align(old.va as usize + rsrc.len(), sa);
    put32(&mut out, opt + 56, size_of_image as u32);
    let directories = opt + 96;
    put32(&mut out, directories + 20, rsrc.len() as u32);
    if field(opt + 92)? > 4 {
        // Certificate table: a file offset behind the last section.
        put32(&mut out, directories + 32, 0);
        put32(&mut out, directories + 36, 0);
    }
    let section = img.section_table + 40 * index;
    put32(&mut out, section + 8, rsrc.len() as u32);
    put32(&mut out, section + 16, raw as u32);

    let sum = pe_checksum(&out, img.info.checksum_offset);
    put32(&mut out, img.info.checksum_offset, sum);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{read_image_info, read_resources};

    fn sample() -> ResourceSet {
        let mut s = ResourceSet::new();
        s.put(
            "TEXTFILE",
            "THEMES_INI",
            1033,
            "[documentation]\r\n"
                .encode_utf16()
                .flat_map(|u| u.to_le_bytes())
                .collect(),
        );
        s.put(2u16, "NORMAL_BUTTON_BMP", 1033, vec![1, 2, 3]);
        s.put(2u16, 7u16, 0, vec![9; 1000]);
        s.put("PACKTHEM_VERSION", 1u16, 1033, vec![3, 0]);
        s.put(6u16, 63u16, 1033, vec![0; 32]);
        s
    }

    #[test]
    fn roundtrip_keeps_every_resource() {
        let set = sample();
        let dll = write_resource_dll(&set, &WriteOptions::default());
        let back = read_resources(&dll).unwrap();
        assert_eq!(back.len(), set.len());
        for r in set.iter() {
            let got = back
                .get_lang(&r.kind, &r.name, r.lang)
                .expect("resource missing");
            assert_eq!(got.data, r.data);
        }
    }

    #[test]
    fn header_matches_xp_style_layout() {
        let dll = write_resource_dll(&sample(), &WriteOptions::default());
        let info = read_image_info(&dll).unwrap();
        assert_eq!(info.machine, 0x14c);
        assert_eq!(info.characteristics, 0x210e);
        assert_eq!(info.image_base, 0x1000_0000);
        assert_eq!(info.entry_point, 0);
        assert_eq!(info.section_names, [".rsrc", ".reloc"]);
        assert_eq!(info.overlay_len, 0);
        assert_eq!(info.checksum, pe_checksum(&dll, info.checksum_offset));
        assert_eq!(dll.len() % 0x200, 0);
    }

    #[test]
    fn empty_set_still_produces_valid_image() {
        let dll = write_resource_dll(&ResourceSet::new(), &WriteOptions::default());
        assert!(read_resources(&dll).unwrap().is_empty());
    }

    /// Resources as the only section, the way `WriteOptions` leaves them.
    fn program() -> Vec<u8> {
        let opts = WriteOptions {
            with_reloc: false,
            ..Default::default()
        };
        write_resource_dll(&sample(), &opts)
    }

    #[test]
    fn resources_of_an_image_can_be_replaced() {
        let old = program();
        let mut set = sample();
        set.put(2u16, 7u16, 0, vec![5; 9000]);
        let new = replace_resources(&old, &set).unwrap();
        // The same as writing the file with them in the first place.
        let opts = WriteOptions {
            with_reloc: false,
            ..Default::default()
        };
        assert!(new == write_resource_dll(&set, &opts));
        assert!(replace_resources(&new, &sample()).unwrap() == old);
    }

    #[test]
    fn a_signature_is_dropped_and_other_layouts_are_refused() {
        let old = program();
        let mut signed = old.clone();
        let certificates = E_LFANEW + 24 + 96 + 32;
        put32(&mut signed, certificates, old.len() as u32);
        put32(&mut signed, certificates + 4, 8);
        signed.extend([1; 8]);
        assert!(replace_resources(&signed, &sample()).unwrap() == old);

        let with_reloc = write_resource_dll(&sample(), &WriteOptions::default());
        assert!(replace_resources(&with_reloc, &sample()).is_err());
        assert!(replace_resources(b"MZ", &sample()).is_err());
        for len in [0x40, 0x90, 0x150, 0x1a0] {
            assert!(replace_resources(&old[..len], &sample()).is_err(), "{len}");
        }
    }

    #[test]
    fn output_is_deterministic() {
        let a = write_resource_dll(&sample(), &WriteOptions::default());
        let mut reversed = sample();
        reversed.resources.reverse();
        let b = write_resource_dll(&reversed, &WriteOptions::default());
        assert_eq!(a, b);
    }
}
