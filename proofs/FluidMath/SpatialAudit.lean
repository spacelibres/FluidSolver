module
public import Mathlib.Algebra.Order.Field.Basic
public import Mathlib.Tactic.Ring

@[expose] public section
namespace FluidMath.SpatialAudit
variable {K : Type*} [Field K] [LinearOrder K] [IsStrictOrderedRing K]

/-- Four parallel columns running through a two-cell-thick block. -/
structure Faces (K : Type*) where
  lo : Fin 4 → K
  mid : Fin 4 → K
  hi : Fin 4 → K

def four (x : Fin 4 → K) := x 0 + x 1 + x 2 + x 3

def fine (f : Faces K) (n : K) :=
  four (fun i => n * (f.mid i - f.lo i) + n * (f.hi i - f.mid i)) / 8

def coarse (f : Faces K) (n : K) :=
  n / 2 * (four f.hi / 4 - four f.lo / 4)

theorem cancel (f : Faces K) (n : K) : fine f n = coarse f n := by
  unfold fine coarse four
  ring

theorem commute (x y z : Faces K) (n : K) :
    fine x n + fine y n + fine z n = coarse x n + coarse y n + coarse z n := by
  rw [cancel x, cancel y, cancel z]

theorem hidden (a : K) (ha : a ≠ 0) :
    ∃ f : Fin 4 → K, four f / 4 = 0 ∧ f 0 ≠ 0 := by
  let q : Fin 4 → K := fun i => if i.val % 2 = 0 then a else -a
  refine ⟨q, ?_, ha⟩
  change (a + -a + a + -a) / 4 = 0
  ring

end FluidMath.SpatialAudit
