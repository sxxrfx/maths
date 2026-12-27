-- What the first builds of this app wrote, as `sqlite3 maths.db .dump` gives it.
PRAGMA application_id = 0x4d617468;
PRAGMA user_version = 1;
BEGIN TRANSACTION;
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
INSERT INTO subject VALUES('geo','Géométrie','Author Two, Shapes',NULL,NULL,'active','main',NULL,2);
INSERT INTO subject VALUES('num','Numbers','Author One, A Book of Numbers (2nd ed.)',NULL,'t3code://threads/env/num','active','main','https://example.org/c.jpg',1);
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
    -- Labels of the sections it builds on, `proofs/5.1` for another subject's.
    needs    TEXT NOT NULL DEFAULT '',
    UNIQUE (subject, label)
);
INSERT INTO section VALUES(11,'num','1.1','Counting','1 Whole numbers',5,'done','2026-12-09','2026-12-25',1,'');
INSERT INTO section VALUES(12,'num','1.2','Adding','1 Whole numbers',9,'doing',NULL,NULL,2,'');
INSERT INTO section VALUES(13,'num','2.1','Halves, ½','2 Fractions',20,'todo',NULL,NULL,3,'');
INSERT INTO section VALUES(21,'geo','A','Points','',NULL,'todo',NULL,NULL,1,'');
INSERT INTO section VALUES(22,'geo','B','Lines','',NULL,'todo',NULL,NULL,2,'');
CREATE TABLE exercise (
    section    INTEGER NOT NULL REFERENCES section ON DELETE CASCADE,
    label      TEXT NOT NULL CHECK (label <> ''),
    difficulty TEXT NOT NULL CHECK (difficulty IN ('routine', 'medium', 'hard')),
    result     TEXT NOT NULL DEFAULT 'assigned' CHECK (result IN ('assigned', 'unaided', 'hint', 'unsolved')),
    changed_on TEXT NOT NULL,
    due_on     TEXT,
    PRIMARY KEY (section, label)
) WITHOUT ROWID;
INSERT INTO exercise VALUES(11,'1','routine','unaided','2026-12-10','2026-12-12');
INSERT INTO exercise VALUES(11,'2','hard','hint','2026-12-11',NULL);
INSERT INTO exercise VALUES(21,'1','routine','unaided','2026-12-25',NULL);
INSERT INTO exercise VALUES(21,'2','routine','assigned','2026-12-25',NULL);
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
INSERT INTO video VALUES(3,'num',12,'Adding up','https://example.org/v',12,NULL,'done','2026-12-11',1);
CREATE TABLE session (
    id       INTEGER PRIMARY KEY,
    subject  TEXT REFERENCES subject ON DELETE CASCADE,
    section  INTEGER REFERENCES section ON DELETE SET NULL,
    day      TEXT NOT NULL,
    minutes  INTEGER NOT NULL CHECK (minutes >= 0),
    kind     TEXT NOT NULL CHECK (kind IN ('study', 'tutor', 'review')),
    note     TEXT NOT NULL DEFAULT '',
    finished INTEGER NOT NULL DEFAULT 0,
    took     TEXT,
    took_at  INTEGER
);
INSERT INTO session VALUES(1,'num',NULL,'2026-12-09',50,'study','first',0,NULL,NULL);
INSERT INTO session VALUES(2,NULL,NULL,'2026-12-09',20,'review','',0,NULL,NULL);
INSERT INTO session VALUES(3,'num',11,'2026-12-25',50,'study',unistr('a\u0009b'),1,'study',0);
CREATE TABLE skill (
    subject    TEXT NOT NULL REFERENCES subject ON DELETE CASCADE,
    name       TEXT NOT NULL CHECK (name <> ''),
    level      INTEGER NOT NULL CHECK (level BETWEEN 0 AND 5),
    changed_on TEXT NOT NULL,
    PRIMARY KEY (subject, name)
) WITHOUT ROWID;
INSERT INTO skill VALUES('num','Counting on',3,'2026-12-09');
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
INSERT INTO exam VALUES(1,NULL,NULL,'Placement','diagnostic',NULL,'upcoming',NULL,NULL,0);
INSERT INTO exam VALUES(2,'num','1 Whole numbers','First check','chapter','2026-12-15','upcoming',NULL,NULL,1);
CREATE TABLE rotation (
    position INTEGER PRIMARY KEY,
    subject  TEXT NOT NULL REFERENCES subject ON DELETE CASCADE,
    kind     TEXT NOT NULL CHECK (kind IN ('study', 'tutor'))
);
INSERT INTO rotation VALUES(1,'num','study');
INSERT INTO rotation VALUES(2,'geo','study');
CREATE TABLE queue (
    position INTEGER PRIMARY KEY,
    subject  TEXT NOT NULL REFERENCES subject ON DELETE CASCADE,
    kind     TEXT NOT NULL CHECK (kind IN ('study', 'tutor'))
);
INSERT INTO queue VALUES(1,'geo','study');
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
INSERT INTO course VALUES('later','Something later',2,'geometry','','','',NULL,'next',2);
INSERT INTO course VALUES('num','Numbers',1,'algebra','Math 1','One','note','num','later',1);
CREATE TABLE reading (size INTEGER NOT NULL, list BLOB NOT NULL);
INSERT INTO reading VALUES(576,X'fd377a585a000000ff12d94103c08f02c004210116000000a1d6119ee0023f01075d003d8889865474c5b6d27d21343c8db7a204ca7286ec93218c273d3ad3ac9a0c0e8743412ae4790f67f05c385ccd16df713b9d6c4d94027043eb61976cd0d9d13d582a6410a6128136c230568201447bf44c84dbc0b4652ad8d4d2a25e645560394384634c091880c5f5ef42e9ba4b5d75fc6bbcac3e6bf9289f5ba9208bc1f30125cc8b8d8f5e04151c5e84fb00d98cf699db4dae1698b206bd20896fa1a41dfb4b242b1e5907b96759955074e3bbaded008ca4a34d9b358441d7a6820d40e8c346a01cf35888c1c2accdb9e1726cfa3d596ddf09d25cc5dead32808c68e02879847a7c673fa67998f14c030adc9639865624bd8a6c6f6c77f9ca4e0e0c24be4c83ae7147790900000000019f02c0040000f165e124a8000afc020000000000595a');
CREATE TABLE setting (key TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;
INSERT INTO setting VALUES('ease','2026-12-21');
INSERT INTO setting VALUES('pace','3010000');
CREATE TABLE retired (source TEXT NOT NULL, row TEXT NOT NULL);
INSERT INTO retired VALUES('schedule','{"weekday":1,"block":1,"subject_id":"num","kind":"study"}');
INSERT INTO retired VALUES('schedule','{"weekday":1,"block":2,"subject_id":"geo","kind":"study"}');
INSERT INTO retired VALUES('schedule','{"weekday":1,"block":3,"subject_id":null,"kind":"review"}');
INSERT INTO retired VALUES('schedule','{"weekday":3,"block":1,"subject_id":"num","kind":"tutor"}');
INSERT INTO retired VALUES('day_changes','{"day":"2026-12-14","kind":"skip","other_day":null,"note":"away"}');
INSERT INTO retired VALUES('day_blocks','{"day":"2026-12-14","block":1,"subject_id":"num","kind":"study"}');
INSERT INTO retired VALUES('block_shifts','{"day":"2026-12-16","block":1,"shift":-1}');
INSERT INTO retired VALUES('settings','{"key":"schedule.ramp","value":"2026-12-21"}');
INSERT INTO retired VALUES('settings','{"key":"other","value":"kept"}');
INSERT INTO retired VALUES('sessions','{"id":1,"block":1}');
COMMIT;
