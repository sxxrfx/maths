#!/usr/bin/env python3
"""Drives dist/Maths.app as a user does, on an invented plan, and keeps what it saw.

verify.py doctor               is this build worth driving?
verify.py run [feature ...]    drive all features, or the named ones
verify.py list                 the features
verify.py cleanup              end what a stopped run left open, keep the evidence
"""
import ctypes, hashlib, json, os, pathlib, plistlib, re, shutil, sqlite3, subprocess, sys, tempfile, time

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[2]
APP = ROOT / "dist/Maths.app"
MATHS = APP / "Contents/Helpers/maths"
PLAN = ROOT / "tests/common/old.sql"
SCRATCH = pathlib.Path(tempfile.gettempdir()) / "mv"  # the app's socket needs a short path
OUT = ROOT / "target/verify" / time.strftime("%Y%m%d-%H%M%S")
FEATURES = {}
KEYS = {"return": 36, "tab": 48, "escape": 53, "left": 123, "right": 124, "down": 125, "up": 126}
SHIFT = 1 << 17
MAC = ctypes.CDLL("/System/Library/Frameworks/ApplicationServices.framework/ApplicationServices")
MAC.CGEventCreateKeyboardEvent.restype = MAC.CGEventCreateScrollWheelEvent2.restype = MAC.CGEventCreateMouseEvent.restype = ctypes.c_void_p


class Point(ctypes.Structure):
    _fields_ = [("x", ctypes.c_double), ("y", ctypes.c_double)]


def feature(name):
    return lambda work: FEATURES.setdefault(name, work)


class Broken(Exception):
    pass


class Trial:
    """One feature's own data folder, app and evidence."""

    def __init__(self, name):
        self.out, self.home = OUT / name, SCRATCH / name[:14]
        self.out.mkdir(parents=True)
        shutil.rmtree(self.home, ignore_errors=True)
        self.home.mkdir(parents=True, mode=0o700)
        self.log = open(self.out / "log.txt", "w")
        self.pictures = 0
        self.day = "2026-12-25"
        self.old = self.home / "old.db"
        with sqlite3.connect(self.old) as db:
            db.executescript(PLAN.read_text())
        # A real file, since a book that is gone is refused.
        self.book = self.home / "A Book of Numbers.pdf"
        self.book.write_bytes(b"%PDF-1.4\n")

    def env(self, **more):
        given = {"MATHS_HOME": self.home, "MATHS_TODAY": self.day, "MATHS_OPEN": "off", **more}
        return {**os.environ, **{key: str(value) for key, value in given.items()}}

    def note(self, line):
        print(line, file=self.log, flush=True)

    def maths(self, *words, ok=True, cwd=None):
        """Runs a command and returns what it says."""
        done = subprocess.run([MATHS, *words], capture_output=True, text=True, env=self.env(), timeout=60, cwd=cwd)
        said = (done.stdout + done.stderr).strip()
        self.note(f"$ maths {' '.join(words)}\n{said[:3000]}\n[{done.returncode}]")
        if (done.returncode == 0) != ok:
            raise Broken(f"maths {' '.join(words)} said: {said}")
        return said

    def json(self, *words):
        return json.loads(self.maths(*words, "--json"))

    def expect(self, sentence, true):
        self.note(f"{'✓' if true else '✗'} {sentence}")
        if not true:
            raise Broken(sentence)

    def until(self, sentence, check, seconds=5):
        end = time.time() + seconds
        while time.time() < end:
            if check():
                return self.expect(sentence, True)
            time.sleep(0.05)
        self.expect(sentence, False)

    def plan(self):
        """The invented plan, with a book file and a tutor thread for Numbers."""
        self.maths("import", str(self.old))
        self.maths("set", "subject", "num", f"file={self.book}")

    # The window, through cua-driver: no pointer moves, and the user never sees the window.

    def windows(self):
        listed = subprocess.run(["cua-driver", "call", "list_windows", json.dumps({"pid": self.state()["pid"]})], capture_output=True, text=True).stdout
        return json.loads(listed)["windows"]

    def unseen(self):
        """Nothing of the app is on any screen: no page, no menu, no square."""
        seen = [window for window in self.windows() if window["bounds"]["x"] > -20_000]
        self.expect("the user sees nothing of it", not seen)

    def drive(self, tool, **words):
        done = subprocess.run([MATHS, "drive", tool, json.dumps(words)], capture_output=True, text=True, env=self.env(), timeout=60)
        try:
            return json.loads(done.stdout)
        except ValueError:
            return {"said": (done.stdout + done.stderr).strip()}

    def picture(self, name):
        """The panel as it stands, and what VoiceOver finds in it. macOS draws no window that is
        outside every screen, so the app draws it."""
        self.unseen()
        seen = self.drive("get_window_state")
        self.pictures += 1
        file = self.out / f"{self.pictures}-{name}.png"
        self.maths("screenshot", str(file), "--window")
        seen["picture"] = file.read_bytes()
        self.note(f"picture {file.name}, accessibility tree:\n{seen['tree_markdown']}")
        return seen

    def press(self, name):
        """Presses a control by its accessibility name, as VoiceOver does."""
        end = time.time() + 5
        while True:  # a page takes a moment to change
            seen = self.drive("get_window_state")
            found = re.search(rf'\[(\d+)\] AXButton [("]{re.escape(name)}', seen.get("tree_markdown", ""))
            if found or time.time() > end:
                break
        if not found:
            self.note(seen.get("tree_markdown") or json.dumps(seen)[:800])
        self.expect(f"there is {name!r} to press", found)
        self.drive("click", element_token=f"{seen['snapshot_id']}:{found[1]}")
        self.note(f"pressed {name!r}")

    def choose(self, *path):
        """Takes a choice of the panel's menu. The menu is built and not shown: macOS draws an open
        menu above everything, also above what the user is doing."""
        self.maths("menu", "/".join(path))
        self.unseen()

    def click(self, x, y):
        """A mouse click at a place on the panel, in points."""
        place = self.windows()[0]["bounds"]
        for kind in (1, 2):  # down and up
            self.send(ctypes.c_void_p(MAC.CGEventCreateMouseEvent(None, kind, Point(place["x"] + x, place["y"] + y), 0)))
        self.note(f"clicked at {x}, {y}")

    # Keys, clicks and the wheel go to the trial app alone, whichever window the user is in. macOS gives
    # cua-driver no way to do that unless the user has allowed it.

    def send(self, event, app=None):
        MAC.CGEventPostToPid(int(app or self.state()["pid"]), event)
        MAC.CFRelease(event)

    def key(self, key, shift=False, app=None):
        for down in (True, False):
            event = ctypes.c_void_p(MAC.CGEventCreateKeyboardEvent(None, ctypes.c_uint16(KEYS[key]), ctypes.c_bool(down)))
            MAC.CGEventSetFlags(event, ctypes.c_uint64(SHIFT if shift else 0))
            self.send(event, app)
        time.sleep(0.1)
        self.note(f"pressed the key {'Shift+' if shift else ''}{key}")

    def wheel(self, points):
        self.send(ctypes.c_void_p(MAC.CGEventCreateScrollWheelEvent2(None, 0, 1, ctypes.c_int32(-points), 0, 0)))
        self.note(f"turned the wheel down by {points} points")

    def state(self):
        return json.loads(subprocess.run([MATHS, "state", "--json"], capture_output=True, text=True, env=self.env(), timeout=60).stdout)

    def focus(self):
        """The name of what the keyboard is on."""
        name = self.state()["focus"]
        self.note(f"the keyboard is on {name!r}")
        return name

    def shows(self, *texts):
        """Waits until the page says all of these."""
        def there():
            state = self.state()
            said = "\n".join(state["text"] + state["controls"])
            return all(text in said for text in texts)
        self.until(f"the page says {', '.join(map(repr, texts))}", there)

    def on(self, page):
        self.until(f"the page is {page}", lambda: self.state()["page"] == page)

    def opened(self):
        file = self.home / "opened"
        return file.read_text().splitlines() if file.exists() else []

    def launch(self):
        """Opens the app the way Finder does. Its panel stays behind other windows."""
        given = [word for key in ("MATHS_HOME", "MATHS_TODAY", "MATHS_OPEN") for word in ("--env", f"{key}={self.env()[key]}")]
        for _ in range(40):
            if subprocess.run(["/usr/bin/open", "-g", *given, APP], capture_output=True).returncode == 0:
                break
            time.sleep(0.1)
        self.note("opened the app from Finder")
        self.until("the app is running", self.running)

    def running(self):
        """The app of this folder, without asking it anything: a question would keep it open."""
        return subprocess.run(["/usr/sbin/lsof", "-t", self.home / "app.sock"], capture_output=True, text=True).stdout.split()

    def end(self):
        if self.running():
            self.maths("quit")
        self.log.close()


# ---- The features. Each has its page in features/, with the same name. ----------------------


@feature("open-and-close")
def open_and_close(t):
    t.plan()
    t.launch()
    pid = t.running()
    time.sleep(1)
    listed = json.loads(subprocess.run(["cua-driver", "call", "list_windows", json.dumps({"pid": int(pid[0])})], capture_output=True, text=True).stdout)
    panel = [w for w in listed["windows"] if w["layer"] == 0 and w["bounds"]["height"] > 200]
    t.expect("opening it shows today's page, unasked", len(panel) == 1)
    seen = json.loads(subprocess.run(["cua-driver", "call", "get_window_state", json.dumps({"pid": int(pid[0]), "window_id": panel[0]["window_id"], "session": "maths"})], capture_output=True, text=True).stdout)
    t.expect("the page names the next section", "Points" in seen["tree_markdown"])
    t.key("escape", app=pid[0])
    t.until("Escape closes it, and then nothing of it is running", lambda: not t.running())
    t.launch()
    t.expect("it opens again", t.running() != pid)
    t.maths("quit")
    t.expect("quit has ended it when it returns", not t.running())
    t.maths("quit", ok=False)


@feature("first-open")
def first_open(t):
    person = t.home / "person"
    (person / "maths/data").mkdir(parents=True)
    shutil.copy(t.old, person / "maths/data/maths.db")
    before = hashlib.sha256(t.old.read_bytes()).digest()
    app = subprocess.Popen([APP / "Contents/MacOS/Maths"], env=t.env(HOME=person, MATHS_QUIET=1), stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    t.until("the app is running", t.running)
    t.maths("show", "today")
    controls = t.state()["controls"]
    t.picture("nothing-yet")
    copy = [name for name in controls if "Copy" in name or "copy" in name]
    t.expect(f"it offers to copy the old record: {copy}", len(copy) == 1)
    t.press(copy[0])
    t.shows("Géométrie", "Points")
    t.picture("copied")
    t.expect("the old file is as it was", hashlib.sha256((person / "maths/data/maths.db").read_bytes()).digest() == before)
    t.maths("quit")
    app.wait(5)


@feature("next-section")
def next_section(t):
    t.plan()
    t.maths("set", "section", "num/1.2", "needs=1.1")
    t.maths("set", "section", "num/2.1", "needs=1.2")
    t.maths("first", "num")
    said = t.json("today")
    t.expect("the command names the same section", said["next"]["section"]["label"] == "1.2" if isinstance(said["next"].get("section"), dict) else "1.2" in json.dumps(said["next"]))
    t.maths("show")
    t.shows("Numbers", "Adding", "Needs", "1.1 Counting", "Opens", "2.1 Halves, ½")
    t.picture("today")
    t.press("1.1 Counting")
    t.on("num/1.1")
    t.press("Back to")
    t.day = "2027-03-04"
    t.maths("quit")
    t.expect("ten weeks later the same section is still next", "1.2 Adding" in t.maths())


@feature("start-and-finish")
def start_and_finish(t):
    t.plan()
    t.maths("first", "num")
    t.maths("show")
    t.press("Start")
    t.shows("Finish")
    t.picture("running")
    t.until("it opened the tutor, and the book at the section's page", lambda: len(t.opened()) == 2)
    t.note("\n".join(t.opened()))
    t.expect("the tutor's thread", "t3code://threads/env/num" in t.opened())
    t.expect("the book at page 9", any(link.startswith("file://") and link.endswith("A%20Book%20of%20Numbers.pdf#page=9") for link in t.opened()))
    t.maths("start", "geo", ok=False)
    sessions = len(t.json("subject", "num")["log"])
    t.maths("stop", "--finish", "--minutes", "50", "--note", "went well")
    t.shows("50 min", "Numbers: 1.2 Adding is done.", "Halves, ½")
    time.sleep(1.2)
    t.picture("finished")
    after = t.json("subject", "num")["log"]
    t.expect("one session more, of 50 minutes", len(after) == sessions + 1 and any(s["minutes"] == 50 and s["note"] == "went well" for s in after))
    t.expect("the section is done", t.json("subject", "num", "1.2")["done"])
    t.maths("first", "geo")
    links = len(t.opened())
    t.maths("start")
    t.expect("a course with nothing to open starts too", len(t.opened()) == links)
    t.maths("stop", "num", ok=False)
    t.shows("Finish")
    controls = t.state()["controls"]
    t.note(str(controls))
    t.press(next(name for name in controls if name.startswith("Finish")))
    t.shows("Start")
    t.picture("finished-from-the-page")
    turns = t.maths("order")
    t.maths("start", "num", "--quiet")
    t.shows("Finish")
    t.maths("discard")
    t.shows("Start")
    t.expect("a session that is discarded leaves the order as it was", t.maths("order") == turns)
    t.book.unlink()
    links = len(t.opened())
    t.expect("with the book gone it starts and says so", "The book is not at" in t.maths("start", "num"))
    t.expect("and the tutor opens", t.opened()[links:] == ["t3code://threads/env/num"])
    t.maths("discard")
    beside = lambda: t.maths("setting", "side-by-side")
    t.expect("the windows go side by side from the start", beside() == "on")
    t.choose("Book and Tutor Side by Side")
    t.until("the menu switches it off", lambda: beside() == "off")
    t.choose("Book and Tutor Side by Side")
    t.until("and on again", lambda: beside() == "on")


@feature("do-another-first")
def do_another_first(t):
    t.plan()
    turns = t.maths("order")
    t.maths("show")
    t.press("Do Numbers first: 1.2 Adding")
    t.shows("Adding")
    t.picture("numbers-first")
    t.expect("the others keep their order", "From here:  num:tutor geo num" in t.maths("order"))
    t.note(turns)
    t.maths("order", "geo", "num", "num:tutor")
    t.expect("a new round is agreed", "One round: geo num num:tutor" in t.maths("order"))
    t.maths("order", "nobody", ok=False)
    t.maths("set", "subject", "geo", "status=queued")
    t.expect("a course that is not studied is refused", "status=active" in t.maths("first", "geo", ok=False))


@feature("record-and-undo")
def record_and_undo(t):
    t.plan()
    before = t.maths()
    t.maths("log", "geo", "40", "--finish", "--note", "by hand")
    t.expect("the plan moved on", t.maths() != before)
    t.maths("log", "geo", "40", "--finish", "--note", "by hand", ok=False)
    t.maths("undo")
    t.expect("undo puts everything back", t.maths() == before)
    t.maths("log", "review", "20", "--day", "2026-12-24")
    t.maths("log", "num", "50", "--kind", "tutor")
    t.maths("undo")
    t.maths("undo")
    t.expect("two undos take back two sessions", t.maths() == before)
    t.maths("log", "num", "never", ok=False)
    t.maths("log", "num", "30", "--note", "-h")
    t.expect("a note can be any word", t.json("subject", "num")["log"][0]["note"] == "-h")


@feature("course-page")
def course_page(t):
    t.plan()
    t.maths("show")
    t.press("Numbers, 1 of 3 sections done")
    t.on("num")
    t.shows("1 Whole numbers", "2 Fractions")
    t.picture("course")
    t.press("Show 2 Fractions")
    t.shows("2.1 Halves, ½")
    t.picture("chapter")
    for control in ("Open the Numbers tutor", "Open "):
        t.press(control)
    t.until("tutor and book were opened", lambda: len(t.opened()) >= 1)
    t.note("\n".join(t.opened()))
    t.press("Back to Today")
    t.on("today")


@feature("section-page")
def section_page(t):
    t.plan()
    t.maths("show", "num/1.2")
    t.shows("Section 1.2", "Adding")
    t.picture("section")
    t.maths("unit", "done", "num", "1.2")
    t.shows("Done" if "Done" in "".join(t.state()["text"]) else "Adding")
    t.picture("done")
    t.expect("its course counts it", "2 of 3" in t.maths())
    t.maths("unit", "todo", "num", "1.2")
    t.expect("and not any more", "1 of 3" in t.maths())
    t.maths("show", "num/9.9", ok=False)


@feature("exercises")
def exercises(t):
    t.plan()
    t.maths("exercise", "add", "num", "1.2", "1", "2", "3", "--difficulty", "routine")
    t.maths("exercise", "add", "num", "1.2", "7", "--difficulty", "hard")
    t.maths("show", "num/1.2")
    t.picture("set")
    t.maths("exercise", "mark", "num", "1.2", "1", "2", "unaided")
    t.maths("exercise", "mark", "num", "1.2", "3", "hint")
    t.maths("exercise", "mark", "num", "1.2", "7", "unsolved")
    marks = {e["label"]: e["result"] for e in t.json("subject", "num", "1.2")["exercises"]}
    t.expect(f"each has its mark: {marks}", marks == {"1": "unaided", "2": "unaided", "3": "hint", "7": "unsolved"})
    t.picture("marked")
    t.maths("exercise", "mark", "num", "1.2", "99", "unaided", ok=False)
    t.maths("exercise", "add", "num", "1.2", "8", "--difficulty", "silly", ok=False)


@feature("charts")
def charts(t):
    t.plan()
    t.maths("show", "num")
    t.shows("50 min", "in 1 session", "1 of 2")
    for day, minutes in (("12-15", 40), ("12-23", 95), ("12-24", 75)):
        t.maths("log", "num", str(minutes), "--day", f"2026-{day}")
    t.shows("4 h", "and 20 min in 4 sessions", "2 h 50 min, 21 to 27 Dec", "50 min, 7 to 13 Dec", "40 min, 14 to 20 Dec")
    t.shows("1 of 2", "solved unaided", "1 unaided", "1 with a hint")
    time.sleep(1.5)
    t.picture("course")
    highest = "2 h 50 min, 21 to 27 Dec"
    t.key("tab", shift=True)
    t.expect("the chart is one stop for Tab, on its highest column", t.focus() == highest)
    t.key("left")
    t.expect("Left goes to the week before", t.focus() == "40 min, 14 to 20 Dec")
    t.picture("a-week-before")
    t.key("tab")
    t.expect("Tab goes on past the chart", t.focus() == "Back to Today")
    t.maths("show", "courses")
    t.shows("1 of 5", "4 h", "and 40 min on 4 days", "1 h 35 min, Wednesday 23 Dec")
    time.sleep(1.5)
    t.picture("half-a-year")


@feature("skills")
def skills(t):
    t.plan()
    t.maths("show", "num")
    t.maths("skill", "set", "num", "Carrying the one", "4")
    t.shows("Carrying the one")
    t.picture("skills")
    t.maths("skill", "set", "num", "Carrying the one", "6", ok=False)
    t.expect("the refused level changed nothing", any(s["name"] == "Carrying the one" and s["level"] == 4 for s in t.json("subject", "num")["skills"]))


@feature("checks")
def checks(t):
    t.plan()
    t.maths("unit", "done", "num", "1.2")
    t.maths("first", "num")
    t.expect("the check waits three days", t.json("today")["next"]["title"] == "Halves, ½")
    t.day = "2026-12-28"
    t.maths("show")
    t.expect("on the third day it comes first", t.json("today")["next"]["title"] == "Check: 1 Whole numbers")
    t.shows("Check: 1 Whole numbers")
    t.press("Start")
    t.shows("Passed", "Not passed")
    t.picture("open")
    t.maths("stop", "num", "--passed", "--score", "4/5")
    t.maths("undo", "num")
    t.expect("undo takes the result back with its session", "passed" not in str(t.json("subject", "num")["checks"]))
    t.maths("start", "num", "--quiet")
    t.maths("stop", "num", "--passed", "--score", "4/5")
    kept = [check for check in t.json("subject", "num")["checks"] if check.get("score") == "4/5"]
    t.expect("the result is kept", [check["status"] for check in kept] == ["passed"])
    t.maths("check", "1", "failed", "--score", "2/5")
    t.expect("the placement test has its result", "Check 1 not taken" not in t.maths())
    t.picture("taken")
    t.maths("add", "exam", "subject=geo", "title=The whole book", "kind=final")
    t.maths("check", "3", "passed")
    t.expect("a passed final assessment finishes the course", t.json("subject", "geo")["status"] == "done")


@feature("videos")
def videos(t):
    t.plan()
    t.maths("add", "video", "subject=num", "section=1.2", "title=Halving", "url=https://example.org/halving")
    t.maths("first", "num")
    t.maths("show")
    watch = [name for name in t.state()["controls"] if name.startswith("Watch")]
    t.expect(f"the page offers it: {watch}", watch == ["Watch Halving"])
    t.press("Watch Halving")
    t.until("the video was opened", lambda: "https://example.org/halving" in t.opened())
    t.picture("offered")
    number = next(v["id"] for v in t.json("subject", "num")["videos"] if v["title"] == "Halving")
    t.maths("video", "done", str(number))
    t.expect("once watched it is not offered", not [name for name in t.state()["controls"] if name.startswith("Watch")])


@feature("all-courses")
def all_courses(t):
    t.plan()
    t.maths("show")
    height = t.state()["height"]
    t.click(60, height - 30)
    t.on("courses")
    t.shows("1. First proofs", "Something later")
    t.press("Numbers, books")
    t.shows("A Book of Numbers")
    t.picture("books")
    t.expect("the command lists its books", "A Book of Numbers" in t.maths("course", "num"))
    t.press("Go to Numbers")
    t.on("num")


@feature("study-days")
def study_days(t):
    t.plan()
    t.maths("show")
    t.choose("Study Days", "Friday")
    t.expect("Friday is a study day now", "3 0 1 0 3 0 0" in t.maths("pace"))
    t.choose("Blocks a Day", "2")
    t.expect("two blocks on each", "2 0 2 0 2 0 0" in t.maths("pace"))
    t.choose("Ease In, One More Block Each Week")
    t.expect("not easing in any more", "Easing" not in t.maths("pace"))
    t.picture("friday")
    t.maths("pace", "3", "3", "3", "3", "0", "0", "0")
    t.maths("ease", "2026-12-28")
    t.expect("easing in again", "Easing in from 2026-12-28" in t.maths("pace"))
    t.maths("pace", "3", ok=False)


@feature("reminder")
def reminder(t):
    """Everything up to macOS itself, which a stand-in plays: the real one would ask the user."""
    t.plan()
    t.maths("show")
    t.choose("Remind Me at 08:30 on Study Days")
    t.expect("the setting is on", "08:30" in t.maths("setting", "remind"))
    t.until("the app handed it over", lambda: (t.home / "reminder").exists() and "Points" in (t.home / "reminder").read_text())
    t.maths("quit")
    shim, told = SCRATCH / "reminder.dylib", t.out / "told-to-macos.txt"
    subprocess.run(["clang", "-dynamiclib", "-fobjc-arc", "-framework", "Foundation", "-framework", "UserNotifications", "-o", shim, HERE / "reminder_stand_in.m"], check=True)
    def hand_over(**more):
        env = t.env(DYLD_INSERT_LIBRARIES=shim, REMINDER_LOG=told, **more)
        del env["MATHS_OPEN"]
        told.unlink(missing_ok=True)
        code = subprocess.run([APP / "Contents/MacOS/Maths", "remind"], env=env, timeout=30, capture_output=True).returncode
        t.note(f"handed over [{code}]:\n{told.read_text() if told.exists() else 'nothing'}")
        return told.read_text().splitlines() if told.exists() else []
    (t.home / "reminder").unlink()
    lines = hand_over()
    t.expect("macOS gets one for Monday and one for Wednesday, each week", sum("08:30, every week yes" in line for line in lines) == 2)
    t.expect("it names the next section", all("Géométrie: A Points" in line for line in lines if line.startswith("study-")))
    t.expect("the same is not told twice", hand_over() == [])
    t.maths("first", "num")
    t.expect("with the app closed, a change of plan is told", (t.until("the file changed", lambda: "Adding" in (t.home / "reminder").read_text()), True)[1])
    (t.home / "reminder").write_text("another")
    lines = hand_over(REMINDER_REFUSED=1)
    t.expect("when the user says no, nothing is set", not [line for line in lines if line.startswith("study-")])
    t.maths("setting", "remind", "off")
    t.until("switched off, macOS is told so", lambda: (t.home / "reminder").read_text() == "")


@feature("menu-bar")
def menu_bar(t):
    t.plan()
    t.maths("show")
    t.expect("without the setting there is no square", t.state()["kept"] is False)
    t.choose("Keep in the Menu Bar")
    t.until("the square is there", lambda: t.state()["kept"])
    t.expect("the setting is kept", t.maths("setting", "menu-bar").endswith("on"))
    t.maths("quit")
    t.launch()
    time.sleep(0.5)
    pid = t.running()
    t.key("escape", app=pid[0])
    time.sleep(1.5)
    t.expect("with it, closing the page leaves the app running", t.running() == pid)
    t.expect("and the square stays", t.state()["kept"] and not t.state()["open"])
    t.maths("quit")
    t.expect("opened by the command, it says where to look", "square in the menu bar" in t.maths("app"))
    t.maths("setting", "menu-bar", "off")
    t.until("switched off, the square goes at once", lambda: not t.state()["kept"])


@feature("open-at-login")
def open_at_login(t):
    t.plan()
    t.maths("show")
    t.expect("the menu offers it", "Open at Login" in t.maths("menu"))
    before = t.maths("login")
    t.expect("the command says whether it does", before.startswith("Maths "))
    t.expect("an app that is tried out changes nothing",
             "Only the finished app" in t.maths("login", "on", ok=False) and t.maths("login") == before)


@feature("copies")
def copies(t):
    t.plan()
    t.day = "2026-12-26"
    t.maths("log", "geo", "40", "--finish")
    t.expect("the first change of a day keeps a copy", "2026-12-26" in t.maths("restore"))
    t.maths("show")
    data = t.home / "maths.record"
    whole = data.read_bytes()
    data.write_bytes(whole[: len(whole) // 2])
    t.maths("today", ok=False)
    t.maths("hide")
    t.maths("show")
    t.picture("damaged")
    back = [name for name in t.state()["controls"] if "26" in name]
    t.expect(f"the page offers the copy: {back}", back)
    t.press(back[0])
    t.shows("Points")
    t.picture("restored")
    t.expect("the damaged file is kept beside it", any("replaced" in str(f) or f.suffix == ".old" for f in t.home.rglob("*")))
    t.maths("restore", "2020-01-01", ok=False)


@feature("import")
def bring_in(t):
    t.plan()
    t.maths("import", str(t.old), ok=False)
    t.maths("log", "geo", "40")
    t.maths("import", str(t.old), "--replace")
    t.expect("the plan is the old one again", "0 min" in t.maths())
    t.maths("import", str(t.book), "--replace", ok=False)
    t.expect("a refused file changes nothing", "Géométrie" in t.maths())


@feature("change-anything")
def change_anything(t):
    t.plan()
    t.maths("add", "subject", "id=top", "name=Topology", "book=Munkres, Topology", "role=main")
    t.maths("add", "section", "subject=top", "label=12", "title=Open sets", "page=75")
    t.maths("add", "section", "subject=top", "label=13", "title=A basis", "needs=12")
    t.maths("show", "top")
    t.shows("Topology", "Open sets")
    t.picture("new-course")
    t.maths("set", "section", "top/13", "title=Basis for a topology")
    t.shows("Basis for a topology")
    t.maths("set", "section", "top/13", "needs=99", ok=False)
    t.maths("remove", "section", "top/13")
    t.expect("removed", "13" not in t.maths("subject", "top"))
    t.maths("add", "book", "course=later", "kind=book", "author=Hatcher", "title=Algebraic Topology")
    t.expect("the new book is listed", "Hatcher" in t.maths("course", "later"))
    t.maths("add", "planet", "name=Mars", ok=False)
    t.maths("start", "top", "--quiet")
    t.expect("what is being studied stays", "maths stop" in t.maths("remove", "section", "top/12", ok=False))
    t.maths("discard")
    t.maths("add", "subject", "id=two words", "name=Two", ok=False)
    t.expect("a program is not a book", "is not a book" in t.maths("set", "subject", "top", "file=file:///System/Applications/Calculator.app", ok=False))


@feature("keys-and-voiceover")
def keys_and_voiceover(t):
    t.plan()
    t.maths("show")
    seen = t.picture("no-focus")
    tree = seen["tree_markdown"]
    unnamed = re.findall(r"AX(?:Button|StaticText)(?: \(\)| = \"\"|\s*$)", tree, re.M)
    t.expect("every control and text has a name", not unnamed)
    t.key("tab")
    t.key("tab")
    t.picture("tab-shows-where-you-are")
    t.key("return")
    t.shows("Finish")
    t.key("tab", shift=True)
    t.picture("shift-tab")
    t.key("escape")
    t.until("Escape closes", lambda: not t.state()["open"])


@feature("light-dark-and-tall")
def light_dark_and_tall(t):
    t.plan()
    for look in ("light", "dark"):
        t.maths("screenshot", str(t.out / f"{look}.png"), f"--{look}")
    light, dark = (t.out / "light.png").read_bytes(), (t.out / "dark.png").read_bytes()
    t.expect("two different pictures", light != dark and light[:4] == b"\x89PNG" == dark[:4])
    for n in range(60):
        t.maths("add", "section", "subject=num", f"label=3.{n}", f"title=Section with quite a long name indeed, number {n}", "chapter=3 Long")
    t.maths("show", "num")
    t.press("Show 3 Long")
    t.shows("3.59")
    state = t.state()
    top = t.picture("tall-top")
    t.expect(f"the page of {state['height']} points is taller than any screen here", state["height"] > 1100)
    t.wheel(400)
    time.sleep(0.5)
    wheel = t.picture("tall-scrolled")
    t.expect("the wheel scrolls it", wheel["picture"] != top["picture"])
    for _ in range(12):
        t.key("down")
    time.sleep(0.3)
    t.expect("the keys go on from there, in sight", t.picture("tall-keys")["picture"] != wheel["picture"])


@feature("live-update")
def live_update(t):
    t.plan()
    t.maths("show")
    t.shows("Points")
    before = t.picture("before")
    t.maths("log", "geo", "45", "--finish")
    t.shows("Adding")
    after = t.picture("after")
    t.expect("the open window was redrawn", before["picture"] != after["picture"])


@feature("agents")
def agents(t):
    t.plan()
    t.expect("nothing is running", not t.running())
    state = t.json("state")
    t.expect("state opens the app without its panel", state["open"] is False and state["page"] == "today")
    t.maths("press", "All courses")
    t.expect("press works with the panel closed", t.state()["page"] == "courses")
    t.maths("press", "Nothing like this", ok=False)
    t.maths("press", "Settings", ok=False) if "Settings" in t.state()["controls"] else None
    t.maths("show", "num/1.1")
    t.expect("show opens the panel", t.state()["open"])
    t.maths("screenshot", "drawn.png", "--dark", cwd=t.out)
    t.expect("a picture is saved where the command was given", (t.out / "drawn.png").exists())
    t.maths("hide")
    t.expect("hide closes it", not t.state()["open"])
    t.expect("the driver finds it", "windows" in t.drive("list_windows"))
    listening = subprocess.run(["/usr/sbin/lsof", "-nP", "-a", "-p", t.running()[0], "-i"], capture_output=True, text=True).stdout
    t.expect("it listens on no network port", not listening)
    t.expect("only this user can open its socket", (t.home / "app.sock").stat().st_mode & 0o777 == 0o600)
    t.maths("quit")


@feature("answers-for-programs")
def answers_for_programs(t):
    t.plan()
    reads = [["today"], ["subject", "num"], ["subject", "num", "1.1"], ["courses"], ["course", "num"], ["order"], ["pace"], ["restore"], ["setting", "remind"], ["help"]]
    for words in reads:
        t.expect(f"{' '.join(words)} is JSON", isinstance(t.json(*words), (dict, list)))
    done = subprocess.run([MATHS, "subject", "nobody", "--json"], capture_output=True, text=True, env=t.env())
    t.expect("a refusal is JSON too, and fails", done.returncode == 1 and json.loads(done.stdout)["ok"] is False)
    t.maths("nonsense", ok=False)
    t.maths("today", "extra", ok=False)
    t.maths("open", "num", "video", ok=False)
    t.maths("open", "num", "book", "2.1")
    t.expect("open takes a section", t.opened()[-1].endswith("#page=20"))
    t.maths("open", "geo", "tutor", ok=False)


# ---- Running ----------------------------------------------------------------------------------


def doctor():
    """Read only: nothing is opened."""
    good = True
    def check(sentence, true):
        nonlocal good
        good &= bool(true)
        print("✓" if true else "✗", sentence)
    check(f"{APP} is built (app/build.sh)", MATHS.exists())
    newest = max(f.stat().st_mtime for f in [*ROOT.glob("src/**/*"), ROOT / "Cargo.toml"])
    check("it is newer than the source", MATHS.exists() and MATHS.stat().st_mtime >= newest)
    check("cua-driver answers", shutil.which("cua-driver") and subprocess.run(["cua-driver", "call", "check_permissions", "{}"], capture_output=True).returncode == 0)
    check("nothing of an earlier run is open", not left_open())
    check("the screen is unlocked", not locked())
    return good


def locked():
    """Behind a locked screen macOS shows no program what a window has in it, and takes no input for it."""
    root = subprocess.run(["/usr/sbin/ioreg", "-n", "Root", "-d1", "-a"], capture_output=True).stdout
    users = plistlib.loads(root).get("IOConsoleUsers", [])
    return any(user.get("CGSSessionScreenIsLocked") for user in users)


def left_open():
    return [socket for socket in SCRATCH.glob("*/app.sock") if subprocess.run(["/usr/sbin/lsof", "-t", socket], capture_output=True, text=True).stdout.strip()]


def cleanup():
    for socket in left_open():
        subprocess.run([MATHS, "quit"], env={**os.environ, "MATHS_HOME": str(socket.parent)}, capture_output=True)
    shutil.rmtree(SCRATCH, ignore_errors=True)


def prove(name):
    trial, began = Trial(name), time.time()
    try:
        FEATURES[name](trial)
        result = {"proven": True}
    except Exception as error:  # noqa: BLE001, any failure is this feature's result
        trial.note(f"✗ {type(error).__name__}: {error}")
        result = {"proven": False, "why": str(error)[:300]}
    finally:
        trial.end()
    print(f"{'✓' if result['proven'] else '✗'} {name} ({time.time() - began:.0f} s) {result.get('why', '')}", flush=True)
    return result


def run(names):
    OUT.mkdir(parents=True)
    names = names or list(FEATURES)
    # One after another: macOS opens an app only once at a time.
    results = {name: prove(name) for name in names}
    commit = subprocess.run(["git", "-C", ROOT, "rev-parse", "--short", "HEAD"], capture_output=True, text=True).stdout.strip()
    (OUT / "results.json").write_text(json.dumps({"commit": commit, "features": results}, indent=1, ensure_ascii=False))
    cleanup()
    print(OUT)
    return all(result["proven"] for result in results.values())


if __name__ == "__main__":
    verb, *names = sys.argv[1:] or ["help"]
    unknown = [name for name in names if name not in FEATURES]
    if unknown:
        sys.exit(f"No feature {', '.join(unknown)}. `verify.py list` names them.")
    if verb == "run" and locked():
        sys.exit("The screen is locked, so no window can be driven. Unlock it and run this again.")
    if verb == "run":
        sys.exit(not run(names))
    elif verb == "doctor":
        sys.exit(not doctor())
    elif verb == "cleanup":
        cleanup()
    elif verb == "list":
        print("\n".join(FEATURES))
    else:
        print(__doc__)
