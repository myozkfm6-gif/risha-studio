//! نواة محرك «بُعد» — الواجهة ويا جافا بآخر الملف.
pub mod brush;
pub mod edit;
pub mod history;
pub mod io;
pub mod math;
pub mod mesh;
pub mod ops;
pub mod remesh;
pub mod scene;
#[cfg(test)]
mod tests;

use brush::{Brush, Settings, Stroke};
use jni::objects::{JByteBuffer, JClass};
use jni::sys::{jboolean, jfloat, jint, jlong};
use jni::JNIEnv;
use mesh::{Mesh, CHUNK};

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
        out[i * 6 + 3..i * 6 + 6].copy_from_slice(&m.nor[i]);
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
pub extern "system" fn Java_com_risha_bud_Core_vertices(_: JNIEnv, _: JClass, h: jlong) -> jint {
    unsafe { get(h) }.pos.len() as jint
}
#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_triangles(_: JNIEnv, _: JClass, h: jlong) -> jint {
    unsafe { get(h) }.tris.len() as jint
}
#[no_mangle]
pub extern "system" fn Java_com_risha_bud_Core_fill(mut env: JNIEnv, _: JClass, h: jlong, vbo: JByteBuffer, ibo: JByteBuffer) {
    let m = unsafe { get(h) };
    let (Some(v), Some(i)) = (floats(&mut env, &vbo), floats(&mut env, &ibo)) else { return };
    write(m, v, 0, m.pos.len());
    for (k, t) in m.tris.iter().flatten().enumerate() {
        i[k] = f32::from_bits(*t);
    }
}
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "system" fn Java_com_risha_bud_Core_stroke(
    mut env: JNIEnv, _: JClass, h: jlong,
    ox: jfloat, oy: jfloat, oz: jfloat, dx: jfloat, dy: jfloat, dz: jfloat,
    radius: jfloat, strength: jfloat, kind: jint, mirror: jboolean, vbo: JByteBuffer, ids: JByteBuffer,
) -> jint {
    let m = unsafe { get(h) };
    let Some((p, face)) = m.raycast([ox, oy, oz], [dx, dy, dz]) else { return -1 };
    let s = Settings {
        brush: if kind == 1 { Brush::Smooth } else { Brush::Draw },
        radius, strength, mirror: [mirror != 0, false, false], ..Default::default()
    };
    let changed = Stroke::default().dab(m, &s, p, face, [0.0; 3]);
    let (Some(v), Some(out)) = (floats(&mut env, &vbo), floats(&mut env, &ids)) else { return 0 };
    let mut chunks: Vec<usize> = changed.iter().map(|&i| i as usize / CHUNK).collect();
    chunks.dedup();
    for (k, &c) in chunks.iter().enumerate() {
        write(m, v, c * CHUNK, (c + 1) * CHUNK);
        out[k] = f32::from_bits(c as u32);
    }
    chunks.len() as jint
}
