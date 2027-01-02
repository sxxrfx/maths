---------------------------- MODULE MathsRecord ----------------------------
(* How maths.record is changed: by the app and by commands of several tutor
   threads at the same moment, any of which can be killed between two steps.

   A step here is one thing the code does to a file or to the lock. What a
   command works out in memory, holding the lock, is part of the step that read
   the file. Names are the code's; `SKILL.md` says which function each is.

   Numbers that the file does not have, to tell things apart here:
   `sitting` is one time of really sitting down to study, `n` is one turn. *)
EXTENDS Naturals, Sequences, FiniteSets, TLC

CONSTANTS
  Writers,    \* the app and the tutors' commands
  Order,      \* one agreed round, a sequence of courses
  Commands,   \* what the writers may ask for
  Asks,       \* how many commands each writer gives
  Kills,      \* how many times a writer is killed
  Cuts,       \* how many times the power goes

  \* What the code does. Each is TRUE for the code as it is, and FALSE for a
  \* copy that leaves it out, which has to break a promise.
  Locks,      \* lock() is taken before the file is read
  ReadsAgain, \* change() reads the file again once it has the lock
  Renames,    \* put() writes a second file and renames it
  DataFirst,  \* put() has the disk take the bytes before the new name
  Guards,     \* log() refuses a second session of a course on one day
  Names,      \* stop, discard and undo say which course they mean
  Follows,    \* first() moves the places that undo puts turns back to
  Fresh,      \* not_first() goes back only while no turn was used or given back since
  Stays,      \* start() leaves the order alone until the session is recorded
  Unused      \* replace() keeps the old file under a name not used yet

VARIABLES
  file,       \* maths.record
  temp,       \* maths.new
  copy,       \* backups/<day>.record
  kept,       \* backups/replaced-<second>.record.old
  held,       \* who has the lock on the folder
  pc, job, seen, new, asks, kills, cuts, second,
  onDisk,     \* what maths.record can be after a power cut
  \* What really happened, to compare with.
  known, undone, dropped, told, wrong, replaced

files  == <<file, temp, copy, kept, held, onDisk>>
truth  == <<known, undone, dropped, told, wrong, replaced>>
budget == <<asks, kills, cuts, second>>
vars   == <<files, pc, job, seen, new, budget, truth>>

Courses == {Order[i] : i \in 1..Len(Order)}
None    == [none |-> TRUE]
Part    == [part |-> TRUE]     \* a file that was not written to its end
NoClock == [of |-> "", sitting |-> 0]
Whole(f) == f # None /\ f # Part

--------------------------------------------------------------------------------
\* The order: src/plan.rs

Deal(r) == [i \in 1..Len(Order) |-> [of |-> Order[i], n |-> r.dealt + i, moved |-> FALSE]]
Round(r) == IF r.queue = <<>>
            THEN [r EXCEPT !.queue = Deal(r), !.dealt = @ + Len(Order)]
            ELSE r

At(queue, course) ==
  LET places == {i \in 1..Len(queue) : queue[i].of = course}
  IN  IF places = {} THEN 0 ELSE CHOOSE i \in places : \A j \in places : i <= j

Without(queue, i) == SubSeq(queue, 1, i - 1) \o SubSeq(queue, i + 1, Len(queue))
Insert(queue, i, turn) == SubSeq(queue, 1, i - 1) \o <<turn>> \o SubSeq(queue, i, Len(queue))
Min(a, b) == IF a < b THEN a ELSE b

\* take(): the turn that a session of this course uses up, if this round has one.
Take(r, course) ==
  LET round == Round(r)
      i     == At(round.queue, course)
  IN  IF i = 0 THEN [r |-> r, turn |-> None, at |-> 0]
      ELSE [r |-> [round EXCEPT !.queue = Without(@, i), !.way = IF Fresh THEN None ELSE @],
            turn |-> round.queue[i], at |-> i]

\* A turn that moves from place i to the front moves the places it passes. Those are kept in
\* the sessions, newest last, each as it was when that session took its turn.
RECURSIVE Followed(_, _, _)
Followed(sessions, last, i) ==
  IF last = 0 THEN sessions
  ELSE LET one == sessions[last]
       IN  IF one.turn = None THEN Followed(sessions, last - 1, i)
           ELSE IF one.at <= i
           THEN Followed([sessions EXCEPT ![last].at = @ + 1], last - 1, i + 1)
           ELSE Followed(sessions, last - 1, i)

\* first(): the course's nearest turn comes to the front, or a new one if there is none.
First(r, course) ==
  LET round == Round(r)
      i     == At(round.queue, course)
      from  == IF i = 0 THEN Len(round.queue) + 1 ELSE i
      turn  == IF i = 0 THEN [of |-> course, n |-> round.dealt + 1, moved |-> TRUE]
               ELSE [round.queue[i] EXCEPT !.moved = TRUE]
      queue == <<turn>> \o (IF i = 0 THEN round.queue ELSE Without(round.queue, i))
      after == IF Follows THEN Followed(r.sessions, Len(r.sessions), from) ELSE r.sessions
      moves == {k \in 1..Len(after) : after[k] # r.sessions[k]}
      way   == IF "back" \notin Commands THEN None
               ELSE IF i = 1 THEN (IF moves = {} THEN r.way ELSE None)
               ELSE [of |-> course, after |-> queue, moves |-> moves, before |-> r.queue, dealt |-> r.dealt]
  IN  [round EXCEPT !.queue = queue, !.dealt = IF i = 0 THEN @ + 1 ELSE @,
                    !.sessions = after, !.way = way]

\* moved(): the file has only the names of the turns to tell by.
OfEach(queue) == [i \in 1..Len(queue) |-> queue[i].of]
CanGoBack(r, course) ==
  /\ r.way # None /\ r.way.of = course
  /\ Fresh => OfEach(r.way.after) = OfEach(r.queue)

\* not_first(): the turns as they were, and the places that moved with them.
NotFirst(r) ==
  [r EXCEPT !.queue = r.way.before, !.dealt = r.way.dealt, !.way = None,
            !.sessions = [k \in 1..Len(@) |-> IF k \in r.way.moves THEN [@[k] EXCEPT !.at = @ - 1] ELSE @[k]]]

--------------------------------------------------------------------------------
\* The commands: write() in src/command.rs. Each gives the new record, and what it did.

No == [ok |-> FALSE]
Did(r, adds, takes) == [ok |-> TRUE, to |-> r, adds |-> adds, undoes |-> {}, drops |-> {}, takes |-> takes]

Enter(r, course, sitting) ==
  LET took == Take(r, course)
  IN  [took.r EXCEPT !.sessions = Append(@, [of |-> course, sitting |-> sitting,
                                             turn |-> took.turn, at |-> took.at])]

ByHand(course) == 100 + At([i \in 1..Len(Order) |-> [of |-> Order[i]]], course)
Has(r, course) == \E i \in 1..Len(r.sessions) : r.sessions[i].of = course

Start(r, course) ==
  LET lead   == IF r.queue = <<>> THEN Order[1] ELSE r.queue[1].of
      it     == IF course = "" THEN lead ELSE course
      placed == IF Stays \/ course = "" THEN r ELSE First(r, course)
      fresh  == Cardinality({k \in known : k < 100}) + 1
  IN  IF r.clock # NoClock THEN No
      ELSE Did([placed EXCEPT !.clock = [of |-> it, sitting |-> fresh]], {fresh}, "")

Stop(r, course) ==
  IF r.clock = NoClock \/ (Names /\ r.clock.of # course) THEN No
  ELSE Did(Enter([r EXCEPT !.clock = NoClock], r.clock.of, r.clock.sitting), {}, r.clock.of)

Discard(r, course) ==
  IF r.clock = NoClock \/ (Names /\ r.clock.of # course) THEN No
  ELSE [Did([r EXCEPT !.clock = NoClock], {}, r.clock.of) EXCEPT !.drops = {r.clock.sitting}]

\* A session of the course whose clock runs is the sitting under way. Otherwise it is one that
\* the program has not seen, or, without the guard, the one that it has.
Log(r, course) ==
  LET running == r.clock.of = course
      earlier == {r.sessions[i].sitting : i \in {j \in 1..Len(r.sessions) : r.sessions[j].of = course}}
      sitting == IF running THEN r.clock.sitting
                 ELSE IF earlier # {} THEN CHOOSE k \in earlier : TRUE
                 ELSE ByHand(course)
      quiet   == IF running THEN [r EXCEPT !.clock = NoClock] ELSE r
  IN  IF Guards /\ Has(r, course) THEN No
      ELSE Did(Enter(quiet, course, sitting), {sitting}, "")

Undo(r, course) ==
  LET last  == r.sessions[Len(r.sessions)]
      fewer == [r EXCEPT !.sessions = SubSeq(@, 1, Len(@) - 1)]
      back  == IF last.turn = None THEN fewer
               ELSE [fewer EXCEPT !.queue = Insert(@, Min(last.at, Len(@) + 1), last.turn),
                                     !.way = IF Fresh THEN None ELSE @]
  IN  IF r.sessions = <<>> \/ (Names /\ last.of # course) THEN No
      ELSE [Did(back, {}, last.of) EXCEPT !.undoes = {last.sitting}]

Work(r, c) ==
  CASE c.do = "start"   -> Start(r, c.of)
    [] c.do = "stop"    -> Stop(r, c.of)
    [] c.do = "discard" -> Discard(r, c.of)
    [] c.do = "log"     -> Log(r, c.of)
    [] c.do = "undo"    -> Undo(r, c.of)
    [] c.do = "first"   -> Did(First(r, c.of), {}, "")
    [] c.do = "back"    -> IF CanGoBack(r, c.of) THEN Did(NotFirst(r), {}, "") ELSE No
    [] c.do = "restore" -> Did(copy, {}, "")

\* Whoever asks has looked first, and means the course that they saw.
LastOf(r) == IF r.sessions = <<>> THEN "" ELSE r.sessions[Len(r.sessions)].of
Asked(r) ==
  {[do |-> "start",   of |-> course] : course \in Courses \cup {""}}
  \cup {[do |-> "log",   of |-> course] : course \in Courses}
  \cup {[do |-> "first", of |-> course] : course \in Courses}
  \cup {[do |-> "back",  of |-> course] : course \in {c \in Courses : CanGoBack(r, c)}}
  \cup (IF r.clock = NoClock THEN {} ELSE {[do |-> "stop", of |-> r.clock.of],
                                           [do |-> "discard", of |-> r.clock.of]})
  \cup (IF LastOf(r) = "" THEN {} ELSE {[do |-> "undo", of |-> LastOf(r)]})
  \cup (IF copy = None THEN {} ELSE {[do |-> "restore", of |-> ""]})

\* What the asker sees of it, to know after a kill whether to ask again.
Aim(r, c) == IF c.do = "undo" THEN Len(r.sessions)
             ELSE IF c.do \in {"stop", "discard"} THEN r.clock.sitting ELSE 0

--------------------------------------------------------------------------------
\* The steps: change(), back_up(), save() and put() in src/store.rs

\* Only a power cut asks for it.
OnDisk(now, before) == IF cuts = 0 THEN {} ELSE before \cup {now}

Init ==
  /\ kills = Kills /\ cuts = Cuts
  /\ file = [sessions |-> <<>>, queue |-> [i \in 1..Len(Order) |->
              [of |-> Order[i], n |-> i, moved |-> FALSE]], clock |-> NoClock, dealt |-> Len(Order),
             way |-> None]
  /\ temp = None /\ copy = None /\ held = None /\ onDisk = OnDisk(file, {})
  /\ kept = [s \in {} |-> None]
  /\ pc = [w \in Writers |-> "idle"]
  /\ job = [w \in Writers |-> None]
  /\ seen = [w \in Writers |-> None]
  /\ new = [w \in Writers |-> None]
  /\ asks = [w \in Writers |-> Asks] /\ second = 1
  /\ known = {} /\ undone = {} /\ dropped = {} /\ told = {} /\ wrong = FALSE /\ replaced = {}

Goes(w, to) == pc' = [pc EXCEPT ![w] = to]

\* Store::open reads the file without the lock.
Ask(w) ==
  /\ pc[w] = "idle" /\ asks[w] > 0 /\ Whole(file)
  /\ \E c \in {c \in Asked(file) : c.do \in Commands} :
       job' = [job EXCEPT ![w] = [do |-> c.do, of |-> c.of, aim |-> Aim(file, c)]]
  /\ seen' = [seen EXCEPT ![w] = IF ReadsAgain THEN None ELSE file]
  /\ asks' = [asks EXCEPT ![w] = @ - 1]
  /\ Goes(w, "waiting")
  /\ UNCHANGED <<files, new, kills, cuts, second, truth>>

\* After a kill nobody has an answer. They look, and ask again if it is not done. A start, log,
\* first or back is asked again in any case.
AskAgain(w) ==
  /\ pc[w] = "dead" /\ Whole(file)
  /\ IF Aim(file, job[w]) = job[w].aim
     THEN Goes(w, "waiting") /\ seen' = [seen EXCEPT ![w] = IF ReadsAgain THEN None ELSE file]
          /\ UNCHANGED job
     ELSE Goes(w, "idle") /\ job' = [job EXCEPT ![w] = None] /\ UNCHANGED seen
  /\ UNCHANGED <<files, new, budget, truth>>

TakeLock(w) ==
  /\ pc[w] = "waiting" /\ (Locks => held = None)
  /\ held' = IF Locks THEN w ELSE held
  /\ Goes(w, "locked")
  /\ UNCHANGED <<file, temp, copy, kept, onDisk, job, seen, new, budget, truth>>

\* lock() gives up after five seconds and says so.
GiveUp(w) ==
  /\ pc[w] = "waiting" /\ held # None
  /\ Goes(w, "idle") /\ job' = [job EXCEPT ![w] = None] /\ seen' = [seen EXCEPT ![w] = None]
  /\ UNCHANGED <<files, new, budget, truth>>

ReadAndWork(w) ==
  /\ pc[w] = "locked" /\ Whole(file)
  /\ LET before == IF ReadsAgain THEN file ELSE seen[w]
         done   == Work(before, job[w])
     IN  IF done.ok
         THEN /\ seen' = [seen EXCEPT ![w] = before]
              /\ new' = [new EXCEPT ![w] = done]
              /\ Goes(w, "worked") /\ UNCHANGED <<job, held>>
         ELSE /\ seen' = [seen EXCEPT ![w] = None]
              /\ held' = IF Locks THEN None ELSE held
              /\ job' = [job EXCEPT ![w] = None]
              /\ Goes(w, "idle") /\ UNCHANGED new
  /\ UNCHANGED <<file, temp, copy, kept, onDisk, budget, truth>>

\* back_up() on the first change of the day. replace() keeps the file under the second instead.
BackUp(w) ==
  /\ pc[w] = "worked"
  /\ IF job[w].do = "restore"
     THEN LET name == IF Unused /\ second \in DOMAIN kept THEN Cardinality(DOMAIN kept) + 10 ELSE second
          IN  kept' = [s \in DOMAIN kept \cup {name} |-> IF s = name THEN seen[w] ELSE kept[s]]
              /\ UNCHANGED copy
     ELSE copy' = (IF copy = None THEN seen[w] ELSE copy) /\ UNCHANGED kept
  /\ Goes(w, "kept")
  /\ UNCHANGED <<file, temp, held, onDisk, job, seen, new, budget, truth>>

\* put() opens maths.new and empties it. A copy that writes in place does that to the file itself.
OpenNew(w) ==
  /\ pc[w] = "kept"
  /\ IF Renames THEN temp' = Part /\ UNCHANGED <<file, onDisk>>
     ELSE file' = Part /\ onDisk' = OnDisk(Part, onDisk) /\ UNCHANGED temp
  /\ Goes(w, "opened")
  /\ UNCHANGED <<copy, kept, held, job, seen, new, budget, truth>>

Write(w) ==
  /\ pc[w] = "opened" /\ Renames
  /\ temp' = new[w].to
  /\ Goes(w, "written")
  /\ UNCHANGED <<file, copy, kept, held, onDisk, job, seen, new, budget, truth>>

Happened(w) ==
  /\ known' = known \cup new[w].adds
  /\ undone' = (undone \cup new[w].undoes) \ new[w].adds
  /\ dropped' = dropped \cup new[w].drops
  /\ wrong' = (wrong \/ (new[w].takes # "" /\ new[w].takes # job[w].of))
  /\ replaced' = IF job[w].do = "restore" THEN replaced \cup {seen[w]} ELSE replaced
  /\ UNCHANGED told

\* The new name is there at once for everyone, and on the disk some time later.
Rename(w) ==
  /\ IF Renames THEN pc[w] = "written" /\ temp # None /\ file' = temp /\ temp' = None
     ELSE pc[w] = "opened" /\ file' = new[w].to /\ UNCHANGED temp
  /\ onDisk' = OnDisk(file', IF DataFirst THEN onDisk ELSE OnDisk(Part, onDisk))
  /\ Happened(w)
  /\ Goes(w, "renamed")
  /\ UNCHANGED <<copy, kept, held, job, seen, new, budget>>

\* Without the lock another writer can have renamed maths.new first. The command says so and ends.
Lost(w) ==
  /\ pc[w] = "written" /\ temp = None
  /\ held' = (IF held = w THEN None ELSE held)
  /\ Goes(w, "idle") /\ job' = [job EXCEPT ![w] = None]
  /\ seen' = [seen EXCEPT ![w] = None] /\ new' = [new EXCEPT ![w] = None]
  /\ UNCHANGED <<file, temp, copy, kept, onDisk, budget, truth>>

\* "Recorded 40 min of Calculus."
Answer(w) ==
  /\ pc[w] = "renamed"
  /\ held' = (IF held = w THEN None ELSE held)
  /\ told' = IF job[w].do \in {"stop", "log"}
             THEN told \cup {new[w].to.sessions[Len(new[w].to.sessions)].sitting} ELSE told
  /\ Goes(w, "idle") /\ job' = [job EXCEPT ![w] = None]
  /\ seen' = [seen EXCEPT ![w] = None] /\ new' = [new EXCEPT ![w] = None]
  /\ UNCHANGED <<file, temp, copy, kept, onDisk, budget, known, undone, dropped, wrong, replaced>>

\* The files stay as they are, and macOS lets go of the lock.
Kill(w) ==
  /\ kills > 0 /\ pc[w] \notin {"idle", "dead"}
  /\ kills' = kills - 1
  /\ held' = (IF held = w THEN None ELSE held)
  /\ Goes(w, "dead")
  /\ seen' = [seen EXCEPT ![w] = None] /\ new' = [new EXCEPT ![w] = None]
  /\ UNCHANGED <<file, temp, copy, kept, onDisk, job, asks, cuts, second, truth>>

\* The barriers keep the order of what reaches the disk, not the last moment of it.
PowerCut ==
  /\ cuts > 0 /\ cuts' = cuts - 1
  /\ file' \in onDisk /\ onDisk' = {file'}
  /\ temp' \in {temp, None, Part}
  /\ held' = None
  /\ pc' = [w \in Writers |-> "idle"]
  /\ job' = [w \in Writers |-> None] /\ seen' = [w \in Writers |-> None] /\ new' = [w \in Writers |-> None]
  /\ UNCHANGED <<copy, kept, asks, kills, second, truth>>

Tick ==
  /\ "restore" \in Commands /\ second < 2 /\ second' = second + 1
  /\ UNCHANGED <<files, pc, job, seen, new, asks, kills, cuts, truth>>

Step(w) ==
  \/ Ask(w) \/ AskAgain(w) \/ TakeLock(w) \/ GiveUp(w) \/ ReadAndWork(w) \/ BackUp(w)
  \/ OpenNew(w) \/ Write(w) \/ Rename(w) \/ Lost(w) \/ Answer(w) \/ Kill(w)
Next == (\E w \in Writers : Step(w)) \/ PowerCut \/ Tick
Spec == Init /\ [][Next]_vars

--------------------------------------------------------------------------------
\* The promises

\* The power has not gone and no saved copy was put back: both take back what came later.
Quiet == cuts = Cuts /\ replaced = {}

\* Whoever reads the file finds all of it.
FileIsWhole == Whole(file)

Times(k) == Cardinality({i \in 1..Len(file.sessions) : file.sessions[i].sitting = k})
Is(it) == IF it THEN 1 ELSE 0

\* No sitting is recorded twice, also after a power cut.
NeverTwice == Whole(file) => \A i, j \in 1..Len(file.sessions) :
  file.sessions[i].sitting = file.sessions[j].sitting => i = j

\* Every sitting that was started or recorded is in one place: under way, recorded, taken back or
\* discarded.
NoneLost == (Whole(file) /\ Quiet) => \A k \in known :
  Times(k) + Is(file.clock.sitting = k) + Is(k \in undone) + Is(k \in dropped) = 1

\* What a command said it recorded is there until someone takes it back.
SaidIsSo == (Whole(file) /\ Quiet) => \A k \in told : Times(k) = 1 \/ k \in undone

\* Stop, discard and undo reach the course that was meant.
AsMeant == ~wrong

\* Every turn is waiting or was used by one session.
NoTurnLost == Whole(file) =>
  LET waiting == {file.queue[i].n : i \in 1..Len(file.queue)}
      by      == {i \in 1..Len(file.sessions) : file.sessions[i].turn # None}
      used    == {file.sessions[i].turn.n : i \in by}
  IN  /\ waiting \cup used = 1..file.dealt
      /\ Len(file.queue) + Cardinality(by) = file.dealt

\* Turns that nobody put first are in the order that was agreed.
InOrder == Whole(file) => \A i, j \in 1..Len(file.queue) :
  (i < j /\ ~file.queue[i].moved /\ ~file.queue[j].moved) => file.queue[i].n < file.queue[j].n

\* Only a `first` puts a turn in front of others. A session that is started and forgotten again
\* leaves the order as it was.
OnlyFirstMoves == (Whole(file) /\ "first" \notin Commands) =>
  \A i \in 1..Len(file.queue) : ~file.queue[i].moved

\* The first change of a day leaves a copy of the record as it was.
CopyKept == (Whole(file) /\ "restore" \notin Commands /\ file.sessions # <<>>) =>
  copy # None /\ copy.sessions = <<>>

\* A record that a restore replaced is kept beside it.
ReplacedIsKept == \A r \in replaced : \E s \in DOMAIN kept : kept[s] = r

Same == Permutations(Writers)
=============================================================================
