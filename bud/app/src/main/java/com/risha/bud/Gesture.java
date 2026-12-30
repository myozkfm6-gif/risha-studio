package com.risha.bud;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.DashPathEffect;
import android.graphics.Paint;
import android.graphics.Path;
import android.view.View;
import java.util.ArrayList;

/** يرسم خط التحديد (مستطيل، حر، خط) فوق المشهد */
final class Gesture extends View {
    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    final ArrayList<float[]> points = new ArrayList<>();
    int kind;

    Gesture(Context c) {
        super(c);
        paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeWidth(3);
        paint.setColor(0xFFFFB020);
        paint.setPathEffect(new DashPathEffect(new float[]{14, 8}, 0));
    }

    float[] flat() {
        float[] out = new float[points.size() * 2];
        for (int i = 0; i < points.size(); i++) {
            out[i * 2] = points.get(i)[0];
            out[i * 2 + 1] = points.get(i)[1];
        }
        return out;
    }

    @Override protected void onDraw(Canvas c) {
        if (points.size() < 2) return;
        float[] a = points.get(0), b = points.get(points.size() - 1);
        if (kind == 0) {
            c.drawRect(Math.min(a[0], b[0]), Math.min(a[1], b[1]), Math.max(a[0], b[0]), Math.max(a[1], b[1]), paint);
        } else if (kind == 2) {
            c.drawLine(a[0], a[1], b[0], b[1], paint);
        } else {
            Path p = new Path();
            p.moveTo(a[0], a[1]);
            for (float[] q : points) p.lineTo(q[0], q[1]);
            p.close();
            c.drawPath(p, paint);
        }
    }
}
