package com.risha.bud;

import android.media.MediaCodec;
import android.media.MediaCodecInfo;
import android.media.MediaFormat;
import android.media.MediaMuxer;
import java.io.FileDescriptor;
import java.io.IOException;
import java.nio.ByteBuffer;

/** يحول إطارات RGBA (مقلوبة مثل glReadPixels) لفيديو MP4 */
final class Video {
    private final MediaCodec codec;
    private final MediaMuxer muxer;
    private final int w, h, fps;
    private final boolean planar;
    private final MediaCodec.BufferInfo info = new MediaCodec.BufferInfo();
    private int track = -1, count;
    private byte[] yuv;

    Video(FileDescriptor out, int width, int height, int fps) throws IOException {
        w = width & ~1;
        h = height & ~1;
        this.fps = fps;
        codec = MediaCodec.createEncoderByType("video/avc");
        int color = MediaCodecInfo.CodecCapabilities.COLOR_FormatYUV420SemiPlanar;
        boolean semi = false;
        for (int c : codec.getCodecInfo().getCapabilitiesForType("video/avc").colorFormats) semi |= c == color;
        planar = !semi;
        if (planar) color = MediaCodecInfo.CodecCapabilities.COLOR_FormatYUV420Planar;
        MediaFormat f = MediaFormat.createVideoFormat("video/avc", w, h);
        f.setInteger(MediaFormat.KEY_COLOR_FORMAT, color);
        f.setInteger(MediaFormat.KEY_BIT_RATE, Math.max(2_000_000, w * h * fps / 6));
        f.setInteger(MediaFormat.KEY_FRAME_RATE, fps);
        f.setInteger(MediaFormat.KEY_I_FRAME_INTERVAL, 1);
        codec.configure(f, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE);
        codec.start();
        muxer = new MediaMuxer(out, MediaMuxer.OutputFormat.MUXER_OUTPUT_MPEG_4);
        yuv = new byte[w * h * 3 / 2];
    }

    /** rgba بعرض stride بكسل، السطر الأول هو الجوه */
    void frame(ByteBuffer rgba, int stride, int rows) {
        int u = w * h, v = u + (planar ? w * h / 4 : 1), step = planar ? 1 : 2;
        byte[] row = new byte[w * 4];
        for (int y = 0; y < h; y++) {
            rgba.position((rows - 1 - y) * stride * 4);
            rgba.get(row);
            for (int x = 0; x < w; x++) {
                int r = row[x * 4] & 255, g = row[x * 4 + 1] & 255, b = row[x * 4 + 2] & 255;
                yuv[y * w + x] = (byte) (((66 * r + 129 * g + 25 * b + 128) >> 8) + 16);
                if ((x & 1) == 0 && (y & 1) == 0) {
                    yuv[u] = (byte) (((-38 * r - 74 * g + 112 * b + 128) >> 8) + 128);
                    yuv[v] = (byte) (((112 * r - 94 * g - 18 * b + 128) >> 8) + 128);
                    u += step;
                    v += step;
                }
            }
        }
        rgba.position(0);
        int in;
        while ((in = codec.dequeueInputBuffer(10_000)) < 0) drain(false);
        ByteBuffer b = codec.getInputBuffer(in);
        b.clear();
        b.put(yuv);
        codec.queueInputBuffer(in, 0, yuv.length, count++ * 1_000_000L / fps, 0);
        drain(false);
    }

    private void drain(boolean end) {
        int tries = 0;
        while (true) {
            int out = codec.dequeueOutputBuffer(info, end ? 10_000 : 0);
            if (out == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED) {
                track = muxer.addTrack(codec.getOutputFormat());
                muxer.start();
            } else if (out >= 0) {
                if ((info.flags & MediaCodec.BUFFER_FLAG_CODEC_CONFIG) != 0) info.size = 0;
                if (info.size > 0 && track >= 0) muxer.writeSampleData(track, codec.getOutputBuffer(out), info);
                codec.releaseOutputBuffer(out, false);
                if ((info.flags & MediaCodec.BUFFER_FLAG_END_OF_STREAM) != 0) return;
            } else if (!end || ++tries > 300) {
                return;
            }
        }
    }

    void finish() {
        int in;
        while ((in = codec.dequeueInputBuffer(10_000)) < 0) drain(false);
        codec.queueInputBuffer(in, 0, 0, count * 1_000_000L / fps, MediaCodec.BUFFER_FLAG_END_OF_STREAM);
        drain(true);
        close();
    }

    void close() {
        try { codec.stop(); } catch (IllegalStateException ignored) { }
        codec.release();
        try { muxer.stop(); } catch (IllegalStateException ignored) { }
        muxer.release();
    }
}
