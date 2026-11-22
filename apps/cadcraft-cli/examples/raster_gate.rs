//! Rasteriser gate for the tiny-skia -> rusty_raster move (Freehold CAD round).
//!
//! `raster_gate hash [file.dxf|file.dwg]...` renders the engine's sample drawings and each file given,
//! model space and every paper layout, at three sizes, with and without transparency, and prints one
//! FNV-1a hash of the premultiplied RGBA bytes per render. Run it on a build with each rasteriser and
//! diff the output.
//!
//! `raster_gate time <secs> [file]...` renders every case in a loop for about `secs` seconds and prints
//! the minimum frame time in ms (in-process `Instant`). The workspace forbids `unsafe`, so the runner
//! pins the process and reads the affinity back.

// The shipping allocator, as in cadcraft-cli and the desktop app: a gate on the system allocator
// measures a different program (allocation-heavy paths such as Pixmap::new differ by several times).
#[global_allocator]
static ALLOC: rusty_alloc_api::RustyAlloc = rusty_alloc_api::RustyAlloc;

use cadcraft_engine::doc::{Drawing, Space};
use cadcraft_render::raster::{RasterOptions, View, render};
use std::process::ExitCode;
use std::time::Instant;

const SIZES: [(u32, u32); 3] = [(800, 600), (2400, 1600), (333, 777)];

fn fnv(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

fn drawings(files: &[String]) -> Vec<(String, Drawing)> {
    let mut out = vec![
        ("sample-bracket".to_string(), cadcraft_engine::sample::bracket()),
        ("sample-floorplan".to_string(), cadcraft_engine::sample::floor_plan()),
        ("sample-default".to_string(), cadcraft_engine::sample::default_sample()),
    ];
    for f in files {
        let name = std::path::Path::new(f).file_name().map_or_else(|| f.clone(), |n| n.to_string_lossy().into_owned());
        match std::fs::read(f).map_err(|e| e.to_string()).and_then(|b| cadcraft_io::read(&b, f).map_err(|e| e.to_string())) {
            Ok(d) => out.push((name, d)),
            Err(e) => eprintln!("can't open {f}: {e}"),
        }
    }
    out
}

fn spaces(d: &Drawing) -> Vec<Space> {
    let mut s = vec![Space::Model];
    s.extend(d.layouts.iter().map(|l| Space::Paper(l.name.clone())));
    s
}

/// Render every case and hand `f` its label and premultiplied RGBA bytes (`None` when it fails).
fn renders(docs: &[(String, Drawing)], sizes: &[(u32, u32)], transparency: &[bool], mut f: impl FnMut(String, Option<&[u8]>)) {
    for (name, d) in docs {
        for space in spaces(d) {
            for &t in transparency {
                let list = cadcraft_render::build(d, &space, &cadcraft_render::Options { transparency: t, ..cadcraft_render::Options::default() });
                for &(w, h) in sizes {
                    let view = View::fit(&list.bounds, w, h, 0.05);
                    let label = format!("{name}\t{}\tt{}\t{w}x{h}", space.tab_name(), u8::from(t));
                    let pix = render(&list, &view, &RasterOptions::default());
                    f(label, pix.as_ref().map(|p| p.data()));
                }
            }
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("hash") => {
            let docs = drawings(&args[1..]);
            renders(&docs, &SIZES, &[false, true], |label, data| match data {
                Some(d) => println!("{label}\t{:016x}", fnv(d)),
                None => println!("{label}\tNONE"),
            });
        }
        Some("time") => {
            let secs: f64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(1.0);
            let docs = drawings(args.get(2..).unwrap_or(&[]));
            let frame = || {
                let mut k = 0usize;
                renders(&docs, &[(1600, 1200)], &[true], |_, data| k += usize::from(data.is_some()));
                k
            };
            let n_cases = frame();
            let start = Instant::now();
            let mut best = f64::INFINITY;
            let mut n = 0u32;
            while start.elapsed().as_secs_f64() < secs || n < 3 {
                let t = Instant::now();
                let k = frame();
                best = best.min(t.elapsed().as_secs_f64() * 1e3);
                if k != n_cases {
                    println!("ERROR cases {k} != {n_cases}");
                    return ExitCode::from(5);
                }
                n += 1;
            }
            println!("time\tmin_ms\t{best:.4}\tframes\t{n}\tpages\t{n_cases}");
        }
        Some("each") => {
            // Per case at 1600x1200 with transparency: the minimum over `reps` of building the
            // display list and, separately, of rasterising it.
            let reps: u32 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(30);
            let docs = drawings(args.get(2..).unwrap_or(&[]));
            for (name, d) in &docs {
                for space in spaces(d) {
                    let opts = cadcraft_render::Options { transparency: true, ..cadcraft_render::Options::default() };
                    let (mut build_ms, mut render_ms) = (f64::INFINITY, f64::INFINITY);
                    let mut prims = 0usize;
                    for _ in 0..reps {
                        let t = Instant::now();
                        let list = cadcraft_render::build(d, &space, &opts);
                        build_ms = build_ms.min(t.elapsed().as_secs_f64() * 1e3);
                        prims = list.prims.len();
                        let view = View::fit(&list.bounds, 1600, 1200, 0.05);
                        let t = Instant::now();
                        let ok = render(&list, &view, &RasterOptions::default()).is_some();
                        render_ms = render_ms.min(t.elapsed().as_secs_f64() * 1e3);
                        if !ok {
                            println!("ERROR render failed");
                            return ExitCode::from(5);
                        }
                    }
                    println!("each\t{name}\t{}\tprims\t{prims}\tbuild_ms\t{build_ms:.4}\trender_ms\t{render_ms:.4}", space.tab_name());
                }
            }
        }
        _ => {
            eprintln!("usage: raster_gate hash [file]... | raster_gate time <secs> [file]... | raster_gate each <reps> [file]...");
            return ExitCode::from(2);
        }
    }
    ExitCode::SUCCESS
}
