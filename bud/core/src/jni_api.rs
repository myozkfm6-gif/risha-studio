//! الواجهة ويا جافا (com.risha.bud.Core). كل النداءات من خيط الرسم.
use crate::engine::Engine;
use crate::mesh::CHUNK;
use crate::ops::Region;
use crate::scene::Scene;
use jni::objects::{JByteArray, JByteBuffer, JClass, JFloatArray, JString};
use jni::sys::{jboolean, jbyteArray, jfloat, jint, jlong, jstring};
use jni::JNIEnv;

/// أعداد كل رأس: موقع 3، عمودي 3، قناع، لون مجموعة
const STRIDE: usize = 8;

unsafe fn engine<'a>(h: jlong) -> &'a mut Engine { &mut *(h as *mut Engine) }

fn floats<'a>(env: &mut JNIEnv, b: &JByteBuffer) -> Option<&'a mut [f32]> {
    let p = env.get_direct_buffer_address(b).ok()?;
    let n = env.get_direct_buffer_capacity(b).ok()?;
    Some(unsafe { std::slice::from_raw_parts_mut(p as *mut f32, n / 4) })
}
fn array(env: &mut JNIEnv, a: &JFloatArray) -> Vec<f32> {
    let n = env.get_array_length(a).unwrap_or(0).max(0) as usize;
    let mut v = vec![0.0; n];
    if env.get_float_array_region(a, 0, &mut v).is_err() {
        v.clear();
    }
    v
}
fn text(env: &mut JNIEnv, s: &JString) -> String {
    env.get_string(s).map(String::from).unwrap_or_default()
}
fn bytes(env: &JNIEnv, data: &[u8]) -> jbyteArray {
    env.byte_array_from_slice(data).map(|a| a.into_raw()).unwrap_or(std::ptr::null_mut())
}

fn write(o: &crate::scene::Object, selected: &[bool], weights: bool, out: &mut [f32], from: usize, to: usize) {
    let m = &o.mesh;
    let (pos, nor) = o.posed.as_ref().filter(|p| p.0.len() == m.pos.len()).map_or((&m.pos, &m.nor), |p| (&p.0, &p.1));
    let group = weights.then(|| o.deform.groups.get(o.deform.group)).flatten();
    for i in from..to.min(m.pos.len()).min(out.len() / STRIDE) {
        let at = i * STRIDE;
        out[at..at + 3].copy_from_slice(&pos[i]);
        out[at + 3..at + 6].copy_from_slice(&nor[i]);
        out[at + 6] = m.mask[i];
        // صفر = عادي، -1 = محدد، غير ذلك رقم مجموعة الأوجه
        // -2 وأقل = وزن للعرض الحراري
        out[at + 7] = if weights {
            -2.0 - group.and_then(|g| g.w.get(i)).copied().unwrap_or(0.0).clamp(0.0, 1.0)
        } else if selected.get(i).copied().unwrap_or(false) {
            -1.0
        } else {
            m.faces.get(i).first().map_or(0.0, |&f| m.face_set[f as usize] as f32)
        };
    }
}

fn selection(e: &Engine, index: usize) -> Vec<bool> {
    let m = &e.scene.objects[index].mesh;
    let any = !e.scene.selected.is_empty() || !e.scene.picked.is_empty();
    let mut v = vec![false; if index == e.scene.active && any { m.pos.len() } else { 0 }];
    if !v.is_empty() {
        for k in e.scene.picked_verts() {
            if let Some(x) = v.get_mut(k as usize) {
                *x = true;
            }
        }
    }
    v
}

#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_open(env: JNIEnv, _: JClass, project: JByteArray) -> jlong {
    let scene = (!project.is_null()).then(|| env.convert_byte_array(&project).ok()).flatten()
        .and_then(|d| Scene::load(&d).ok()).unwrap_or_else(Scene::new);
    Box::into_raw(Box::new(Engine::new(scene))) as jlong
}

#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_close(_: JNIEnv, _: JClass, h: jlong) {
    if h != 0 { unsafe { drop(Box::from_raw(h as *mut Engine)) } }
}

#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_set(mut env: JNIEnv, _: JClass, h: jlong, a: JFloatArray) {
    let a = array(&mut env, &a);
    unsafe { engine(h) }.set(&a);
}

#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_command(mut env: JNIEnv, _: JClass, h: jlong, name: JString, a: JFloatArray) -> jboolean {
    let (name, a) = (text(&mut env, &name), array(&mut env, &a));
    unsafe { engine(h) }.scene.command(&name, &a) as jboolean
}

/// حالة المشهد سطر لكل مجسم: رقم\tاسم\tظاهر\tإصدار\tرؤوس\tمثلثات\tمجموعة
#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_info(env: JNIEnv, _: JClass, h: jlong) -> jstring {
    let s = &unsafe { engine(h) }.scene;
    let mut out = format!("{}\t{}\t{}\t{}\n", s.active, s.local as u8, s.selected.len(), s.objects[s.active].history.names().len());
    for o in &s.objects {
        let name = o.name.replace(['\t', '\n'], " ");
        out += &format!("{}\t{}\t{}\t{}\t{}\t{}\t{}\n", o.id, name, o.visible as u8, o.version, o.mesh.pos.len(), o.mesh.tris.len(), o.collection);
    }
    out += &s.objects[s.active].history.names().join("\t");
    env.new_string(out).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_history(_: JNIEnv, _: JClass, h: jlong, count: jint) {
    let s = &mut unsafe { engine(h) }.scene;
    let i = s.active;
    let o = &mut s.objects[i];
    o.history.go_to(&mut o.mesh, count.max(0) as usize);
    s.objects[i].version += 1;
    s.selected.clear();
}

/// يملأ مخازن مجسم: الرؤوس، المثلثات، وحواف العرض السلكي
#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_fill(mut env: JNIEnv, _: JClass, h: jlong, index: jint, vbo: JByteBuffer, ibo: JByteBuffer, lines: JByteBuffer) {
    let e = unsafe { engine(h) };
    let Some(o) = e.scene.objects.get(index as usize) else { return };
    let sel = selection(e, index as usize);
    let (Some(v), Some(i), Some(l)) = (floats(&mut env, &vbo), floats(&mut env, &ibo), floats(&mut env, &lines)) else { return };
    write(o, &sel, e.show_weights && index as usize == e.scene.active, v, 0, o.mesh.pos.len());
    for (k, t) in o.mesh.tris.iter().flatten().enumerate().take(i.len()) {
        i[k] = f32::from_bits(*t);
    }
    for (k, t) in o.mesh.tris.iter().enumerate().take(l.len() / 6) {
        for i in 0..3 {
            let (a, b) = (t[i], t[(i + 1) % 3]);
            // القطر المخفي ينرسم كخط بطول صفر
            let b = if o.mesh.hidden.contains(&(a.min(b), a.max(b))) { a } else { b };
            l[k * 6 + i * 2] = f32::from_bits(a);
            l[k * 6 + i * 2 + 1] = f32::from_bits(b);
        }
    }
}

/// يكتب الدفعات المتغيرة ويرجع عددها
fn publish(env: &mut JNIEnv, e: &Engine, changed: &[u32], vbo: &JByteBuffer, ids: &JByteBuffer) -> jint {
    let (Some(v), Some(out)) = (floats(env, vbo), floats(env, ids)) else { return 0 };
    let i = e.scene.active;
    let o = &e.scene.objects[i];
    let sel = selection(e, i);
    let mut chunks: Vec<usize> = changed.iter().map(|&i| i as usize / CHUNK).collect();
    chunks.dedup();
    chunks.truncate(out.len());
    for (k, &c) in chunks.iter().enumerate() {
        write(o, &sel, e.show_weights, v, c * CHUNK, (c + 1) * CHUNK);
        out[k] = f32::from_bits(c as u32);
    }
    chunks.len() as jint
}

/// phase: 0 نزول، 1 حركة، 2 رفع. يرجع -1 إذا ما لمس المجسم
#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_stroke(mut env: JNIEnv, _: JClass, h: jlong, phase: jint, ray: JFloatArray, vbo: JByteBuffer, ids: JByteBuffer) -> jint {
    let r = array(&mut env, &ray);
    let e = unsafe { engine(h) };
    if phase == 2 {
        e.up();
        return 0;
    }
    if r.len() < 6 {
        return -1;
    }
    let (o, d) = ([r[0], r[1], r[2]], [r[3], r[4], r[5]]);
    let version = e.scene.object().version;
    if r.len() >= 8 && phase == 1 {
        e.pressure(r[6], r[7]);
    }
    let changed = if phase == 0 {
        match e.down(o, d) {
            Some(c) => c,
            None => return -1,
        }
    } else {
        e.drag(o, d)
    };
    // إذا تغيرت البنية الواجهة تعيد رفع المجسم كله
    if e.scene.object().version != version {
        return 0;
    }
    publish(&mut env, e, &changed, &vbo, &ids)
}

#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_pick(mut env: JNIEnv, _: JClass, h: jlong, ray: JFloatArray, add: jboolean, angle: jfloat) -> jint {
    let r = array(&mut env, &ray);
    if r.len() < 6 {
        return 0;
    }
    let e = unsafe { engine(h) };
    let n = e.pick([r[0], r[1], r[2]], [r[3], r[4], r[5]], add != 0, angle);
    e.scene.object().version += 1;
    n as jint
}

/// mode: 0 رأس، 1 حافة، 2 نقطة طوبولوجيا
#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_pickPoint(mut env: JNIEnv, _: JClass, h: jlong, ray: JFloatArray, mode: jint, add: jboolean) -> jint {
    let r = array(&mut env, &ray);
    if r.len() < 6 {
        return 0;
    }
    let e = unsafe { engine(h) };
    let n = e.pick_point([r[0], r[1], r[2]], [r[3], r[4], r[5]], mode as u32, add != 0);
    e.scene.object().version += 1;
    n as jint
}

/// الطبقة العلوية: [عدد رؤوس الخطوط، مركز المجسم، رؤوس الخطوط، النقاط]
#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_overlay(env: JNIEnv, _: JClass, h: jlong) -> jni::sys::jfloatArray {
    let e = unsafe { engine(h) };
    let r = &e.scene.retopo;
    let mut v: Vec<f32> = Vec::new();
    for t in &r.tris {
        for i in 0..3 {
            v.extend(r.pos[t[i] as usize]);
            v.extend(r.pos[t[(i + 1) % 3] as usize]);
        }
    }
    let lines = (v.len() / 3) as f32;
    v.extend(r.pos.iter().flatten());
    let m = &e.scene.objects[e.scene.active].mesh;
    for &k in &e.scene.picked {
        if let Some(p) = m.pos.get(k as usize) {
            v.extend(p);
        }
    }
    let (lo, hi) = m.bounds();
    let c = crate::math::mul(crate::math::add(lo, hi), 0.5);
    v.splice(0..0, [lines, c[0], c[1], c[2]]);
    let Ok(a) = env.new_float_array(v.len() as i32) else { return std::ptr::null_mut() };
    let _ = env.set_float_array_region(&a, 0, &v);
    a.into_raw()
}

/// kind: 0 مستطيل، 1 حر، 2 خط
#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_region(mut env: JNIEnv, _: JClass, h: jlong, kind: jint, points: JFloatArray, mvp: JFloatArray, w: jfloat, hh: jfloat, what: jint) -> jint {
    let p = array(&mut env, &points);
    let m = array(&mut env, &mvp);
    let (Ok(m), true) = (<[f32; 16]>::try_from(m), p.len() >= 4) else { return 0 };
    let region = match kind {
        0 => Region::Box([p[0], p[1], p[p.len() - 2], p[p.len() - 1]]),
        1 => Region::Lasso(p.chunks_exact(2).map(|c| [c[0], c[1]]).collect()),
        _ => Region::Line([p[0], p[1]], [p[p.len() - 2], p[p.len() - 1]]),
    };
    let e = unsafe { engine(h) };
    let n = e.region(&region, &m, w, hh, what as u32);
    if what == 3 {
        e.scene.object().version += 1;
    }
    n as jint
}

#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_save(env: JNIEnv, _: JClass, h: jlong) -> jbyteArray {
    bytes(&env, &unsafe { engine(h) }.scene.save())
}

/// يفتح مشروع محفوظ، false إذا الملف تالف
#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_load(env: JNIEnv, _: JClass, h: jlong, data: JByteArray) -> jboolean {
    let Some(scene) = env.convert_byte_array(&data).ok().and_then(|d| Scene::load(&d).ok()) else { return 0 };
    unsafe { engine(h) }.scene = scene;
    1
}

/// يرجع رسالة الخطأ، أو فارغ إذا نجح
#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_importFile(mut env: JNIEnv, _: JClass, h: jlong, name: JString, data: JByteArray) -> jstring {
    let name = text(&mut env, &name);
    let result = env.convert_byte_array(&data).map_err(|_| "ما انقرا الملف".to_string())
        .and_then(|d| unsafe { engine(h) }.scene.import(&name, &d));
    env.new_string(result.err().unwrap_or_default()).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_exportFile(mut env: JNIEnv, _: JClass, h: jlong, name: JString) -> jbyteArray {
    let name = text(&mut env, &name);
    let data = unsafe { engine(h) }.scene.export(&name);
    bytes(&env, &data)
}

fn float_array(env: &JNIEnv, v: &[f32]) -> jni::sys::jfloatArray {
    let Ok(a) = env.new_float_array(v.len() as i32) else { return std::ptr::null_mut() };
    let _ = env.set_float_array_region(&a, 0, v);
    a.into_raw()
}

#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_state(env: JNIEnv, _: JClass, h: jlong) -> jni::sys::jfloatArray {
    float_array(&env, &unsafe { engine(h) }.scene.state())
}

/// بيانات الرسم النهائي: الكاميرا والأضواء والإعدادات
#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_scene(env: JNIEnv, _: JClass, h: jlong, frame: jfloat) -> jni::sys::jfloatArray {
    float_array(&env, &unsafe { engine(h) }.scene.render_data(frame))
}

#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_preview(env: JNIEnv, _: JClass, h: jlong, index: jint) -> jni::sys::jfloatArray {
    let e = unsafe { engine(h) };
    let Some(o) = e.scene.objects.get(index as usize) else { return std::ptr::null_mut() };
    float_array(&env, &crate::paint::preview(&o.mesh, o.posed.as_ref()))
}

#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_texture(env: JNIEnv, _: JClass, h: jlong, index: jint) -> jni::sys::jbyteArray {
    let e = unsafe { engine(h) };
    match e.scene.objects.get(index as usize) {
        Some(o) if !o.mesh.paint.texture.is_empty() => env.byte_array_from_slice(&o.mesh.paint.texture).map(|a| a.into_raw()).unwrap_or(std::ptr::null_mut()),
        _ => std::ptr::null_mut(),
    }
}

#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_setTexture(env: JNIEnv, _: JClass, h: jlong, rgba: JByteArray, w: jint, hh: jint) -> jboolean {
    let Ok(data) = env.convert_byte_array(&rgba) else { return 0 };
    let e = unsafe { engine(h) };
    if w <= 0 || hh <= 0 {
        return 0;
    }
    e.scene.command("texture_new", &[]);
    let o = e.scene.object();
    let ok = crate::paint::set_texture(&mut o.mesh, &data, w as usize, hh as usize);
    o.version += 1;
    ok as jboolean
}

/// target: 0 رؤوس، 1 صورة
#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_paint(mut env: JNIEnv, _: JClass, h: jlong, ray: JFloatArray, start: jboolean, target: jint) -> jboolean {
    let r = array(&mut env, &ray);
    if r.len() < 6 {
        return 0;
    }
    unsafe { engine(h) }.paint([r[0], r[1], r[2]], [r[3], r[4], r[5]], start != 0, target as u32) as jboolean
}

/// حالة الهيكل والتحريك كـJSON
#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_rig(env: JNIEnv, _: JClass, h: jlong) -> jstring {
    let text = unsafe { engine(h) }.scene.rig_info();
    env.new_string(text).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_bones(env: JNIEnv, _: JClass, h: jlong) -> jni::sys::jfloatArray {
    float_array(&env, &unsafe { engine(h) }.scene.bone_lines())
}

#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_showWeights(_: JNIEnv, _: JClass, h: jlong, on: jboolean) {
    let e = unsafe { engine(h) };
    if e.show_weights != (on != 0) {
        e.show_weights = on != 0;
        e.scene.object().version += 1;
    }
}

#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_panel(env: JNIEnv, _: JClass, h: jlong) -> jstring {
    let text = unsafe { engine(h) }.scene.panel();
    env.new_string(text).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}

/// المتتبع ياخذ نسخة من المشهد، فيشتغل بخيط منفصل بأمان
#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_traceBegin(_: JNIEnv, _: JClass, h: jlong, frame: jfloat, width: jint, height: jint) -> jlong {
    let e = unsafe { engine(h) };
    Box::into_raw(Box::new(crate::trace::Tracer::new(&e.scene, frame, width.max(1) as usize, height.max(1) as usize))) as jlong
}

#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_traceStep(_: JNIEnv, _: JClass, t: jlong, samples: jint) {
    let t = unsafe { &mut *(t as *mut crate::trace::Tracer) };
    t.step(samples.clamp(1, 64) as u32);
}

#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_traceImage(env: JNIEnv, _: JClass, t: jlong, denoise: jboolean) -> jni::sys::jbyteArray {
    let t = unsafe { &*(t as *mut crate::trace::Tracer) };
    env.byte_array_from_slice(&t.image(denoise != 0)).map(|a| a.into_raw()).unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_traceEnd(_: JNIEnv, _: JClass, t: jlong) {
    if t != 0 {
        drop(unsafe { Box::from_raw(t as *mut crate::trace::Tracer) });
    }
}

#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_script(mut env: JNIEnv, _: JClass, h: jlong, text: JString) -> jstring {
    let text: String = env.get_string(&text).map(|s| s.into()).unwrap_or_default();
    let report = unsafe { engine(h) }.scene.run_script(&text);
    unsafe { engine(h) }.scene.update_pose();
    env.new_string(report).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_info3(mut env: JNIEnv, _: JClass, h: jlong, title: JString, author: JString, note: JString) {
    let mut text = |s: &JString| env.get_string(s).map(|s| String::from(s)).unwrap_or_default();
    let (t, a, n) = (text(&title), text(&author), text(&note));
    unsafe { engine(h) }.scene.set_info(&t, &a, &n);
}

#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_relief(env: JNIEnv, _: JClass, h: jlong, mask: JByteArray, w: jint, hh: jint, depth: jfloat) -> jboolean {
    let Ok(data) = env.convert_byte_array(&mask) else { return 0 };
    unsafe { engine(h) }.scene.add_relief(&data, w.max(0) as usize, hh.max(0) as usize, depth) as jboolean
}

#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_decal(env: JNIEnv, _: JClass, h: jlong, rgba: JByteArray, side: jint, size: jfloat) -> jboolean {
    let Ok(data) = env.convert_byte_array(&rgba) else { return 0 };
    unsafe { engine(h) }.scene.add_decal(&data, side.max(0) as usize, size) as jboolean
}

/// يطبق سلسلة التركيب على صورة RGBA بمكانها
#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_composite(env: JNIEnv, _: JClass, h: jlong, rgba: JByteArray, w: jint, hh: jint) -> jboolean {
    let chain = unsafe { engine(h) }.scene.world.meta.comp.clone();
    if chain.is_empty() || w <= 0 || hh <= 0 {
        return 0;
    }
    let Ok(mut data) = env.convert_byte_array(&rgba) else { return 0 };
    if !crate::graph::composite(&mut data, w as usize, hh as usize, &chain) {
        return 0;
    }
    let signed: Vec<i8> = data.iter().map(|&b| b as i8).collect();
    env.set_byte_array_region(&rgba, 0, &signed).is_ok() as jboolean
}

/// تلوين إسقاطي: الصورة من زاوية العرض على نسيج المجسم النشط
#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_project(mut env: JNIEnv, _: JClass, h: jlong, rgba: JByteArray, w: jint, hh: jint, mvp: JFloatArray, eye: JFloatArray) -> jint {
    let (m, e) = (array(&mut env, &mvp), array(&mut env, &eye));
    let Ok(data) = env.convert_byte_array(&rgba) else { return 0 };
    let (Ok(matrix), true) = (<[f32; 16]>::try_from(m), e.len() >= 3 && w > 0 && hh > 0) else { return 0 };
    let engine = unsafe { engine(h) };
    let o = engine.scene.object();
    if o.mesh.paint.uv.len() != o.mesh.tris.len() * 3 {
        crate::paint::unwrap(&mut o.mesh, false, 66.0);
    }
    let n = crate::graph::project(&mut o.mesh, &data, w as usize, hh as usize, &matrix, [e[0], e[1], e[2]], 1.0);
    o.version += 1;
    n as jint
}

#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_udim(env: JNIEnv, _: JClass, h: jlong, tile: jint) -> jni::sys::jbyteArray {
    let engine = unsafe { engine(h) };
    let data = crate::graph::udim_tile(&engine.scene.object().mesh, tile.max(0) as usize).map(|t| t.1).unwrap_or_default();
    env.byte_array_from_slice(&data).map(|a| a.into_raw()).unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_link(mut env: JNIEnv, _: JClass, h: jlong, source: JString, data: JByteArray) -> jstring {
    let source = text(&mut env, &source);
    let result = env.convert_byte_array(&data).map_err(|_| "ما انقرا الملف".to_string())
        .and_then(|d| unsafe { engine(h) }.scene.link_asset(&source, &d));
    unsafe { engine(h) }.scene.update_pose();
    env.new_string(result.err().unwrap_or_default()).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}

/// خريطة المجسم: 0 خشونة، 1 معدنية، 2 عمودي
#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_map(env: JNIEnv, _: JClass, h: jlong, index: jint, kind: jint) -> jni::sys::jbyteArray {
    let engine = unsafe { engine(h) };
    match engine.scene.objects.get(index.max(0) as usize).and_then(|o| o.mesh.paint.maps.get(kind.max(0) as usize)).filter(|m| !m.is_empty()) {
        Some(m) => env.byte_array_from_slice(m).map(|a| a.into_raw()).unwrap_or(std::ptr::null_mut()),
        None => std::ptr::null_mut(),
    }
}

#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_setMap(env: JNIEnv, _: JClass, h: jlong, kind: jint, rgba: JByteArray, w: jint, hh: jint) -> jboolean {
    let Ok(data) = env.convert_byte_array(&rgba) else { return 0 };
    if !(0..3).contains(&kind) || w <= 0 || hh <= 0 || w > 8192 || hh > 8192 || data.len() < w as usize * hh as usize * 4 {
        return 0;
    }
    let o = unsafe { engine(h) }.scene.object();
    o.mesh.paint.maps[kind as usize] = crate::paint::resize(&data, w as usize, hh as usize, 1024, true);
    o.version += 1;
    1
}

/// [شفافية الضوء، عدد النسخ، ثم x y z دوران حجم لكل نسخة، ثم الحدود min وmax]
#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_extra(env: JNIEnv, _: JClass, h: jlong, index: jint) -> jni::sys::jfloatArray {
    let engine = unsafe { engine(h) };
    let mut out = vec![0.0f32, 0.0];
    if let Some(o) = engine.scene.objects.get(index.max(0) as usize) {
        out = vec![o.deform.translucency, o.deform.instances.len().min(63) as f32];
        out.extend(o.deform.instances.iter().take(63).flatten());
        let (lo, hi) = o.mesh.bounds();
        out.extend(lo);
        out.extend(hi);
    }
    let Ok(a) = env.new_float_array(out.len() as i32) else { return std::ptr::null_mut() };
    let _ = env.set_float_array_region(&a, 0, &out);
    a.into_raw()
}
