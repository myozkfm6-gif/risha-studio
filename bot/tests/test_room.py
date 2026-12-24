"""غرفة الوكلاء الذكية: فهم الطلب العراقي بدون نموذج، تحليل الشخصية، الذاكرة، الفحص والتصحيح، الإيقاف والإلغاء.
كل شي بمحرك ريشة الحقيقي؛ النموذج ممنوع هنا (أي استدعاء له = فشل)."""
import zipfile, json, os, shutil, sys, tempfile, threading, time, unittest
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
os.environ.setdefault("RISHA_ENGINE", os.path.join(HERE, "../../native/target/release/risha"))
import risha_agents as A
import agents_room as R

EX = os.path.join(HERE, "../../app/src/main/assets/examples")
CORE = "خلي الشخصية تمشي للإمام يمين باتجاه ثلاثة أرباع، لمدة 4 ثواني، من بداية اللوحة إلى نهايتها"


def no_llm(*a, **k):
    raise AssertionError("الطلب المفهوم ما يحتاج نموذج")


class ParseTest(unittest.TestCase):
    def test_core_request(self):
        p = R.parse_intent(CORE)
        t = p["tasks"][0]
        self.assertEqual((t["preset"], t["seconds"], t["direction"], t["from_edge"]), ("walk", 4.0, 1, True))
        self.assertTrue(p["three_quarter"])

    def test_iraqi_numbers_sequences_and_ease(self):
        p = R.parse_intent("خلي الثعلب يمشي ٣ ثواني يسار وبعدين ينط")
        self.assertEqual([(t["preset"], t["start"], t["end"]) for t in p["tasks"]], [("walk", 0, 3), ("jump", 3, 4.2)])
        self.assertEqual(p["tasks"][0]["direction"], -1)
        p = R.parse_intent("خليه يركض ببطء ثم تسرّع لمدة خمس ثواني لليمين")
        self.assertEqual((p["tasks"][0]["preset"], p["tasks"][0]["seconds"], p["tasks"][0]["ease"]), ("run", 5.0, "in"))

    def test_unknown_actions_go_to_the_model(self):
        for q in ["خليه يمشي وينام", "خليه يمشي 3 ثواني وبعدين ينام على الأرض", "سويله شقلبة بالهوا", ""]:
            self.assertIsNone(R.parse_intent(q), q)


class RoomTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        A.DATA = self.tmp
        self.old = A.chat
        A.chat = no_llm

    def tearDown(self):
        A.chat = self.old
        shutil.rmtree(self.tmp, ignore_errors=True)

    def run_core(self, name, request=CORE):
        lines, rep = [], {}
        out = os.path.join(self.tmp, name + "-out.risha")
        t0 = time.time()
        s = A.run_team(os.path.join(EX, name + ".risha"), request, out, lambda a, t: lines.append((a, t)), report=lambda k, v: rep.__setitem__(k, v))
        return s, lines, rep, out, time.time() - t0

    def test_four_second_walk_on_human_animal_and_moho(self):
        for name in ["pd_adventurer", "goat", "moho_officer"]:
            s, lines, rep, out, took = self.run_core(name)
            self.assertTrue(s["planned"] and s["approved"], (name, rep.get("checks")))
            self.assertLess(took, 60)
            info = json.loads(A.engine("info", out))
            self.assertEqual(info["frames"], 4 * info["fps"])
            ids = {c["id"] for c in rep["checks"][0]["checks"]}
            for need in ("moved", "direction", "reach", "inside", "deform", "ground", "slip", "timing", "layers"):
                self.assertIn(need, ids)
            agents = {a for a, _ in lines}
            for need in ("analyst", "planner", "animator", "critic", "director"):
                self.assertIn(need, agents)
            # ثلاثة أرباع: ما ندعيها إذا الشخصية ما بيها
            self.assertTrue(any("ثلاثة أرباع" in t and "ما" in t for a, t in lines if a == "planner"), name)

    def test_original_project_is_untouched(self):
        src = os.path.join(EX, "fox.risha")
        with open(src, "rb") as f:
            before = f.read()
        self.run_core("fox")
        with open(src, "rb") as f:
            self.assertEqual(before, f.read())

    def test_memory_is_reused(self):
        self.run_core("fox")
        _, lines, _, _, _ = self.run_core("fox", "خليه يلوح ثانيتين")
        self.assertTrue(any("أتذكر" in t for a, t in lines if a == "analyst"))
        mem = R.load_memory(self.tmp, json.loads(A.engine("query", os.path.join(EX, "fox.risha"), "character_profile", "{}"))["signature"])
        self.assertEqual(len(mem["history"]), 2)
        self.assertEqual(mem["profile"]["kind"], "biped")

    def test_correction_loop_fixes_a_failed_check(self):
        # المحرك صار يوقف الشخصية داخل اللوحة وحده، فنخرّب أول تنفيذ عمداً (الجذر ينزل تحت اللوحة بنص المشي):
        # الناقد لازم يكشفها بالقياس، والمصحّح يعيد التنفيذ والنتيجة تنقبل
        intent = R.parse_intent(CORE)
        intent["tasks"][0]["from_edge"] = False
        intent["tasks"][0]["across"] = False
        lines, rep, runs = [], {}, []
        out = os.path.join(self.tmp, "fix.risha")
        src = os.path.join(EX, "goat.risha")
        with zipfile.ZipFile(src) as z:
            root = next(b["id"] for b in json.loads(z.read("document/document.json"))["bones"] if b.get("parent") is None)
        real = A.run_steps
        def broken_once(path, steps, o):
            runs.append(1)
            if len(runs) == 1:
                steps = steps + [{"m": "exec", "a": {"op": "set_key", "target": {"type": "bone", "id": root}, "channel": "y", "frame": f, "value": 5000.0, "interp": {"kind": "linear"}}} for f in range(40, 60)]
            return real(path, steps, o)
        A.run_steps = broken_once
        self.addCleanup(setattr, A, "run_steps", real)
        prof = A.analyze(src, lambda a, t: None, lambda k, v: None)
        A._ctx.deadline = time.time() + 55
        s = A._run_planned(src, CORE, out, lambda a, t: lines.append((a, t)), time.time(), A.Control(), lambda k, v: rep.__setitem__(k, v), prof, intent)
        self.assertGreaterEqual(len(runs), 2, "نفذ من جديد")
        self.assertTrue(any(a == "corrector" for a, _ in lines), lines)
        self.assertTrue(s["approved"], rep["checks"])

    def test_cancel_and_pause(self):
        ctl = A.Control()
        ctl.cancel.set()
        out = os.path.join(self.tmp, "c.risha")
        with self.assertRaises(A.TeamError):
            A.run_team(os.path.join(EX, "fox.risha"), CORE, out, lambda a, t: None, ctl)
        self.assertFalse(os.path.exists(out))
        ctl = A.Control()
        ctl.pause.set()
        done = []
        th = threading.Thread(target=lambda: done.append(A.run_team(os.path.join(EX, "fox.risha"), CORE, os.path.join(self.tmp, "p.risha"), lambda a, t: None, ctl)))
        th.start()
        time.sleep(0.6)
        self.assertFalse(done, "لازم يوقف لحد ما نكمله")
        ctl.pause.clear()
        th.join(30)
        self.assertTrue(done and done[0]["approved"])


if __name__ == "__main__":
    unittest.main()
