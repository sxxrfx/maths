CREATE TABLE subject (
    id       TEXT PRIMARY KEY,
    name     TEXT NOT NULL CHECK (name <> ''),
    book     TEXT NOT NULL DEFAULT '',
    file     TEXT,
    thread   TEXT,
    status   TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'queued', 'done')),
    role     TEXT NOT NULL DEFAULT 'main' CHECK (role IN ('main', 'light')),
    cover    TEXT,
    position INTEGER NOT NULL
) WITHOUT ROWID;

CREATE TABLE section (
    id       INTEGER PRIMARY KEY,
    subject  TEXT NOT NULL REFERENCES subject ON DELETE CASCADE,
    label    TEXT NOT NULL CHECK (label <> ''),
    title    TEXT NOT NULL CHECK (title <> ''),
    chapter  TEXT NOT NULL DEFAULT '',
    page     INTEGER CHECK (page > 0),
    status   TEXT NOT NULL DEFAULT 'todo' CHECK (status IN ('todo', 'doing', 'done')),
    read_on  TEXT,
    done_on  TEXT,
    position INTEGER NOT NULL,
    UNIQUE (subject, label)
);

CREATE TABLE exercise (
    section    INTEGER NOT NULL REFERENCES section ON DELETE CASCADE,
    label      TEXT NOT NULL CHECK (label <> ''),
    difficulty TEXT NOT NULL CHECK (difficulty IN ('routine', 'medium', 'hard')),
    result     TEXT NOT NULL DEFAULT 'assigned' CHECK (result IN ('assigned', 'unaided', 'hint', 'unsolved')),
    changed_on TEXT NOT NULL,
    due_on     TEXT,
    PRIMARY KEY (section, label)
) WITHOUT ROWID;

CREATE TABLE video (
    id       INTEGER PRIMARY KEY,
    subject  TEXT NOT NULL REFERENCES subject ON DELETE CASCADE,
    section  INTEGER REFERENCES section ON DELETE SET NULL,
    title    TEXT NOT NULL CHECK (title <> ''),
    url      TEXT NOT NULL CHECK (url <> ''),
    minutes  INTEGER,
    image    TEXT,
    status   TEXT NOT NULL DEFAULT 'todo' CHECK (status IN ('todo', 'done')),
    done_on  TEXT,
    position INTEGER NOT NULL
);

-- One sitting. `finished` and `took` say what it changed, so that undo can put it back.
CREATE TABLE session (
    id       INTEGER PRIMARY KEY,
    subject  TEXT REFERENCES subject ON DELETE CASCADE,
    section  INTEGER REFERENCES section ON DELETE SET NULL,
    day      TEXT NOT NULL,
    minutes  INTEGER NOT NULL CHECK (minutes >= 0),
    kind     TEXT NOT NULL CHECK (kind IN ('study', 'tutor', 'review')),
    note     TEXT NOT NULL DEFAULT '',
    finished INTEGER NOT NULL DEFAULT 0,
    took     TEXT
);

CREATE TABLE skill (
    subject    TEXT NOT NULL REFERENCES subject ON DELETE CASCADE,
    name       TEXT NOT NULL CHECK (name <> ''),
    level      INTEGER NOT NULL CHECK (level BETWEEN 0 AND 5),
    changed_on TEXT NOT NULL,
    PRIMARY KEY (subject, name)
) WITHOUT ROWID;

CREATE TABLE exam (
    id       INTEGER PRIMARY KEY,
    subject  TEXT REFERENCES subject ON DELETE CASCADE,
    chapter  TEXT,
    title    TEXT NOT NULL CHECK (title <> ''),
    kind     TEXT NOT NULL CHECK (kind IN ('diagnostic', 'chapter', 'review', 'tutor', 'final')),
    due_on   TEXT,
    status   TEXT NOT NULL DEFAULT 'upcoming' CHECK (status IN ('upcoming', 'passed', 'failed')),
    score    TEXT,
    taken_on TEXT,
    auto     INTEGER NOT NULL DEFAULT 0
);

-- The agreed order of courses, and what is left of the current round of it.
CREATE TABLE rotation (
    position INTEGER PRIMARY KEY,
    subject  TEXT NOT NULL REFERENCES subject ON DELETE CASCADE,
    kind     TEXT NOT NULL CHECK (kind IN ('study', 'tutor'))
);
CREATE TABLE queue (
    position INTEGER PRIMARY KEY,
    subject  TEXT NOT NULL REFERENCES subject ON DELETE CASCADE,
    kind     TEXT NOT NULL CHECK (kind IN ('study', 'tutor'))
);

CREATE TABLE course (
    id       TEXT PRIMARY KEY,
    title    TEXT NOT NULL CHECK (title <> ''),
    phase    INTEGER NOT NULL CHECK (phase BETWEEN 1 AND 5),
    strand   TEXT NOT NULL DEFAULT '',
    harvard  TEXT NOT NULL DEFAULT '',
    book     TEXT NOT NULL DEFAULT '',
    note     TEXT NOT NULL DEFAULT '',
    subject  TEXT REFERENCES subject ON DELETE SET NULL,
    status   TEXT NOT NULL DEFAULT 'later' CHECK (status IN ('later', 'next', 'done')),
    position INTEGER NOT NULL
) WITHOUT ROWID;

CREATE TABLE book (
    id       INTEGER PRIMARY KEY,
    course   TEXT NOT NULL REFERENCES course ON DELETE CASCADE,
    kind     TEXT NOT NULL DEFAULT 'book' CHECK (kind IN ('book', 'video', 'notes', 'other')),
    author   TEXT NOT NULL DEFAULT '',
    title    TEXT NOT NULL CHECK (title <> ''),
    edition  TEXT NOT NULL DEFAULT '',
    level    TEXT CHECK (level IN ('gentle', 'standard', 'demanding')),
    role     TEXT NOT NULL DEFAULT 'alternative' CHECK (role IN ('main', 'alternative', 'problems', 'reference')),
    why      TEXT NOT NULL DEFAULT '',
    url      TEXT,
    file     TEXT,
    chosen   INTEGER NOT NULL DEFAULT 0 CHECK (chosen IN (0, 1)),
    plan     INTEGER NOT NULL DEFAULT 0 CHECK (plan IN (0, 1)),
    position INTEGER NOT NULL
);
-- A department's page, and the books it assigns with what it says of them.
CREATE TABLE source (
    id         INTEGER PRIMARY KEY,
    university TEXT NOT NULL,
    url        TEXT NOT NULL
);
CREATE TABLE cite (
    book   INTEGER NOT NULL REFERENCES book ON DELETE CASCADE,
    source INTEGER NOT NULL REFERENCES source,
    course TEXT NOT NULL DEFAULT ''
);

CREATE TABLE setting (key TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;

-- Rows of the old app that mean nothing here, word for word as JSON.
CREATE TABLE retired (source TEXT NOT NULL, row TEXT NOT NULL);
