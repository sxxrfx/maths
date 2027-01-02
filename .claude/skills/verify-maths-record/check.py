#!/usr/bin/env python3
"""Checks the model of how maths.record is changed, and that it still fails where it should.

check.py            all of the three below
check.py same       are the functions that the model describes as they were when it was compared
check.py code       do the promises hold, for the model as it is
check.py broken     does every broken copy break
check.py model      `code` and `broken`, which read nothing but the model
check.py <copy>     one broken copy, with the steps that break it
check.py confirm    the model describes the code as it is now: only after comparing them
"""
import concurrent.futures, hashlib, json, os, pathlib, re, subprocess, sys, tempfile, time

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[2]
CONFIRMED = HERE / "confirmed.json"
# The functions that the model describes, and the part of it that does.
COVERED = {
    "src/store.rs": {
        "open": "Ask", "lock": "TakeLock, GiveUp", "change": "ReadAndWork, Answer", "back_up": "BackUp",
        "replace": "BackUp", "unused": "BackUp", "save": "Rename", "put": "OpenNew, Write, Rename", "in_order": "PowerCut",
        "hold": "TakeLock", "write": "OpenNew, Write",
    },
    "src/command.rs": {
        "start": "Start", "stop": "Stop", "log": "Log", "undo": "Undo", "enter": "Enter", "reach": "Stop, Discard, Undo",
        '"discard"': "Discard", '"first"': "First, CanGoBack, NotFirst",
    },
    "src/plan.rs": {
        "round": "Round", "without": "Take, First", "take": "Take", "give_back": "Undo", "first": "First, Followed",
        "moved": "CanGoBack", "put_first": "CanGoBack", "written": "OfEach", "not_first": "NotFirst",
    },
}
JAR = pathlib.Path(os.environ.get("TLA_JAR", pathlib.Path.home() / ".cache/tla/tla2tools-1.7.4.jar"))
PARTS = ["Locks", "ReadsAgain", "Renames", "DataFirst", "Guards", "Names", "Follows", "Fresh", "Stays", "Unused"]
PROMISES = ["FileIsWhole", "NeverTwice", "NoneLost", "SaidIsSo", "AsMeant", "NoTurnLost", "InOrder", "OnlyFirstMoves", "CopyKept", "ReplacedIsKept"]
STUDY = "start stop discard log undo first".split()

# Each scope: writers, commands each gives, kills, power cuts, the agreed round, commands.
SCOPES = {
    "three writers, a command each, two kills": (3, 1, 2, 0, "geo num", STUDY),
    "two writers, two commands each, two kills": (2, 2, 2, 0, "geo num", STUDY),
    "two writers, three commands each": (2, 3, 0, 0, "geo num", STUDY),
    "one writer, five commands, three courses": (1, 5, 0, 0, "geo num la", STUDY),
    "two writers, two commands each, a power cut": (2, 2, 0, 1, "geo num", STUDY),
    "two writers that restore": (2, 2, 1, 0, "geo num", ["restore", "log"]),
    "two writers, three commands each, without first": (2, 3, 0, 0, "geo num", STUDY[:-1]),
    "one writer, five commands, and the way back": (1, 5, 0, 0, "geo num la", ["log", "undo", "first", "back"]),
    "two writers, two commands each, a kill, and the way back": (2, 2, 1, 0, "geo num", ["log", "undo", "first", "back"]),
}
# What a copy leaves out, the promise that has to break, and the scope that shows it.
BROKEN = {
    "Locks": ("NoneLost", 0), "ReadsAgain": ("NoneLost", 0), "Renames": ("FileIsWhole", 0),
    "DataFirst": ("FileIsWhole", 4), "Guards": ("NeverTwice", 1), "Names": ("AsMeant", 1),
    "Follows": ("InOrder", 3), "Fresh": ("NoTurnLost", 7), "Stays": ("OnlyFirstMoves", 6), "Unused": ("ReplacedIsKept", 5),
}


def functions():
    """A short sum of each covered function's text."""
    sums = {}
    for file, names in COVERED.items():
        text = (ROOT / file).read_text()
        for name in names:
            # A command in quotes is its arm in write(). What a trait only names has no body.
            head = rf"{name} => {{" if name[0] == '"' else rf"(?:pub )?fn {name}\b[^;{{]*\{{"
            found = re.search(rf"^( *){head}.*?^\1}}$", text, re.M | re.S)
            sums[f"{file} {name}"] = hashlib.sha256(found[0].encode()).hexdigest()[:12] if found else "gone"
    return sums


def changed():
    """Says which covered functions are not the ones that the model was compared with."""
    then, now = json.loads(CONFIRMED.read_text()), functions()
    others = [key for key in now if now[key] != then["functions"].get(key)]
    for key in others:
        file, name = key.split()
        print(f"✗ {name} in {file} changed since {then['compared']}. Compare it with {COVERED[file][name]}, then run `check.py confirm`.")
    if not others:
        print(f"✓ the {len(now)} functions it describes are as they were on {then['compared']}")
    return not others


def confirm():
    CONFIRMED.write_text(json.dumps({"compared": time.strftime("%Y-%m-%d"), "functions": functions()}, indent=1) + "\n")


def tlc(scope, without=(), promises=PROMISES, beside=1):
    writers, asks, kills, cuts, order, commands = SCOPES[scope]
    names = [f"w{n}" for n in range(1, writers + 1)]
    config = [f"CONSTANT {name} = {name}" for name in names]
    config += [f"CONSTANT Writers = {{{', '.join(names)}}}", "CONSTANT Order <- TheOrder"]
    config += ["CONSTANT Commands = {" + ", ".join(f'"{c}"' for c in commands) + "}"]
    config += [f"CONSTANT Asks = {asks}", f"CONSTANT Kills = {kills}", f"CONSTANT Cuts = {cuts}"]
    config += [f"CONSTANT {part} = {'FALSE' if part in without else 'TRUE'}" for part in PARTS]
    config += ["SPECIFICATION Spec", "SYMMETRY Same", "CHECK_DEADLOCK FALSE", *(f"INVARIANT {p}" for p in promises)]
    with tempfile.TemporaryDirectory() as folder:
        folder = pathlib.Path(folder)
        (folder / "MathsRecord.tla").write_text((HERE / "MathsRecord.tla").read_text())
        turns = ", ".join(f'"{course}"' for course in order.split())
        (folder / "Check.tla").write_text(f"---- MODULE Check ----\nEXTENDS MathsRecord\nCONSTANTS {', '.join(names)}\nTheOrder == <<{turns}>>\n====\n")
        (folder / "Check.cfg").write_text("\n".join(config) + "\n")
        began = time.time()
        # TLC unpacks its own modules there, under the same names in every run.
        own = f"-Djava.io.tmpdir={folder}"
        said = subprocess.run(["nice", "-n", "10", "java", own, f"-Xmx{900 // beside}m", "-XX:+UseParallelGC", "-XX:ParallelGCThreads=3", "-cp", JAR, "tlc2.TLC", "-workers", os.environ.get("TLA_WORKERS", str(5 // beside)), "-metadir", folder / "states", "Check"], cwd=folder, capture_output=True, text=True).stdout
    broke = re.search(r"Invariant (\w+) is violated", said)
    states = re.findall(r"([\d,]+) distinct states found", said)
    whole = "Model checking completed. No error has been found." in said
    if not broke and not whole:
        sys.exit(said[-3000:])
    return broke and broke[1], states[-1] if states else "?", time.time() - began, said


def story(said):
    """The steps that TLC found, a line for each: who does what for which command, and the file after it."""
    lines, before = [], {}
    first = said[said.index("Error: Invariant"):].split("Error: The behavior up to this point is:")[1]
    for step, state in enumerate(re.split(r"\nState \d+: ", re.split(r"\nError|\n\d+ states generated", first)[0])[1:]):
        action = re.match(r"<(\w+)", state)[1]
        now = {part.split(" = ", 1)[0]: re.sub(r"\s+", " ", part.split(" = ", 1)[1]) for part in re.split(r"\n/\\ ", state.split("\n\n")[0])[1:]}
        for name in ("pc", "job"):
            now[name] = dict(re.findall(r"(w\d) :> (\[[^]]*\]|\"\w+\")", now[name]))
        who = [w for w in now["pc"] if before and now["pc"][w] != before["pc"][w]]
        jobs = [now["job"][w] if "do" in now["job"][w] else before["job"][w] for w in who]
        words = [" ".join(filter(None, (dict(re.findall(r'(\w+) \|-> "(\w*)"', job)).get(key, "") for key in ("do", "of")))) for job in jobs]
        lines.append(f"{step:3} {action:<12} {' '.join(who):<3} {', '.join(words)}")
        if now["file"] != before.get("file"):
            file = now["file"]
            turns = re.search(r"queue \|-> <<(.*?)>>", file)[1] if "queue" in file else file
            clock = re.search(r'clock \|-> \[ ?of \|-> "(\w*)", sitting \|-> (\d+)', file)
            sessions = re.findall(r'\[ ?of \|-> "(\w+)", sitting \|-> (\d+)', file.replace(clock[0], "") if clock else file)
            queue = [f"{of}#{n}{'*' if moved == 'TRUE' else ''}" for of, n, moved in re.findall(r'of \|-> "(\w+)", n \|-> (\d+), moved \|-> (\w+)', turns)]
            if clock:
                recorded = [f"{of}({sitting})" for of, sitting in sessions]
                lines.append(f"      file: next {' '.join(queue) or 'a new round'}; recorded {' '.join(recorded) or 'nothing'}; running {clock[1] or 'nothing'}")
            else:
                lines.append(f"      file: {'not whole' if 'part' in file else file}")
        before = now
    return "\n".join(lines)


def main(asked):
    good = changed() if asked in ("", "same") else True
    if asked in ("", "model", "code"):
        for scope in SCOPES:
            broke, states, took, said = tlc(scope)
            good &= not broke
            print(f"{'✗ ' + broke + ' breaks' if broke else '✓ every promise holds'}: {scope} ({states} states, {took:.0f} s)", flush=True)
            if broke:
                print(story(said))
    if asked in ("", "model", "broken") or asked in BROKEN:
        parts = [asked] if asked in BROKEN else list(BROKEN)
        # These are over soon, and most of that is one processor starting Java.
        with concurrent.futures.ThreadPoolExecutor(3) as pool:
            tried = pool.map(lambda part: tlc(list(SCOPES)[BROKEN[part][1]], [part], [BROKEN[part][0]], 3), parts)
            for part, (broke, states, took, said) in zip(parts, tried):
                promise = BROKEN[part][0]
                good &= broke == promise
                print(f"{'✓' if broke == promise else '✗'} without {part}, {promise} {'breaks' if broke else 'does not break'} ({states} states, {took:.0f} s)", flush=True)
                if asked == part:
                    print(story(said) if broke else said[-1500:])
    return good


if __name__ == "__main__":
    asked = (sys.argv[1:] or [""])[0]
    if asked not in ("", "same", "model", "code", "broken", "confirm", *BROKEN):
        sys.exit(__doc__)
    if asked == "confirm":
        sys.exit(confirm())
    sys.exit(not main(asked))
