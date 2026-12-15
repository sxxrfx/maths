"""Merge the research files into one catalogue, marking the plan's own books.
usage: merge.py <research dir> <courses.json> <out.json>"""
import json, re, sys, os
research, courses_path, out = sys.argv[1:4]
TEN = ["MIT","Harvard","Princeton","Stanford","UC Berkeley","University of Chicago","Yale","University of Cambridge","University of Oxford","ETH Zurich"]
courses = json.load(open(courses_path))
found = {}
for letter in "ABCDEF":
    path = os.path.join(research, letter + ".json")
    if not os.path.exists(path):
        print("missing file", path); continue
    for c in json.load(open(path))["courses"]:
        found[c["id"]] = c
def words(t): return [w for w in re.split(r"[^a-z0-9]+", t.lower()) if w]
# Attributions the later passes found but that are too weak to keep: not a mathematics
# department's course, or a provisional syllabus that names the book only as extra material.
DROP = {
    # Second pass: the course cited is a different or lower course, is outside the mathematics
    # department, or names the book only among other books.
    ("algebraic-geometry-2", "Princeton", "liu"), ("class-field-theory", "Princeton", "serre"),
    ("graduate-algebra", "Princeton", "dummit"), ("graduate-probability", "University of Chicago", "kallenberg"),
    ("algebraic-topology-2", "University of Chicago", "bott"), ("pde-theory", "University of Chicago", "evans"),
    # Third pass: student seminars, a discrete mathematics course, a logic book in a first proofs
    # course, and a manifolds course standing in for differential topology.
    ("proofs", "ETH Zurich", "halbeisen"), ("proofs", "UC Berkeley", "rosen"), ("ode", "ETH Zurich", "arnold"),
    ("logic", "ETH Zurich", "halbeisen"), ("differential-topology", "University of Oxford", "barden"),
    ("proofs", "Stanford", "abbott"), ("proofs", "Stanford", "axler"), ("multivariable", "Stanford", "munkres"),
    ("multivariable", "Stanford", "spivak"), ("stochastic-analysis", "Harvard", "revuz"),
    ("stochastic-analysis", "Harvard", "stroock"),
    # Fourth pass: an engineering course under a MAT number, number theory books in a course that
    # teaches proof through number theory, and books from a course's "other references" list rather than its text.
    ("ode", "Princeton", "boyce"), ("proofs", "Princeton", "niven"), ("proofs", "Princeton", "davenport"),
    ("graduate-probability", "Yale", "billingsley"),
    ("graduate-probability", "Yale", "dudley"), ("graduate-probability", "Yale", "williams"),
    # Fifth pass: a topics course that says only that some of its material "can be found in" the
    # book, and books a course lists as supplementary to its main text.
    ("harmonic-analysis", "Yale", "muscalu"), ("algebraic-topology-2", "Yale", "milnor"),
}
# Single pages too weak to keep where the same department's own course pages name the book:
# a study-abroad sequence and a Philosophy department syllabus.
DROP_URLS = {
    # A list of classes that misnames the book ("Bruce and DiPrima"); the department's own textbook
    # list names Boyce & DiPrima for the same course.
    "https://web.archive.org/web/20021212002749/http://www.math.yale.edu:80/~cz28/homepage/classes.html",
    # An engineering and applied physics summer course (ENAS 194), not a mathematics course.
    "https://summer.yale.edu/sites/default/files/uploaded-files/syllabi/2026/enas1940-aphy-s1940.pdf",
    "https://users.physics.ox.ac.uk/~pierrehumbert/ParisMath/syllabus.pdf",
    "https://home.uchicago.edu/~anubav/courses/syllabi/Intermediate%20Logic%20(Winter%202014).pdf",
    # A methods course for physical scientists, not the analysis-in-R^n sequence.
    "https://web.archive.org/web/20180801192815/http://math.uchicago.edu/~feldman/teaching_files/F15/Syllabus.pdf",
    # Listed in the archive's index but served as 404, so nothing backs the citation.
    "https://web.archive.org/web/20191210222151/https://math.uchicago.edu/~henderson/2019/27200/27200.html",
}
def dropped(course, university, author, url=""):
    first = re.split(r"[^a-z]+", author.lower().strip())[0]
    return (course, university, first) in DROP or url in DROP_URLS
# Later passes that only add attributions and books to courses already researched.
gaps = {}
for letter in "GHIJKL":
    path = os.path.join(research, letter + ".json")
    if not os.path.exists(path):
        print("missing file", path); continue
    for c in json.load(open(path))["courses"]:
        g = gaps.setdefault(c["id"], {"uses": [], "new_books": []})
        g["uses"] += [u for u in c.get("uses", []) if not dropped(c["id"], u["university"], u["author"], u.get("url", ""))]
        for b in c.get("new_books", []):
            b = dict(b, used_at=[u for u in b.get("used_at", []) if not dropped(c["id"], u["university"], b["author"], u.get("url", ""))])
            # A book whose only attribution was dropped has no place in a list of what departments assign.
            if b["used_at"]: g["new_books"].append(b)
def same(book, author, title):
    """The research names the same book: first author's surname and a title word agree."""
    a = words(author); aw = words(book["author"])
    if not a or a[0] not in aw: return False
    tw = set(w for w in words(title) if len(w) >= 4); bw = set(words(book["title"]))
    return not tw or len(tw & bw) >= max(1, min(2, len(tw)))
added = [0, 0]
problems = []
result = []
for course in courses:
    c = found.get(course["id"])
    if not c:
        problems.append(f"no research for {course['id']}"); continue
    # The catalogue names one or more books, split by ';' or ', then '.
    named = [part.strip() for part in re.split(r";|, then ", course["book"]) if part.strip()]
    books = []
    gap = gaps.get(course["id"], {"uses": [], "new_books": []})
    extra = [b for b in gap["new_books"] if not any(same(x, b["author"], b["title"]) for x in c["books"])]
    for b in gap["new_books"]:
        # A "new" book that is already listed only brings its attributions.
        if b not in extra:
            gap["uses"] += [dict(u, author=b["author"], title=b["title"]) for u in b.get("used_at", [])]
    added[1] += len(extra)
    for b in c["books"] + extra:
        b = dict(b)
        b["used_at"] = list(b.get("used_at", []))
        for u in gap["uses"]:
            if same(b, u["author"], u["title"]) and not any(x["university"] == u["university"] for x in b["used_at"]):
                b["used_at"].append({"university": u["university"], "course": u.get("course", ""), "url": u.get("url", "")})
                u["matched"] = True; added[0] += 1
        if b.get("level") not in ("gentle","standard","demanding"):
            problems.append(f"{course['id']}: level {b.get('level')!r} on {b['title']}"); b["level"]=None
        if b.get("role") not in ("main","alternative","problems","reference"):
            problems.append(f"{course['id']}: role {b.get('role')!r} on {b['title']}"); b["role"]="alternative"
        uses=[]
        for u in b.get("used_at", []):
            if u["university"] not in TEN:
                problems.append(f"{course['id']}: university {u['university']!r}"); continue
            if not str(u.get("url","")).startswith("http"):
                problems.append(f"{course['id']}: no url for {u['university']} on {b['title']}"); continue
            uses.append({"university":u["university"],"course":u.get("course",""),"url":u["url"]})
        b["used_at"]=uses
        fu=b.get("free_url")
        if fu and not fu.startswith("http"): b["free_url"]=None
        b["chosen"]=False; b["plan"]=False
        books.append(b)
    for u in gap["uses"]:
        if not u.get("matched") and not any(same(b, u["author"], u["title"]) for b in books):
            problems.append(f"{course['id']}: gap attribution names a book not listed: {u['author']}, {u['title']} ({u['university']})")
    for index, text in enumerate(named):
        author = words(text.split(",")[0])
        tw = set(w for w in words(",".join(text.split(",")[1:])) if len(w) >= 4)
        best = None
        for b in books:
            aw = words(b["author"])
            if not author or author[0] not in aw: continue
            score = len(tw & set(words(b["title"])))
            if tw and score == 0: continue
            if best is None or score > best[0]: best = (score, b)
        if best is None:
            problems.append(f"{course['id']}: catalogue book not in research: {text}")
            continue
        best[1]["chosen"] = True
        if index == 0: best[1]["plan"] = True
    # Plan book first, then the other chosen ones, then by how many departments use it.
    books.sort(key=lambda b: (not b["plan"], not b["chosen"], -len(b["used_at"])))
    lectures=[l for l in c.get("lectures",[]) if str(l.get("url","")).startswith("http")]
    result.append({"id":course["id"],"title":course["title"],"books":books,"lectures":lectures,"notes":c.get("notes","")})
# Pages whose host has gone, swapped for an archive copy that still names the same books.
MOVED = {
    "https://www.stat.berkeley.edu/~aldous/205A/index.html":
        "https://web.archive.org/web/20260617125232/https://www.stat.berkeley.edu/~aldous/205A/index.html",
}
for c in result:
    for b in c["books"]:
        for u in b["used_at"]:
            u["url"] = MOVED.get(u.get("url", ""), u.get("url", ""))
json.dump({"about":"Textbooks that ten mathematics departments assign for each course of the plan, with the page each attribution was read from. Loaded into the store with `maths resource import`.","departments":TEN,"courses":result}, open(out,"w"), indent=1, ensure_ascii=False)
print(len(result), "courses,", sum(len(c["books"]) for c in result), "books,", sum(len(c["lectures"]) for c in result), "lecture series")
print(added[0], "attributions and", added[1], "books added by the later passes")
for p in problems: print(" !", p)
