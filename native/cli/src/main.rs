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
    if args[1] == "new" {
        // new OUT NAME W H FPS FRAMES — مشروع فارغ
        let g = |i: usize, d: u32| args.get(i).and_then(|v| v.parse().ok()).unwrap_or(d);
        let mut doc = risha_core::model::Document::new(args.get(3).map_or("مشروع", |s| s.as_str()), g(4, 1280), g(5, 720), g(6, 24), g(7, 48));
        doc.background = 0xFFFDF3EA;
        let b = io::encode(&doc, &Default::default(), "cli").unwrap_or_else(|e| die(&e));
        std::fs::write(&args[2], b).unwrap_or_else(|e| die(&e.to_string()));
        println!("created {}", args[2]);
        return;
    }
    if args[1] == "live-draw" {
        // live-draw IMAGE OUT.risha [opts.json]
        if args.len() < 4 { die("usage: risha live-draw IMAGE OUT.risha [OPTS_JSON]"); }
        let b = std::fs::read(&args[2]).unwrap_or_else(|e| die(&e.to_string()));
        let o = args.get(4).map_or(Default::default(), |t| serde_json::from_str(t).unwrap_or_else(|e| die(&e.to_string())));
        let im = risha_core::live::run("رسم حي", &b, &o).unwrap_or_else(|e| die(&e));
        println!("{}", im.doc.meta["live_draw"]);
        std::fs::write(&args[3], io::encode(&im.doc, &im.assets, "cli").unwrap_or_else(|e| die(&e))).unwrap_or_else(|e| die(&e.to_string()));
        return;
    }
    if args[1] == "import-many" {
        // import-many IN DIR — حزمة بيها أكثر من مشروع (مثل ملفات موهو كثيرة)
        if args.len() < 4 { die("usage: risha import-many IN DIR"); }
        let b = std::fs::read(&args[2]).unwrap_or_else(|e| die(&e.to_string()));
        let all = risha_core::import::import_many(&args[2], &b).unwrap_or_else(|e| die(&e));
        std::fs::create_dir_all(&args[3]).unwrap_or_else(|e| die(&e.to_string()));
        for (i, (out, fmt, notes)) in all.iter().enumerate() {
            let f = format!("{}/{:02}.risha", args[3], i + 1);
            std::fs::write(&f, out).unwrap_or_else(|e| die(&e.to_string()));
            println!("{}", serde_json::json!({"file": f, "format": fmt, "notes": notes}));
        }
        return;
    }
    // open مجلد ملف…: مثل زر «استيراد» بالتطبيق (أرشيف RAR/ZIP، مقسوم، أكثر من ملف)
    if args[1] == "open" && args.len() > 3 {
        let out = std::path::PathBuf::from(&args[2]);
        let files: Vec<(String, std::path::PathBuf)> = args[3..].iter().map(|f| (f.rsplit('/').next().unwrap_or(f).to_string(), f.into())).collect();
        let all = risha_core::import::pack::import_paths(&files, &std::env::temp_dir()).unwrap_or_else(|e| die(&e));
        for (i, (b, fmt, notes)) in all.iter().enumerate() {
            let p = out.join(format!("{i}.risha"));
            std::fs::write(&p, b).unwrap_or_else(|e| die(&e.to_string()));
            println!("{} | {fmt} | {}", p.display(), notes.join(" ؛ "));
        }
        return;
    }
    if args[1] == "import" {
        // import IN OUT.risha — محرك الاستيراد الشامل (SVG، Lottie، Synfig، OpenRaster، GIF، صور، zip)
        if args.len() < 4 { die("usage: risha import IN OUT.risha"); }
        let b = std::fs::read(&args[2]).unwrap_or_else(|e| die(&e.to_string()));
        let (out, fmt, notes) = risha_core::import::import_any(&args[2], &b).unwrap_or_else(|e| die(&e));
        std::fs::write(&args[3], out).unwrap_or_else(|e| die(&e.to_string()));
        println!("{}", serde_json::json!({"format": fmt, "notes": notes, "out": args[3]}));
        return;
    }
    if args[1] == "add" {
        // add SCENE.risha CHAR.risha OUT.risha — يضيف شخصية جنب الموجودين بحجمهم وعلى نفس الأرض
        if args.len() < 5 { die("usage: risha add SCENE CHAR OUT"); }
        let rd = |p: &String| std::fs::read(p).unwrap_or_else(|e| die(&e.to_string()));
        let mut e = risha_core::Engine::from_bytes(&rd(&args[2])).unwrap_or_else(|e| die(&e)).0;
        let r = e.add_character(&rd(&args[3])).unwrap_or_else(|e| die(&e));
        std::fs::write(&args[4], e.save_bytes().unwrap_or_else(|e| die(&e))).unwrap_or_else(|e| die(&e.to_string()));
        println!("{r}");
        return;
    }
    if args[1] == "compose" {
        // compose BG.risha CHAR.risha OUT.risha 'RECIPE_JSON' — صانع المشاريع الجاهزة
        if args.len() < 6 { die("usage: risha compose BG CHAR OUT RECIPE_JSON"); }
        let bg = std::fs::read(&args[2]).unwrap_or_else(|e| die(&e.to_string()));
        let ch = std::fs::read(&args[3]).unwrap_or_else(|e| die(&e.to_string()));
        let r: risha_core::compose::Recipe = serde_json::from_str(&args[5]).unwrap_or_else(|e| die(&e.to_string()));
        let b = risha_core::compose::compose(&bg, &ch, &r).unwrap_or_else(|e| die(&e));
        std::fs::write(&args[4], b).unwrap_or_else(|e| die(&e.to_string()));
        println!("composed {}", args[4]);
        return;
    }
    let (loaded, recovered) = io::open_with_recovery(Path::new(&args[2])).unwrap_or_else(|e| die(&e));
    let doc = &loaded.doc;
    let assets = raster::decode_assets(&loaded.assets);
    let scale = arg(&args, "--scale", 1.0).clamp(0.05, 4.0);
    // ‎--clear‎: خلفية شفافة (الشخصية بس)
    let bg = !args.iter().any(|a| a == "--clear");
    match args[1].as_str() {
        "info" => {
            let v = serde_json::json!({
                "name": doc.name, "width": doc.width, "height": doc.height, "fps": doc.fps, "frames": doc.frames,
                "layers": doc.layers.len(), "bones": doc.bones.len(), "tracks": doc.tracks.len(),
                "assets": doc.assets.len(), "recovered": recovered, "warnings": loaded.warnings, "meta": doc.meta,
            });
            println!("{v}");
        }
        "export" => {
            // risha export FILE moho|adobe|blender OUT
            let t = args.get(3).and_then(|t| risha_core::exchange::Target::parse(t)).unwrap_or_else(|| die("target: moho | adobe | blender"));
            let out = args.get(4).unwrap_or_else(|| die("missing OUT"));
            let ex = risha_core::exchange::export(doc, &loaded.assets, t, |_| {}).unwrap_or_else(|e| die(&e));
            std::fs::write(out, &ex.bytes).unwrap_or_else(|e| die(&e.to_string()));
            println!("{out} {} bytes, {} frames", ex.bytes.len(), ex.frames);
            for n in ex.notes { println!("- {n}"); }
        }
        "svg" => {
            let out = args.get(3).unwrap_or_else(|| die("missing OUT"));
            let f = arg(&args, "--frame", 0.0);
            std::fs::write(out, risha_core::exchange::svg(doc, &assets, f, true)).unwrap_or_else(|e| die(&e.to_string()));
            println!("{out}");
        }
        "png" => {
            let out = args.get(3).unwrap_or_else(|| die("missing OUT"));
            let f = arg(&args, "--frame", 0.0);
            let img = raster::rasterize(doc, &render::draw_list(doc, f, None), &assets, scale, bg);
            std::fs::write(out, raster::encode_png(&img)).unwrap_or_else(|e| die(&e.to_string()));
            println!("{out} {}x{}", img.w, img.h);
        }
        "frames" => {
            let dir = args.get(3).unwrap_or_else(|| die("missing DIR"));
            std::fs::create_dir_all(dir).unwrap_or_else(|e| die(&e.to_string()));
            let (a, b) = range(&args, doc.frames);
            for f in a..b {
                let img = raster::rasterize(doc, &render::draw_list(doc, f as f32, None), &assets, scale, bg);
                std::fs::write(format!("{dir}/f{:05}.png", f - a), raster::encode_png(&img)).unwrap_or_else(|e| die(&e.to_string()));
            }
            println!("{} frames fps={}", b - a, doc.fps);
        }
        "gif" => {
            let out = args.get(3).unwrap_or_else(|| die("missing OUT"));
            let (a, b) = range(&args, doc.frames);
            let first = raster::rasterize(doc, &render::draw_list(doc, a as f32, None), &assets, scale, bg);
            let file = std::fs::File::create(out).unwrap_or_else(|e| die(&e.to_string()));
            let mut enc = gif::Encoder::new(file, first.w as u16, first.h as u16, &[]).unwrap_or_else(|e| die(&e.to_string()));
            enc.set_repeat(gif::Repeat::Infinite).ok();
            let delay = (100.0 / doc.fps.max(1) as f32).round() as u16;
            for f in a..b {
                let mut img = if f == a { first.clone() } else { raster::rasterize(doc, &render::draw_list(doc, f as f32, None), &assets, scale, bg) };
                let mut fr = gif::Frame::from_rgba_speed(img.w as u16, img.h as u16, &mut img.px, 10);
                fr.delay = delay.max(2);
                enc.write_frame(&fr).unwrap_or_else(|e| die(&e.to_string()));
            }
            println!("{out} {} frames", b - a);
        }
        // مشهد + شخصية من ملف ثاني (مثل زر «ضيف شخصية» بالتطبيق)
        "join" => {
            // join SCENE OUT CHAR…
            let mut e = risha_core::Engine::from_bytes(&std::fs::read(&args[2]).unwrap_or_else(|e| die(&e.to_string()))).unwrap_or_else(|e| die(&e)).0;
            for c in &args[4..] { println!("{}", e.add_character(&std::fs::read(c).unwrap_or_else(|e| die(&e.to_string()))).unwrap_or_else(|e| die(&e))); }
            let b = e.save_bytes().unwrap_or_else(|e| die(&e));
            std::fs::write(&args[3], b).unwrap_or_else(|e| die(&e.to_string()));
        }
        "query" => {
            // query FILE METHOD ['ARGS_JSON'] — يطبع نتيجة أمر قراءة كاملة بدون حفظ (للوكلاء)
            let m = args.get(3).unwrap_or_else(|| die("missing METHOD"));
            let a: serde_json::Value = serde_json::from_str(args.get(4).map(|s| s.as_str()).unwrap_or("{}")).unwrap_or_else(|e| die(&e.to_string()));
            let bytes = std::fs::read(&args[2]).unwrap_or_else(|e| die(&e.to_string()));
            let (mut eng, _) = risha_core::Engine::from_bytes(&bytes).unwrap_or_else(|e| die(&e));
            match eng.call(m, &a) { Ok(v) => println!("{v}"), Err(e) => die(&format!("{m}: {e}")) }
        }
        "run" => {
            // run FILE SCRIPT.json OUT — ينفذ أوامر المحرك بالتسلسل ثم يحفظ (للوكلاء والبوت والأمثلة)
            let script = args.get(3).unwrap_or_else(|| die("missing SCRIPT"));
            let out = args.get(4).unwrap_or_else(|| die("missing OUT"));
            let bytes = std::fs::read(&args[2]).unwrap_or_else(|e| die(&e.to_string()));
            let (mut eng, _) = risha_core::Engine::from_bytes(&bytes).unwrap_or_else(|e| die(&e));
            let steps: Vec<serde_json::Value> = serde_json::from_str(&std::fs::read_to_string(script).unwrap_or_else(|e| die(&e.to_string()))).unwrap_or_else(|e| die(&e.to_string()));
            for st in steps {
                let m = st["m"].as_str().unwrap_or_else(|| die("step without m"));
                match eng.call(m, &st["a"]) {
                    Ok(v) => println!("{m}: {}", v.to_string().chars().take(300).collect::<String>()),
                    Err(e) => die(&format!("{m}: {e}")),
                }
            }
            let b = eng.save_bytes().unwrap_or_else(|e| die(&e));
            std::fs::write(out, b).unwrap_or_else(|e| die(&e.to_string()));
            println!("saved {out}");
        }
        _ => die("unknown command"),
    }
}

fn range(args: &[String], frames: u32) -> (u32, u32) {
    let a = arg(args, "--from", 0.0).max(0.0) as u32;
    let b = (arg(args, "--to", frames as f32) as u32).min(frames.max(1));
    (a.min(b.saturating_sub(1)), b.max(a + 1))
}
