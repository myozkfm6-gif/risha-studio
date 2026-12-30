pub mod mesh;

use jni::objects::{JByteBuffer, JClass};
use jni::sys::{jboolean, jfloat, jint, jlong};
use jni::JNIEnv;
use mesh::{Brush, Mesh, CHUNK};

unsafe fn get<'a>(h: jlong) -> &'a mut Mesh { &mut *(h as *mut Mesh) }

fn floats<'a>(env: &mut JNIEnv, b: &JByteBuffer) -> Option<&'a mut [f32]> {
    let p = env.get_direct_buffer_address(b).ok()?;
    let n = env.get_direct_buffer_capacity(b).ok()?;
    Some(unsafe { std::slice::from_raw_parts_mut(p as *mut f32, n / 4) })
}

/// موقع وعمودي متداخلين (6 أعداد لكل رأس)
fn write(m: &Mesh, out: &mut [f32], from: usize, to: usize) {
    for i in from..to.min(m.pos.len()) {
        out[i * 6..i * 6 + 3].copy_from_slice(&m.pos[i]);
        out[i * 6 + 3..i * 6 + 6].copy_from_slice(&m.nrm[i]);
    }
}

#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_create(_: JNIEnv, _: JClass, n: jint) -> jlong {
    Box::into_raw(Box::new(Mesh::sphere(n as usize))) as jlong
}
#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_free(_: JNIEnv, _: JClass, h: jlong) {
    if h != 0 { unsafe { drop(Box::from_raw(h as *mut Mesh)) } }
}
#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_vertices(_: JNIEnv, _: JClass, h: jlong) -> jint { unsafe { get(h) }.pos.len() as jint }
#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_triangles(_: JNIEnv, _: JClass, h: jlong) -> jint { unsafe { get(h) }.tris.len() as jint }

#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_fill(mut env: JNIEnv, _: JClass, h: jlong, vbo: JByteBuffer, ibo: JByteBuffer) {
    let m = unsafe { get(h) };
    if let Some(v) = floats(&mut env, &vbo) { if v.len() >= m.pos.len() * 6 { write(m, v, 0, m.pos.len()); } }
    if let (Ok(p), Ok(n)) = (env.get_direct_buffer_address(&ibo), env.get_direct_buffer_capacity(&ibo)) {
        if n >= m.tris.len() * 12 {
            let out = unsafe { std::slice::from_raw_parts_mut(p as *mut u32, m.tris.len() * 3) };
            for (o, t) in out.chunks_exact_mut(3).zip(&m.tris) { o.copy_from_slice(t); }
        }
    }
}

/// شعاع من الإصبع ثم ضربة. ترجع: -1 إذا ما لمس المجسم، وإلا عدد القطع المكتوبة بـ`ids`.
#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_stroke(
    mut env: JNIEnv, _: JClass, h: jlong,
    ox: jfloat, oy: jfloat, oz: jfloat, dx: jfloat, dy: jfloat, dz: jfloat,
    radius: jfloat, strength: jfloat, kind: jint, mirror: jboolean, vbo: JByteBuffer, ids: JByteBuffer,
) -> jint {
    let m = unsafe { get(h) };
    let Some(hit) = m.raycast([ox, oy, oz], [dx, dy, dz]) else { return -1 };
    let kind = if kind == 1 { Brush::Smooth } else { Brush::Draw };
    let chunks = m.stroke(hit, radius, strength, kind, mirror != 0);
    let (Some(v), Ok(p), Ok(n)) = (floats(&mut env, &vbo), env.get_direct_buffer_address(&ids), env.get_direct_buffer_capacity(&ids)) else { return 0 };
    if v.len() < m.pos.len() * 6 || n < chunks.len() * 4 { return 0; }
    for &c in &chunks { write(m, v, c as usize * CHUNK, (c as usize + 1) * CHUNK); }
    unsafe { std::slice::from_raw_parts_mut(p as *mut u32, chunks.len()) }.copy_from_slice(&chunks);
    chunks.len() as jint
}
