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

end ScootLayout
