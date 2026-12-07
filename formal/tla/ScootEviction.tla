---------------- MODULE ScootEviction ----------------
\* The output eviction/restore protocol in crates/scoot-core/src/world:
\* `World::evict_output` -> `World::remove_output` (events.rs) and
\* `World::restore_output` (reconnect.rs), abstracted.
\*
\* When an output goes away, its non-empty workspaces are adopted by the
\* focused output, tagged with an `origin` token, and recorded in an
\* `EvictedOutput` the shell keeps keyed by connector identity. When the same
\* monitor comes back the record is handed to `restore_output`, which moves
\* back only the windows still on the workspace the adoption put them on --
\* in the same layer -- and leaves a hand move, a close, or an unrelated
\* structural shift alone. That bias is the property this model is about.
\*
\* What is modelled exactly:
\*   - the workspace list per output, its trailing empty workspace, and
\*     `Output::normalize` (drop inactive empties, keep the active one,
\*     always end in an empty);
\*   - the snapshot (non-empty workspaces only, in order) and its raw
\*     active index, which the restore clamps rather than trusts;
\*   - `adopted_at` (the block start *after* the switch's normalize),
\*     `AdopterView::BeforeBlock(distance)` and `Trailing`, and their
\*     verified-on-restore indices;
\*   - carries (window still on the *tagged* workspace at the adopted index,
\*     in the same layer), the phase-2 takes, the return count, and the
\*     origin tag/clear. The tag is read in phase 1 and cleared after it,
\*     which is the `ef88ea0c0` fix; `TagCheck = FALSE` models the pre-fix
\*     check and reproduces the hand-move/normalize counterexample;
\*   - the active index clamp on the restored output.
\*
\* What it abstracts:
\*   - columns and window order inside a workspace. A workspace is a set of
\*     tiled windows plus a set of floating windows, so a same-workspace
\*     column reorder cannot be seen. The code deliberately *does* carry
\*     such a window back; the model pins only moves that change the
\*     output, the workspace index, or the layer, which are the "by hand"
\*     moves the code promises to respect.
\*   - the session's focused window and output. Eviction may or may not
\*     switch the adopter (`switching`), and when it switches the adopted
\*     workspace is any one of the block's workspaces -- the code picks the
\*     one holding the focused window. That is an over-approximation.
\*   - floating geometry, presets, fullscreen/maximize, `unplaced`. The
\*     model never evicts the last output (`Cardinality(up) >= 2`), so no
\*     window is ever parked in `unplaced`; a record whose adopter is down
\*     therefore carries nothing, which is what the code does too.
\*   - the shell's record store: at most `MaxStash` records, each with a
\*     fresh bounded token and a fresh bounded origin. Every eviction /
\*     restore in the model consumes its record, as the shell does.
\*
\* Bounds (all in the configs, none hidden):
\*   - at most two live outputs, from three connector ids, so a monitor can
\*     be unplugged and plugged back under a new id;
\*   - at most three workspaces per output (`MaxWs`);
\*   - the configs also constrain the graph to at most two non-empty
\*     workspaces alive at once, and `Evict` only files a record for an
\*     output holding at most two non-empty ones. The live three-workspace
\*     shape is modelled; the constraint keeps TLC's graph finite and small;
\*   - one pending record (`MaxStash`), so a second unplug while one is
\*     pending and the two-origin chain are out of scope;
\*   - a small bounded set of origin and record tokens;
\*   - `TagCheck`, a knob for the pre-fix variant. The main configs set it
\*     true, i.e. the code after `ef88ea0c0`.
\* `ScootEvictionSmall.cfg` is the two-window instance that finishes in a few
\* minutes; `ScootEviction.cfg` is the three-window one.
EXTENDS Naturals, FiniteSets, Sequences, TLC

CONSTANTS Windows, Outputs, MaxWs, MaxStash, MaxTokens, MaxOrigins, TagCheck

Layers == {"tiled", "floating"}

WSValues == [tiled: SUBSET Windows, floating: SUBSET Windows, origin: 0..MaxOrigins]

Views == {<<"none", 0>>, <<"trailing", 0>>} \union {<<"before", d>> : d \in 0..MaxWs}

NilRec == [id |-> 0, snapshot |-> <<>>, active |-> 0, adopted_by |-> 0,
           adopted_at |-> 0, origin |-> 0, view |-> <<"none", 0>>]

EmptyWS == [tiled |-> {}, floating |-> {}, origin |-> 0]

Cell(S) == [tiled |-> S, floating |-> {}, origin |-> 0]

VARIABLES up, ws, active, stash, pin, open, op, returned, yanked,
          beforeOut, targetWasFresh, lastRec, lastTarget

vars == <<up, ws, active, stash, pin, open, op, returned, yanked,
          beforeOut, targetWasFresh, lastRec, lastTarget>>

\* ---------------------------------------------------------------------------
\* Sequence/workspace helpers. Indices are 0-based, like the Rust code:
\* `WsAt(s,i)` is `s.workspaces[i]`.
\* ---------------------------------------------------------------------------

WsAt(s, i) == s[i + 1]

RemoveAt(s, i) ==
  [j \in 1..Len(s)-1 |-> IF j <= i THEN s[j] ELSE s[j + 1]]

Empty(w) == w.tiled = {} /\ w.floating = {}

Wins(w, layer) == IF layer = "tiled" THEN w.tiled ELSE w.floating

SetOrigin(w, o) == [w EXCEPT !.origin = o]

StripOrigin(w) == SetOrigin(w, 0)

Tag(w, o) == IF w.origin = 0 THEN SetOrigin(w, o) ELSE w

RemoveWin(w, x) == [w EXCEPT !.tiled = @ \ {x}, !.floating = @ \ {x}]

InsertTiled(w, x) == [w EXCEPT !.tiled = @ \union {x}]

InsertFloating(w, x) == [w EXCEPT !.floating = @ \union {x}]

InsertLayer(w, x, layer) ==
  IF layer = "tiled" THEN InsertTiled(w, x) ELSE InsertFloating(w, x)

WsContent(w) == [tiled |-> w.tiled, floating |-> w.floating]

MinNat(a, b) == IF a < b THEN a ELSE b

ClearTagIn(s, o) ==
  [j \in 1..Len(s) |-> IF s[j].origin = o THEN SetOrigin(s[j], 0) ELSE s[j]]

\* `Output::normalize`: drop every empty workspace except the active one,
\* always end in exactly one empty workspace.
RECURSIVE NormAux(_, _, _, _)
NormAux(s, a, i, acc) ==
  IF i = Len(s) THEN acc
  ELSE LET w == WsAt(s, i)
           next == IF i = a
                   THEN [list |-> Append(acc.list, w), active |-> Len(acc.list)]
                   ELSE IF Empty(w) THEN acc
                   ELSE [list |-> Append(acc.list, w), active |-> acc.active]
       IN NormAux(s, a, i + 1, next)

Normalize(s, a) ==
  LET r == NormAux(s, a, 0, [list |-> <<>>, active |-> 0])
  IN IF Len(r.list) = 0
     THEN [list |-> <<EmptyWS>>, active |-> 0]
     ELSE IF ~Empty(WsAt(r.list, Len(r.list) - 1))
          THEN [list |-> Append(r.list, EmptyWS), active |-> r.active]
          ELSE r

\* `World::snapshot_output_index`: the non-empty workspaces, in order.
RECURSIVE SnapshotFrom(_, _)
SnapshotFrom(s, i) ==
  IF i = Len(s) THEN <<>>
  ELSE IF Empty(WsAt(s, i))
       THEN SnapshotFrom(s, i + 1)
       ELSE <<WsAt(s, i)>> \o SnapshotFrom(s, i + 1)

SnapshotOf(s) == SnapshotFrom(s, 0)

NonEmptyCount(s) == Cardinality({i \in 0..Len(s)-1 : ~Empty(WsAt(s, i))})

\* Where a window is: <<output, workspace index, layer>>, or
\* <<0, 0, "none">> when no live output holds it.
LocIn(s, x) ==
  LET found == { p \in up \X (0..MaxWs-1) \X Layers :
                   p[2] < Len(s[p[1]]) /\ x \in Wins(WsAt(s[p[1]], p[2]), p[3]) }
  IN IF found = {} THEN <<0, 0, "none">> ELSE CHOOSE p \in found : TRUE

OutOf(s, x) == (LocIn(s, x))[1]

\* The windows a record's snapshot would carry home.
SnapshotWindows(R) ==
  { x \in Windows :
      \E k \in 1..Len(R.snapshot) :
        x \in R.snapshot[k].tiled \union R.snapshot[k].floating }

\* Does the workspace at the adopted index still carry the record's origin
\* tag? `restore_output`'s phase 1 requires it (`still_adopted`), because a
\* hand move into the trailing empty followed by a normalize can put that
\* window on the adopted index in a *different* workspace object. The tag
\* is the adoption association; an index alone aliases.
StillAdopted(R, k) ==
  R.origin = 0 \/
  (R.adopted_at + k < Len(ws[R.adopted_by])
   /\ WsAt(ws[R.adopted_by], R.adopted_at + k).origin = R.origin)

\* Is `x` on the adopted *workspace object* it was carried into: the tagged
\* workspace at its snapshot ordinal, in the snapshot's layer? This is
\* deliberately identity by tag, not by index: a hand move into the trailing
\* empty followed by a normalize can put the window on the adopted index in
\* an untagged workspace, and that is still "off" the adopted workspace.
AtAdoptedPlaceIn(s, R, x) ==
  /\ R.adopted_by # 0
  /\ \E k \in 1..Len(R.snapshot) :
       R.adopted_at + (k - 1) < Len(s[R.adopted_by])
       /\ (R.origin = 0
           \/ WsAt(s[R.adopted_by], R.adopted_at + (k - 1)).origin = R.origin)
       /\ ( (x \in R.snapshot[k].tiled
             /\ (LocIn(s, x))[1] = R.adopted_by
             /\ (LocIn(s, x))[2] = R.adopted_at + (k - 1)
             /\ (LocIn(s, x))[3] = "tiled")
            \/ (x \in R.snapshot[k].floating
                /\ (LocIn(s, x))[1] = R.adopted_by
                /\ (LocIn(s, x))[2] = R.adopted_at + (k - 1)
                /\ (LocIn(s, x))[3] = "floating") )

\* Pin a window to each pending record while the window is off the adopted
\* workspace object: a restore of that record must leave it where the user
\* put it. A move that leaves the index but not the tagged workspace (the
\* pre-fix alias) stays pinned; a float-and-unfloat round trip ends back on
\* the tagged workspace and is not a move off it.
PinsFor(s, x) ==
  {<<x, stash[i].id>> :
     i \in {j \in 1..Len(stash) :
             x \in SnapshotWindows(stash[j])
             /\ ~AtAdoptedPlaceIn(s, stash[j], x)}}

HasToken(t) == \E i \in 1..Len(stash) : stash[i].id = t

RecOf(t) == CHOOSE r \in {stash[i] : i \in 1..Len(stash)} : r.id = t

PinAlive(s, p) == HasToken(p[2]) /\ ~AtAdoptedPlaceIn(s, RecOf(p[2]), p[1])

PinsAlive(s) == {p \in pin : PinAlive(s, p)}

PinsAliveExcept(s, t) == {p \in pin : p[2] # t /\ PinAlive(s, p)}

PinsAfter(s, x) == PinsAlive(s) \union PinsFor(s, x)

UsedOrigins ==
  UNION {{WsAt(ws[o], i).origin : i \in 0..Len(ws[o])-1} : o \in Outputs} \ {0}

UsedTokens ==
  {stash[i].id : i \in 1..Len(stash)} \union {p[2] : p \in pin}

FreshOrigin == CHOOSE x \in (1..MaxOrigins) \ UsedOrigins : TRUE

FreshToken == CHOOSE t \in (1..MaxTokens) \ UsedTokens : TRUE

\* ---------------------------------------------------------------------------
\* Eviction: `World::remove_output`.
\* ---------------------------------------------------------------------------

\* The state after the adopt and, when the session was on the removed
\* output, the switch. Returns the adapter's new list/active and the record.
EvictCompute(o, t, switching, ordinal) ==
  LET live == SnapshotOf(ws[o])
      count == Len(live)
      origin == IF count = 0 THEN 0 ELSE FreshOrigin
      at == Len(ws[t]) - 1
      b == active[t]
      bEmpty == Empty(WsAt(ws[t], b))
      block == [k \in 1..count |-> Tag(live[k], origin)]
      adoptedRaw == SubSeq(ws[t], 1, at) \o block \o SubSeq(ws[t], at + 1, Len(ws[t]))
      act1 == IF b >= at THEN b + count ELSE b
      norm1 == Normalize(adoptedRaw, act1)
      dropped == IF switching /\ b < at /\ bEmpty THEN 1 ELSE 0
      adoptedAt == at - dropped
      view == IF ~switching THEN <<"none", 0>>
              ELSE IF b = at THEN <<"trailing", 0>>
              ELSE IF bEmpty THEN <<"none", 0>>
              ELSE <<"before", at - b>>
      act2 == IF switching THEN at + ordinal ELSE norm1.active
      norm2 == IF switching THEN Normalize(norm1.list, act2) ELSE norm1
      rec == [id |-> FreshToken,
              snapshot |-> [k \in 1..count |-> StripOrigin(live[k])],
              active |-> active[o],
              adopted_by |-> t,
              adopted_at |-> adoptedAt,
              origin |-> origin,
              view |-> view]
  IN [adopterList |-> norm2.list, adopterActive |-> norm2.active, record |-> rec]

Evict(o, t, switching, ordinal) ==
  /\ o \in up
  /\ Cardinality(up) >= 2
  /\ t \in up \ {o}
  /\ Len(stash) < MaxStash
  \* Bound: an output holding three separate workspaces is not evicted, so a
  \* record's snapshot has at most two workspaces. The live three-workspace
  \* layout is still modelled; only that eviction is out of scope.
  /\ NonEmptyCount(ws[o]) <= 2
  /\ NonEmptyCount(ws[o]) = 0 \/ (1..MaxOrigins) \ UsedOrigins # {}
  /\ (1..MaxTokens) \ UsedTokens # {}
  /\ LET pre == EvictCompute(o, t, switching, ordinal)
         count == NonEmptyCount(ws[o])
     IN /\ switching => (count > 0 /\ ordinal \in 0..count-1)
        /\ Len(pre.adopterList) <= MaxWs
        /\ up' = up \ {o}
        /\ ws' = [ws EXCEPT ![t] = pre.adopterList, ![o] = <<EmptyWS>>]
        /\ active' = [active EXCEPT ![t] = pre.adopterActive, ![o] = 0]
        /\ stash' = Append(stash, pre.record)
        /\ op' = "evict"
        /\ lastRec' = pre.record
        /\ lastTarget' = t
        /\ pin' = PinsAlive(ws')
        /\ beforeOut' = [y \in Windows |-> OutOf(ws', y)]
        /\ targetWasFresh' = FALSE
        /\ UNCHANGED <<open, returned, yanked>>

\* ---------------------------------------------------------------------------
\* Restore: `World::restore_output`.
\* ---------------------------------------------------------------------------

\* The window is still where the adoption put it: on the adopter, on the
\* adopted workspace ordinal `k`, in the same layer.
EligibleIn(R, a, k, x, layer) ==
  a # 0
  /\ (TagCheck => StillAdopted(R, k))
  /\ LET loc == LocIn(ws, x)
     IN loc[1] = a /\ loc[2] = R.adopted_at + k /\ loc[3] = layer

CarriedTiled(R, a, k) ==
  {x \in R.snapshot[k+1].tiled : EligibleIn(R, a, k, x, "tiled")}

CarriedFloating(R, a, k) ==
  {x \in R.snapshot[k+1].floating : EligibleIn(R, a, k, x, "floating")}

CarriedSet(R, a) ==
  { x \in Windows :
      \E k \in 1..Len(R.snapshot) :
        (x \in R.snapshot[k].tiled /\ EligibleIn(R, a, k - 1, x, "tiled"))
        \/ (x \in R.snapshot[k].floating /\ EligibleIn(R, a, k - 1, x, "floating")) }

\* Phase 1/3: rebuild the snapshot workspaces from the kept windows, in
\* snapshot order, dropping a workspace that kept none. `k` counts every
\* snapshot workspace, kept or not -- the same ordinal `rebuilt.len()` uses.
RECURSIVE Rebuilt(_, _, _)
Rebuilt(R, a, k) ==
  IF k = Len(R.snapshot) THEN <<>>
  ELSE LET w == [tiled |-> CarriedTiled(R, a, k),
                 floating |-> CarriedFloating(R, a, k),
                 origin |-> 0]
           rest == Rebuilt(R, a, k + 1)
       IN IF Empty(w) THEN rest ELSE <<w>> \o rest

\* Phase 2: take the carried windows off the adopter's adopted workspaces.
RemoveCarried(R, a, s) ==
  [j \in 1..Len(s) |->
     LET k == j - 1 - R.adopted_at
     IN IF k >= 0 /\ k < Len(R.snapshot)
        THEN [s[j] EXCEPT
                !.tiled = @ \ CarriedTiled(R, a, k),
                !.floating = @ \ CarriedFloating(R, a, k)]
        ELSE s[j]]

Restore(target, r) ==
  /\ r \in 1..Len(stash)
  /\ LET R == stash[r]
         snapCount == Len(R.snapshot)
         known == target \in up
         a == IF R.adopted_by \in up THEN R.adopted_by ELSE 0
         liveAdopter == a # 0
         noop == snapCount = 0 \/ ~known \/ R.adopted_by = target
     IN IF noop
        THEN /\ ws' = ws
             /\ active' = active
             /\ pin' = PinsAliveExcept(ws, R.id)
             /\ stash' = RemoveAt(stash, r - 1)
             /\ returned' = 0
             /\ yanked' = {}
             /\ op' = "restore"
             /\ lastRec' = R
             /\ lastTarget' = target
             /\ beforeOut' = [y \in Windows |-> OutOf(ws, y)]
             /\ targetWasFresh' = (Len(ws[target]) = 1)
               /\ UNCHANGED <<up, open>>
        ELSE \* Phase 1 (`CarriedSet`/`Rebuilt`) reads the tags from `ws`,
             \* before `cleared` below: the origin is cleared after the carry
             \* decision, as `ef88ea0c0` made it.
             LET cleared == IF liveAdopter /\ R.origin # 0
                            THEN [o \in Outputs |->
                                    IF o = a THEN ClearTagIn(ws[o], R.origin) ELSE ws[o]]
                            ELSE ws
                 restored == Rebuilt(R, a, 0)
                 rlen == Len(restored)
                 carried == CarriedSet(R, a)
                 oldT == cleared[target]
                 atT == Len(oldT) - 1
                 spliced == SubSeq(oldT, 1, atT) \o restored
                            \o SubSeq(oldT, atT + 1, Len(oldT))
                 tnorm == Normalize(spliced, MinNat(R.active, Len(spliced) - 1))
                 sadt == IF liveAdopter THEN RemoveCarried(R, a, cleared[a]) ELSE <<>>
                 anorm0 == IF liveAdopter
                           THEN Normalize(sadt, active[a])
                           ELSE [list |-> <<>>, active |-> 0]
                 returnAdopter == liveAdopter /\ R.view[1] # "none"
                                  /\ R.adopted_at <= active[a]
                                  /\ active[a] < R.adopted_at + Len(R.snapshot)
                 indexOk == R.view[1] = "trailing" \/ R.view[2] <= R.adopted_at
                 rawIndex == IF R.view[2] <= R.adopted_at
                             THEN R.adopted_at - R.view[2]
                             ELSE 0
                 index == IF R.view[1] = "trailing"
                          THEN Len(anorm0.list) - 1
                          ELSE rawIndex
                 verified == returnAdopter /\ indexOk
                             /\ index >= 0
                             /\ index < Len(anorm0.list)
                             /\ (R.view[1] = "trailing" \/ index < R.adopted_at)
                 anorm == IF verified THEN Normalize(anorm0.list, index) ELSE anorm0
                 newWs == [o \in Outputs |->
                             IF o = target THEN tnorm.list
                             ELSE IF liveAdopter /\ o = a THEN anorm.list
                             ELSE cleared[o]]
                 newActive == [o \in Outputs |->
                                 IF o = target THEN tnorm.active
                                 ELSE IF liveAdopter /\ o = a THEN anorm.active
                                 ELSE active[o]]
                 yankedNow == {x \in carried :
                                 <<x, R.id>> \in pin
                                 /\ LocIn(ws, x) # LocIn(newWs, x)}
             IN IF rlen = 0
                \* Carries empty: the code still clears the origin, then
                \* returns before any normalize.
                THEN /\ ws' = cleared
                     /\ active' = active
                     /\ pin' = PinsAliveExcept(cleared, R.id)
                     /\ stash' = RemoveAt(stash, r - 1)
                     /\ returned' = 0
                     /\ yanked' = {}
                     /\ op' = "restore"
                     /\ lastRec' = R
                     /\ lastTarget' = target
                     /\ beforeOut' = [y \in Windows |-> OutOf(ws, y)]
                     /\ targetWasFresh' = (Len(ws[target]) = 1)
                       /\ UNCHANGED <<up, open>>
                ELSE /\ Len(tnorm.list) <= MaxWs
                     /\ ws' = newWs
                     /\ active' = newActive
                     /\ pin' = PinsAliveExcept(newWs, R.id)
                     /\ stash' = RemoveAt(stash, r - 1)
                     /\ returned' = Cardinality(carried)
                     /\ yanked' = yankedNow
                     /\ op' = "restore"
                     /\ lastRec' = R
                     /\ lastTarget' = target
                     /\ beforeOut' = [y \in Windows |-> OutOf(ws, y)]
                     /\ targetWasFresh' = (Len(ws[target]) = 1)
                       /\ UNCHANGED <<up, open>>

\* ---------------------------------------------------------------------------
\* The rest of the protocol: output add, hand moves, float/unfloat, close,
\* and switching the adopter's active workspace.
\* ---------------------------------------------------------------------------

AddOutput(o) ==
  /\ o \notin up
  /\ Cardinality(up) < 2
  /\ up' = up \union {o}
  /\ ws' = [ws EXCEPT ![o] = <<EmptyWS>>]
  /\ active' = [active EXCEPT ![o] = 0]
  /\ op' = "add"
  /\ beforeOut' = [y \in Windows |-> OutOf(ws', y)]
  /\ targetWasFresh' = FALSE
  /\ lastRec' = NilRec
  /\ lastTarget' = 0
  /\ UNCHANGED <<pin, stash, open, returned, yanked>>

\* `Action::MoveWindowToWorkspaceIndex`: take within the same output,
\* insert right of the focused column at `k2`, follow it there, normalize.
HandMoveWithin(x, k2) ==
  /\ x \in open
  /\ LET loc == LocIn(ws, x)
         o == loc[1]
         srcK == loc[2]
     IN /\ o # 0
        /\ k2 < Len(ws[o])
        /\ k2 # active[o]
        /\ ~(srcK = k2 /\ loc[3] = "tiled")
        /\ LET removed == [j \in 1..Len(ws[o]) |->
                             IF j = srcK + 1 THEN RemoveWin(ws[o][j], x) ELSE ws[o][j]]
               mid == [j \in 1..Len(removed) |->
                        IF j = k2 + 1 THEN InsertLayer(removed[j], x, loc[3]) ELSE removed[j]]
               norm == Normalize(mid, k2)
           IN /\ Len(norm.list) <= MaxWs
              /\ ws' = [ws EXCEPT ![o] = norm.list]
              /\ active' = [active EXCEPT ![o] = norm.active]
              /\ pin' = PinsAfter(ws', x)
              /\ op' = "move"
              /\ beforeOut' = [y \in Windows |-> OutOf(ws', y)]
              /\ targetWasFresh' = FALSE
              /\ lastRec' = NilRec
              /\ lastTarget' = 0
  /\ UNCHANGED <<up, stash, open, returned, yanked>>

\* `Action::MoveFocusedWindowToOutput`: take off the source (which
\* normalizes at once) and insert into the destination's active workspace.
HandMoveOutput(x, o2) ==
  /\ x \in open
  /\ o2 \in up
  /\ LET loc == LocIn(ws, x)
         srcO == loc[1]
         srcK == loc[2]
     IN /\ srcO # 0
        /\ o2 # srcO
        /\ LET removed == [j \in 1..Len(ws[srcO]) |->
                             IF j = srcK + 1 THEN RemoveWin(ws[srcO][j], x) ELSE ws[srcO][j]]
               srcNorm == Normalize(removed, active[srcO])
               k2 == active[o2]
               inserted == [j \in 1..Len(ws[o2]) |->
                             IF j = k2 + 1 THEN InsertLayer(ws[o2][j], x, loc[3]) ELSE ws[o2][j]]
               dstNorm == Normalize(inserted, k2)
           IN /\ Len(srcNorm.list) <= MaxWs
              /\ Len(dstNorm.list) <= MaxWs
              /\ ws' = [ws EXCEPT ![srcO] = srcNorm.list, ![o2] = dstNorm.list]
              /\ active' = [active EXCEPT ![srcO] = srcNorm.active, ![o2] = dstNorm.active]
              /\ pin' = PinsAfter(ws', x)
              /\ op' = "move"
              /\ beforeOut' = [y \in Windows |-> OutOf(ws', y)]
              /\ targetWasFresh' = FALSE
              /\ lastRec' = NilRec
              /\ lastTarget' = 0
  /\ UNCHANGED <<up, stash, open, returned, yanked>>

\* `Action::SetFloating`: within the same workspace, move between the strip
\* and the floating layer. The restore refuses a layer change by hand.
HandFloat(x) ==
  /\ x \in open
  /\ LET loc == LocIn(ws, x)
         o == loc[1]
         k == loc[2]
     IN /\ o # 0
        /\ LET w == WsAt(ws[o], k)
               flipped == IF x \in w.tiled
                          THEN [w EXCEPT !.tiled = @ \ {x}, !.floating = @ \union {x}]
                          ELSE [w EXCEPT !.floating = @ \ {x}, !.tiled = @ \union {x}]
           IN /\ ws' = [ws EXCEPT ![o] = [j \in 1..Len(ws[o]) |->
                                            IF j = k + 1 THEN flipped ELSE ws[o][j]]]
              /\ pin' = PinsAfter(ws', x)
              /\ op' = "float"
              /\ beforeOut' = [y \in Windows |-> OutOf(ws', y)]
              /\ targetWasFresh' = FALSE
              /\ lastRec' = NilRec
              /\ lastTarget' = 0
              /\ UNCHANGED <<up, active, stash, open, returned, yanked>>

\* `World::close_window`: forget the window, take it out, normalize; a
\* workspace left empty while active stays as the allowed active empty.
Close(x) ==
  /\ x \in open
  /\ LET loc == LocIn(ws, x)
         o == loc[1]
         k == loc[2]
     IN /\ o # 0
        /\ LET removed == [j \in 1..Len(ws[o]) |->
                             IF j = k + 1 THEN RemoveWin(ws[o][j], x) ELSE ws[o][j]]
               norm == Normalize(removed, active[o])
           IN /\ ws' = [ws EXCEPT ![o] = norm.list]
              /\ active' = [active EXCEPT ![o] = norm.active]
              /\ open' = open \ {x}
              /\ op' = "close"
              /\ pin' = PinsAlive(ws')
              /\ beforeOut' = [y \in Windows |-> OutOf(ws', y)]
              /\ targetWasFresh' = FALSE
              /\ lastRec' = NilRec
              /\ lastTarget' = 0
              /\ UNCHANGED <<up, stash, returned, yanked>>

\* `Output::focus_workspace_index`: activate, then normalize. This is the
\* user switching the adopter elsewhere after an adoption; it renumbers the
\* list the restore's `adopted_at` was measured against.
SwitchActive(o, k) ==
  /\ o \in up
  /\ k < Len(ws[o])
  /\ LET norm == Normalize(ws[o], k)
     IN /\ ws' = [ws EXCEPT ![o] = norm.list]
        /\ active' = [active EXCEPT ![o] = norm.active]
        /\ op' = "switch"
        /\ pin' = PinsAlive(ws')
        /\ beforeOut' = [y \in Windows |-> OutOf(ws', y)]
        /\ targetWasFresh' = FALSE
        /\ lastRec' = NilRec
        /\ lastTarget' = 0
        /\ UNCHANGED <<up, stash, open, returned, yanked>>

Next ==
  \/ \E o \in Outputs : AddOutput(o)
  \/ \E o \in Outputs, t \in Outputs, switching \in BOOLEAN, k \in 0..MaxWs-1 :
       Evict(o, t, switching, k)
  \/ \E target \in Outputs, r \in 1..MaxStash : Restore(target, r)
  \/ \E x \in Windows, k \in 0..MaxWs-1 : HandMoveWithin(x, k)
  \/ \E x \in Windows, o \in Outputs : HandMoveOutput(x, o)
  \/ \E x \in Windows : HandFloat(x)
  \/ \E x \in Windows : Close(x)
  \/ \E o \in Outputs, k \in 0..MaxWs-1 : SwitchActive(o, k)

LastWin == CHOOSE m \in Windows : \A x \in Windows : x <= m

FirstWins == Windows \ {LastWin}

Init ==
  /\ up = {1, 2}
  /\ ws = [o \in Outputs |->
             IF o = 1 THEN <<Cell(FirstWins), EmptyWS>>
             ELSE IF o = 2 THEN <<Cell({LastWin}), EmptyWS>>
             ELSE <<EmptyWS>>]
  /\ active = [o \in Outputs |-> 0]
  /\ stash = <<>>
  /\ pin = {}
  /\ open = Windows
  /\ op = "init"
  /\ returned = 0
  /\ yanked = {}
  /\ beforeOut = [y \in Windows |-> 0]
  /\ targetWasFresh = FALSE
  /\ lastRec = NilRec
  /\ lastTarget = 0

Spec == Init /\ [][Next]_vars

\* ---------------------------------------------------------------------------
\* Invariants
\* ---------------------------------------------------------------------------

RecOK(r) ==
  /\ r.id \in 0..MaxTokens
  /\ Len(r.snapshot) <= MaxWs
  /\ \A i \in 1..Len(r.snapshot) : r.snapshot[i] \in WSValues
  /\ r.active \in 0..MaxWs
  /\ r.adopted_by \in {0} \union Outputs
  /\ r.adopted_at \in 0..MaxWs
  /\ r.origin \in 0..MaxOrigins
  /\ r.view \in Views

TypeOK ==
  /\ up \subseteq Outputs
  /\ Cardinality(up) <= 2
  /\ \A o \in Outputs : Len(ws[o]) \in 1..MaxWs
  /\ \A o \in Outputs :
       \A i \in 0..Len(ws[o])-1 : WsAt(ws[o], i) \in WSValues
  /\ \A o \in Outputs : active[o] \in 0..MaxWs-1
  /\ Len(stash) <= MaxStash
  /\ \A i \in 1..Len(stash) : RecOK(stash[i])
  /\ pin \subseteq Windows \X (1..MaxTokens)
  /\ open \subseteq Windows
  /\ op \in {"init", "add", "evict", "restore", "move", "float", "close", "switch"}
  /\ returned \in 0..Cardinality(Windows)
  /\ yanked \subseteq Windows
  /\ beforeOut \in [Windows -> {0} \union Outputs]
  /\ targetWasFresh \in BOOLEAN
  /\ RecOK(lastRec)
  /\ lastTarget \in {0} \union Outputs

ActiveInRange ==
  \A o \in up : active[o] < Len(ws[o])

LastEmpty ==
  \A o \in up : Empty(WsAt(ws[o], Len(ws[o]) - 1))

EmptyOnlyActiveOrLast ==
  \A o \in up : \A i \in 0..Len(ws[o])-1 :
    Empty(WsAt(ws[o], i)) => i = active[o] \/ i = Len(ws[o]) - 1

PlacedSet(s) ==
  { x \in Windows :
      \E o \in up : \E i \in 0..Len(s[o])-1 :
        x \in WsAt(s[o], i).tiled \union WsAt(s[o], i).floating }

EveryOpenWindowPlaced ==
  PlacedSet(ws) = open

NoDuplicates ==
  \A x \in Windows :
    Cardinality({ p \in up \X (0..MaxWs-1) \X Layers :
                    p[2] < Len(ws[p[1]]) /\ x \in Wins(WsAt(ws[p[1]], p[2]), p[3]) }) <= 1

\* A window pinned by a hand move after its record was filed is never moved
\* by a restore of that record.
NoYank == yanked = {}

RestoreOntoAdopterNoop ==
  op = "restore"
  /\ Len(lastRec.snapshot) > 0
  /\ lastTarget \in up
  /\ lastRec.adopted_by = lastTarget
  => \A x \in Windows : OutOf(ws, x) = beforeOut[x]

UnknownTargetNoop ==
  op = "restore"
  /\ Len(lastRec.snapshot) > 0
  /\ lastTarget \notin up
  => \A x \in Windows : OutOf(ws, x) = beforeOut[x]

\* A restore only ever places a window on its target output.
RestoredOnTarget ==
  op = "restore"
  => \A x \in Windows :
       OutOf(ws, x) # beforeOut[x] => OutOf(ws, x) = lastTarget

\* The returned count is the number of open windows that really changed
\* output. Locations that only shifted workspace index because normalize
\* dropped an empty workspace are not moves.
RestoreCountHonest ==
  op = "restore"
  => returned = Cardinality({x \in Windows : OutOf(ws, x) # beforeOut[x]})

\* A restore ends the association even when it carries nothing.
OriginCleared ==
  op = "restore"
  /\ Len(lastRec.snapshot) > 0
  /\ lastTarget \in up
  /\ lastRec.adopted_by \in up
  /\ lastRec.adopted_by # lastTarget
  /\ lastRec.origin # 0
  => \A i \in 0..Len(ws[lastRec.adopted_by])-1 :
       WsAt(ws[lastRec.adopted_by], i).origin # lastRec.origin

\* The snapshot's raw active index, clamped to the spliced list and then
\* normalized. Checked on a freshly added target, where the list starts as
\* one empty workspace.
RestoreActiveClamped ==
  op = "restore"
  /\ returned > 0
  /\ targetWasFresh
  => active[lastTarget] = MinNat(lastRec.active, Len(ws[lastTarget]) - 1)

EvictedAtInRange ==
  op = "evict"
  /\ lastRec.adopted_by # 0
  => lastRec.adopted_at < Len(ws[lastRec.adopted_by])

EvictedBlockPlaced ==
  op = "evict"
  /\ Len(lastRec.snapshot) > 0
  => /\ lastRec.adopted_at + Len(lastRec.snapshot) <= Len(ws[lastRec.adopted_by])
     /\ \A k \in 1..Len(lastRec.snapshot) :
          WsContent(WsAt(ws[lastRec.adopted_by], lastRec.adopted_at + (k - 1)))
            = WsContent(lastRec.snapshot[k])

EvictedBlockTagged ==
  op = "evict"
  /\ lastRec.origin # 0
  => \A k \in 1..Len(lastRec.snapshot) :
       WsAt(ws[lastRec.adopted_by], lastRec.adopted_at + (k - 1)).origin # 0

EvictEmptyRecordUntagged ==
  op = "evict"
  => (Len(lastRec.snapshot) = 0 <=> lastRec.origin = 0)

\* Config bound, not an invariant of the code: the configs that finish keep
\* at most this many non-empty workspaces alive at once. See the .cfg.
LiveNonEmpty ==
  Cardinality({ p \in up \X (0..MaxWs-1) :
                  p[2] < Len(ws[p[1]]) /\ ~Empty(WsAt(ws[p[1]], p[2])) })

TwoLiveWorkspaces == LiveNonEmpty <= 2

=============================================================================
