module
public import FluidMath.Consensus
public import Mathlib.Algebra.Order.Field.Basic
import Mathlib.Tactic.Linarith

@[expose] public section
namespace FluidMath.Resolution

variable {K : Type*} [Field K] [LinearOrder K] [IsStrictOrderedRing K]

/-- If every component of the best match has residual in [-r,r],
a component within w of it lies in the expanded residual interval. -/
theorem retain (f a b r w : K)
    (ha : -r ≤ f-a ∧ f-a ≤ r) (hab : -w ≤ a-b ∧ a-b ≤ w) :
    -(r+w) ≤ f-b ∧ f-b ≤ r+w := by
  have h := Consensus.same_query f b a
  constructor <;> linarith [ha.1, ha.2, hab.1, hab.2]

/-- Minima and maxima along a periodic line bound all of its translates. -/
theorem span (a b lo hi w : K) (ha : lo ≤ a ∧ a ≤ hi)
    (hb : lo ≤ b ∧ b ≤ hi) (hw : hi-lo ≤ w) :
    -w ≤ a-b ∧ a-b ≤ w := by
  constructor <;> linarith [ha.1, ha.2, hb.1, hb.2]

theorem translated (f a b r lo hi w : K)
    (hr : -r ≤ f-a ∧ f-a ≤ r) (ha : lo ≤ a ∧ a ≤ hi)
    (hb : lo ≤ b ∧ b ≤ hi) (hw : hi-lo ≤ w) :
    -(r+w) ≤ f-b ∧ f-b ≤ r+w :=
  retain f a b r w hr (span a b lo hi w ha hb hw)

/-- Two proposed outputs too far apart cannot both fit one truth
within the stated per-component tolerance. -/
theorem separated (p q u v t e : K)
    (h : e+e < (p-q)+(u-v)) :
    ¬ ((p+u)-t ≤ e ∧ t-(q+v) ≤ e) := by
  intro hfit
  linarith [Consensus.prediction_gap p q u v, hfit.1, hfit.2]

end FluidMath.Resolution
