# حالة الميزات — ريشة 0.1.0

الحالات: VERIFIED = مختبرة آلياً (لم يُجرَ اختبار يدوي على جهاز حقيقي بعد، لذلك لا شيء معلَّم VERIFIED نهائياً حسب المخطط) · IMPLEMENTED = منفذة ومختبرة آلياً · PLANNED = غير منفذة.

| الميزة | الحالة | الدليل |
|---|---|---|
| نموذج المشروع (طبقات، عظام، مسارات، أصول، IK، بيانات وصفية) | IMPLEMENTED | core_tests: validate، cycles |
| ناقل أوامر + تراجع/إعادة + معاملات (begin/commit/rollback) | IMPLEMENTED | undo_redo، batch_rollback، transaction_grouping، RishaTests.engineUndoRedoSaveRoundTrip |
| حفظ ‎.risha‎ ذري + نسخة ‎.bak‎ + استعادة + رفض المخطط الأحدث | IMPLEMENTED | atomic_save_backup_recovery، newer_schema_refused |
| فرش بالضغط (قلم، حبر، رصاص، ماركر) + مثبّت الخط | IMPLEMENTED | outline_and_stabilizer، round_caps_point_outward |
| ممحاة تقسم الخطوط | IMPLEMENTED | erase_split |
| تعبئة لاسو، خط، مستطيل، بيضوي | IMPLEMENTED | Tools.kt (أوامر add_strokes حقيقية) |
| تحديد (نقر/لاسو) + تحريك، تدوير، تكبير، قلب، تلوين، حذف | IMPLEMENTED | pick_lasso + transform_strokes |
| قطّارة لون من الرسم الفعلي | IMPLEMENTED | WorkState.sample |
| طبقات: إظهار، قفل، شفافية، دمج (عادي/ضرب/شاشة/إضافة)، ترتيب، تكرار، تسمية، حذف | IMPLEMENTED | render_list_well_formed (ITEM_LAYER) |
| عظام: إضافة بالسحب، أب تلقائي، تسمية، حذف مع إعادة ربط الأبناء | IMPLEMENTED | add_bone_from_screen_points_and_ik_chain، remove_bone_reparent |
| ربط صلب للطبقة + ربط مرن بأوزان تلقائية (عظمتان/نقطة) | IMPLEMENTED | bind_layer_binds_all_strokes، skinned_bend، RishaTests.rigBindPoseAndKey |
| IK بعظمتين (تحليلي) + CCD | IMPLEMENTED | two_bone_ik، ccd |
| هيكل تلقائي لشخصية مرسومة (12 عظمة) | IMPLEMENTED | auto_rig — اقتراح هندسي من حدود الرسم، ليس ذكاءً اصطناعياً |
| تحريك بمفاتيح تلقائية + منحنيات (خطي، درجة، سلس، Pow) | IMPLEMENTED | interpolation، godot_ease، pose_ik_autokey |
| إطار بإطار مع الإمساك (hold) + نسخ الخلية | IMPLEMENTED | fbf_hold_copy |
| قشر البصل، تشغيل بمعدل المشروع، خط زمني بمؤشرات المفاتيح | IMPLEMENTED | Workspace.kt |
| تصدير PNG، تسلسل PNG (ZIP)، GIF، MP4، ‎.risha‎ إلى المعرض/التنزيلات | IMPLEMENTED (GIF وZIP مختبران) | examplesOpenRenderAndExport؛ MP4 يحتاج جهاز (MediaCodec) |
| تكبير/تحريك/تدوير اللوحة بإصبعين + رفض راحة اليد | IMPLEMENTED | CanvasView.kt — يحتاج اختبار يدوي على جهاز |
| حفظ تلقائي عند الخروج | IMPLEMENTED | ON_PAUSE |
| 9 أمثلة مستوردة (6 شخصيات بالعظام MIT + 3 مشاهد إطار-بإطار CC0) | IMPLEMENTED | bundled_examples_are_valid |
| مسار رسم Vulkan | PLANNED | المخطط: بعد إثبات على جهاز |
| غرفة الوكلاء (مخرج، منسّق، عمّال وضعيات، مُركِّب، محرّك، مراجع، ناقد) | DONE | على السيرفر خلف البوابة، اقتران بالبوت، كل طلب ≤55 ثانية |
| بوت تيليجرام لريشة | DONE | المفتاح سرّ بالمستودع، يشتغل على السيرفر |
| فرش نقطية/خامات، طبقات صور مستوردة من المعرض، صوت | PLANNED | |

| استيراد Spine (JSON + atlas/صور، شبكات mesh، IK محسوب لكل إطار) | DONE | الشبكة تنربط بأثقل عظمة بدون تشويه مرن؛ المنحنيات البيزيه خطية |
| استيراد DragonBones (‎_ske/_tex‎، الهيكل الرئيسي، تبديل القطع، IK، mesh) | DONE | نفس حدود الشبكات |
| أمثلة روبوتات DragonBones (7، رخصة MIT) | DONE | أمثلة Spine الرسمية ما انضافت لأن رخصتها تحتاج رخصة محرر Spine |
| صورة من معرض الجوال كطبقة (بنص اللوحة، تتحرك وتنربط بعظمة، تراجع) | DONE | الصور الكبيرة تتصغّر لـ2048 بكسل |
| الصوت: إضافة ملف (mp3/m4a/wav/ogg)، بداية بإطار، مستوى، قصّ، كتم، حذف، يتحفظ داخل المشروع، يشتغل ويا المعاينة، ينخلط بتصدير MP4 | DONE | WebM وGIF بدون صوت؛ ما بيه رسم موجة الصوت بعد |
| أدوات الخطوط: كيّ (تنعيم)، مغناطيس، تثخين، ترقيق، قص الخط | DONE | تشتغل على إحداثيات الخط الأصلية (الخط المربوط بعظمة يتعدّل بوضع الراحة) |
| التعبئة الذكية ويا سد الفجوات (خطوط سد وهمية بين الأطراف، تحت الخطوط وفوق التعبئات السابقة) | DONE | المناطق المثقوبة (فتحات داخلية) تنعبّى كلها؛ اللون الداخلي يحتاج تعبئة ثانية فوقها |
| أنواع حركة جديدة بين المفاتيح: تجاوز ورجوع، استعداد وتجاوز، ارتداد، مطاط + قائمة «التنعيم» | DONE | ما بيه بعد محرر منحنيات بمقابض |
