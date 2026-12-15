"""Fills a scratch maths store with five weeks of believable study, for screenshots."""
import datetime as dt
import json
import os
import random
import subprocess
import sys

home, start, end = sys.argv[1], dt.date.fromisoformat(sys.argv[2]), dt.date.fromisoformat(sys.argv[3])
random.seed(7)


def run(day, *args, check=True):
    env = dict(os.environ, MATHS_HOME=home, MATHS_TODAY=day.isoformat())
    r = subprocess.run(["maths", *args], env=env, capture_output=True, text=True)
    if check and r.returncode:
        print("FAIL", day, args, r.stderr.strip()[:200])
    return r.stdout


reads = {}
skills = {"proofs": ["Truth tables", "Quantifiers", "Proof by contradiction", "Induction"],
          "la": ["Vector spaces", "Subspaces", "Span and independence", "Bases"]}
skip = {dt.date(2026, 12, 24), dt.date(2026, 12, 25), dt.date(2027, 1, 1), dt.date(2027, 1, 7)}
day = start
while day <= end:
    if day in skip:
        run(day, "day", "skip", day.isoformat(), check=False)
        day += dt.timedelta(days=1)
        continue
    today = json.loads(run(day, "today", "--json") or "{}")
    for b in today.get("blocks", []):
        if b.get("done"):
            continue
        n, kind, subj = str(b["block"]), b["kind"], b.get("subject_id")
        if kind == "study" and b.get("reading"):
            label = b["reading"]["label"]
            if reads.get((subj, label)):
                run(day, "unit", "done", subj, label)
                labels = [str(i) for i in range(1, 7)]
                run(day, "exercise", "add", subj, label, *labels[:3], "--difficulty", "routine")
                run(day, "exercise", "add", subj, label, *labels[3:5], "--difficulty", "medium")
                run(day, "exercise", "add", subj, label, labels[5], "--difficulty", "hard")
                for e in labels:
                    r = random.random()
                    run(day, "exercise", "mark", subj, label, e,
                        "unaided" if r < .7 else "hint" if r < .9 else "unsolved")
            else:
                run(day, "unit", "read", subj, label)
                reads[(subj, label)] = True
            v = b.get("video")
            if v and not b.get("video_watched"):
                run(day, "video", "done", str(v["id"]))
            run(day, "log", subj, str(random.choice([60, 75, 75, 90])), "--block", n)
        elif kind == "tutor":
            run(day, "log", subj, "60", "--block", n, "--kind", "tutor")
            if subj in skills:
                run(day, "skill", "set", subj, random.choice(skills[subj]), str(random.choice([2, 3, 3, 4])))
        elif kind == "review":
            run(day, "log", "review", "60", "--block", n)
        else:
            print("?", day, b)
    day += dt.timedelta(days=1)
print(run(end + dt.timedelta(days=1), "today"))
