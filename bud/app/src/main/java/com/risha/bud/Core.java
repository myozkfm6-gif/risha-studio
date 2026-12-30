package com.risha.bud;

import java.nio.ByteBuffer;

final class Core {
    static { System.loadLibrary("bud"); }
    static final int CHUNK = 512;

    static native long create(int n);
    static native void free(long h);
    static native int vertices(long h);
    static native int triangles(long h);
    static native void fill(long h, ByteBuffer vbo, ByteBuffer ibo);
    static native int stroke(long h, float ox, float oy, float oz, float dx, float dy, float dz,
                             float radius, float strength, int kind, boolean mirror, ByteBuffer vbo, ByteBuffer ids);
}
