// يشغّل كل حركة بمشغّل OpenBone الأصلي ويأخذ عينات القيم المحلية الفعلية لكل عظمة (بعد IK والفيزياء)
// والمرفق الظاهر لكل خانة وشفافيتها وترتیب الرسم، بكل إطار.
import { readFileSync, writeFileSync } from "node:fs";
import { normalizeDocument, animationDuration } from "@openbone/core";
import { OpenBoneInstance } from "@openbone/runtime";
const [, , inp, out, fpsArg] = process.argv;
const doc = normalizeDocument(JSON.parse(readFileSync(inp, "utf8")));
const fps = Number(fpsArg || 24);
const res: any = { anims: [] };
for (const a of doc.animations) {
  const dur = Math.max(1 / fps, animationDuration(a));
  const inst = new OpenBoneInstance(doc);
  inst.play(a.id, true);
  inst.advance(0);
  const n = Math.max(1, Math.round(dur * fps));
  const frames: any[] = [];
  for (let i = 0; i < n; i++) {
    if (i > 0) inst.advance(1 / fps);
    const sk = inst.skeleton;
    frames.push({
      b: sk.bones.map((b: any) => [b.applied.x, b.applied.y, b.applied.rotation, b.applied.scaleX, b.applied.scaleY, b.active ? 1 : 0]),
      s: sk.slots.map((s: any) => [s.attachmentName, s.color[3], s.color[0], s.color[1], s.color[2]]),
      o: sk.drawOrder.map((s: any) => s.data.id),
    });
  }
  res.anims.push({ name: a.name, frames });
}
writeFileSync(out, JSON.stringify(res));
console.log(inp, res.anims.map((a: any) => `${a.name}:${a.frames.length}`).join(" "));
