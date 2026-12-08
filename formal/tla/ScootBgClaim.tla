---------------- MODULE ScootBgClaim ----------------
\* The claim protocol in crates/scootbg/src/control/claim.rs, abstracted.
\*
\* One lock file guards one socket path. A daemon takes the lock, probes a
\* socket already at the path (a live one refuses; a stale one is replaced by
\* the atomic rename in `stage::bind`), then binds. Release removes the socket
\* first and drops the lock second, so the name never outlives the lock.
\*
\* The model is deliberately small: two daemons, no data, and a `Tamper`
\* switch for the one thing outside the code's control -- somebody deleting
\* the lock file while a daemon runs. That is the boundary the module comment
\* already names, and the second config makes the boundary visible.
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS Procs, MaxEpoch, Tamper

VARIABLES phase, lockEpoch, epoch, sock

vars == <<phase, lockEpoch, epoch, sock>>

Phases == {"down", "starting", "bound", "releasing"}
Socks  == {<<"none">>, <<"stale">>} \union {<<"live", p>> : p \in Procs}

\* A live socket has an owner; `sock` is either a tag or a pair.
LiveOwner == {p \in Procs : sock = <<"live", p>>}

TypeOK ==
  /\ phase \in [Procs -> Phases]
  /\ lockEpoch \in [Procs -> 0..MaxEpoch]
  /\ epoch \in 1..MaxEpoch
  /\ sock \in {<<"none">>, <<"stale">>} \union {<<"live", p>> : p \in Procs}

Init ==
  /\ phase = [p \in Procs |-> "down"]
  /\ lockEpoch = [p \in Procs |-> 0]
  /\ epoch = 1
  /\ sock = <<"none">>

\* The lock is the only current-inode holder: a stale inode's lock is
\* invisible to the path, which is exactly why deleting the file is a hole.
LockFree == \A q \in Procs : lockEpoch[q] # epoch

TakeLock(p) ==
  /\ phase[p] = "down"
  /\ lockEpoch[p] = 0
  /\ LockFree
  /\ lockEpoch' = [lockEpoch EXCEPT ![p] = epoch]
  /\ phase' = [phase EXCEPT ![p] = "starting"]
  /\ UNCHANGED <<epoch, sock>>

\* `clear_stale` + `stage::bind`: a live socket refuses, anything else is
\* replaced by the new listener in one rename.
Refuse(p) ==
  /\ phase[p] = "starting"
  /\ LiveOwner # {}
  /\ phase' = [phase EXCEPT ![p] = "down"]
  /\ lockEpoch' = [lockEpoch EXCEPT ![p] = 0]
  /\ UNCHANGED <<epoch, sock>>

Bind(p) ==
  /\ phase[p] = "starting"
  /\ LiveOwner = {}
  /\ phase' = [phase EXCEPT ![p] = "bound"]
  /\ sock' = <<"live", p>>
  /\ UNCHANGED <<lockEpoch, epoch>>

\* `Claim::release`: unlink the socket, then drop the lock. A new daemon can
\* only take the lock after both, so no one can bind over this daemon's file.
ReleaseSocket(p) ==
  /\ phase[p] = "bound"
  /\ sock = <<"live", p>>
  /\ sock' = <<"none">>
  /\ phase' = [phase EXCEPT ![p] = "releasing"]
  /\ UNCHANGED <<lockEpoch, epoch>>

ReleaseLock(p) ==
  /\ phase[p] = "releasing"
  /\ phase' = [phase EXCEPT ![p] = "down"]
  /\ lockEpoch' = [lockEpoch EXCEPT ![p] = 0]
  /\ UNCHANGED <<epoch, sock>>

\* A crash: the kernel drops the lock and closes the listener. The socket
\* file stays, which is the stale case `clear_stale` handles.
Crash(p) ==
  /\ phase[p] # "down"
  /\ phase' = [phase EXCEPT ![p] = "down"]
  /\ lockEpoch' = [lockEpoch EXCEPT ![p] = 0]
  /\ sock' = IF sock = <<"live", p>> THEN <<"stale">> ELSE sock
  /\ UNCHANGED epoch

\* One request reaches the daemon that owns the live socket. Nothing in the
\* model can deliver it anywhere else, which is the property being checked.
Serve(p) ==
  /\ sock = <<"live", p>>
  /\ phase[p] = "bound"
  /\ UNCHANGED <<phase, lockEpoch, epoch, sock>>

\* An external actor deletes the lock file: the path moves to a new inode,
\* while any daemon's old flock stays on the orphaned one. Gated by `Tamper`.
DeleteLock ==
  /\ Tamper
  /\ epoch < MaxEpoch
  /\ epoch' = epoch + 1
  /\ UNCHANGED <<phase, lockEpoch, sock>>

Next ==
  \/ \E p \in Procs : TakeLock(p)
  \/ \E p \in Procs : Refuse(p)
  \/ \E p \in Procs : Bind(p)
  \/ \E p \in Procs : ReleaseSocket(p)
  \/ \E p \in Procs : ReleaseLock(p)
  \/ \E p \in Procs : Crash(p)
  \/ \E p \in Procs : Serve(p)
  \/ DeleteLock

Spec == Init /\ [][Next]_vars

\* Under the intended filesystem semantics: one daemon at a time, a live
\* socket always has a live lock holder, and a stale file never has one.
OneDaemon ==
  Cardinality({p \in Procs : phase[p] # "down"}) <= 1

LiveImpliesLock ==
  \A p \in Procs : sock = <<"live", p>> => lockEpoch[p] # 0

StaleHasNoOwner ==
  sock = <<"stale">> => \A p \in Procs : phase[p] # "bound"

\* The socket never names a daemon that has released it.
LivePhase ==
  \A p \in Procs : sock = <<"live", p>> => phase[p] = "bound"

====
