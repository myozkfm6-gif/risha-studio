//! risha — أداة سطر أوامر لمحرك ريشة (نفس النواة التي يستخدمها التطبيق).
//! info FILE | png FILE OUT [--frame N] [--scale S] | gif FILE OUT [--scale S] [--from A --to B] | frames FILE DIR [--scale S]
use risha_core::{io, raster, render};
use std::path::Path;

fn arg(args: &[String], k: &str, d: f32) -> f32 {
    args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).and_then(|v| v.parse().ok()).unwrap_or(d)
}

fn die(m: &str) -> ! {
    eprintln!("risha: {m}");
    std::process::exit(2)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        die("usage: risha info|png|gif|frames FILE [OUT] [--frame N] [--scale S] [--from A] [--to B]");
    }
    let (loaded, recovered) = io::open_with_recovery(Path::new(&args[2])).unwrap_or_else(|e| die(&e));
    let doc = &loaded.doc;
    let assets = raster::decode_assets(&loaded.assets);
    let scale = arg(&args, "--scale", 1.0).clamp(0.05, 4.0);
    match args[1].as_str() {
        "info" => {
            let v = serde_json::json!({
                "name": doc.name, "width": doc.width, "height": doc.height, "fps": doc.fps, "frames": doc.frames,
                "layers": doc.layers.len(), "bones": doc.bones.len(), "tracks": doc.tracks.len(),
                "assets": doc.assets.len(), "recovered": recovered, "warnings": loaded.warnings, "meta": doc.meta,
            });
            println!("{v}");
        }
        "png" => {
            let out = args.get(3).unwrap_or_else(|| die("missing OUT"));
            let f = arg(&args, "--frame", 0.0);
            let img = raster::rasterize(doc, &render::draw_list(doc, f, None), &assets, scale, true);
            std::fs::write(out, raster::encode_png(&img)).unwrap_or_else(|e| die(&e.to_string()));
            println!("{out} {}x{}", img.w, img.h);
        }
        "frames" => {
            let dir = args.get(3).unwrap_or_else(|| die("missing DIR"));
            std::fs::create_dir_all(dir).unwrap_or_else(|e| die(&e.to_string()));
            let (a, b) = range(&args, doc.frames);
            for f in a..b {
                let img = raster::rasterize(doc, &render::draw_list(doc, f as f32, None), &assets, scale, true);
                std::fs::write(format!("{dir}/f{:05}.png", f - a), raster::encode_png(&img)).unwrap_or_else(|e| die(&e.to_string()));
            }
            println!("{} frames fps={}", b - a, doc.fps);
        }
        "gif" => {
            let out = args.get(3).unwrap_or_else(|| die("missing OUT"));
            let (a, b) = range(&args, doc.frames);
            let first = raster::rasterize(doc, &render::draw_list(doc, a as f32, None), &assets, scale, true);
            let file = std::fs::File::create(out).unwrap_or_else(|e| die(&e.to_string()));
            let mut enc = gif::Encoder::new(file, first.w as u16, first.h as u16, &[]).unwrap_or_else(|e| die(&e.to_string()));
            enc.set_repeat(gif::Repeat::Infinite).ok();
            let delay = (100.0 / doc.fps.max(1) as f32).round() as u16;
            for f in a..b {
                let mut img = if f == a { first.clone() } else { raster::rasterize(doc, &render::draw_list(doc, f as f32, None), &assets, scale, true) };
                let mut fr = gif::Frame::from_rgba_speed(img.w as u16, img.h as u16, &mut img.px, 10);
                fr.delay = delay.max(2);
                enc.write_frame(&fr).unwrap_or_else(|e| die(&e.to_string()));
            }
            println!("{out} {} frames", b - a);
        }
        _ => die("unknown command"),
    }
}

fn range(args: &[String], frames: u32) -> (u32, u32) {
    let a = arg(args, "--from", 0.0).max(0.0) as u32;
    let b = (arg(args, "--to", frames as f32) as u32).min(frames.max(1));
    (a.min(b.saturating_sub(1)), b.max(a + 1))
}
