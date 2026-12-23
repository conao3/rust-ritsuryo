import Audit.Generators

-- A zero base satisfies the lower bound and divisibility. The upper bounds
-- distinguish the default result from each base rounded down to 1,000 yen.
private theorem incomeTax_base_upper_bounds (year ordinary retirement timber : Nat) :
    let r := RitsuryoRs.Api.incomeTax year ordinary retirement timber
    ordinary < r.ordinaryBase + 1000 ∧ retirement < r.retirementBase + 1000 ∧
      timber < r.timberBase + 1000 := by
  have h := RitsuryoRs.Api.incomeTax_bases year ordinary retirement timber
  exact ⟨h.1.2.1, h.2.1.2.1, h.2.2.2.1⟩

private def expectedIncomeTax (ordinary retirement timber : Nat) : Nat :=
  Ritsuryo.Tax.Income.incomeTaxCentsSpec (Ritsuryo.Tax.taxBase ordinary) / 100 +
    Ritsuryo.Tax.Income.incomeTaxCentsSpec (Ritsuryo.Tax.taxBase retirement) / 100 +
    Ritsuryo.Tax.Income.timberTaxCentsSpec (Ritsuryo.Tax.taxBase timber) / 100

private def expectedReconstructionTax (year it : Nat) : Nat :=
  if year ≤ 2012 then 0
  else if year ≤ 2026 then it * 21 / 1000
  else if year ≤ 2047 then it * 11 / 1000
  else 0

private def expectedDefenseTax (year it : Nat) : Nat :=
  if year ≤ 2026 then 0 else it * 10 / 1000

-- Derived solely from the public RitsuryoRs.Api incomeTax theorems so that every
-- remaining field of Result is checked against input-determined values.
private theorem incomeTax_surtax_and_totals_from_specs (year ordinary retirement timber : Nat) :
    let r := RitsuryoRs.Api.incomeTax year ordinary retirement timber
    let it := expectedIncomeTax ordinary retirement timber
    let rt := expectedReconstructionTax year it
    let dt := expectedDefenseTax year it
    r.incomeTax = it ∧
    (2013 ≤ year ∧ year ≤ 2047 → r.reconstructionTax = rt) ∧
    (2027 ≤ year → r.defenseTax = dt) ∧
    r.total = it + rt + dt ∧
    r.payable = (it + rt + dt) / 100 * 100 := by
  have ho := RitsuryoRs.Api.incomeTax_ordinary_spec year ordinary retirement timber
  have hr := RitsuryoRs.Api.incomeTax_retirement_spec year ordinary retirement timber
  have ht := RitsuryoRs.Api.incomeTax_timber_spec year ordinary retirement timber
  have hs := RitsuryoRs.Api.incomeTax_surtax_and_totals year ordinary retirement timber
  dsimp only [expectedIncomeTax, expectedReconstructionTax, expectedDefenseTax] at *
  have hit : (RitsuryoRs.Api.incomeTax year ordinary retirement timber).incomeTax =
      Ritsuryo.Tax.Income.incomeTaxCentsSpec (Ritsuryo.Tax.taxBase ordinary) / 100 +
        Ritsuryo.Tax.Income.incomeTaxCentsSpec (Ritsuryo.Tax.taxBase retirement) / 100 +
        Ritsuryo.Tax.Income.timberTaxCentsSpec (Ritsuryo.Tax.taxBase timber) / 100 := by
    omega
  rw [hit] at hs
  have htot := hs.2.2.2.1
  rw [hs.2.1, hs.2.2.1] at htot
  refine ⟨hit, ?_, ?_, htot, ?_⟩
  case refine_1 =>
    intro _
    exact hs.2.1
  case refine_2 =>
    intro _
    exact hs.2.2.1
  case refine_3 =>
    have hp1 := hs.2.2.2.2.1
    have hp2 := hs.2.2.2.2.2.1
    have hp3 := hs.2.2.2.2.2.2
    omega

#assay RitsuryoRs.Api.incomeTax using incomeTax_base_upper_bounds
  RitsuryoRs.Api.incomeTax_ordinary_spec
  RitsuryoRs.Api.incomeTax_retirement_spec
  RitsuryoRs.Api.incomeTax_timber_spec
  incomeTax_surtax_and_totals_from_specs
