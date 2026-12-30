package com.risha.bud;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.Path;
import android.view.MotionEvent;
import android.view.View;
import org.json.JSONArray;
import org.json.JSONObject;

/** الدوب شيت ومحرر المنحنيات. الإطارات من اليسار لليمين. */
final class Timeline extends View {
    interface Listener {
        void scrub(int frame);
        void moveKey(int channel, float from, float to, Float value);
        void pickChannel(int channel);
    }

    boolean graph;
    int channel;
    private JSONArray channels = new JSONArray(), markers = new JSONArray();
    private int frame, end = 72, first;
    private final Listener listener;
    private final Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final float dp;
    private int dragChannel = -1;
    private float dragFrom, dragTo, dragValue, downY, lo, hi;
    private boolean scrubbing, scrolling;

    Timeline(Context c, Listener l) {
        super(c);
        listener = l;
        dp = c.getResources().getDisplayMetrics().density;
        setBackgroundColor(0xE6121419);
        setLayoutDirection(LAYOUT_DIRECTION_LTR);
    }

    void set(JSONObject rig, int frame, int end) {
        if (rig != null) {
            channels = rig.optJSONArray("channels");
            markers = rig.optJSONArray("markers");
            if (channels == null) channels = new JSONArray();
            if (markers == null) markers = new JSONArray();
        }
        this.frame = frame;
        this.end = Math.max(1, end);
        channel = Math.max(0, Math.min(channel, channels.length() - 1));
        invalidate();
    }

    private float left() { return 150 * dp; }
    private float ruler() { return 20 * dp; }
    private float row() { return 24 * dp; }
    private float x(float f) { return left() + (getWidth() - left() - 10 * dp) * f / end; }
    private float frameAt(float x) { return Math.max(0, Math.min(end, (x - left()) * end / (getWidth() - left() - 10 * dp))); }
    private float y(float v) { return getHeight() - 8 * dp - (v - lo) / (hi - lo) * (getHeight() - ruler() - 16 * dp); }
    private float valueAt(float y) { return lo + (getHeight() - 8 * dp - y) / (getHeight() - ruler() - 16 * dp) * (hi - lo); }

    private JSONArray keys(int c) {
        JSONObject o = channels.optJSONObject(c);
        return o == null ? new JSONArray() : o.optJSONArray("keys");
    }

    private void range() {
        lo = Float.MAX_VALUE;
        hi = -Float.MAX_VALUE;
        JSONArray k = keys(channel);
        for (int i = 0; i < k.length(); i++) {
            float v = (float) k.optJSONArray(i).optDouble(1);
            lo = Math.min(lo, v);
            hi = Math.max(hi, v);
        }
        if (lo > hi) {
            lo = -1;
            hi = 1;
        }
        float pad = Math.max(0.25f, (hi - lo) * 0.2f);
        lo -= pad;
        hi += pad;
    }

    @Override protected void onDraw(Canvas c) {
        p.setStyle(Paint.Style.FILL);
        p.setTextSize(10 * dp);
        int step = Math.max(1, end / 12);
        for (int f = 0; f <= end; f += step) {
            p.setColor(0xFF9AA0AA);
            c.drawText(String.valueOf(f), x(f) - 5 * dp, 13 * dp, p);
            p.setColor(0x22FFFFFF);
            c.drawLine(x(f), ruler(), x(f), getHeight(), p);
        }
        p.setColor(0xFF66CC88);
        for (int i = 0; i < markers.length(); i++) c.drawCircle(x((float) markers.optDouble(i)), ruler() - 3 * dp, 3 * dp, p);
        if (graph) drawGraph(c);
        else drawSheet(c);
        p.setColor(0xFF5B8CFF);
        p.setStrokeWidth(2 * dp);
        c.drawLine(x(frame), 0, x(frame), getHeight(), p);
        p.setStrokeWidth(1);
        if (channels.length() == 0) {
            p.setColor(0xFFCCCCCC);
            c.drawText("ماكو مفاتيح — حدد عظم واضغط «مفتاح»", left(), getHeight() / 2f, p);
        }
    }

    private void diamond(Canvas c, float x, float y, int color) {
        Path d = new Path();
        float r = 6 * dp;
        d.moveTo(x, y - r);
        d.lineTo(x + r, y);
        d.lineTo(x, y + r);
        d.lineTo(x - r, y);
        d.close();
        p.setColor(color);
        c.drawPath(d, p);
    }

    private void drawSheet(Canvas c) {
        int rows = (int) ((getHeight() - ruler()) / row()) + 1;
        for (int i = first; i < Math.min(channels.length(), first + rows); i++) {
            float top = ruler() + (i - first) * row(), mid = top + row() / 2;
            if (i == channel) {
                p.setColor(0x335B8CFF);
                c.drawRect(0, top, getWidth(), top + row(), p);
            }
            p.setColor(0xFFDDDDDD);
            String label = channels.optJSONObject(i).optString("label");
            c.drawText(label, 6 * dp, mid + 3 * dp, p);
            JSONArray k = keys(i);
            for (int j = 0; j < k.length(); j++) {
                float t = (float) k.optJSONArray(j).optDouble(0);
                boolean dragged = dragChannel == i && Math.abs(t - dragFrom) < 0.5f;
                diamond(c, x(dragged ? dragTo : t), mid, dragged ? 0xFFFFFFFF : 0xFFF2C744);
            }
        }
    }

    private void drawGraph(Canvas c) {
        JSONObject o = channels.optJSONObject(channel);
        if (o == null) return;
        if (dragChannel < 0) range();
        p.setColor(0xFFDDDDDD);
        c.drawText(o.optString("label"), 6 * dp, ruler() + 12 * dp, p);
        c.drawText(String.format(java.util.Locale.US, "%.2f", hi), 6 * dp, ruler() + 28 * dp, p);
        c.drawText(String.format(java.util.Locale.US, "%.2f", lo), 6 * dp, getHeight() - 8 * dp, p);
        JSONArray curve = o.optJSONArray("curve"), k = keys(channel);
        if (curve != null && curve.length() > 1 && k.length() > 1) {
            float a = (float) k.optJSONArray(0).optDouble(0), b = (float) k.optJSONArray(k.length() - 1).optDouble(0);
            p.setColor(0xFF66CC88);
            p.setStrokeWidth(2 * dp);
            for (int i = 1; i < curve.length(); i++) {
                c.drawLine(x(a + (b - a) * (i - 1) / (curve.length() - 1)), y((float) curve.optDouble(i - 1)),
                           x(a + (b - a) * i / (curve.length() - 1)), y((float) curve.optDouble(i)), p);
            }
            p.setStrokeWidth(1);
        }
        for (int j = 0; j < k.length(); j++) {
            float t = (float) k.optJSONArray(j).optDouble(0), v = (float) k.optJSONArray(j).optDouble(1);
            boolean dragged = dragChannel == channel && Math.abs(t - dragFrom) < 0.5f;
            diamond(c, x(dragged ? dragTo : t), y(dragged ? dragValue : v), dragged ? 0xFFFFFFFF : 0xFFF2C744);
        }
    }

    @Override public boolean onTouchEvent(MotionEvent e) {
        float ex = e.getX(), ey = e.getY();
        switch (e.getActionMasked()) {
            case MotionEvent.ACTION_DOWN:
                downY = ey;
                dragChannel = -1;
                scrubbing = scrolling = false;
                if (ey < ruler() + 4 * dp) {
                    scrubbing = true;
                    listener.scrub(Math.round(frameAt(ex)));
                    return true;
                }
                if (graph) range();
                int i = graph ? channel : first + (int) ((ey - ruler()) / row());
                if (i >= 0 && i < channels.length()) {
                    JSONArray k = keys(i);
                    float best = 18 * dp;
                    for (int j = 0; j < k.length(); j++) {
                        float t = (float) k.optJSONArray(j).optDouble(0), v = (float) k.optJSONArray(j).optDouble(1);
                        float d = (float) Math.hypot(x(t) - ex, graph ? y(v) - ey : 0);
                        if (d < best) {
                            best = d;
                            dragChannel = i;
                            dragFrom = dragTo = t;
                            dragValue = v;
                        }
                    }
                    if (!graph && i != channel) {
                        channel = i;
                        listener.pickChannel(i);
                    }
                }
                invalidate();
                return true;
            case MotionEvent.ACTION_MOVE:
                if (scrubbing) listener.scrub(Math.round(frameAt(ex)));
                else if (dragChannel >= 0) {
                    dragTo = Math.round(frameAt(ex));
                    if (graph) dragValue = valueAt(ey);
                    invalidate();
                } else if (!graph && Math.abs(ey - downY) > row()) {
                    first = Math.max(0, Math.min(channels.length() - 1, first + (ey < downY ? 1 : -1)));
                    downY = ey;
                    scrolling = true;
                    invalidate();
                }
                return true;
            default:
                if (dragChannel >= 0 && !scrolling) listener.moveKey(dragChannel, dragFrom, dragTo, graph ? dragValue : null);
                dragChannel = -1;
                scrubbing = false;
                return true;
        }
    }
}
