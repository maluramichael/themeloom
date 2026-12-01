//! Developer tool: prints the resource tree of a PE file.
//! `cargo run -p themeloom-pe --example dump -- <file> [type] [name]`
use themeloom_pe::*;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&args[1]).expect("read");
    let info = read_image_info(&data).unwrap();
    println!("{info:?}");
    let set = read_resources(&data).unwrap();
    let filter_kind = args.get(2).map(|s| {
        s.parse::<u16>()
            .map(ResId::Id)
            .unwrap_or(ResId::Name(s.clone()))
    });
    for r in set.sorted() {
        if let Some(k) = &filter_kind {
            if &r.kind != k {
                continue;
            }
        }
        if r.kind == ResId::Id(rt::STRING) {
            let mut off = 0;
            let block = r.name.as_id().unwrap() as u32;
            for i in 0..16u32 {
                let len = u16::from_le_bytes([r.data[off], r.data[off + 1]]) as usize;
                off += 2;
                let units: Vec<u16> = r.data[off..off + 2 * len]
                    .chunks(2)
                    .map(|c| u16::from_le_bytes([c[0], c[1]]))
                    .collect();
                off += 2 * len;
                if len > 0 {
                    println!(
                        "STRING {} = {:?}",
                        (block - 1) * 16 + i,
                        String::from_utf16_lossy(&units)
                    );
                }
            }
            continue;
        }
        if r.kind == ResId::Id(rt::BITMAP) {
            let d = &r.data;
            let w = i32::from_le_bytes(d[4..8].try_into().unwrap());
            let h = i32::from_le_bytes(d[8..12].try_into().unwrap());
            let bpp = u16::from_le_bytes(d[14..16].try_into().unwrap());
            let comp = u32::from_le_bytes(d[16..20].try_into().unwrap());
            let mut premul_violation = 0;
            let mut alpha_partial = 0;
            if bpp == 32 {
                for px in d[40..].chunks(4) {
                    if px.len() == 4 {
                        let a = px[3];
                        if a > 0 && a < 255 {
                            alpha_partial += 1;
                        }
                        if px[0] > a || px[1] > a || px[2] > a {
                            premul_violation += 1;
                        }
                    }
                }
            }
            println!(
                "BITMAP {} {}x{} {}bpp comp{} partialA={} rgb>a={}",
                r.name, w, h, bpp, comp, alpha_partial, premul_violation
            );
            continue;
        }
        println!("{}/{}/{} {} bytes", r.kind, r.name, r.lang, r.data.len());
    }
}
