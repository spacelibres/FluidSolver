module
public import FluidMath.ScaleRecovery
import Mathlib.Tactic.FieldSimp
public import Mathlib.Algebra.Module.LinearMap.Basic

@[expose] public section
namespace FluidMath.ResponseSelection
variable {K : Type*} [Field K]

/-- A probe measures gain g. A coefficient read in its response units needs one conversion. -/
theorem calibrated (g a q : K) (hg : g ≠ 0) (hq : q ≠ 0) :
    ((g*a)*(g*q))/(g*(g*q)) = a := by
  field_simp

/-- Orthogonal response shapes isolate their own coefficient even in a mixture. -/
theorem read_one {V : Type*} [AddCommMonoid V] [Module K V]
    (r : V →ₗ[K] K) (v w : V) (a : K) (h : r w = 0) (hv : r v ≠ 0) :
    r (a • v + w) / r v = a := by
  rw [map_add, map_smul, h, add_zero, smul_eq_mul]
  exact mul_div_cancel_right₀ _ hv

theorem missing {V : Type*} [AddCommMonoid V] [Module K V]
    (r : V →ₗ[K] K) (v w u : V) (a : K) (h : r w = 0) (hv : r v ≠ 0)
    (hu : r u = 0) (ha : a ≠ 0) : a • v + w ≠ u := by
  intro eq
  have t := read_one r v w a h hv
  rw [eq, hu, zero_div] at t
  exact ha t.symm

/-- Terms erased by cancellation cannot be counted from a linear readout. -/
theorem silent {V : Type*} [AddCommGroup V] [Module K V]
    (r : V →ₗ[K] K) (x y : V) : r (x + y - y) = r x := by
  rw [add_sub_cancel_right]

theorem owned (p x y z g : K) :
    g*(p-x) + g*(x-y) + g*(y-z) = g*(p-z) := by
  rw [← mul_add, ← mul_add, ScaleRecovery.own_once]

end FluidMath.ResponseSelection
