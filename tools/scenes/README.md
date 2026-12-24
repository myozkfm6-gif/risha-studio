# مشاهد ريشة بدون سيرفر

`scene.py` يبني مشهد لقاء بحديقة (مشي، مصافحة، حضن) من الأمثلة الموجودة بالمستودع ويحفظه `park_meeting.risha`.

    export CARGO_TARGET_DIR=/tmp/risha-target
    (cd native && cargo build --release -p risha-cli)
    (cd tools/scenes/worlds && cargo build --release)
    pip install numpy scipy pillow
    (cd tools/scenes && python3 scene.py)
    $CARGO_TARGET_DIR/release/risha frames tools/scenes/park_meeting.risha OUT --scale 0.6667

تنبيه: ملف «البنت المسافرة» الأصلي مكتوب بيه «ممنوع الاستخدام التجاري».
