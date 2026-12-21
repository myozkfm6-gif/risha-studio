#!/usr/bin/env bash
# يبني أمثلة ريشة من مشاريع OpenBone (MIT): عينات المشغّل الأصلي ← محوّل ريشة.
# الاستخدام: build_openbone_examples.sh <مجلد openbone/upstream مبني بـ pnpm> <مجلد الإخراج>
set -e
UP=$1; OUT=$2; T=$(dirname "$0"); W=$(mktemp -d)
cp "$T/openbone_sample.ts" "$UP/packages/mcp/ob2r-sample.ts"
E=$UP/examples
while IFS='|' read -r n path title max skip; do
  [ -z "$n" ] && continue
  (cd "$UP" && node_modules/.bin/tsx packages/mcp/ob2r-sample.ts "$E/$path" "$W/$n.json" 24)
  python3 "$T/import_openbone.py" "$E/$path" "$W/$n.json" "$OUT/ob_$n.risha" "$title" "$max" "$skip"
done <<'LIST'
knight|knight.obone|الفارس|1600|
walker|walker.obone|المغامر|1600|
aster|aster/aster.obone|أستر المقاتلة|560|btn-,screen-flash
fox|fox.obone|بِب الثعلب المتكلم|1600|
robot|robot.obone|الروبوت المتكلم|1600|
tail|tail.obone|الكائن أبو الذيل|1600|
rocket|rocket.obone|الصاروخ والمنصة|1600|
crash|crash.obone|صاروخ الانطلاق الليلي|1600|
campfire|campfire.obone|نار المخيّم|1600|
windswept|windswept.obone|الساحل العاصف|1100|hanko,btn-
LIST
rm -rf "$W"
