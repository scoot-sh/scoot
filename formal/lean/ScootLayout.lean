/-
  Formal model of the arithmetic in `crates/scoot-core/src/layout.rs`.

  This file proves the contract of the *water-filling* formulation of
  `distribute`: the version the optimised implementation computes (one pass to
  find the level, one pass to hand out the remainder, no per-call scratch
  vectors). It is unbounded in the number of entries, unlike the Kani
  harnesses, which are bounded but run on the real Rust source.

  Nothing here is imported by the crates; it is evidence, not a dependency.
-/

namespace ScootLayout

/-! ## Small list helpers -/

def isum : List Int → Int
  | [] => 0
  | x :: xs => x + isum xs

@[simp] theorem isum_nil : isum [] = 0 := rfl

@[simp] theorem isum_cons (x : Int) (xs : List Int) : isum (x :: xs) = x + isum xs := rfl

/-! ## The clamp the layout applies to a minimum -/

/-- `i32::clamp(m, 1, cap)` in unbounded arithmetic. -/
def clampMin (m lo hi : Int) : Int := min (max m lo) hi

/-- The cap `distribute` puts on a minimum: leave one pixel for every other
    entry. -/
def cap (total : Int) (n : Nat) : Int := max (total - (Int.ofNat n - 1)) 1

def clamped (total : Int) (mins : List Int) : List Int :=
  mins.map (fun m => clampMin m 1 (cap total mins.length))

theorem clamped_length (total : Int) (mins : List Int) :
    (clamped total mins).length = mins.length := by
  simp [clamped]

theorem cap_ge_one (total : Int) (n : Nat) : 1 ≤ cap total n := by
  simp only [cap]
  exact Int.le_max_right _ _

theorem clampMin_ge_one (m hi : Int) (hhi : 1 ≤ hi) : 1 ≤ clampMin m 1 hi := by
  simp only [clampMin]
  exact Int.le_min.mpr ⟨Int.le_max_right m 1, hhi⟩

theorem clamped_entry_ge_one (total : Int) (mins : List Int) :
    ∀ m ∈ clamped total mins, 1 ≤ m := by
  intro m hm
  simp only [clamped, List.mem_map] at hm
  rcases hm with ⟨x, _, rfl⟩
  exact clampMin_ge_one x _ (cap_ge_one total mins.length)

/-! ## The water level -/

/-- How much `total` the entries take if every entry is raised to at least
    `L`. -/
def levelSum (mins : List Int) (L : Int) : Int :=
  isum (mins.map (fun m => max m L))

/-- How many entries are at or below `L`, and so gain one pixel from
    `L` to `L + 1`. -/
def countAtMost (mins : List Int) (L : Int) : Nat :=
  (mins.filter (fun m => decide (m ≤ L))).length

@[simp] theorem ofNat_succ (n : Nat) : Int.ofNat (n + 1) = Int.ofNat n + 1 := rfl

@[simp] theorem ofNat_one_add (n : Nat) : Int.ofNat (1 + n) = 1 + Int.ofNat n := by
  rw [Nat.add_comm 1 n, ofNat_succ]
  omega

theorem levelSum_succ (mins : List Int) (L : Int) :
    levelSum mins (L + 1) = levelSum mins L + Int.ofNat (countAtMost mins L) := by
  induction mins with
  | nil => simp [levelSum, countAtMost]
  | cons m ms ih =>
      change max m (L + 1) + levelSum ms (L + 1) =
        max m L + levelSum ms L + Int.ofNat (countAtMost (m :: ms) L)
      rw [ih]
      by_cases h : m ≤ L
      · have h1 : m ≤ L + 1 := by omega
        rw [Int.max_eq_right h, Int.max_eq_right h1]
        simp [countAtMost, h]
        omega
      · have h2 : L ≤ m := Int.le_of_lt (Int.not_le.mp h)
        have h3 : L + 1 ≤ m := by omega
        rw [Int.max_eq_left h2, Int.max_eq_left h3]
        simp [countAtMost, h]
        ac_rfl

/-- The greatest `L ≤ bound` for which `f L` holds (0 when none does). -/
def greatestLe (f : Nat → Bool) : Nat → Nat
  | 0 => if f 0 then 0 else 0
  | n + 1 => if f (n + 1) then n + 1 else greatestLe f n

theorem greatestLe_spec (f : Nat → Bool) (bound : Nat) :
    (f (greatestLe f bound) = true ∨ ∀ k ≤ bound, f k = false) := by
  induction bound with
  | zero =>
      unfold greatestLe
      split <;> simp_all
  | succ n ih =>
      unfold greatestLe
      split
      · rename_i h
        left; exact h
      · rename_i h
        rcases ih with h1 | h2
        · left; exact h1
        · right
          intro k hk
          by_cases hk' : k = n + 1
          · subst hk'; simpa using h
          · exact h2 k (by omega)

theorem greatestLe_le (f : Nat → Bool) (bound : Nat) : greatestLe f bound ≤ bound := by
  induction bound with
  | zero => simp [greatestLe]
  | succ n ih =>
      unfold greatestLe
      split <;> omega

theorem greatestLe_greatest (f : Nat → Bool) (bound : Nat) :
    ∀ k, greatestLe f bound < k → k ≤ bound → f k = false := by
  induction bound with
  | zero =>
      intro k hlt _; omega
  | succ n ih =>
      intro k hlt hk
      unfold greatestLe at hlt
      split at hlt
      · omega
      · rename_i h
        by_cases hk' : k = n + 1
        · subst hk'; simpa using h
        · exact ih k hlt (by omega)

/-- The level: the largest non-negative integer at which the entries still
    fit in `total`. In the feasible case this is at least 0 because every
    clamped minimum is at least 1. -/
def level (total : Int) (mins : List Int) : Nat :=
  greatestLe (fun L => decide (levelSum mins (Int.ofNat L) ≤ total)) total.toNat

theorem level_spec (total : Int) (mins : List Int) (_h : 0 ≤ total) :
    levelSum mins (Int.ofNat (level total mins)) ≤ total ∨
      ∀ k ≤ total.toNat, levelSum mins (Int.ofNat k) > total := by
  have := greatestLe_spec (fun L => decide (levelSum mins (Int.ofNat L) ≤ total)) total.toNat
  unfold level
  rcases this with h' | h'
  · left
    have : (decide (levelSum mins (Int.ofNat (greatestLe _ total.toNat)) ≤ total)) = true := h'
    simpa using of_decide_eq_true this
  · right
    intro k hk
    have := h' k hk
    simpa using of_decide_eq_false this

/-! ## The water-filling output -/

/-- Raise every entry to at least `L`, then give one extra pixel to the first
    `r` entries that were at or below `L`. This is the order `distribute`
    uses: the lowest indices get the remainder. -/
def atLevel (mins : List Int) (L : Int) (r : Nat) : List Int :=
  match mins with
  | [] => []
  | m :: ms =>
      let base := max m L
      if m ≤ L ∧ 0 < r then
        (base + 1) :: atLevel ms L (r - 1)
      else
        base :: atLevel ms L r

theorem atLevel_length (mins : List Int) (L : Int) (r : Nat) :
    (atLevel mins L r).length = mins.length := by
  induction mins generalizing r with
  | nil => simp [atLevel]
  | cons m ms ih => simp [atLevel]; split <;> simp [ih]

theorem one_add_min_pred (r c : Nat) (hr : 0 < r) :
    1 + min (r - 1) c = min r (c + 1) := by
  by_cases h : r ≤ c + 1
  · rw [Nat.min_eq_left h]
    have : r - 1 ≤ c := by omega
    rw [Nat.min_eq_left this]
    omega
  · have hc : c + 1 ≤ r := by omega
    rw [Nat.min_eq_right hc]
    have : c ≤ r - 1 := by omega
    rw [Nat.min_eq_right this]
    omega

theorem ofNat_min_remainder (r c : Nat) (hr : 0 < r) :
    Int.ofNat (min r (c + 1)) = 1 + Int.ofNat (min (r - 1) c) := by
  rw [← one_add_min_pred r c hr]
  exact ofNat_one_add _

@[simp] theorem atLevel_zero (mins : List Int) (L : Int) :
    atLevel mins L 0 = mins.map (fun m => max m L) := by
  induction mins with
  | nil => rfl
  | cons m ms ih =>
      simp only [atLevel]
      split
      · omega
      · simp [ih]

theorem atLevel_sum (mins : List Int) (L : Int) (r : Nat) :
    isum (atLevel mins L r) =
      levelSum mins L + Int.ofNat (min r (countAtMost mins L)) := by
  induction mins generalizing r with
  | nil => simp [atLevel, levelSum, countAtMost]
  | cons m ms ih =>
      simp only [atLevel]
      split
      · rename_i hm
        have hr : 0 < r := hm.2
        have hle : m ≤ L := hm.1
        change (max m L + 1) + isum (atLevel ms L (r - 1)) =
          max m L + levelSum ms L +
            Int.ofNat (min r (countAtMost (m :: ms) L))
        rw [ih]
        simp only [countAtMost, List.filter_cons]
        simp only [hle, decide_true, ite_true, List.length_cons]
        rw [ofNat_min_remainder r ((ms.filter (fun x => decide (x ≤ L))).length) hr]
        omega
      · -- Not raised: either it is above the level, or there is no remainder.
        by_cases hle : m ≤ L
        · have hnpos : ¬ 0 < r := fun hpos =>
            ‹¬ (m ≤ L ∧ 0 < r)› ⟨hle, hpos⟩
          have hr : r = 0 := Nat.eq_zero_of_not_pos hnpos
          subst hr
          simp [levelSum, atLevel_zero, countAtMost, hle]
        · have hmax : max m L = m := Int.max_eq_left (by omega)
          simp [levelSum, countAtMost, hle, hmax, ih]
          ac_rfl

/-! ## The optimised formulation

  `waterfill` is the shape the allocation-free implementation computes: clamp
  the minimums once, find the highest level every entry can be raised to,
  then hand the remainder to the lowest indices. The theorems below are its
  contract; `waterfill_sum_feasible` is the one `column_heights` needs. -/

/-- Entries of two lists are pairwise ordered, and the lists are the same
    length. A local relation rather than `Forall₂`, which core Lean lacks. -/
def LeEach : List Int → List Int → Prop
  | [], [] => True
  | x :: xs, y :: ys => x ≤ y ∧ LeEach xs ys
  | _, _ => False

theorem LeEach_refl (xs : List Int) : LeEach xs xs := by
  induction xs with
  | nil => simp [LeEach]
  | cons x xs ih => simp [LeEach, ih]

theorem LeEach.length {xs ys : List Int} (h : LeEach xs ys) : xs.length = ys.length := by
  induction xs generalizing ys with
  | nil =>
      cases ys with
      | nil => rfl
      | cons _ _ => simp [LeEach] at h
  | cons x xs ih =>
      cases ys with
      | nil => simp [LeEach] at h
      | cons y ys => simp [LeEach] at h; simp [ih h.2]

theorem atLevel_rel (m : List Int) (L : Int) (r : Nat) : LeEach m (atLevel m L r) := by
  induction m generalizing r with
  | nil => simp [atLevel, LeEach]
  | cons x xs ih =>
      simp only [atLevel]
      split
      · simp [LeEach]
        refine ⟨?_, ih (r - 1)⟩
        have := Int.le_max_left x L
        omega
      · simp [LeEach]
        exact ⟨Int.le_max_left x L, ih r⟩

theorem isum_nonneg (xs : List Int) (h : ∀ x ∈ xs, 0 ≤ x) : 0 ≤ isum xs := by
  induction xs with
  | nil => simp [isum]
  | cons x xs ih =>
      simp only [isum_cons]
      have hx : 0 ≤ x := h x (by simp)
      have hxs : 0 ≤ isum xs := ih (fun y hy => h y (by simp [hy]))
      omega

theorem levelSum_zero (m : List Int) (h : ∀ x ∈ m, 0 ≤ x) : levelSum m 0 = isum m := by
  induction m with
  | nil => rfl
  | cons x xs ih =>
      change max x 0 + levelSum xs 0 = x + isum xs
      rw [ih (fun y hy => h y (by simp [hy]))]
      rw [Int.max_eq_left (h x (by simp))]

theorem level_fits (total : Int) (m : List Int)
    (hpos : ∀ x ∈ m, 0 ≤ x) (h : isum m ≤ total) :
    levelSum m (Int.ofNat (level total m)) ≤ total := by
  have htotal : 0 ≤ total := by
    have := isum_nonneg m hpos
    omega
  rcases level_spec total m htotal with h1 | h2
  · exact h1
  · have h0 := h2 0 (Nat.zero_le _)
    have hz : levelSum m (Int.ofNat 0) = isum m := by
      simpa using levelSum_zero m hpos
    omega

theorem level_le (total : Int) (m : List Int) : level total m ≤ total.toNat :=
  greatestLe_le _ _

theorem greatestLe_next (f : Nat → Bool) (bound : Nat)
    (h : greatestLe f bound < bound) :
    f (greatestLe f bound + 1) = false :=
  greatestLe_greatest f bound (greatestLe f bound + 1) (by omega) (by omega)

theorem level_next (total : Int) (m : List Int)
    (h : level total m < total.toNat) :
    levelSum m (Int.ofNat (level total m) + 1) > total := by
  let f := fun L => decide (levelSum m (Int.ofNat L) ≤ total)
  have hg : greatestLe f total.toNat < total.toNat := by
    simpa [level, f] using h
  have hfalse : f (greatestLe f total.toNat + 1) = false :=
    greatestLe_next f total.toNat hg
  have hgt : levelSum m (Int.ofNat (greatestLe f total.toNat + 1)) > total := by
    simp only [f, decide_eq_false_iff_not] at hfalse
    exact Int.not_le.mp hfalse
  simpa [level, f, ofNat_succ] using hgt

theorem levelSum_at_total_ge (total : Int) (m : List Int) (hm : 0 < m.length)
    (htotal : 0 ≤ total) :
    total ≤ levelSum m (Int.ofNat total.toNat) := by
  cases m with
  | nil => simp at hm
  | cons x xs =>
      have hL : Int.ofNat total.toNat = total := Int.toNat_of_nonneg htotal
      change total ≤ max x (Int.ofNat total.toNat) + levelSum xs (Int.ofNat total.toNat)
      rw [hL]
      have hx : total ≤ max x total := Int.le_max_right x total
      have hrest : 0 ≤ levelSum xs total := by
        apply isum_nonneg
        intro y hy
        simp only [List.mem_map] at hy
        rcases hy with ⟨z, _, rfl⟩
        exact Int.le_trans htotal (Int.le_max_right z total)
      omega

theorem level_remainder (total : Int) (m : List Int) (hm : 0 < m.length)
    (htotal : 0 ≤ total)
    (hfit : levelSum m (Int.ofNat (level total m)) ≤ total) :
    total - levelSum m (Int.ofNat (level total m)) = 0 ∨
      total - levelSum m (Int.ofNat (level total m)) <
        Int.ofNat (countAtMost m (Int.ofNat (level total m))) := by
  by_cases hlt : level total m < total.toNat
  · right
    have hnext := level_next total m hlt
    have hsucc := levelSum_succ m (Int.ofNat (level total m))
    omega
  · left
    have hle : total.toNat ≤ level total m := Nat.le_of_not_lt hlt
    have heq : level total m = total.toNat := Nat.le_antisymm (level_le total m) hle
    have hge := levelSum_at_total_ge total m hm htotal
    have hfit' : levelSum m (Int.ofNat total.toNat) ≤ total := by
      have hsame : levelSum m (Int.ofNat (level total m)) =
          levelSum m (Int.ofNat total.toNat) :=
        congrArg (fun x => levelSum m (Int.ofNat x)) heq
      rwa [hsame] at hfit
    have hzero : total - levelSum m (Int.ofNat total.toNat) = 0 := by omega
    have hsame : levelSum m (Int.ofNat (level total m)) =
        levelSum m (Int.ofNat total.toNat) :=
      congrArg (fun x => levelSum m (Int.ofNat x)) heq
    rw [hsame]
    exact hzero

/-- The water-filling output: the clamped minimums, each raised to the
    highest level that fits, with the leftover pixels given to the lowest
    indices. Falls back to the clamped minimums when they do not fit, the
    same documented overflow as the current loop. -/
def waterfill (total : Int) (mins : List Int) : List Int :=
  let m := clamped total mins
  if isum m ≤ total then
    atLevel m (Int.ofNat (level total m))
      (total - levelSum m (Int.ofNat (level total m))).toNat
  else
    m

theorem waterfill_rel (total : Int) (mins : List Int) :
    LeEach (clamped total mins) (waterfill total mins) := by
  by_cases h : isum (clamped total mins) ≤ total
  · simp [waterfill, h]
    exact atLevel_rel _ _ _
  · simp [waterfill, h]
    exact LeEach_refl _

theorem waterfill_sum_feasible (total : Int) (mins : List Int)
    (hm : 0 < (clamped total mins).length)
    (hfit : isum (clamped total mins) ≤ total) :
    isum (waterfill total mins) = total := by
  have hpos : ∀ x ∈ clamped total mins, 1 ≤ x :=
    clamped_entry_ge_one total mins
  have hm0 : 0 ≤ isum (clamped total mins) :=
    isum_nonneg _ (fun x hx => by have := hpos x hx; omega)
  have htotal : 0 ≤ total := by omega
  have hLfits :
      levelSum (clamped total mins) (Int.ofNat (level total (clamped total mins))) ≤ total :=
    level_fits total _ (fun x hx => by have := hpos x hx; omega) hfit
  have hrem := level_remainder total (clamped total mins) hm htotal hLfits
  have hmin :
      min (total - levelSum (clamped total mins)
            (Int.ofNat (level total (clamped total mins)))).toNat
          (countAtMost (clamped total mins)
            (Int.ofNat (level total (clamped total mins)))) =
        (total - levelSum (clamped total mins)
          (Int.ofNat (level total (clamped total mins)))).toNat := by
    rcases hrem with hzero | hlt
    · have hz :
          (total - levelSum (clamped total mins)
            (Int.ofNat (level total (clamped total mins)))).toNat = 0 := by
        exact congrArg Int.toNat hzero
      rw [hz]
      exact Nat.min_eq_left (Nat.zero_le _)
    · have hrr :
          Int.ofNat (total - levelSum (clamped total mins)
            (Int.ofNat (level total (clamped total mins)))).toNat =
          total - levelSum (clamped total mins)
            (Int.ofNat (level total (clamped total mins))) :=
        Int.toNat_of_nonneg (by omega)
      have hlt' :
          (total - levelSum (clamped total mins)
            (Int.ofNat (level total (clamped total mins)))).toNat <
          countAtMost (clamped total mins)
            (Int.ofNat (level total (clamped total mins))) := by
        rw [← hrr] at hlt
        exact Int.ofNat_lt.mp hlt
      exact Nat.min_eq_left (Nat.le_of_lt hlt')
  unfold waterfill
  rw [ite_eq_left hfit]
  calc
    isum (atLevel (clamped total mins)
          (Int.ofNat (level total (clamped total mins)))
          (total - levelSum (clamped total mins)
            (Int.ofNat (level total (clamped total mins)))).toNat)
        = levelSum (clamped total mins)
            (Int.ofNat (level total (clamped total mins))) +
          Int.ofNat (min
            (total - levelSum (clamped total mins)
              (Int.ofNat (level total (clamped total mins)))).toNat
            (countAtMost (clamped total mins)
              (Int.ofNat (level total (clamped total mins))))) :=
        atLevel_sum _ _ _
    _ = levelSum (clamped total mins)
            (Int.ofNat (level total (clamped total mins))) +
          Int.ofNat (total - levelSum (clamped total mins)
            (Int.ofNat (level total (clamped total mins)))).toNat := by
        rw [hmin]
    _ = levelSum (clamped total mins)
            (Int.ofNat (level total (clamped total mins))) +
          (total - levelSum (clamped total mins)
            (Int.ofNat (level total (clamped total mins)))) := by
        have hx : Int.ofNat (total - levelSum (clamped total mins)
              (Int.ofNat (level total (clamped total mins)))).toNat =
            total - levelSum (clamped total mins)
              (Int.ofNat (level total (clamped total mins))) :=
          Int.toNat_of_nonneg (by omega)
        rw [hx]
    _ = total := by omega

theorem waterfill_sum_infeasible (total : Int) (mins : List Int)
    (hfit : ¬ isum (clamped total mins) ≤ total) :
    isum (waterfill total mins) = isum (clamped total mins) := by
  simp [waterfill, hfit]

/-! ## The reference loop

  `crates/scoot-core/src/layout.rs` used to compute `distribute` with a
  fixed-point loop; the loop is kept in the test module as
  `distribute_reference`. This section models that loop and proves it produces
  the same list as `waterfill`.

  The state is the clamped minimums plus a fixed flag per entry. An iteration
  marks every free entry whose minimum exceeds the current share fixed, or —
  when no free minimum exceeds it — hands the free entries the share and the
  remainder to the lowest free indices, then returns. Each iteration either
  returns or fixes at least one free entry, so `n` iterations suffice; `loop`
  takes that iteration budget as an explicit fuel so the proofs can induct on
  it.

  The arithmetic mirrors the Rust: the fixed sum saturates, `available`
  saturates and is clamped at zero, and the split is `Int` division of two
  non-negative values. Two model choices are exact for the inputs the theorem
  admits (`i32` total, clamped values at least 1). `max (total - taken) 0`
  writes the saturating `total.saturating_sub(taken).max(0)` without the
  intermediate cap: `taken ≥ 0` and `total ≤ i32::MAX`, so a negative
  subtraction is clamped to zero either way. And `finishAux` carries the
  remainder as a `Nat` that stops at zero, where the Rust `spare` keeps
  decrementing below zero; only `spare > 0` is read, so the outputs agree.
  The `i32` bounds are `i32Min`/`i32Max`; the theorems state the bounds the
  real code needs. -/

/-- `i32::MIN`. -/
def i32Min : Int := -2147483648

/-- `i32::MAX`. -/
def i32Max : Int := 2147483647

/-- `i32::saturating_add`. -/
def i32SatAdd (a b : Int) : Int := min (max (a + b) i32Min) i32Max

/-- `i32::saturating_sub`. -/
def i32SatSub (a b : Int) : Int := min (max (a - b) i32Min) i32Max

/-- One entry of the loop's state: its fixed flag and its clamped minimum. -/
abbrev Slot := Bool × Int

def slotVal (s : Slot) : Int := s.2

/-- The values in order, which is what the loop returns. -/
def values (l : List Slot) : List Int := l.map slotVal

/-- The initial state: every entry free. -/
def start (c : List Int) : List Slot := c.map (fun v => (false, v))

/-- Number of free entries. -/
def freeCount : List Slot → Nat
  | [] => 0
  | s :: ss => (if s.1 then 0 else 1) + freeCount ss

/-- Sum of the fixed entries, without saturation (the exact sum). -/
def fixedSum : List Slot → Int
  | [] => 0
  | s :: ss => (if s.1 then s.2 else 0) + fixedSum ss

/-- Sum of the free entries, without saturation (the exact sum). -/
def freeSum : List Slot → Int
  | [] => 0
  | s :: ss => (if s.1 then 0 else s.2) + freeSum ss

/-- Whether every free entry's minimum is at most `share`: the loop's
    termination test. -/
def allFreeAtMost (share : Int) : List Slot → Bool
  | [] => true
  | s :: ss => (if s.1 then true else decide (s.2 ≤ share)) && allFreeAtMost share ss

/-- The saturating left fold the loop uses for the fixed sum. -/
def fixedSatAux (acc : Int) : List Slot → Int
  | [] => acc
  | s :: ss => fixedSatAux (if s.1 then i32SatAdd acc s.2 else acc) ss

def fixedSatSum (l : List Slot) : Int := fixedSatAux 0 l

/-- Mark every free entry whose minimum exceeds `share` as fixed. -/
def markAll (share : Int) : List Slot → List Slot
  | [] => []
  | s :: ss =>
      if s.1 then s :: markAll share ss
      else if s.2 > share then (true, s.2) :: markAll share ss
      else s :: markAll share ss

/-- The loop's final pass: keep fixed entries, give every free entry `share`,
    and the first `r` free entries one extra pixel. -/
def finishAux (share : Int) : List Slot → Nat → List Int
  | [], _ => []
  | s :: ss, r =>
      if s.1 then s.2 :: finishAux share ss r
      else
        (share + (if 0 < r then 1 else 0)) :: finishAux share ss (r - 1)

/-- `finishAux` with the remainder the loop computes from `available`. -/
def finish (share available : Int) (l : List Slot) : List Int :=
  finishAux share l ((available - share * (freeCount l : Int)).toNat)

/-- The fixed-point loop, with an explicit iteration budget. Fuel that runs out
    returns the current values; the theorems below show the budget `n` is
    enough, so that branch is unreachable on a real input. -/
def loop (total : Int) : List Slot → Nat → List Int
  | l, 0 => values l
  | l, fuel + 1 =>
      if freeCount l = 0 then values l
      else
        let taken := fixedSatSum l
        let available := max (total - taken) 0
        let share := available / (freeCount l : Int)
        if allFreeAtMost share l then
          finish share available l
        else
          loop total (markAll share l) fuel

/-- The clamp `distribute_reference` applies to a minimum. Its cap is the
    saturating subtraction the Rust performs. -/
def capSat (total : Int) (n : Nat) : Int :=
  max (i32SatSub total (Int.ofNat n - 1)) 1

def clampedReference (total : Int) (mins : List Int) : List Int :=
  mins.map (fun m => clampMin m 1 (capSat total mins.length))

/-- `distribute_reference`, as a pure function. -/
def reference (total : Int) (mins : List Int) : List Int :=
  loop total (start (clampedReference total mins)) mins.length

/-! ### Basic facts about the state -/

@[simp] theorem values_nil : values [] = [] := rfl

@[simp] theorem values_cons (s : Slot) (ss : List Slot) :
    values (s :: ss) = s.2 :: values ss := rfl

@[simp] theorem values_start (c : List Int) : values (start c) = c := by
  simp [values, start, slotVal, List.map_map, Function.comp_def]

theorem values_length (l : List Slot) : (values l).length = l.length := by
  simp [values]

@[simp] theorem freeCount_nil : freeCount [] = 0 := rfl

@[simp] theorem freeCount_cons (s : Slot) (ss : List Slot) :
    freeCount (s :: ss) = (if s.1 then 0 else 1) + freeCount ss := rfl

@[simp] theorem fixedSum_nil : fixedSum [] = 0 := rfl

@[simp] theorem fixedSum_cons (s : Slot) (ss : List Slot) :
    fixedSum (s :: ss) = (if s.1 then s.2 else 0) + fixedSum ss := rfl

@[simp] theorem freeSum_nil : freeSum [] = 0 := rfl

@[simp] theorem freeSum_cons (s : Slot) (ss : List Slot) :
    freeSum (s :: ss) = (if s.1 then 0 else s.2) + freeSum ss := rfl

/-- The exact sum of the values splits into fixed and free parts. -/
theorem isum_values_eq (l : List Slot) :
    isum (values l) = fixedSum l + freeSum l := by
  induction l with
  | nil => simp [values]
  | cons s ss ih =>
      simp only [values_cons, isum_cons, fixedSum_cons, freeSum_cons]
      rw [ih]
      by_cases h : s.1
      · simp [h]; ac_rfl
      · simp [h]; ac_rfl

/-- `freeCount` is the number of free entries. -/
theorem freeCount_eq_zero_iff_all_fixed (l : List Slot) :
    freeCount l = 0 ↔ ∀ s ∈ l, s.1 = true := by
  induction l with
  | nil => simp
  | cons s ss ih =>
      rw [freeCount_cons]
      constructor
      · intro h
        have h1 : (if s.1 then 0 else 1) = 0 := by omega
        have h2 : freeCount ss = 0 := by omega
        intro t ht
        rcases List.mem_cons.mp ht with hts | ht
        · subst hts
          by_cases hs : t.1
          · exact hs
          · simp [hs] at h1
        · exact (ih.mp h2) t ht
      · intro h
        have hs : s.1 = true := h s (by simp)
        have hss : freeCount ss = 0 := ih.mpr (fun t ht => h t (by simp [ht]))
        simp [hs, hss]

/-! ### The termination test and the marking step -/

theorem allFreeAtMost_true (share : Int) (l : List Slot) :
    allFreeAtMost share l = true ↔
      ∀ s ∈ l, s.1 = false → s.2 ≤ share := by
  induction l with
  | nil => simp [allFreeAtMost]
  | cons s ss ih =>
      rw [allFreeAtMost]
      cases h : s.1
      · simp only [Bool.false_eq_true, ite_false, Bool.and_eq_true, ih, List.mem_cons]
        constructor
        · rintro ⟨hd, hall⟩ t hmem hf
          rcases hmem with hts | ht
          · subst hts
            exact of_decide_eq_true hd
          · exact hall t ht hf
        · intro hh
          constructor
          · exact decide_eq_true (hh s (by simp) h)
          · intro t ht hf
            exact hh t (by simp [ht]) hf
      · simp only [ite_true, Bool.true_and, ih, List.mem_cons]
        constructor
        · intro hall t hmem hf
          rcases hmem with hts | ht
          · subst hts
            simp [h] at hf
          · exact hall t ht hf
        · intro hh t ht hf
          exact hh t (by simp [ht]) hf

theorem allFreeAtMost_false (share : Int) (l : List Slot) :
    allFreeAtMost share l = false ↔
      ∃ s ∈ l, s.1 = false ∧ share < s.2 := by
  constructor
  · intro h
    by_cases hc : ∃ s ∈ l, s.1 = false ∧ share < s.2
    · exact hc
    · have ht : allFreeAtMost share l = true := by
        rw [allFreeAtMost_true]
        intro t hmem hfree
        by_cases hle : share < t.2
        · exact absurd ⟨t, hmem, hfree, hle⟩ hc
        · omega
      rw [ht] at h
      exact Bool.noConfusion h
  · rintro ⟨t, hmem, hfree, hgt⟩
    cases hb : allFreeAtMost share l
    · rfl
    · have hle := (allFreeAtMost_true share l).mp hb t hmem hfree
      omega

/-- Number of free entries that are at most `share`: the free entries that
    survive a marking step. -/
def countFreeAtMost (share : Int) : List Slot → Nat
  | [] => 0
  | s :: ss =>
      (if s.1 then 0 else if s.2 ≤ share then 1 else 0) + countFreeAtMost share ss

theorem countFreeAtMost_eq_freeCount_markAll (share : Int) (l : List Slot) :
    countFreeAtMost share l = freeCount (markAll share l) := by
  induction l with
  | nil => simp [countFreeAtMost, markAll]
  | cons s ss ih =>
      rw [countFreeAtMost, markAll]
      by_cases hfix : s.1
      · simp [hfix, freeCount_cons, ih]
      · by_cases hgt : s.2 > share
        · simp [hfix, hgt, freeCount_cons, ih]
        · simp [hfix, hgt, freeCount_cons, ih, show s.2 ≤ share by omega]

theorem countFreeAtMost_le (share : Int) (l : List Slot) :
    countFreeAtMost share l ≤ freeCount l := by
  induction l with
  | nil => simp [countFreeAtMost, freeCount]
  | cons s ss ih =>
      rw [countFreeAtMost, freeCount_cons]
      by_cases hfix : s.1
      · simp [hfix]; omega
      · by_cases hgt : s.2 ≤ share
        · simp [hfix, hgt]; omega
        · simp [hfix, hgt]; omega

theorem freeCount_markAll_le (share : Int) (l : List Slot) :
    freeCount (markAll share l) ≤ freeCount l := by
  rw [← countFreeAtMost_eq_freeCount_markAll]
  exact countFreeAtMost_le share l

theorem freeCount_markAll_lt (share : Int) (l : List Slot)
    (h : allFreeAtMost share l = false) (hk : 0 < freeCount l) :
    freeCount (markAll share l) < freeCount l := by
  rw [← countFreeAtMost_eq_freeCount_markAll]
  induction l with
  | nil => simp [freeCount] at hk
  | cons s ss ih =>
      rw [countFreeAtMost, freeCount_cons]
      by_cases hfix : s.1
      · have hss : allFreeAtMost share ss = false := by
          simpa [allFreeAtMost, hfix] using h
        have hk' : 0 < freeCount ss := by
          simp [freeCount, hfix] at hk ⊢
          exact hk
        have := ih hss hk'
        simp [hfix]; omega
      · by_cases hle : s.2 ≤ share
        · have hss : allFreeAtMost share ss = false := by
            have hs : (if s.1 = true then true else decide (s.2 ≤ share)) = true := by
              simp [hfix, hle]
            simpa [allFreeAtMost, hs] using h
          have hk' : 0 < freeCount ss := by
            by_cases hz : 0 < freeCount ss
            · exact hz
            · have hz0 : freeCount ss = 0 := by omega
              have hall := (freeCount_eq_zero_iff_all_fixed ss).mp hz0
              have ht : allFreeAtMost share ss = true :=
                (allFreeAtMost_true share ss).mpr (fun t ht hfree => by
                  have := hall t ht
                  simp [this] at hfree)
              rw [ht] at hss
              exact Bool.noConfusion hss
          have := ih hss hk'
          simp [hfix, hle]; omega
        · have hlt : share < s.2 := by omega
          simp [hfix, hle]
          have := countFreeAtMost_le share ss
          omega

/-- Every fixed entry is strictly above `share`. -/
def fixedAbove (share : Int) (l : List Slot) : Prop :=
  ∀ s ∈ l, s.1 = true → share < s.2

theorem fixedAbove_start (share : Int) (c : List Int) :
    fixedAbove share (start c) := by
  intro s hs hfix
  simp [start] at hs
  rcases hs with ⟨v, _, rfl⟩
  simp at hfix

theorem fixedAbove_markAll (share share' : Int) (l : List Slot)
    (h : fixedAbove share l) (hle : share' ≤ share) :
    fixedAbove share' (markAll share l) := by
  induction l with
  | nil => intro z hz; simp [markAll] at hz
  | cons t ts ih =>
      intro z hz hfz
      rw [markAll] at hz
      by_cases ht : t.1
      · simp only [ht, ite_true] at hz
        rcases List.mem_cons.mp hz with htz | hz
        · subst htz
          have := h z (by simp) ht
          omega
        · exact ih (fun u hu hf => h u (by simp [hu]) hf) z hz hfz
      · by_cases hgt : t.2 > share
        · simp only [ht, hgt, ite_true] at hz
          rcases List.mem_cons.mp hz with htz | hz
          · subst htz
            simp at hfz
            omega
          · exact ih (fun u hu hf => h u (by simp [hu]) hf) z hz hfz
        · simp only [ht, hgt, ite_false] at hz
          rcases List.mem_cons.mp hz with htz | hz
          · subst htz
            simp [ht] at hfz
          · exact ih (fun u hu hf => h u (by simp [hu]) hf) z hz hfz

theorem values_markAll (share : Int) (l : List Slot) :
    values (markAll share l) = values l := by
  induction l with
  | nil => rfl
  | cons s ss ih =>
      rw [markAll]
      cases hf : s.1
      · by_cases hgt : s.2 > share
        · simp [hgt, values, slotVal]
          simpa [values, slotVal] using ih
        · simp [hgt, values, slotVal]
          simpa [values, slotVal] using ih
      · simp [values, slotVal]
        simpa [values, slotVal] using ih

/-! ### Sums over the state

  The loop's fixed sum and the free entries' sum add up to the sum of all
  values, and a threshold splits the values into fixed (above) and free (at or
  below). Those two facts connect the loop's share to `levelSum`. -/

@[simp] theorem levelSum_cons (m : Int) (ms : List Int) (L : Int) :
    levelSum (m :: ms) L = max m L + levelSum ms L := rfl

theorem freeSum_nonneg (l : List Slot) (h : ∀ s ∈ l, 0 ≤ s.2) :
    0 ≤ freeSum l := by
  induction l with
  | nil => simp [freeSum]
  | cons s ss ih =>
      rw [freeSum_cons]
      have ih' := ih (fun t ht => h t (by simp [ht]))
      by_cases hf : s.1
      · simp [hf]; exact ih'
      · have := h s (by simp)
        simp [hf]; omega

theorem fixedSum_nonneg (l : List Slot) (h : ∀ s ∈ l, 0 ≤ s.2) :
    0 ≤ fixedSum l := by
  induction l with
  | nil => simp [fixedSum]
  | cons s ss ih =>
      rw [fixedSum_cons]
      have ih' := ih (fun t ht => h t (by simp [ht]))
      by_cases hf : s.1
      · have := h s (by simp)
        simp [hf]; omega
      · simp [hf]; exact ih'

theorem fixedSum_le_isum_values (l : List Slot) (h : ∀ s ∈ l, 0 ≤ s.2) :
    fixedSum l ≤ isum (values l) := by
  rw [isum_values_eq l]
  have := freeSum_nonneg l h
  omega

theorem freeSum_eq_zero_of_all_fixed (l : List Slot)
    (h : ∀ s ∈ l, s.1 = true) : freeSum l = 0 := by
  induction l with
  | nil => simp [freeSum]
  | cons s ss ih =>
      rw [freeSum_cons]
      have hs := h s (by simp)
      have := ih (fun t ht => h t (by simp [ht]))
      simp [hs, this]

theorem fixedSum_eq_isum_of_all_fixed (l : List Slot)
    (h : ∀ s ∈ l, s.1 = true) : fixedSum l = isum (values l) := by
  rw [isum_values_eq l]
  rw [freeSum_eq_zero_of_all_fixed l h]
  omega

/-- A threshold splits the values: fixed entries are above `share`, free
    entries at or below it. The raised sum at the threshold is then the fixed
    sum plus `share` for each free entry. -/
theorem levelSum_eq_fixedSum_add_mul (l : List Slot) (c : List Int) (s : Int)
    (hv : values l = c) (habove : fixedAbove s l)
    (hall : allFreeAtMost s l = true) :
    levelSum c s = fixedSum l + s * (freeCount l : Int) := by
  induction l generalizing c with
  | nil =>
      have hc : c = [] := by simpa using hv.symm
      subst hc
      simp [levelSum, fixedSum, freeCount]
  | cons x xs ih =>
      rw [values_cons] at hv
      cases hv
      have habove' : fixedAbove s xs := fun u hu hf => habove u (by simp [hu]) hf
      have hall' : allFreeAtMost s xs = true := by
        have h := hall
        rw [allFreeAtMost] at h
        simp only [Bool.and_eq_true] at h
        exact h.2
      have ih' := ih (values xs) rfl habove' hall'
      rw [levelSum_cons, fixedSum_cons, freeCount_cons]
      cases hx : x.1 with
      | false =>
          have hle : x.2 ≤ s :=
            (allFreeAtMost_true s (x :: xs)).mp hall x (by simp) hx
          have hmax : max x.2 s = s := Int.max_eq_right hle
          rw [hmax, ih']
          simp [hx, Int.natCast_add, Int.natCast_one, Int.mul_add, Int.mul_one]
          omega
      | true =>
          have hgt : s < x.2 := habove x (by simp) hx
          have hmax : max x.2 s = x.2 := Int.max_eq_left (by omega)
          rw [hmax, ih']
          simp [hx, Int.natCast_add]
          omega

/-- The same split one level higher, after a marking step: the entries above
    `s` are exactly the fixed ones `markAll s` leaves or makes fixed. -/
theorem levelSum_succ_eq_fixedSum_mul_mark (l : List Slot) (c : List Int) (s : Int)
    (hv : values l = c) (habove : fixedAbove s l) :
    levelSum c (s + 1) =
      fixedSum (markAll s l) + (s + 1) * (freeCount (markAll s l) : Int) := by
  induction l generalizing c with
  | nil =>
      have hc : c = [] := by simpa using hv.symm
      subst hc
      simp [levelSum, markAll]
  | cons x xs ih =>
      rw [values_cons] at hv
      cases hv
      have habove' : fixedAbove s xs := fun u hu hf => habove u (by simp [hu]) hf
      have ih' := ih (values xs) rfl habove'
      rw [levelSum_cons]
      cases hx : x.1 with
      | false =>
          by_cases hgt : x.2 > s
          · have hle : s + 1 ≤ x.2 := by omega
            have hmax : max x.2 (s + 1) = x.2 := Int.max_eq_left hle
            have hm : markAll s (x :: xs) = (true, x.2) :: markAll s xs := by
              simp [markAll, hx, hgt]
            rw [hm, hmax, ih', fixedSum_cons, freeCount_cons]
            simp
            omega
          · have hle : x.2 ≤ s := by omega
            have hmax : max x.2 (s + 1) = s + 1 := Int.max_eq_right (by omega)
            have hm : markAll s (x :: xs) = x :: markAll s xs := by simp [markAll, hx, hgt]
            rw [hm, hmax, ih', fixedSum_cons, freeCount_cons]
            simp [hx, Int.natCast_add, Int.natCast_one, Int.mul_add, Int.mul_one]
            omega
      | true =>
          have hgt : s < x.2 := habove x (by simp) hx
          have hmax : max x.2 (s + 1) = x.2 := Int.max_eq_left (by omega)
          have hm : markAll s (x :: xs) = x :: markAll s xs := by simp [markAll, hx]
          rw [hm, hmax, ih', fixedSum_cons, freeCount_cons]
          simp [hx, Int.natCast_add]
          omega

/-- A lower bound: every entry raised to `s + 1` costs at least `s + 1`, and a
    fixed entry costs at least that too. -/
theorem levelSum_succ_ge (l : List Slot) (c : List Int) (s : Int)
    (hv : values l = c) (habove : fixedAbove s l) :
    fixedSum l + (s + 1) * (freeCount l : Int) ≤ levelSum c (s + 1) := by
  induction l generalizing c with
  | nil =>
      have hc : c = [] := by simpa using hv.symm
      subst hc
      simp [levelSum, fixedSum, freeCount]
  | cons x xs ih =>
      rw [values_cons] at hv
      cases hv
      have habove' : fixedAbove s xs := fun u hu hf => habove u (by simp [hu]) hf
      have ih' := ih (values xs) rfl habove'
      rw [levelSum_cons, fixedSum_cons, freeCount_cons]
      cases hx : x.1 with
      | false =>
          have hmax : s + 1 ≤ max x.2 (s + 1) := Int.le_max_right x.2 (s + 1)
          simp [hx, Int.natCast_add, Int.natCast_one, Int.mul_add, Int.mul_one]
          omega
      | true =>
          have hgt : s < x.2 := habove x (by simp) hx
          have hmax : max x.2 (s + 1) = x.2 := Int.max_eq_left (by omega)
          rw [hmax]
          simp [hx, Int.natCast_add]
          omega

/-- `markAll` changes nothing when every free entry is already at most the
    share. -/
theorem markAll_eq_self_of_allFree (s : Int) (l : List Slot)
    (h : allFreeAtMost s l = true) : markAll s l = l := by
  induction l with
  | nil => rfl
  | cons x xs ih =>
      have hall' : allFreeAtMost s xs = true := by
        have hh := h
        rw [allFreeAtMost] at hh
        simp only [Bool.and_eq_true] at hh
        exact hh.2
      have ih' := ih hall'
      rw [markAll]
      cases hx : x.1 with
      | false =>
          have hle : x.2 ≤ s := (allFreeAtMost_true s (x :: xs)).mp h x (by simp) hx
          have hnot : ¬ x.2 > s := by omega
          simp [hnot, ih']
      | true =>
          simp [ih']

/-- `levelSum` is monotone in the level. -/
theorem levelSum_mono (c : List Int) {a b : Int} (h : a ≤ b) :
    levelSum c a ≤ levelSum c b := by
  induction c with
  | nil => simp [levelSum]
  | cons m ms ih =>
      rw [levelSum_cons, levelSum_cons]
      have hm : max m a ≤ max m b := by
        by_cases hb : m ≤ b
        · rw [Int.max_eq_right hb]
          exact Int.max_le.mpr ⟨hb, h⟩
        · have hmb : b ≤ m := by omega
          rw [Int.max_eq_left hmb, Int.max_eq_left (by omega)]
          exact Int.le_refl m
      exact Int.add_le_add hm ih

/-- With non-negative entries and a non-negative level, the raised sum is at
    least the level. -/
theorem levelSum_ge_self (c : List Int) (s : Int)
    (hpos : ∀ x ∈ c, 0 ≤ x) (hs : 0 ≤ s) (hne : 0 < c.length) :
    s ≤ levelSum c s := by
  induction c with
  | nil => simp at hne
  | cons m ms ih =>
      rw [levelSum_cons]
      have hhead : s ≤ max m s := Int.le_max_right m s
      have htail : 0 ≤ levelSum ms s := by
        apply isum_nonneg
        intro y hy
        simp only [List.mem_map] at hy
        rcases hy with ⟨z, _, rfl⟩
        exact Int.le_trans hs (Int.le_max_right z s)
      omega

/-! ### The final pass matches `atLevel` -/

/-- On a partition where fixed entries are above `s` and free entries at or
    below it, the loop's final pass is exactly `atLevel`. -/
theorem finishAux_eq_atLevel (l : List Slot) (c : List Int) (s : Int) (r : Nat)
    (hv : values l = c) (habove : fixedAbove s l)
    (hall : allFreeAtMost s l = true) :
    finishAux s l r = atLevel c s r := by
  induction l generalizing c r with
  | nil =>
      have hc : c = [] := by simpa using hv.symm
      subst hc
      simp [finishAux, atLevel]
  | cons x xs ih =>
      rw [values_cons] at hv
      cases hv
      have habove' : fixedAbove s xs := fun u hu hf => habove u (by simp [hu]) hf
      have hall' : allFreeAtMost s xs = true := by
        have h := hall
        rw [allFreeAtMost] at h
        simp only [Bool.and_eq_true] at h
        exact h.2
      have ihall : ∀ r, finishAux s xs r = atLevel (values xs) s r :=
        fun r => ih (values xs) r rfl habove' hall'
      rw [finishAux, atLevel]
      cases hx : x.1 with
      | true =>
          have hgt : s < x.2 := habove x (by simp) hx
          have hnot : ¬ x.2 ≤ s := by omega
          have hmax : max x.2 s = x.2 := Int.max_eq_left (by omega)
          simp [hnot, hmax, ihall r]
      | false =>
          have hle : x.2 ≤ s :=
            (allFreeAtMost_true s (x :: xs)).mp hall x (by simp) hx
          have hmax : max x.2 s = s := Int.max_eq_right hle
          by_cases hr : 0 < r
          · simp [hle, hmax, hr, ihall (r - 1)]
          · have hr0 : r = 0 := by omega
            subst hr0
            simp [hle, hmax, ihall 0]

/-! ### Saturating sums

  Over the clamped minimums the saturating fold is exactly the exact sum
  capped at `i32::MAX`. That is all the loop needs: in the feasible case the
  cap never binds, and in the infeasible case a bound sum can only be smaller. -/

theorem i32SatAdd_eq_min (a b : Int) (ha : 0 ≤ a) (hb : 0 ≤ b) :
    i32SatAdd a b = min (a + b) i32Max := by
  have hmin : i32Min ≤ 0 := by simp [i32Min]
  have h1 : max (a + b) i32Min = a + b := Int.max_eq_left (by omega)
  simp [i32SatAdd, h1]

theorem i32SatAdd_eq_add (a b : Int) (ha : 0 ≤ a) (hb : 0 ≤ b)
    (h : a + b ≤ i32Max) : i32SatAdd a b = a + b := by
  rw [i32SatAdd_eq_min a b ha hb, Int.min_eq_left h]

theorem min_add_i32Max (x y : Int) (hy : 0 ≤ y) :
    min (min x i32Max + y) i32Max = min (x + y) i32Max := by
  have hpos : 0 ≤ i32Max := by simp [i32Max]
  by_cases h : x + y ≤ i32Max
  · have hx : x ≤ i32Max := by omega
    rw [Int.min_eq_left hx, Int.min_eq_left h]
  · have hgt : i32Max < x + y := by omega
    by_cases hx : x ≤ i32Max
    · rw [Int.min_eq_left hx]
    · have hx' : i32Max ≤ x := by omega
      rw [Int.min_eq_right hx']
      have h1 : min (i32Max + y) i32Max = i32Max := Int.min_eq_right (by omega)
      have h2 : min (x + y) i32Max = i32Max := Int.min_eq_right (by omega)
      rw [h1, h2]

theorem fixedSatAux_eq_min (l : List Slot) (acc : Int)
    (hacc0 : 0 ≤ acc) (haccMax : acc ≤ i32Max)
    (hv : ∀ s ∈ l, 0 ≤ s.2 ∧ s.2 ≤ i32Max) :
    fixedSatAux acc l = min (acc + fixedSum l) i32Max := by
  induction l generalizing acc with
  | nil => simp [fixedSatAux, fixedSum, Int.min_eq_left haccMax]
  | cons s ss ih =>
      rw [fixedSatAux, fixedSum_cons]
      have hs := hv s (by simp)
      have hv' : ∀ t ∈ ss, 0 ≤ t.2 ∧ t.2 ≤ i32Max :=
        fun t ht => hv t (by simp [ht])
      have hfs0 : 0 ≤ fixedSum ss := fixedSum_nonneg ss (fun t ht => (hv' t ht).1)
      by_cases hfix : s.1
      · have hacc : (if s.1 then i32SatAdd acc s.2 else acc) = i32SatAdd acc s.2 := by
          simp [hfix]
        rw [hacc]
        have hsat : i32SatAdd acc s.2 = min (acc + s.2) i32Max :=
          i32SatAdd_eq_min acc s.2 hacc0 hs.1
        rw [hsat]
        have h0 : 0 ≤ min (acc + s.2) i32Max := by
          apply Int.le_min.mpr
          exact ⟨by omega, by simp [i32Max]⟩
        have hmax : min (acc + s.2) i32Max ≤ i32Max := Int.min_le_right _ _
        rw [ih (min (acc + s.2) i32Max) h0 hmax hv']
        have hsum : min (acc + s.2) i32Max + fixedSum ss
            = min (acc + s.2) i32Max + fixedSum ss := rfl
        rw [min_add_i32Max (acc + s.2) (fixedSum ss) hfs0]
        have : (if s.1 then s.2 else 0) + fixedSum ss = s.2 + fixedSum ss := by
          simp [hfix]
        rw [this]
        omega
      · have hacc : (if s.1 then i32SatAdd acc s.2 else acc) = acc := by simp [hfix]
        rw [hacc, ih acc hacc0 haccMax hv']
        have : (if s.1 then s.2 else 0) + fixedSum ss = fixedSum ss := by simp [hfix]
        rw [this]

theorem fixedSatSum_eq_min (l : List Slot)
    (hv : ∀ s ∈ l, 0 ≤ s.2 ∧ s.2 ≤ i32Max) :
    fixedSatSum l = min (fixedSum l) i32Max := by
  unfold fixedSatSum
  rw [fixedSatAux_eq_min l 0 (by omega) (by simp [i32Max]) hv]
  simp

theorem fixedSatSum_eq_fixedSum (l : List Slot)
    (hv : ∀ s ∈ l, 0 ≤ s.2 ∧ s.2 ≤ i32Max)
    (h : fixedSum l ≤ i32Max) :
    fixedSatSum l = fixedSum l := by
  rw [fixedSatSum_eq_min l hv, Int.min_eq_left h]

/-! ### The level from the bounds

  If `s` fits, `s + 1` does not, and `s` is not past the search bound, it is
  the level. -/

theorem level_eq_of_bounds (total : Int) (c : List Int) (s : Int)
    (hs0 : 0 ≤ s) (hleTotal : s ≤ total)
    (hfit : levelSum c s ≤ total)
    (hnext : total < levelSum c (s + 1))
    (hbound : s ≤ Int.ofNat total.toNat) :
    level total c = s.toNat := by
  have htotal : 0 ≤ total := by omega
  have hsEq : Int.ofNat s.toNat = s := Int.toNat_of_nonneg hs0
  have hst : s.toNat ≤ total.toNat := by
    have : Int.ofNat s.toNat ≤ Int.ofNat total.toNat := by rwa [hsEq]
    exact Int.ofNat_le.mp this
  have hspec := level_spec total c htotal
  have hlevelfit : levelSum c (Int.ofNat (level total c)) ≤ total := by
    rcases hspec with h | h
    · exact h
    · exfalso
      have hgt := h s.toNat hst
      rw [hsEq] at hgt
      omega
  have hge : s.toNat ≤ level total c := by
    by_cases hlt : level total c < s.toNat
    · have hf := greatestLe_greatest
          (fun L => decide (levelSum c (Int.ofNat L) ≤ total)) total.toNat s.toNat hlt hst
      have hgt : total < levelSum c (Int.ofNat s.toNat) := by
        rw [decide_eq_false_iff_not] at hf
        exact Int.not_le.mp hf
      rw [hsEq] at hgt
      omega
    · omega
  have hle : level total c ≤ s.toNat := by
    by_cases hlt : s.toNat < level total c
    · have hs1 : s + 1 ≤ Int.ofNat (level total c) := by
        have hn : s.toNat + 1 ≤ level total c := Nat.succ_le_of_lt hlt
        have hs1eq : Int.ofNat (s.toNat + 1) = s + 1 := by
          rw [ofNat_succ, hsEq]
        rw [← hs1eq]
        exact Int.ofNat_le.mpr hn
      have hmono := levelSum_mono c hs1
      omega
    · omega
  exact Nat.le_antisymm hle hge

/-! ### The loop's share, and one marking step

  `shareOf` is the share the loop computes in the feasible case, where the
  saturating fixed sum is the exact one. The lemmas below prove the two facts
  the induction needs: the next share is at most the current one, and a
  marking step leaves at least one free entry. -/

def shareOf (total : Int) (l : List Slot) : Int :=
  (max (total - fixedSum l) 0) / (freeCount l : Int)

theorem values_range (l : List Slot) (c : List Int) (hv : values l = c)
    (hlo : ∀ x ∈ c, 0 ≤ x) (hhi : ∀ x ∈ c, x ≤ i32Max) :
    ∀ s ∈ l, 0 ≤ s.2 ∧ s.2 ≤ i32Max := by
  intro s hs
  have hmem : s.2 ∈ c := by
    have : s.2 ∈ values l := List.mem_map.mpr ⟨s, hs, rfl⟩
    rwa [hv] at this
  exact ⟨hlo s.2 hmem, hhi s.2 hmem⟩

theorem fixedSum_le_total (total : Int) (l : List Slot) (c : List Int)
    (hv : values l = c) (hlo : ∀ x ∈ c, 0 ≤ x) (hhi : ∀ x ∈ c, x ≤ i32Max)
    (hfit : isum c ≤ total) : fixedSum l ≤ total := by
  have hrange := values_range l c hv hlo hhi
  have h1 := fixedSum_le_isum_values l (fun s hs => (hrange s hs).1)
  rw [hv] at h1
  omega

theorem loopShare_eq_shareOf (total : Int) (l : List Slot) (c : List Int)
    (hlo : ∀ x ∈ c, 0 ≤ x) (hhi : ∀ x ∈ c, x ≤ i32Max)
    (hv : values l = c) (hfit : isum c ≤ total) (htotalMax : total ≤ i32Max) :
    (max (total - fixedSatSum l) 0) / (freeCount l : Int) = shareOf total l := by
  have hrange := values_range l c hv hlo hhi
  have hfsLe := fixedSum_le_total total l c hv hlo hhi hfit
  have hfsMax : fixedSum l ≤ i32Max := by
    have h1 := fixedSum_le_isum_values l (fun s hs => (hrange s hs).1)
    rw [hv] at h1
    omega
  have hsat := fixedSatSum_eq_fixedSum l hrange hfsMax
  rw [hsat, shareOf]

theorem total_lt_levelSum_succ (total : Int) (l : List Slot) (c : List Int)
    (hlo : ∀ x ∈ c, 0 ≤ x) (hhi : ∀ x ∈ c, x ≤ i32Max)
    (hv : values l = c) (hfit : isum c ≤ total)
    (habove : fixedAbove (shareOf total l) l) (hk : 0 < freeCount l) :
    total < levelSum c (shareOf total l + 1) := by
  have hfsLe := fixedSum_le_total total l c hv hlo hhi hfit
  have hkInt : 0 < (freeCount l : Int) := Int.natCast_pos.mpr hk
  have hsdef : shareOf total l = (total - fixedSum l) / (freeCount l : Int) := by
    simp [shareOf, Int.max_eq_left (show 0 ≤ total - fixedSum l by omega)]
  have hdiv : total - fixedSum l < (shareOf total l + 1) * (freeCount l : Int) := by
    rw [hsdef]
    exact Int.lt_ediv_add_one_mul_self (total - fixedSum l) hkInt
  have hbound := levelSum_succ_ge l c (shareOf total l) hv habove
  omega

theorem nextState_props (total : Int) (l : List Slot) (c : List Int)
    (hlo : ∀ x ∈ c, 1 ≤ x) (hhi : ∀ x ∈ c, x ≤ i32Max)
    (hfit : isum c ≤ total) (hv : values l = c)
    (habove : fixedAbove (shareOf total l) l)
    (hk : 0 < freeCount l)
    (hall : allFreeAtMost (shareOf total l) l = false) :
    0 < freeCount (markAll (shareOf total l) l) ∧
      shareOf total (markAll (shareOf total l) l) ≤ shareOf total l ∧
      freeCount (markAll (shareOf total l) l) < freeCount l := by
  let s := shareOf total l
  let l' := markAll s l
  have hrange := values_range l c hv (fun x hx => by have := hlo x hx; omega) hhi
  have hfsLe := fixedSum_le_total total l c hv (fun x hx => by have := hlo x hx; omega) hhi hfit
  have hkInt : 0 < (freeCount l : Int) := Int.natCast_pos.mpr hk
  have hsdef : s = (total - fixedSum l) / (freeCount l : Int) := by
    simp [s, shareOf, Int.max_eq_left (show 0 ≤ total - fixedSum l by omega)]
  have hdiv : total - fixedSum l < (s + 1) * (freeCount l : Int) := by
    rw [hsdef]
    exact Int.lt_ediv_add_one_mul_self (total - fixedSum l) hkInt
  have hbound := levelSum_succ_ge l c s hv habove
  have htotLt : total < levelSum c (s + 1) := by
    calc
      total = fixedSum l + (total - fixedSum l) := by omega
      _ < fixedSum l + (s + 1) * (freeCount l : Int) :=
        Int.add_lt_add_left hdiv (fixedSum l)
      _ ≤ levelSum c (s + 1) := hbound
  have hv' : values l' = c := by
    rw [show values l' = values l from values_markAll s l, hv]
  have hmarkEq : levelSum c (s + 1) = fixedSum l' + (s + 1) * (freeCount l' : Int) := by
    simpa [l'] using levelSum_succ_eq_fixedSum_mul_mark l c s hv habove
  have hfs'Le : fixedSum l' ≤ total :=
    fixedSum_le_total total l' c hv' (fun x hx => by have := hlo x hx; omega) hhi hfit
  have hk' : 0 < freeCount l' := by
    by_cases h : 0 < freeCount l'
    · exact h
    · have hz : freeCount l' = 0 := by omega
      have hallf := (freeCount_eq_zero_iff_all_fixed l').mp hz
      have hsum : fixedSum l' = isum (values l') := fixedSum_eq_isum_of_all_fixed l' hallf
      rw [hv'] at hsum
      have hlev : levelSum c (s + 1) = fixedSum l' := by
        rw [hmarkEq]
        simp [hz]
      omega
  have hk'Int : 0 < (freeCount l' : Int) := Int.natCast_pos.mpr hk'
  have hs'def : shareOf total l' = (total - fixedSum l') / (freeCount l' : Int) := by
    simp [shareOf, Int.max_eq_left (show 0 ≤ total - fixedSum l' by omega)]
  have hlt : total - fixedSum l' < (s + 1) * (freeCount l' : Int) := by
    have := htotLt
    rw [hmarkEq] at this
    omega
  have hlt' : shareOf total l' < s + 1 := by
    rw [hs'def]
    exact (Int.ediv_lt_iff_lt_mul hk'Int).mpr hlt
  refine ⟨?_, ?_, ?_⟩
  · simpa [l'] using hk'
  · simpa [l', s] using Int.lt_add_one_iff.mp hlt'
  · simpa [l', s] using freeCount_markAll_lt s l hall hk

/-! ### The feasible case

  Under `isum c ≤ total` the saturating arithmetic never saturates. The loop's
  share is the level, and when it stops the remaining entries are exactly the
  ones at or below it, so the result is `atLevel` at that level. -/

theorem loop_feasible (total : Int) (c : List Int)
    (hpos : ∀ x ∈ c, 1 ≤ x) (hmax : ∀ x ∈ c, x ≤ i32Max)
    (hfit : isum c ≤ total) (htotalMax : total ≤ i32Max)
    (l : List Slot) (fuel : Nat)
    (hv : values l = c)
    (hfree : 0 < freeCount l)
    (hfuel : freeCount l ≤ fuel)
    (habove : fixedAbove (shareOf total l) l) :
    ∃ s : Int, ∃ r : Nat,
      loop total l fuel = atLevel c s r ∧
      0 ≤ s ∧ levelSum c s ≤ total ∧ total < levelSum c (s + 1) ∧
      r = (total - levelSum c s).toNat := by
  induction fuel generalizing l with
  | zero => omega
  | succ fuel ih =>
      by_cases hk0 : freeCount l = 0
      · omega
      · have hk : 0 < freeCount l := Nat.pos_of_ne_zero hk0
        have hpos0 : ∀ x ∈ c, 0 ≤ x := fun x hx => by have := hpos x hx; omega
        have hrange := values_range l c hv hpos0 hmax
        have hfsLe := fixedSum_le_total total l c hv hpos0 hmax hfit
        have hfsMax : fixedSum l ≤ i32Max := by
          have h1 := fixedSum_le_isum_values l (fun s hs => (hrange s hs).1)
          rw [hv] at h1
          omega
        have hsat := fixedSatSum_eq_fixedSum l hrange hfsMax
        have hshare := loopShare_eq_shareOf total l c hpos0 hmax hv hfit htotalMax
        have havail : max (total - fixedSatSum l) 0 = total - fixedSum l := by
          rw [hsat]
          exact Int.max_eq_left (by omega)
        have havail' : max (total - fixedSum l) 0 = total - fixedSum l :=
          Int.max_eq_left (by omega)
        have hshare' : (max (total - fixedSum l) 0) / (freeCount l : Int) = shareOf total l := by
          rw [← hsat]
          exact hshare
        have hshare'' : (total - fixedSum l) / (freeCount l : Int) = shareOf total l := by
          rw [← havail']
          exact hshare'
        have hunfold : loop total l (fuel + 1) =
            (if allFreeAtMost (shareOf total l) l then
              finish (shareOf total l) (total - fixedSum l) l
             else loop total (markAll (shareOf total l) l) fuel) := by
          rw [loop, ite_eq_right hk0]
          simp only [hsat, havail', hshare'']
        rw [hunfold]
        by_cases hall : allFreeAtMost (shareOf total l) l
        · rw [ite_eq_left hall]
          let r : Nat := ((total - fixedSum l) - shareOf total l * (freeCount l : Int)).toNat
          refine ⟨shareOf total l, r, ?_, ?_, ?_, ?_, ?_⟩
          · rw [finish]
            exact finishAux_eq_atLevel l c (shareOf total l) r hv habove hall
          · have hsdef : shareOf total l = (total - fixedSum l) / (freeCount l : Int) := by
              unfold shareOf
              rw [Int.max_eq_left (by omega)]
            have hkInt : 0 < (freeCount l : Int) := Int.natCast_pos.mpr hk
            rw [hsdef]
            exact Int.ediv_nonneg (by omega) (Int.natCast_nonneg _)
          · have hsdef : shareOf total l = (total - fixedSum l) / (freeCount l : Int) := by
              unfold shareOf
              rw [Int.max_eq_left (by omega)]
            have hkInt : 0 < (freeCount l : Int) := Int.natCast_pos.mpr hk
            have hlevelS : levelSum c (shareOf total l) =
                fixedSum l + shareOf total l * (freeCount l : Int) :=
              levelSum_eq_fixedSum_add_mul l c (shareOf total l) hv habove hall
            rw [hlevelS]
            have hd := Int.ediv_mul_le (total - fixedSum l)
              (show (freeCount l : Int) ≠ 0 by omega)
            rw [← hsdef] at hd
            omega
          · exact total_lt_levelSum_succ total l c hpos0 hmax hv hfit habove hk
          · have hsdef : shareOf total l = (total - fixedSum l) / (freeCount l : Int) := by
              unfold shareOf
              rw [Int.max_eq_left (by omega)]
            have hlevelS : levelSum c (shareOf total l) =
                fixedSum l + shareOf total l * (freeCount l : Int) :=
              levelSum_eq_fixedSum_add_mul l c (shareOf total l) hv habove hall
            have hnonneg : 0 ≤ (total - fixedSum l) - shareOf total l * (freeCount l : Int) := by
              have hd := Int.ediv_mul_le (total - fixedSum l)
                (show (freeCount l : Int) ≠ 0 by omega)
              rw [← hsdef] at hd
              omega
            have hrval : total - levelSum c (shareOf total l) = Int.ofNat r := by
              rw [hlevelS]
              dsimp [r]
              rw [Int.toNat_of_nonneg hnonneg]
              omega
            rw [hrval]
            exact (Int.toNat_natCast r).symm
        · rw [ite_eq_right hall]
          have hfalse : allFreeAtMost (shareOf total l) l = false := by
            cases h : allFreeAtMost (shareOf total l) l <;> simp_all
          have hprop := nextState_props total l c hpos hmax hfit hv habove hk hfalse
          have hfree' : 0 < freeCount (markAll (shareOf total l) l) := hprop.1
          have hle' : shareOf total (markAll (shareOf total l) l) ≤ shareOf total l := hprop.2.1
          have hlt' : freeCount (markAll (shareOf total l) l) < freeCount l := hprop.2.2
          have hfuel' : freeCount (markAll (shareOf total l) l) ≤ fuel := by omega
          have hv' : values (markAll (shareOf total l) l) = c := by
            rw [values_markAll, hv]
          have habove' : fixedAbove (shareOf total (markAll (shareOf total l) l))
              (markAll (shareOf total l) l) :=
            fixedAbove_markAll (shareOf total l) (shareOf total (markAll (shareOf total l) l))
              l habove hle'
          exact ih (markAll (shareOf total l) l) hv' hfree' hfuel' habove'

/-! ### The infeasible case

  When the clamped minimums do not fit, a round either fixes every entry that
  is above the share (at least one, or the sum would fit) and the loop ends with
  every entry fixed, returning the clamped minimums unchanged. -/

theorem exists_free_of_freeCount_pos (l : List Slot) (h : 0 < freeCount l) :
    ∃ s ∈ l, s.1 = false := by
  induction l with
  | nil => simp [freeCount] at h
  | cons x xs ih =>
      rw [freeCount_cons] at h
      by_cases hx : x.1
      · have h' : 0 < freeCount xs := by
          simp [hx] at h ⊢
          exact h
        rcases ih h' with ⟨s, hs, hf⟩
        exact ⟨s, by simp [hs], hf⟩
      · have hxf : x.1 = false := by
          cases h : x.1 with
          | false => rfl
          | true => exact absurd h hx
        exact ⟨x, by simp, hxf⟩

theorem freeSum_le_mul_freeCount (l : List Slot) (s : Int)
    (h : ∀ t ∈ l, t.1 = false → t.2 ≤ s) :
    freeSum l ≤ s * (freeCount l : Int) := by
  induction l with
  | nil => simp [freeSum, freeCount]
  | cons x xs ih =>
      rw [freeSum_cons, freeCount_cons]
      have ih' := ih (fun t ht hf => h t (by simp [ht]) hf)
      by_cases hx : x.1
      · simp [hx]
        exact ih'
      · have hxf : x.1 = false := by
          cases h : x.1 with
          | false => rfl
          | true => exact absurd h hx
        have hxle := h x (by simp) hxf
        have hcast : (((if x.1 then 0 else 1) + freeCount xs : Nat) : Int)
            = 1 + (freeCount xs : Int) := by
          rw [hxf]
          simp [Int.natCast_add]
        rw [hcast, Int.mul_add, Int.mul_one]
        simp only [hxf, Bool.false_eq_true, ite_false]
        omega

theorem loop_infeasible (total : Int) (c : List Int)
    (hpos : ∀ x ∈ c, 1 ≤ x) (hmax : ∀ x ∈ c, x ≤ i32Max)
    (hinf : total < isum c) (htotalMax : total ≤ i32Max)
    (l : List Slot) (fuel : Nat)
    (hv : values l = c)
    (hfuel : freeCount l ≤ fuel) :
    loop total l fuel = c := by
  induction fuel generalizing l with
  | zero =>
      have hz : freeCount l = 0 := by omega
      simp [loop, hv]
  | succ fuel ih =>
      let s : Int := (max (total - fixedSatSum l) 0) / (freeCount l : Int)
      by_cases hk0 : freeCount l = 0
      · rw [loop, ite_eq_left hk0]
        exact hv
      · have hk : 0 < freeCount l := Nat.pos_of_ne_zero hk0
        have hpos0 : ∀ x ∈ c, 0 ≤ x := fun x hx => by have := hpos x hx; omega
        have hrange := values_range l c hv hpos0 hmax
        have hval1 : ∀ t ∈ l, 1 ≤ t.2 := by
          intro t ht
          have hmem : t.2 ∈ c := by
            have : t.2 ∈ values l := List.mem_map.mpr ⟨t, ht, rfl⟩
            rwa [hv] at this
          exact hpos t.2 hmem
        have hunfold : loop total l (fuel + 1) =
            (if allFreeAtMost s l then finish s (max (total - fixedSatSum l) 0) l
             else loop total (markAll s l) fuel) := by
          rw [loop, ite_eq_right hk0]
        have hall : allFreeAtMost s l = false := by
          by_cases hA : max (total - fixedSatSum l) 0 = 0
          · have hs0 : s = 0 := by
              dsimp [s]
              rw [hA, Int.zero_ediv]
            rcases exists_free_of_freeCount_pos l hk with ⟨t, ht, htf⟩
            have ht1 := hval1 t ht
            have hgt : s < t.2 := by omega
            exact (allFreeAtMost_false s l).mpr ⟨t, ht, htf, hgt⟩
          · have hApos : 0 < max (total - fixedSatSum l) 0 := by omega
            have htakenLt : fixedSatSum l < total := by omega
            have hsatMin := fixedSatSum_eq_min l hrange
            have hfixEq : fixedSum l = fixedSatSum l := by
              by_cases hle : fixedSum l ≤ i32Max
              · rw [Int.min_eq_left hle] at hsatMin
                omega
              · have hge : i32Max ≤ fixedSum l := by omega
                rw [Int.min_eq_right hge] at hsatMin
                omega
            have hshareLe : s * (freeCount l : Int)
                ≤ max (total - fixedSatSum l) 0 := by
              have hd := Int.ediv_mul_le (max (total - fixedSatSum l) 0)
                (show (freeCount l : Int) ≠ 0 by omega)
              simpa [s] using hd
            by_cases hallt : allFreeAtMost s l = true
            · exfalso
              have hfreeLe : freeSum l ≤ s * (freeCount l : Int) :=
                freeSum_le_mul_freeCount l s
                  ((allFreeAtMost_true s l).mp hallt)
              have hsum := isum_values_eq l
              rw [hv] at hsum
              have hAeq : max (total - fixedSatSum l) 0 = total - fixedSatSum l :=
                Int.max_eq_left (by omega)
              omega
            · have hfalse : allFreeAtMost s l = false := by
                cases hb : allFreeAtMost s l with
                | false => rfl
                | true => exact absurd hb hallt
              exact hfalse
        have hlt := freeCount_markAll_lt s l hall hk
        have hfuel' : freeCount (markAll s l) ≤ fuel := by omega
        have hv' : values (markAll s l) = c := by
          rw [values_markAll, hv]
        have hnot : ¬ allFreeAtMost s l = true := by
          rw [hall]
          simp
        rw [hunfold, ite_eq_right hnot]
        exact ih (markAll s l) hv' hfuel'

/-! ### `reference` is `waterfill` -/

@[simp] theorem freeCount_start (c : List Int) : freeCount (start c) = c.length := by
  induction c with
  | nil => simp [start]
  | cons x xs ih =>
      change 1 + freeCount (start xs) = xs.length + 1
      rw [ih]
      omega

/-- The Rust cap uses `i32::saturating_sub`; over a non-empty list and an
    `i32` total that is the same as the unbounded subtraction `cap`. -/
theorem capSat_eq_cap (total : Int) (n : Nat) (hn : 0 < n) (htotalMax : total ≤ i32Max) :
    capSat total n = cap total n := by
  have hn1 : 1 ≤ n := hn
  have hnInt : (1 : Int) ≤ Int.ofNat n := Int.ofNat_le.mpr hn1
  have hx0 : 0 ≤ Int.ofNat n - 1 := by omega
  have hdMax : total - (Int.ofNat n - 1) ≤ i32Max := by omega
  have hmin1 : i32Min < 1 := by simp [i32Min]
  have h1max : 1 ≤ i32Max := by simp [i32Max]
  unfold capSat cap
  by_cases hlo : total - (Int.ofNat n - 1) < i32Min
  · have hsat : i32SatSub total (Int.ofNat n - 1) = i32Min := by
      unfold i32SatSub
      rw [Int.max_eq_right (by omega)]
      rw [Int.min_eq_left (by simp [i32Min, i32Max])]
    rw [hsat]
    have hd1 : total - (Int.ofNat n - 1) < 1 := by omega
    rw [Int.max_eq_right (by omega), Int.max_eq_right (by omega)]
  · have hd0 : i32Min ≤ total - (Int.ofNat n - 1) := by omega
    have hsat : i32SatSub total (Int.ofNat n - 1) = total - (Int.ofNat n - 1) := by
      unfold i32SatSub
      rw [Int.max_eq_left (by omega), Int.min_eq_left hdMax]
    rw [hsat]

theorem clampedReference_eq_clamped (total : Int) (mins : List Int)
    (hne : 0 < mins.length) (htotalMax : total ≤ i32Max) :
    clampedReference total mins = clamped total mins := by
  unfold clampedReference clamped
  rw [capSat_eq_cap total mins.length hne htotalMax]

theorem reference_eq_waterfill (total : Int) (mins : List Int)
    (_htotalLo : i32Min ≤ total) (htotalHi : total ≤ i32Max)
    (hlen : (mins.length : Int) ≤ i32Max) :
    reference total mins = waterfill total mins := by
  by_cases hnil : mins = []
  · subst hnil
    simp [reference, waterfill, clampedReference, clamped, loop, start, atLevel]
  · have hne : 0 < mins.length := by
      cases mins with
      | nil => exact absurd rfl hnil
      | cons _ _ => simp [List.length_cons]
    have hclamp := clampedReference_eq_clamped total mins hne htotalHi
    unfold reference
    rw [hclamp]
    generalize hc : clamped total mins = c
    have hneC : 0 < c.length := by
      rw [← hc, clamped_length]
      exact hne
    have hpos : ∀ x ∈ c, 1 ≤ x := by
      intro x hx
      rw [← hc] at hx
      exact clamped_entry_ge_one total mins x hx
    have hpos0 : ∀ x ∈ c, 0 ≤ x := fun x hx => by have := hpos x hx; omega
    have hcapLe : cap total c.length ≤ i32Max := by
      rw [← hc, clamped_length]
      unfold cap
      apply Int.max_le.mpr
      constructor
      · change total - ((mins.length : Int) - 1) ≤ i32Max
        have hn1 : (1 : Int) ≤ (mins.length : Int) := Int.ofNat_le.mpr hne
        omega
      · simp [i32Max]
    have hcapLe' : cap total mins.length ≤ i32Max := by
      rw [← hc, clamped_length] at hcapLe
      exact hcapLe
    have hmax : ∀ x ∈ c, x ≤ i32Max := by
      intro x hx
      rw [← hc] at hx
      simp only [clamped, List.mem_map] at hx
      rcases hx with ⟨m, _, rfl⟩
      exact Int.le_trans (Int.min_le_right _ _) hcapLe'
    have hfuel : freeCount (start c) ≤ mins.length := by
      rw [freeCount_start, ← hc, clamped_length]
      exact Nat.le_refl _
    by_cases hfit : isum c ≤ total
    · obtain ⟨s, r, hloop, hs0, hfitS, hnextS, hr⟩ :=
        loop_feasible total c hpos hmax hfit htotalHi (start c) mins.length
          (values_start c) (by rw [freeCount_start]; exact hneC)
          hfuel (fixedAbove_start (shareOf total (start c)) c)
      have hleTotal : s ≤ total := by
        have h1 := levelSum_ge_self c s hpos0 hs0 hneC
        omega
      have ht0 : 0 ≤ total := by omega
      have hbound : s ≤ Int.ofNat total.toNat := by
        simpa [Int.toNat_of_nonneg ht0] using hleTotal
      have hlevel : level total c = s.toNat :=
        level_eq_of_bounds total c s hs0 hleTotal hfitS hnextS hbound
      have hsEq : Int.ofNat (level total c) = s := by
        rw [hlevel]
        exact Int.toNat_of_nonneg hs0
      have hrEq : (total - levelSum c (Int.ofNat (level total c))).toNat = r := by
        rw [hsEq]
        exact hr.symm
      unfold waterfill
      rw [hc, ite_eq_left hfit, hrEq, hsEq]
      exact hloop
    · have hinf : total < isum c := by omega
      have hloop := loop_infeasible total c hpos hmax hinf htotalHi (start c) mins.length
        (values_start c) hfuel
      unfold waterfill
      rw [hc, ite_eq_right hfit]
      exact hloop

/-! ### Concrete cross-checks

  The same shapes the Rust tests use; `decide` evaluates the definitions. -/

example : reference 100 [0, 0, 0] = [34, 33, 33] := by decide

example : reference 100 [60, 0] = [60, 40] := by decide

example : reference 100 [0, 70, 0] = [15, 70, 15] := by decide

example : reference 100 [80, 80] = [80, 80] := by decide

example : reference 570 [580, 0] = [569, 1] := by decide

example : reference 2 [0, 0, 0] = [1, 1, 1] := by decide

example : reference 100 [] = [] := by decide

example : reference 5 [7] = [5] := by decide

example : reference 100 [10, 60, 30] = waterfill 100 [10, 60, 30] := by decide

end ScootLayout
