"""يشغّل خادم وكلاء ريشة الحقيقي بنموذج تجريبي مكتوب (لاختبار التطبيق بدون نت). يطبع رمز ربط بأول سطر."""
import itertools, os, sys, tempfile
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
import risha_agents as A
A.DATA = tempfile.mkdtemp()
A.PORT = int(sys.argv[1])
script = itertools.cycle([
    '{"say":"الشخصية تمشي عبر اللوحة","seconds":3,"moves":[{"preset":"walk","from_sec":0,"to_sec":3,"across":true,"direction":1}]}',
    '{"ok":true,"say":"الحركة واضحة ومقبولة"}',
])
A.chat = lambda s, u, m=700: next(script)
print(A.new_pair_code(), flush=True)
A.serve()
