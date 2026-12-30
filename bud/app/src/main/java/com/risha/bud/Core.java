package com.risha.bud;

import java.nio.ByteBuffer;

final class Core {
    static { System.loadLibrary("bud"); }
    static final int CHUNK = 512, STRIDE = 32;

    static native long open(byte[] project);
    static native void close(long h);
    static native void set(long h, float[] settings);
    static native boolean command(long h, String name, float[] args);
    static native String info(long h);
    static native void history(long h, int count);
    static native void fill(long h, int index, ByteBuffer vbo, ByteBuffer ibo, ByteBuffer lines);
    static native int stroke(long h, int phase, float[] ray, ByteBuffer vbo, ByteBuffer ids);
    static native int pick(long h, float[] ray, boolean add, float angle);
    static native int region(long h, int kind, float[] points, float[] mvp, float w, float hh, int what);
    static native int pickPoint(long h, float[] ray, int mode, boolean add);
    static native float[] overlay(long h);
    static native float[] state(long h);
    static native float[] scene(long h, float frame);
    static native float[] preview(long h, int index);
    static native byte[] texture(long h, int index);
    static native boolean setTexture(long h, byte[] rgba, int w, int hh);
    static native boolean paint(long h, float[] ray, boolean start, int target);
    static native String rig(long h);
    static native float[] bones(long h);
    static native void showWeights(long h, boolean on);
    static native byte[] save(long h);
    static native boolean load(long h, byte[] data);
    static native String importFile(long h, String name, byte[] data);
    static native byte[] exportFile(long h, String name);
    static native String panel(long h);
    static native long traceBegin(long h, float frame, int width, int height);
    static native void traceStep(long t, int samples);
    static native byte[] traceImage(long t, boolean denoise);
    static native void traceEnd(long t);
    static native String script(long h, String text);
    static native boolean composite(long h, byte[] rgba, int w, int hh);
    static native int project(long h, byte[] rgba, int w, int hh, float[] mvp, float[] eye);
    static native byte[] udim(long h, int tile);
    static native String link(long h, String source, byte[] data);
    static native byte[] map(long h, int index, int kind);
    static native boolean setMap(long h, int kind, byte[] rgba, int w, int hh);
    static native float[] extra(long h, int index);
    static native void info3(long h, String title, String author, String note);
    static native boolean relief(long h, byte[] mask, int width, int height, float depth);
    static native boolean decal(long h, byte[] rgba, int side, float size);
}
