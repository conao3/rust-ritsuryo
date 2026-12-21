import Leanassay
import RitsuryoRs.Api

deriving instance Inhabited, DecidableEq for Ritsuryo.Tax.Income.Result

open Plausible

instance (priority := high) : Arbitrary Int where
  arbitrary := do
    let offset ← Gen.choose Nat 0 80 (by decide)
    return 1951 + Int.ofNat offset.val

instance (priority := high) : Arbitrary Nat where
  arbitrary := do
    let branch ← Gen.choose Nat 0 2 (by decide)
    if branch.val = 0 then
      return (← Gen.choose Nat 0 32 (by decide)).val
    else if branch.val = 1 then
      return (← Gen.choose Nat 0 50000000 (by decide)).val
    else
      let values := #[0, 999, 1000, 1001, 2012, 2013, 2026, 2027, 2047, 2048,
        1949999, 1950000, 1950001, 3300000, 6950000, 9000000, 18000000, 40000000]
      return values[(← Gen.choose Nat 0 (values.size - 1) (by decide)).val]!

#assay RitsuryoRs.Api.invoke
#assay RitsuryoRs.Api.isHoliday
#assay RitsuryoRs.Api.holidayYearInRange
#assay RitsuryoRs.Api.holidays

-- A zero base satisfies the lower bound and divisibility. The upper bounds
-- distinguish the default result from each base rounded down to 1,000 yen.
private theorem incomeTax_base_upper_bounds (year ordinary retirement timber : Nat) :
    let r := RitsuryoRs.Api.incomeTax year ordinary retirement timber
    ordinary < r.ordinaryBase + 1000 ∧ retirement < r.retirementBase + 1000 ∧
      timber < r.timberBase + 1000 := by
  have h := RitsuryoRs.Api.incomeTax_bases year ordinary retirement timber
  exact ⟨h.1.2.1, h.2.1.2.1, h.2.2.2.1⟩

#assay RitsuryoRs.Api.incomeTax using incomeTax_base_upper_bounds
  RitsuryoRs.Api.incomeTax_ordinary_spec RitsuryoRs.Api.incomeTax_timber_spec
