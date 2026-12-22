"""يشغّل خادم وكلاء ريشة الحقيقي بنموذج تجريبي مكتوب (لاختبار التطبيق بدون نت). يطبع رمز ربط بأول سطر."""
import os, sys, tempfile
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
import risha_agents as A
A.DATA = tempfile.mkdtemp()
A.PORT = int(sys.argv[1])
R = {"«المخرج»": '{"say":"الشخصية تمشي عبر اللوحة","beats":["تمشي عبر اللوحة 3 ثواني"]}',
     "«المنسّق»": '{"tasks":[{"do":"preset","preset":"walk","seconds":3,"across":true}]}',
     "«الناقد»": '{"ok":true,"say":"الحركة واضحة ومقبولة"}'}
A.chat = lambda s, u, m=700: next(v for k, v in R.items() if k in s)
print(A.new_pair_code(), flush=True)
A.serve()
