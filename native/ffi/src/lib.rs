//! جسر JNI ضيق بين Kotlin ونواة ريشة. كل دالة تلتقط الـpanic حتى لا ينهار التطبيق.
use jni::objects::{JByteArray, JClass, JString};
use jni::sys::{jbyteArray, jfloat, jfloatArray, jint, jintArray, jlong, jstring};
use jni::JNIEnv;
use risha_core::{model::Document, Engine};
use std::cell::RefCell;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Mutex;

thread_local! {
    static LAST_ERROR: RefCell<String> = RefCell::new(String::new());
}

fn set_err(e: impl Into<String>) {
    LAST_ERROR.with(|c| *c.borrow_mut() = e.into());
}

type Handle = Mutex<Engine>;

fn engine<'a>(h: jlong) -> Option<&'a Handle> {
    if h == 0 {
        None
    } else {
        Some(unsafe { &*(h as *const Handle) })
    }
}

/// قفل المشروع. إذا عملية سابقة صار بيها خطأ داخلي ما يبقى مقفول: الوثيقة تتبدل دفعة وحدة بنهاية كل أمر، فالموجود سليم.
fn hold(m: &Handle) -> std::sync::MutexGuard<'_, Engine> {
    m.lock().unwrap_or_else(|p| { m.clear_poison(); p.into_inner() })
}

/// أمر واحد: الخطأ الداخلي يلغي هالأمر بس، ويرجع رسالة بيها مكان الخطأ حتى ينحل.
fn run_call(m: &Handle, method: &str, args: &serde_json::Value) -> String {
    let mut e = hold(m);
    match catch_unwind(AssertUnwindSafe(|| e.call(method, args))) {
        Ok(Ok(r)) => format!("ok:{r}"),
        Ok(Err(err)) => format!("err:{err}"),
        Err(_) => format!("err:صار خطأ داخلي وانلغت العملية، ومشروعك سليم ({method} {})", panic_place()),
    }
}

static PLACE: Mutex<String> = Mutex::new(String::new());
fn panic_place() -> String { PLACE.lock().unwrap_or_else(|p| p.into_inner()).clone() }
fn watch_panics() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let old = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |i| {
            let at = i.location().map(|l| format!("{}:{}", l.file().rsplit('/').next().unwrap_or(""), l.line())).unwrap_or_default();
            *PLACE.lock().unwrap_or_else(|p| p.into_inner()) = at;
            old(i);
        }));
    });
}

fn boxed(e: Engine) -> jlong {
    watch_panics();
    Box::into_raw(Box::new(Mutex::new(e))) as jlong
}

fn jstr(env: &mut JNIEnv, s: &JString) -> String {
    env.get_string(s).map(|s| s.into()).unwrap_or_default()
}

fn new_jstring(env: &mut JNIEnv, s: &str) -> jstring {
    env.new_string(s).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}

fn floats(env: &mut JNIEnv, v: &[f32]) -> jfloatArray {
    match env.new_float_array(v.len() as i32) {
        Ok(arr) => {
            let _ = env.set_float_array_region(&arr, 0, v);
            arr.into_raw()
        }
        Err(_) => std::ptr::null_mut(),
    }
}

fn bytes(env: &mut JNIEnv, v: &[u8]) -> jbyteArray {
    env.byte_array_from_slice(v).map(|a| a.into_raw()).unwrap_or(std::ptr::null_mut())
}

fn guard<T>(default: T, f: impl FnOnce() -> T) -> T {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(v) => v,
        Err(p) => {
            let msg = p.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.downcast_ref::<String>().cloned()).unwrap_or_default();
            set_err(format!("خطأ داخلي بالنواة: {msg}"));
            default
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_com_risha_studio_engine_Native_nCreate(
    mut env: JNIEnv, _c: JClass, name: JString, w: jint, h: jint, fps: jint, frames: jint,
) -> jlong {
    let name = jstr(&mut env, &name);
    guard(0, || boxed(Engine::new(Document::new(&name, w.max(16) as u32, h.max(16) as u32, fps.max(1) as u32, frames.max(1) as u32))))
}

#[no_mangle]
pub extern "system" fn Java_com_risha_studio_engine_Native_nOpenBytes(env: JNIEnv, _c: JClass, data: JByteArray) -> jlong {
    let v = env.convert_byte_array(&data).unwrap_or_default();
    guard(0, || match Engine::from_bytes(&v) {
        Ok((e, warns)) => {
            set_err(warns.join("\n"));
            boxed(e)
        }
        Err(e) => {
            set_err(e);
            0
        }
    })
}

#[no_mangle]
pub extern "system" fn Java_com_risha_studio_engine_Native_nOpenPath(mut env: JNIEnv, _c: JClass, path: JString) -> jlong {
    let p = jstr(&mut env, &path);
    guard(0, || match risha_core::io::open_with_recovery(std::path::Path::new(&p)) {
        Ok((l, _)) => {
            set_err(l.warnings.join("\n"));
            let mut e = Engine::new(l.doc);
            e.assets = l.assets;
            boxed(e)
        }
        Err(e) => {
            set_err(e);
            0
        }
    })
}

#[no_mangle]
pub extern "system" fn Java_com_risha_studio_engine_Native_nFree(_env: JNIEnv, _c: JClass, h: jlong) {
    if h != 0 {
        guard((), || unsafe { drop(Box::from_raw(h as *mut Handle)) });
    }
}

#[no_mangle]
pub extern "system" fn Java_com_risha_studio_engine_Native_nLastError(mut env: JNIEnv, _c: JClass) -> jstring {
    let s = LAST_ERROR.with(|c| c.borrow().clone());
    new_jstring(&mut env, &s)
}

/// يعيد نصاً يبدأ بـ "ok:" ثم JSON، أو "err:" ثم رسالة.
#[no_mangle]
pub extern "system" fn Java_com_risha_studio_engine_Native_nCall(mut env: JNIEnv, _c: JClass, h: jlong, method: JString, args: JString) -> jstring {
    let m = jstr(&mut env, &method);
    let a = jstr(&mut env, &args);
    let out = guard("err:خطأ داخلي".to_string(), || {
        let Some(e) = engine(h) else { return "err:لا يوجد مشروع مفتوح".into() };
        let v: serde_json::Value = if a.is_empty() { serde_json::Value::Null } else {
            match serde_json::from_str(&a) {
                Ok(v) => v,
                Err(err) => return format!("err:JSON غير صالح: {err}"),
            }
        };
        run_call(e, &m, &v)
    });
    new_jstring(&mut env, &out)
}

#[no_mangle]
pub extern "system" fn Java_com_risha_studio_engine_Native_nDrawList(mut env: JNIEnv, _c: JClass, h: jlong, frame: jfloat, only_layer: jlong) -> jfloatArray {
    let v = guard(vec![0.0], || {
        let Some(e) = engine(h) else { return vec![0.0] };
        let e = hold(e);
        e.draw_list(frame, if only_layer > 0 { Some(only_layer as u64) } else { None })
    });
    floats(&mut env, &v)
}

/// النقل الحي: أول أربع أرقام حدود الشخصية، وبعدها قائمة رسمها بس.
#[no_mangle]
pub extern "system" fn Java_com_risha_studio_engine_Native_nCastList(mut env: JNIEnv, _c: JClass, h: jlong, frame: jfloat, layers: jni::objects::JLongArray) -> jfloatArray {
    let n = env.get_array_length(&layers).unwrap_or(0).max(0) as usize;
    let mut ids = vec![0i64; n];
    let _ = env.get_long_array_region(&layers, 0, &mut ids);
    let v = guard(vec![0.0; 5], || {
        let Some(e) = engine(h) else { return vec![0.0; 5] };
        let e = hold(e);
        let set: std::collections::HashSet<u64> = ids.iter().map(|x| *x as u64).collect();
        let list = risha_core::render::draw_cast(&e.doc, frame, &set);
        let mut out = risha_core::render::list_bounds(&list).unwrap_or([0.0; 4]).to_vec();
        out.extend(list);
        out
    });
    floats(&mut env, &v)
}

#[no_mangle]
pub extern "system" fn Java_com_risha_studio_engine_Native_nBones(mut env: JNIEnv, _c: JClass, h: jlong, frame: jfloat) -> jfloatArray {
    let v = guard(vec![0.0], || {
        let Some(e) = engine(h) else { return vec![0.0] };
        let e = hold(e);
        risha_core::render::bones_overlay(&e.doc, frame)
    });
    floats(&mut env, &v)
}

#[no_mangle]
pub extern "system" fn Java_com_risha_studio_engine_Native_nAddAsset(
    mut env: JNIEnv, _c: JClass, h: jlong, name: JString, mime: JString, w: jint, hh: jint, data: JByteArray,
) -> jlong {
    let n = jstr(&mut env, &name);
    let m = jstr(&mut env, &mime);
    let v = env.convert_byte_array(&data).unwrap_or_default();
    guard(0, || {
        let Some(e) = engine(h) else { return 0 };
        let mut e = hold(e);
        e.add_asset(&n, &m, w.max(1) as u32, hh.max(1) as u32, v) as jlong
    })
}

#[no_mangle]
pub extern "system" fn Java_com_risha_studio_engine_Native_nAsset(mut env: JNIEnv, _c: JClass, h: jlong, id: jlong) -> jbyteArray {
    let v = guard(vec![], || {
        let Some(e) = engine(h) else { return vec![] };
        let e = hold(e);
        e.assets.get(&(id as u64)).cloned().unwrap_or_default()
    });
    bytes(&mut env, &v)
}

#[no_mangle]
pub extern "system" fn Java_com_risha_studio_engine_Native_nSave(mut env: JNIEnv, _c: JClass, h: jlong, path: JString) -> jstring {
    let p = jstr(&mut env, &path);
    let out = guard("خطأ داخلي".to_string(), || {
        let Some(e) = engine(h) else { return "لا يوجد مشروع".into() };
        let (doc, assets, rev) = { let mut e = hold(e); e.save_job() };
        let done = risha_core::io::encode(&doc, &assets, risha_core::APP_VERSION).and_then(|b| risha_core::io::save_atomic(std::path::Path::new(&p), &b));
        match done {
            Ok(()) => { hold(e).saved_revision = rev; String::new() }
            Err(err) => err,
        }
    });
    new_jstring(&mut env, &out)
}

/// مسودة استرجاع: نسخة من الوضع الحالي بملف جانبي، بدون ما تنهي أي سحب مفتوح ولا تعتبر المشروع محفوظ.
#[no_mangle]
pub extern "system" fn Java_com_risha_studio_engine_Native_nDraft(mut env: JNIEnv, _c: JClass, h: jlong, path: JString) -> jstring {
    let p = jstr(&mut env, &path);
    let out = guard("خطأ داخلي".to_string(), || {
        let Some(e) = engine(h) else { return "لا يوجد مشروع".into() };
        let (doc, assets) = { let e = hold(e); (e.doc.clone(), e.assets.clone()) };
        let tmp = format!("{p}.tmp");
        match risha_core::io::encode(&doc, &assets, risha_core::APP_VERSION).and_then(|b| std::fs::write(&tmp, b).and_then(|_| std::fs::rename(&tmp, &p)).map_err(|e| e.to_string())) {
            Ok(()) => String::new(),
            Err(err) => err,
        }
    });
    new_jstring(&mut env, &out)
}

#[no_mangle]
pub extern "system" fn Java_com_risha_studio_engine_Native_nSaveBytes(mut env: JNIEnv, _c: JClass, h: jlong) -> jbyteArray {
    let v = guard(vec![], || {
        let Some(e) = engine(h) else { return vec![] };
        let mut e = hold(e);
        e.save_bytes().unwrap_or_else(|err| {
            set_err(err);
            vec![]
        })
    });
    bytes(&mut env, &v)
}

/// صانع المشاريع الجاهزة: خلفية + شخصية + وصفة ← بايتات ‎.risha‎ (فارغة عند الخطأ، والسبب بـ nLastError).
#[no_mangle]
pub extern "system" fn Java_com_risha_studio_engine_Native_nCompose(mut env: JNIEnv, _c: JClass, bg: JByteArray, ch: JByteArray, recipe: JString) -> jbyteArray {
    let bgv = env.convert_byte_array(&bg).unwrap_or_default();
    let chv = env.convert_byte_array(&ch).unwrap_or_default();
    let rj = jstr(&mut env, &recipe);
    let res = guard(Err("panic".to_string()), || {
        let r: risha_core::compose::Recipe = serde_json::from_str(&rj).map_err(|e| e.to_string())?;
        risha_core::compose::compose(&bgv, &chv, &r)
    });
    match res {
        Ok(b) => bytes(&mut env, &b),
        Err(e) => { set_err(e); bytes(&mut env, &[]) }
    }
}

/// يضيف شخصية من بايتات مشروع ثاني للمشهد المفتوح. يرجع «ok:json» أو «err:السبب».
#[no_mangle]
pub extern "system" fn Java_com_risha_studio_engine_Native_nAddCharacter(mut env: JNIEnv, _c: JClass, h: jlong, data: JByteArray) -> jstring {
    let d = env.convert_byte_array(&data).unwrap_or_default();
    let out = guard("err:panic".to_string(), || {
        let Some(e) = engine(h) else { return "err:closed".into() };
        let mut e = hold(e);
        match e.add_character(&d) { Ok(v) => format!("ok:{v}"), Err(x) => format!("err:{x}") }
    });
    new_jstring(&mut env, &out)
}

/// محرك الاستيراد الشامل: أي ملف مدعوم → بايتات ‎.risha‎ (فارغة عند الخطأ، والسبب بـ nLastError).
#[no_mangle]
pub extern "system" fn Java_com_risha_studio_engine_Native_nImportMany(mut env: JNIEnv, _c: JClass, name: JString, data: JByteArray) -> jbyteArray {
    // حزمة بيها أكثر من مشروع: [عدد][لكل مشروع: طول العنوان، العنوان، طول البيانات، البيانات] (أرقام 4 بايت little-endian)
    let n = jstr(&mut env, &name);
    let d = env.convert_byte_array(&data).unwrap_or_default();
    let res = guard(Err("panic".to_string()), || risha_core::import::import_many(&n, &d));
    pack_many(&mut env, res)
}

/// استيراد من ملفات على القرص (أرشيف كبير، مقسوم لأجزاء، أكثر من ملف). `names` و`paths` كل سطر ملف، و`tmp` مجلد مؤقت.
#[no_mangle]
pub extern "system" fn Java_com_risha_studio_engine_Native_nImportPaths(mut env: JNIEnv, _c: JClass, names: JString, paths: JString, tmp: JString) -> jbyteArray {
    let (n, p, t) = (jstr(&mut env, &names), jstr(&mut env, &paths), jstr(&mut env, &tmp));
    let files: Vec<(String, std::path::PathBuf)> = n.lines().zip(p.lines()).map(|(a, b)| (a.to_string(), b.into())).collect();
    let res = guard(Err("panic".to_string()), || risha_core::import::pack::import_paths(&files, std::path::Path::new(&t)));
    pack_many(&mut env, res)
}

fn pack_many(env: &mut JNIEnv, res: Result<Vec<(Vec<u8>, String, Vec<String>)>, String>) -> jbyteArray {
    match res {
        Ok(all) => {
            let mut out = Vec::new();
            out.extend_from_slice(&(all.len() as u32).to_le_bytes());
            for (b, _, notes) in &all {
                let t = notes.iter().find_map(|x| x.strip_prefix("من الحزمة: ")).map(|k| k.rsplit('/').next().unwrap_or(k).trim_end_matches(".moho").to_string()).unwrap_or_default();
                out.extend_from_slice(&(t.len() as u32).to_le_bytes());
                out.extend_from_slice(t.as_bytes());
                out.extend_from_slice(&(b.len() as u32).to_le_bytes());
                out.extend_from_slice(b);
            }
            bytes(env, &out)
        }
        Err(e) => { set_err(e); bytes(env, &[]) }
    }
}

#[no_mangle]
pub extern "system" fn Java_com_risha_studio_engine_Native_nImport(mut env: JNIEnv, _c: JClass, name: JString, data: JByteArray) -> jbyteArray {
    let n = jstr(&mut env, &name);
    let d = env.convert_byte_array(&data).unwrap_or_default();
    let res = guard(Err("panic".to_string()), || risha_core::import::import_any(&n, &d).map(|(b, _, _)| b));
    match res {
        Ok(b) => bytes(&mut env, &b),
        Err(e) => { set_err(e); bytes(&mut env, &[]) }
    }
}

/// رسم حي: صورة ← مشروع .risha. الخيارات JSON (live::Opt). فاضي = فشل أو إلغاء (nLastError).
#[no_mangle]
pub extern "system" fn Java_com_risha_studio_engine_Native_nLiveDraw(mut env: JNIEnv, _c: JClass, name: JString, data: JByteArray, opts: JString) -> jbyteArray {
    let n = jstr(&mut env, &name); let o: risha_core::live::Opt = serde_json::from_str(&jstr(&mut env, &opts)).unwrap_or_default();
    let d = env.convert_byte_array(&data).unwrap_or_default(); risha_core::live::JOB.start();
    let res = guard(Err("panic".to_string()), || { let im = risha_core::live::run(&n, &d, &o)?; drop(d); risha_core::io::encode(&im.doc, &im.assets, env!("CARGO_PKG_VERSION")) });
    match res { Ok(b) => bytes(&mut env, &b), Err(e) => { set_err(e); bytes(&mut env, &[]) } }
}
/// المرحلة × 10000 + نسبتها بالألف.
#[no_mangle]
pub extern "system" fn Java_com_risha_studio_engine_Native_nLiveProgress(_env: JNIEnv, _c: JClass) -> jint { let (s, p) = risha_core::live::JOB.now(); (s * 10000 + p) as jint }
/// 0 كمّل، 1 وگّف مؤقت، 2 ألغِ.
#[no_mangle]
pub extern "system" fn Java_com_risha_studio_engine_Native_nLiveControl(_env: JNIEnv, _c: JClass, order: jint) { risha_core::live::JOB.order(order.clamp(0, 2) as u32) }

/// مربع ملمس الفرشاة (GRAIN_TILE²) كألوان ARGB بيضاء شفافيتها = كثافة الحبيبات. نفس دالة المحرك، فالمعاينة = التصدير.
#[no_mangle]
pub extern "system" fn Java_com_risha_studio_engine_Native_nGrainTile(env: JNIEnv, _c: JClass, kind: jint) -> jintArray {
    let n = risha_core::model::GRAIN_TILE;
    let px: Vec<i32> = (0..n * n).map(|i| {
        let g = risha_core::model::grain(kind as u8, (i % n) as f32, (i / n) as f32);
        ((((g.clamp(0.0, 1.0) * 255.0).round() as u32) << 24) | 0x00FFFFFF) as i32
    }).collect();
    match env.new_int_array(px.len() as i32) {
        Ok(a) => { let _ = env.set_int_array_region(&a, 0, &px); a.into_raw() }
        Err(_) => std::ptr::null_mut(),
    }
}

/// تقدّم التصدير للغات الثانية (0..1000)، تقراه الواجهة أثناء التصدير.
static EXPORT_PROGRESS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

#[no_mangle]
pub extern "system" fn Java_com_risha_studio_engine_Native_nExportProgress(_env: JNIEnv, _c: JClass) -> jfloat {
    EXPORT_PROGRESS.load(std::sync::atomic::Ordering::Relaxed) as f32 / 1000.0
}

/// تصدير المشروع بلغة محرك ثاني (moho | adobe | blender) لملف بالمسار. يرجع JSON:
/// {"ext":..,"frames":..,"bytes":..,"notes":[..]} أو {"error":".."}.
#[no_mangle]
pub extern "system" fn Java_com_risha_studio_engine_Native_nExport(mut env: JNIEnv, _c: JClass, h: jlong, target: JString, path: JString) -> jstring {
    let t = jstr(&mut env, &target);
    let p = jstr(&mut env, &path);
    let out = guard(serde_json::json!({"error": "خطأ داخلي"}).to_string(), || {
        let Some(target) = risha_core::exchange::Target::parse(&t) else { return serde_json::json!({"error": "لغة غير معروفة"}).to_string() };
        // ننسخ المشروع ونفك القفل حتى الرسم يبقى شغال أثناء التصدير
        let (doc, assets) = {
            let Some(e) = engine(h) else { return serde_json::json!({"error": "لا يوجد مشروع"}).to_string() };
            let e = hold(e);
            (e.doc.clone(), e.assets.clone())
        };
        EXPORT_PROGRESS.store(0, std::sync::atomic::Ordering::Relaxed);
        let res = risha_core::exchange::export(&doc, &assets, target, |x| EXPORT_PROGRESS.store((x.clamp(0.0, 1.0) * 1000.0) as u32, std::sync::atomic::Ordering::Relaxed));
        match res {
            Ok(ex) => match std::fs::write(&p, &ex.bytes) {
                Ok(()) => serde_json::json!({"ext": ex.ext, "frames": ex.frames, "bytes": ex.bytes.len(), "notes": ex.notes}).to_string(),
                Err(e) => serde_json::json!({"error": e.to_string()}).to_string(),
            },
            Err(e) => serde_json::json!({"error": e}).to_string(),
        }
    });
    new_jstring(&mut env, &out)
}

#[cfg(test)]
mod tests {
    use super::*;
    /// خطأ داخلي بنص عملية ما يقفل المشروع: الي بعده يشتغل ويحفظ.
    #[test]
    fn a_panic_never_locks_the_project() {
        watch_panics();
        let m: Handle = Mutex::new(Engine::new(Document::new("t", 100, 100, 24, 9)));
        let _ = catch_unwind(AssertUnwindSafe(|| { let _g = hold(&m); panic!("x") }));
        assert!(m.is_poisoned());
        assert!(panic_place().starts_with("lib.rs:"));
        assert!(run_call(&m, "summary", &serde_json::Value::Null).starts_with("ok:"));
        assert!(!m.is_poisoned());
        assert_eq!(hold(&m).save_job().0.frames, 9);
        assert!(run_call(&m, "ma_mawjood", &serde_json::Value::Null).starts_with("err:"));
    }
}
