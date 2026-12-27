-- The old app's tables (its version 6), with a small invented plan.
CREATE TABLE subjects (
    id       TEXT PRIMARY KEY,
    name     TEXT NOT NULL,
    book     TEXT NOT NULL DEFAULT '',
    role     TEXT NOT NULL CHECK (role IN ('main', 'light')),
    status   TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'queued', 'done')),
    position INTEGER NOT NULL
, cover_url TEXT, book_file TEXT, thread TEXT);
CREATE TABLE units (
    id         INTEGER PRIMARY KEY,
    subject_id TEXT NOT NULL REFERENCES subjects (id),
    label      TEXT NOT NULL,
    title      TEXT NOT NULL,
    position   INTEGER NOT NULL,
    status     TEXT NOT NULL DEFAULT 'todo' CHECK (status IN ('todo', 'doing', 'done')),
    done_on    TEXT, chapter TEXT NOT NULL DEFAULT '', page INTEGER, read_on TEXT,
    UNIQUE (subject_id, label)
);
CREATE TABLE exercises (
    id         INTEGER PRIMARY KEY,
    unit_id    INTEGER NOT NULL REFERENCES units (id),
    label      TEXT NOT NULL,
    difficulty TEXT NOT NULL CHECK (difficulty IN ('routine', 'medium', 'hard')),
    status     TEXT NOT NULL DEFAULT 'assigned'
               CHECK (status IN ('assigned', 'unaided', 'hint', 'unsolved')),
    updated_on TEXT NOT NULL, due_on TEXT,
    UNIQUE (unit_id, label)
);
CREATE TABLE videos (
    id         INTEGER PRIMARY KEY,
    subject_id TEXT NOT NULL REFERENCES subjects (id),
    unit_id    INTEGER REFERENCES units (id),
    title      TEXT NOT NULL,
    url        TEXT NOT NULL,
    minutes    INTEGER,
    position   INTEGER NOT NULL,
    status     TEXT NOT NULL DEFAULT 'todo' CHECK (status IN ('todo', 'done')),
    done_on    TEXT
, image_url TEXT);
CREATE TABLE sessions (
    id         INTEGER PRIMARY KEY,
    subject_id TEXT REFERENCES subjects (id),
    day        TEXT NOT NULL,
    block      INTEGER,
    minutes    INTEGER NOT NULL,
    kind       TEXT NOT NULL CHECK (kind IN ('study', 'tutor', 'review')),
    note       TEXT NOT NULL DEFAULT ''
);
CREATE TABLE skills (
    subject_id TEXT NOT NULL REFERENCES subjects (id),
    name       TEXT NOT NULL,
    level      INTEGER NOT NULL CHECK (level BETWEEN 0 AND 5),
    updated_on TEXT NOT NULL,
    PRIMARY KEY (subject_id, name)
);
CREATE TABLE schedule (
    weekday    INTEGER NOT NULL CHECK (weekday BETWEEN 1 AND 7),
    block      INTEGER NOT NULL CHECK (block >= 1),
    subject_id TEXT REFERENCES subjects (id),
    kind       TEXT NOT NULL CHECK (kind IN ('study', 'tutor', 'review')),
    PRIMARY KEY (weekday, block)
);
CREATE TABLE day_changes (
    day       TEXT PRIMARY KEY,
    kind      TEXT NOT NULL CHECK (kind IN ('skip', 'extra')),
    other_day TEXT,
    note      TEXT NOT NULL DEFAULT ''
);
CREATE TABLE day_blocks (
    day        TEXT NOT NULL REFERENCES day_changes (day) ON DELETE CASCADE,
    block      INTEGER NOT NULL CHECK (block >= 1),
    subject_id TEXT REFERENCES subjects (id),
    kind       TEXT NOT NULL CHECK (kind IN ('study', 'tutor', 'review')),
    PRIMARY KEY (day, block)
);
CREATE TABLE settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
CREATE TABLE courses (
    id         TEXT PRIMARY KEY,
    title      TEXT NOT NULL,
    phase      INTEGER NOT NULL CHECK (phase BETWEEN 1 AND 5),
    strand     TEXT NOT NULL,
    harvard    TEXT NOT NULL DEFAULT '',
    book       TEXT NOT NULL DEFAULT '',
    note       TEXT NOT NULL DEFAULT '',
    subject_id TEXT REFERENCES subjects (id),
    status     TEXT NOT NULL DEFAULT 'later' CHECK (status IN ('later', 'next', 'done')),
    position   INTEGER NOT NULL
);
CREATE TABLE tests (
                 id         INTEGER PRIMARY KEY,
                 subject_id TEXT REFERENCES subjects (id),
                 title      TEXT NOT NULL,
                 kind       TEXT NOT NULL
                            CHECK (kind IN ('diagnostic', 'chapter', 'review', 'tutor', 'final')),
                 due_on     TEXT,
                 status     TEXT NOT NULL DEFAULT 'upcoming'
                            CHECK (status IN ('upcoming', 'passed', 'failed')),
                 score      TEXT,
                 taken_on   TEXT,
                 chapter    TEXT,
                 auto       INTEGER NOT NULL DEFAULT 0
             );
CREATE TABLE resources (
    id        INTEGER PRIMARY KEY,
    course_id TEXT NOT NULL REFERENCES courses (id) ON DELETE CASCADE,
    kind      TEXT NOT NULL DEFAULT 'book' CHECK (kind IN ('book', 'video', 'notes', 'other')),
    author    TEXT NOT NULL DEFAULT '',
    title     TEXT NOT NULL,
    edition   TEXT NOT NULL DEFAULT '',
    level     TEXT CHECK (level IN ('gentle', 'standard', 'demanding')),
    role      TEXT NOT NULL DEFAULT 'alternative'
              CHECK (role IN ('main', 'alternative', 'problems', 'reference')),
    why       TEXT NOT NULL DEFAULT '',
    url       TEXT,
    file      TEXT,
    chosen    INTEGER NOT NULL DEFAULT 0,
    plan      INTEGER NOT NULL DEFAULT 0,
    position  INTEGER NOT NULL,
    UNIQUE (course_id, author, title)
);
CREATE TABLE resource_uses (
    resource_id INTEGER NOT NULL REFERENCES resources (id) ON DELETE CASCADE,
    university  TEXT NOT NULL,
    course      TEXT NOT NULL DEFAULT '',
    url         TEXT NOT NULL DEFAULT '',
    PRIMARY KEY (resource_id, university)
);
CREATE TABLE block_shifts (
    day   TEXT NOT NULL,
    block INTEGER NOT NULL CHECK (block >= 1),
    shift INTEGER NOT NULL CHECK (shift IN (-1, 1)),
    PRIMARY KEY (day, block)
);
PRAGMA user_version = 6;

INSERT INTO subjects (id, name, book, role, position, cover_url, book_file, thread) VALUES
    ('num', 'Numbers', 'Author One, A Book of Numbers (2nd ed.)', 'main', 1, 'https://example.org/c.jpg', NULL, 't3code://threads/env/num'),
    ('geo', 'Géométrie', 'Author Two, Shapes', 'main', 2, NULL, NULL, NULL);
INSERT INTO units (id, subject_id, label, title, position, status, done_on, chapter, page, read_on) VALUES
    (11, 'num', '1.1', 'Counting', 1, 'done', '2026-12-10', '1 Whole numbers', 5, '2026-12-09'),
    (12, 'num', '1.2', 'Adding', 2, 'doing', NULL, '1 Whole numbers', 9, NULL),
    (13, 'num', '2.1', 'Halves, ½', 3, 'todo', NULL, '2 Fractions', 20, NULL),
    (21, 'geo', 'A', 'Points', 1, 'todo', NULL, '', NULL, NULL),
    (22, 'geo', 'B', 'Lines', 2, 'todo', NULL, '', NULL, NULL);
INSERT INTO exercises (unit_id, label, difficulty, status, updated_on, due_on) VALUES
    (11, '1', 'routine', 'unaided', '2026-12-10', '2026-12-12'),
    (11, '2', 'hard', 'hint', '2026-12-11', NULL);
INSERT INTO videos VALUES (3, 'num', 12, 'Adding up', 'https://example.org/v', 12, 1, 'done', '2026-12-11', NULL);
INSERT INTO sessions VALUES
    (1, 'num', '2026-12-09', 1, 50, 'study', 'first'),
    (2, NULL, '2026-12-09', NULL, 20, 'review', '');
INSERT INTO skills VALUES ('num', 'Counting on', 3, '2026-12-09');
INSERT INTO schedule VALUES
    (1, 1, 'num', 'study'), (1, 2, 'geo', 'study'), (1, 3, NULL, 'review'), (3, 1, 'num', 'tutor');
INSERT INTO day_changes VALUES ('2026-12-14', 'skip', NULL, 'away');
INSERT INTO day_blocks VALUES ('2026-12-14', 1, 'num', 'study');
INSERT INTO block_shifts VALUES ('2026-12-16', 1, -1);
INSERT INTO settings VALUES ('schedule.ramp', '2026-12-21'), ('other', 'kept');
INSERT INTO courses VALUES
    ('num', 'Numbers', 1, 'algebra', 'Math 1', 'One', 'note', 'num', 'later', 1),
    ('later', 'Something later', 2, 'geometry', '', '', '', NULL, 'next', 2);
INSERT INTO tests VALUES
    (1, NULL, 'Placement', 'diagnostic', NULL, 'upcoming', NULL, NULL, NULL, 0),
    (2, 'num', 'First check', 'chapter', '2026-12-15', 'upcoming', NULL, NULL, NULL, 1);
INSERT INTO resources VALUES
    (7, 'num', 'book', 'One', 'A Book of Numbers', '2nd', 'gentle', 'main', 'Clear', 'https://example.org/b', NULL, 1, 1, 1),
    (8, 'later', 'notes', 'Two', 'Notes', '', NULL, 'reference', '', NULL, NULL, 0, 0, 1);
INSERT INTO resource_uses VALUES
    (7, 'Uni A', 'Math 1', 'https://example.org/a'), (8, 'Uni A', 'Math 9', 'https://example.org/a'),
    (8, 'Uni B', '', '');
