//! Times the steps behind the app's live recolor preview.
//! `cargo run --release --example bench_recolor -- <file.msstyles> [scheme]`
use std::time::Instant;
use themeloom_core::color::{hue_delta, Adjust};
use themeloom_core::VisualStyle;

fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next().expect("path to .msstyles");
    let scheme = args.next().unwrap_or_else(|| "NormalColor".into());
    let data = std::fs::read(&path).unwrap();
    let t = Instant::now();
    let style = VisualStyle::from_bytes(&data).unwrap();
    println!("parse    {:>6.1} ms", t.elapsed().as_secs_f64() * 1e3);
    let src = style.scheme_hue(&scheme).unwrap().unwrap();
    let adj = Adjust::hue(hue_delta(src, 275.0)).focused(src);
    for _ in 0..3 {
        let t = Instant::now();
        let mut s = style.clone();
        let c = t.elapsed();
        let rep = s.recolor_scheme(&scheme, &adj).unwrap();
        println!(
            "clone {:>5.1} ms  recolor {:>6.1} ms  ({} bitmaps)",
            c.as_secs_f64() * 1e3,
            (t.elapsed() - c).as_secs_f64() * 1e3,
            rep.bitmaps_changed
        );
    }
    let t = Instant::now();
    let n = style
        .bitmap_names()
        .iter()
        .filter(|n| style.bitmap(n).is_ok())
        .count();
    println!(
        "decode all {n} bitmaps {:>6.1} ms",
        t.elapsed().as_secs_f64() * 1e3
    );
    let t = Instant::now();
    let b = style.to_bytes();
    println!(
        "write {} B {:>6.1} ms",
        b.len(),
        t.elapsed().as_secs_f64() * 1e3
    );
}
