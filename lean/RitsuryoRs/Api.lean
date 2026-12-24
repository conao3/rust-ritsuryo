import Ritsuryo
import Ritsuryo.Cli.Commands
import Ritsuryo.Cli.Render

/-!
# The functions the Rust crate exports

leanfran compiles this module, with everything it calls in `ritsuryo`, to one Rust module in
`crates/ritsuryo/src/generated/`.

- `invoke` runs a subcommand of the `ritsuryo` CLI on parameters given as a JSON object, through
  the same command table, value checks and computations as the CLI, without IO. It also limits the
  numbers of heirs, whose shares take one row per heir.
- `describe` gives the command table as JSON, from which the web page builds its forms.
- `isHoliday`, `holidays` and `incomeTax` call the library functions directly, with Rust types.
- `isHolidayChecked` and `incomeTaxChecked` reject the inputs outside the range that `isHoliday`
  and `incomeTax` support, with the exit code of the CLI.
-/

namespace RitsuryoRs.Api

open Ritsuryo Ritsuryo.Cli

/-- A failed `invoke`: the exit code of the CLI (252, 254 or 255) and its message. -/
structure Failure where
  code : UInt32
  message : String

/-- The kind of a row of the holiday table. -/
inductive HolidayKind where
  | national
  | treatedAsNational
  | specialLaw
  | rest

/-- A row of the holiday table of a year. -/
structure HolidayEntry where
  month : Nat
  day : Nat
  name : String
  kind : HolidayKind

private def failureOf (e : CliError) : Failure := ⟨e.code, e.message⟩

private def outputFormatOf : String → Except CliError OutputFormat
  | "json" => pure .json
  | "text" => pure .text
  | "table" => pure .table
  | v => throw (usageError s!"--output には json | text | table を渡す（{v} は使えない）")

private def renderOutput (fmt : OutputFormat) (title : String) (j : Json) : String :=
  match fmt with
  | .json => Json.pretty j ++ "\n"
  | .text => renderText j
  | .table => renderTable title j

/-- Checks that every key names a parameter of `sub` and that none repeats. It stops at the first
wrong key, so `seen` never outgrows the parameters of `sub`. -/
private def checkKeys (sub : Subcommand) (seen : List String) : List String → Except CliError Unit
  | [] => .ok ()
  | key :: rest =>
    if sub.params.any (fun p => p.key == key) then
      if key ∈ seen then .error (usageError s!"{key} が重複している")
      else checkKeys sub (key :: seen) rest
    else .error (usageError s!"{key} は {sub.name} のパラメータではない")

/-- Checks the fields of `params` (keys in PascalCase, as the CLI's JSON output names them)
against the parameters of `sub`, the same way the CLI checks its command line. -/
private def bindFields (sub : Subcommand) (fields : Array (String × Json)) :
    Except CliError Args := do
  let mut values : Array (String × Json) := #[]
  for (key, v) in fields do
    match sub.params.find? (fun p => p.key == key) with
    | none => throw (usageError s!"{key} は {sub.name} のパラメータではない")
    | some p => values := values.push (key, ← checkValue p v)
  for p in sub.params do
    if p.required && !(values.any (fun kv => kv.1 == p.key)) then
      throw (usageError s!"{p.key} は必須")
  return ⟨values⟩

private def bindJson (sub : Subcommand) : Json → Except CliError Args
  | .obj fields => do
    checkKeys sub [] (fields.toList.map (·.1))
    bindFields sub fields
  | _ => .error (usageError "パラメータには JSON のオブジェクトを渡す")

/-- The largest number of heirs of each kind. -/
private def maxHeirCount : Nat := 1000

private def heirCountKeys : List String :=
  ["BiologicalChildren", "AdoptedChildren", "Ascendants", "FullSiblings", "HalfSiblings"]

private def checkHeirCounts (args : Args) : Except CliError Unit :=
  match heirCountKeys.find? (fun key => maxHeirCount < (args.nat? key).getD 0) with
  | some key => .error (domainError s!"{key} は {maxHeirCount} 人まで")
  | none => .ok ()

private def invokeCore (command subcommand paramsJson output : String) : Except CliError String := do
  let fmt ← outputFormatOf output
  let cmd ← match commands.find? (fun c => c.name == command) with
    | some c => pure c
    | none => throw (usageError s!"コマンド {command} はない")
  let sub ← match cmd.subcommands.find? (fun s => s.name == subcommand) with
    | some s => pure s
    | none => throw (usageError s!"サブコマンド {subcommand} はない")
  let params ← match Json.parse paramsJson with
    | .ok j => pure j
    | .error e => throw (usageError s!"パラメータの JSON を解析できない: {e}")
  let args ← bindJson sub params
  checkHeirCounts args
  let j ← sub.run args
  return renderOutput fmt (pascalCase sub.name) j

/-- Runs `ritsuryo <command> <subcommand>` with the parameters in `paramsJson` (a JSON object
with PascalCase keys, such as `{"TaxYear": 2025, "TaxableIncome": 5000000}`), and renders the
result as `output` (`json`, `text` or `table`), as the CLI prints it. -/
def invoke (command subcommand paramsJson output : String) : Except Failure String :=
  (invokeCore command subcommand paramsJson output).mapError failureOf

private def paramTypeJson : ParamType → Json
  | .date => .obj #[("Kind", .str "date")]
  | .nat => .obj #[("Kind", .str "nat")]
  | .flag => .obj #[("Kind", .str "flag")]
  | .decimal => .obj #[("Kind", .str "decimal")]
  | .enum vs => .obj #[("Kind", .str "enum"), ("Values", .arr (vs.toArray.map .str))]
  | .enumList vs => .obj #[("Kind", .str "enum-list"), ("Values", .arr (vs.toArray.map .str))]
  | .structList fields =>
    .obj #[("Kind", .str "struct-list"),
      ("Fields", .arr (fields.toArray.map fun (k, t) =>
        .obj #[("Name", .str k), ("Type", match t with
          | .nat => .obj #[("Kind", .str "nat")]
          | .decimal => .obj #[("Kind", .str "decimal")]
          | .date => .obj #[("Kind", .str "date")]
          | .enum vs => .obj #[("Kind", .str "enum"), ("Values", .arr (vs.toArray.map .str))]
          | _ => .obj #[("Kind", .str "string")])]))]

/-- The bounds outside which the parameter `key` of the subcommand `sub` fails with code 254. -/
private def boundsJson (sub key : String) : Array (String × Json) :=
  if key ∈ heirCountKeys then #[("Maximum", .num maxHeirCount)]
  else match sub, key with
    | "compute-tax", "TaxYear" => #[("Minimum", .num 2015)]
    | "list-holidays", "Year" =>
      #[("Minimum", .num Holiday.Data.firstYear), ("Maximum", .num Holiday.Data.lastYear)]
    | "check-holiday", "Date" =>
      #[("Minimum", dateJson ⟨Holiday.Data.firstYear, 1, 1⟩),
        ("Maximum", dateJson ⟨Holiday.Data.lastYear, 12, 31⟩)]
    | _, _ => #[]

private def paramJson (sub : Subcommand) (p : Param) : Json :=
  let type := match paramTypeJson p.type with
    | .obj fields => .obj (fields ++ boundsJson sub.name p.key)
    | j => j
  .obj #[("Name", .str p.name), ("Key", .str p.key), ("Help", .str p.help),
    ("Required", .bool p.required), ("Type", type)]

/-- The command table of the CLI as JSON: the commands, their subcommands and parameters. The
type of a parameter with a limited range has its `Minimum` and `Maximum`. -/
def describe : String :=
  Json.pretty (.arr (commands.toArray.map fun c =>
    .obj #[("Name", .str c.name), ("Help", .str c.help),
      ("Subcommands", .arr (c.subcommands.toArray.map fun s =>
        .obj #[("Name", .str s.name), ("Help", .str s.help),
          ("Params", .arr (s.params.toArray.map (paramJson s)))]))]))

/-- Whether the day is a holiday under 国民の祝日に関する法律 (a row of the holiday table). -/
def isHoliday (year : Int) (month day : Nat) : Bool :=
  Holiday.isHoliday ⟨year, month, day⟩

/-- Whether the year is in the range of the holiday table. -/
def holidayYearInRange (year : Int) : Bool :=
  Holiday.inRange ⟨year, 1, 1⟩

private def kindOf : Holiday.EntryKind → HolidayKind
  | .national => .national
  | .treatedAsNational => .treatedAsNational
  | .specialLaw => .specialLaw
  | .rest => .rest

private theorem kindOf_injective {a b : Holiday.EntryKind} (h : kindOf a = kindOf b) : a = b := by
  cases a <;> cases b <;> cases h <;> rfl

/-- `isHoliday`, with code 254 for a date that does not exist or a year outside the range of the
holiday table. -/
def isHolidayChecked (year : Int) (month day : Nat) : Except Failure Bool :=
  let date : Date := ⟨year, month, day⟩
  if ¬date.Valid then
    .error { code := 254, message := s!"{dateText date} は存在しない日付" }
  else if holidayYearInRange year then .ok (isHoliday year month day)
  else
    .error { code := 254, message := s!"{dateText date} は祝日データの範囲\
      （{Holiday.Data.firstYear} から {Holiday.Data.lastYear} 年）の外" }

/-- The rows of the holiday table of the year (empty outside the range of the table). -/
def holidays (year : Int) : List HolidayEntry :=
  (Holiday.entriesOf year).map fun e => ⟨e.month, e.day, e.name, kindOf e.kind⟩

/-- 所得税法 第89条 with 復興特別所得税 and 防衛特別所得税, on the taxable incomes in yen. -/
def incomeTax (year ordinary retirement timber : Nat) : Tax.Income.Result :=
  Tax.Income.compute year ordinary retirement timber

/-- `incomeTax`, with code 254 for a tax year before the rate table of 第89条 is in force. -/
def incomeTaxChecked (year ordinary retirement timber : Nat) :
    Except Failure Tax.Income.Result :=
  if year < 2015 then
    .error { code := 254, message := s!"{year} 年分は扱えない。所得税法第89条の現行の税率表は\
      2015 年分以後に適用される" }
  else .ok (incomeTax year ordinary retirement timber)

private theorem checkKeys_error_code (sub : Subcommand) (seen keys : List String) (e : CliError)
    (h : checkKeys sub seen keys = .error e) : e.code = 252 := by
  induction keys generalizing seen with
  | nil => simp [checkKeys] at h
  | cons key rest ih =>
    simp only [checkKeys] at h
    split at h
    case isTrue =>
      split at h
      case isTrue => cases h; rfl
      case isFalse => exact ih _ h
    case isFalse => cases h; rfl

private theorem checkKeys_ok_nodup (sub : Subcommand) (seen keys : List String)
    (h : checkKeys sub seen keys = .ok ()) : keys.Nodup ∧ ∀ key ∈ keys, key ∉ seen := by
  induction keys generalizing seen with
  | nil => simp
  | cons key rest ih =>
    simp only [checkKeys] at h
    split at h
    case isFalse => cases h
    case isTrue =>
      split at h
      case isTrue => cases h
      case isFalse hseen =>
        have ⟨hnodup, hrest⟩ := ih _ h
        refine ⟨List.nodup_cons.mpr ⟨fun hmem => hrest key hmem List.mem_cons_self, hnodup⟩, ?_⟩
        intro k hk
        rcases List.mem_cons.mp hk with rfl | hk
        case inl => exact hseen
        case inr => exact fun hs => hrest k hk (List.mem_cons_of_mem _ hs)

private theorem bindJson_not_object (sub : Subcommand) (j : Json)
    (h : ∀ fields, j ≠ .obj fields) :
    ∃ e, bindJson sub j = .error e ∧ e.code = 252 := by
  cases j with
  | obj fields => exact absurd rfl (h fields)
  | _ => exact ⟨_, rfl, rfl⟩

private theorem bindJson_duplicate_key (sub : Subcommand) (fields : Array (String × Json))
    (h : ¬(fields.toList.map (·.1)).Nodup) :
    ∃ e, bindJson sub (.obj fields) = .error e ∧ e.code = 252 := by
  cases hk : checkKeys sub [] (fields.toList.map (·.1)) with
  | ok u => exact absurd (checkKeys_ok_nodup sub [] _ hk).1 h
  | error e =>
    refine ⟨e, ?_, checkKeys_error_code sub [] _ e hk⟩
    simp only [bindJson, hk]
    rfl

private theorem invoke_bind_error (command subcommand paramsJson : String) (j : Json)
    (hparse : Json.parse paramsJson = .ok j)
    (hbind : ∀ sub, ∃ e, bindJson sub j = .error e ∧ e.code = 252) :
    match invoke command subcommand paramsJson "json" with
    | .error e => e.code = 252
    | .ok _ => False := by
  simp only [invoke, invokeCore, outputFormatOf, bind, pure, Except.pure, Except.bind, hparse]
  cases commands.find? (fun c => c.name == command) with
  | none => rfl
  | some c =>
    cases hs : c.subcommands.find? (fun s => s.name == subcommand) with
    | none => simp only [hs]; rfl
    | some sub =>
      have ⟨e, he, hcode⟩ := hbind sub
      simp only [hs, he]
      exact hcode

/-- Parameters that are JSON but not an object, `null` included, are a usage error. -/
theorem invoke_params_not_object (command subcommand paramsJson : String)
    (h : (match Json.parse paramsJson with
      | .ok (.obj _) => false
      | .ok _ => true
      | .error _ => false) = true) :
    match invoke command subcommand paramsJson "json" with
    | .error e => e.code = 252
    | .ok _ => False := by
  split at h
  case h_1 => cases h
  case h_2 j hnot hparse =>
    exact invoke_bind_error command subcommand paramsJson j hparse
      fun sub => bindJson_not_object sub j hnot
  case h_3 => cases h

/-- A parameter object that repeats a key is a usage error. -/
theorem invoke_duplicate_key (command subcommand paramsJson : String)
    (h : (match Json.parse paramsJson with
      | .ok (.obj fields) => !decide (fields.toList.map (·.1)).Nodup
      | _ => false) = true) :
    match invoke command subcommand paramsJson "json" with
    | .error e => e.code = 252
    | .ok _ => False := by
  split at h
  case h_1 fields hparse =>
    exact invoke_bind_error command subcommand paramsJson _ hparse
      fun sub => bindJson_duplicate_key sub fields (by simpa using h)
  case h_2 => cases h

/-- `checkHeirCounts` accepts exactly the parameters with at most `maxHeirCount` heirs of each
kind, and fails with code 254 otherwise. -/
private theorem checkHeirCounts_spec (args : Args) :
    match checkHeirCounts args with
    | .ok _ => ∀ key ∈ heirCountKeys, (args.nat? key).getD 0 ≤ maxHeirCount
    | .error e =>
      e.code = 254 ∧ ∃ key ∈ heirCountKeys, maxHeirCount < (args.nat? key).getD 0 := by
  unfold checkHeirCounts
  cases h : heirCountKeys.find? (fun key => maxHeirCount < (args.nat? key).getD 0) with
  | none =>
    intro key hkey
    have := List.find?_eq_none.mp h key hkey
    simpa using this
  | some key =>
    exact ⟨rfl, key, List.mem_of_find?_eq_some h, by simpa using List.find?_some h⟩

theorem invoke_invalid_output (command subcommand paramsJson output : String)
    (h : output ≠ "json" ∧ output ≠ "text" ∧ output ≠ "table") :
    match invoke command subcommand paramsJson output with
    | .error e => e.code = 252
    | .ok _ => False := by
  rcases h with ⟨hj, ht, htb⟩
  have ho :
      outputFormatOf output =
        .error (usageError s!"--output には json | text | table を渡す（{output} は使えない）") := by
    unfold outputFormatOf
    split <;> first | (simp_all; done) | rfl
  simp only [invoke, invokeCore, ho, bind, Except.bind, Except.mapError, failureOf, usageError]

theorem invoke_unknown_command (command subcommand paramsJson : String)
    (h : commands.find? (fun c => c.name == command) = none) :
    match invoke command subcommand paramsJson "json" with
    | .error e => e.code = 252
    | .ok _ => False := by
  simp only [invoke, invokeCore, outputFormatOf, bind, pure, Except.pure, Except.bind, h]
  rfl

theorem invoke_unknown_subcommand (command subcommand paramsJson : String)
    (h : ((commands.find? (fun c => c.name == command)).map
      fun c => (c.subcommands.find? (fun s => s.name == subcommand)).isNone) = some true) :
    match invoke command subcommand paramsJson "json" with
    | .error e => e.code = 252
    | .ok _ => False := by
  simp only [invoke, invokeCore, outputFormatOf, bind, pure, Except.pure, Except.bind]
  cases hc : commands.find? (fun c => c.name == command) with
  | none => simp [hc] at h
  | some c =>
    simp only [hc, Option.map_some, Option.some.injEq, Option.isNone_iff_eq_none] at h
    simp [h]
    rfl

theorem isHoliday_iff_mem_holidays (year : Int) (month day : Nat) :
    isHoliday year month day = true ↔
      ∃ e ∈ holidays year, e.month = month ∧ e.day = day := by
  simp only [isHoliday, Holiday.isHoliday, Holiday.entry?, List.find?_isSome,
    Bool.and_eq_true, beq_iff_eq, holidays, List.mem_map]
  constructor
  case mp =>
    rintro ⟨e, he, hm, hd⟩
    exact ⟨⟨e.month, e.day, e.name, kindOf e.kind⟩, ⟨e, he, rfl⟩, hm, hd⟩
  case mpr =>
    rintro ⟨_, ⟨e, he, rfl⟩, hm, hd⟩
    exact ⟨e, he, hm, hd⟩

theorem holidayYearInRange_iff (year : Int) :
    holidayYearInRange year = true ↔ 1955 ≤ year ∧ year ≤ 2027 := by
  simp only [holidayYearInRange, Holiday.inRange, Holiday.Data.firstYear,
    Holiday.Data.lastYear, Bool.and_eq_true]
  constructor
  case mp =>
    rintro ⟨h₁, h₂⟩
    exact ⟨of_decide_eq_true h₁, of_decide_eq_true h₂⟩
  case mpr =>
    rintro ⟨h₁, h₂⟩
    exact ⟨decide_eq_true h₁, decide_eq_true h₂⟩

theorem isHolidayChecked_ok_iff (year : Int) (month day : Nat) (b : Bool) :
    isHolidayChecked year month day = .ok b ↔
      (⟨year, month, day⟩ : Date).Valid ∧ (1955 ≤ year ∧ year ≤ 2027) ∧
        isHoliday year month day = b := by
  rw [← holidayYearInRange_iff]
  unfold isHolidayChecked
  dsimp only
  split
  case isTrue h => simp [h]
  case isFalse h =>
    have hvalid := Decidable.not_not.mp h
    split
    case isTrue hrange => simp [hvalid, hrange]
    case isFalse hrange => simp [hrange]

theorem isHolidayChecked_error_code (year : Int) (month day : Nat) :
    match isHolidayChecked year month day with
    | .error e => e.code = 254
    | .ok _ => True := by
  unfold isHolidayChecked
  dsimp only
  by_cases hvalid : (⟨year, month, day⟩ : Date).Valid
  case neg => simp only [hvalid, not_false_eq_true, ite_true]
  case pos =>
    by_cases hrange : holidayYearInRange year = true
    case pos => simp [hvalid, hrange]
    case neg => simp [hvalid, hrange]

theorem holidays_length (year : Int) :
    (holidays year).length = (Holiday.entriesOf year).length := by
  simp [holidays]

theorem holidays_entries (year : Int) :
    holidays year = (Holiday.entriesOf year).map fun e =>
      { month := e.month
        day := e.day
        name := e.name
        kind := match e.kind with
          | .national => .national
          | .treatedAsNational => .treatedAsNational
          | .specialLaw => .specialLaw
          | .rest => .rest } := by
  rfl

theorem incomeTax_bases (year ordinary retirement timber : Nat) :
    let r := incomeTax year ordinary retirement timber
    (r.ordinaryBase ≤ ordinary ∧ ordinary < r.ordinaryBase + 1000 ∧
      r.ordinaryBase % 1000 = 0) ∧
    (r.retirementBase ≤ retirement ∧ retirement < r.retirementBase + 1000 ∧
      r.retirementBase % 1000 = 0) ∧
    (r.timberBase ≤ timber ∧ timber < r.timberBase + 1000 ∧
      r.timberBase % 1000 = 0) := by
  simp only [incomeTax, Tax.Income.compute, Tax.taxBase, Tax.floorTo]
  omega

theorem incomeTax_ordinary_spec (year ordinary retirement timber : Nat) :
    100 * (incomeTax year ordinary retirement timber).ordinaryTax =
      Tax.Income.incomeTaxCentsSpec (Tax.taxBase ordinary) := by
  exact (Tax.Income.tax1_quick_eq_spec ordinary).2

theorem incomeTax_retirement_spec (year ordinary retirement timber : Nat) :
    100 * (incomeTax year ordinary retirement timber).retirementTax =
      Tax.Income.incomeTaxCentsSpec (Tax.taxBase retirement) := by
  exact (Tax.Income.tax1_quick_eq_spec retirement).2

theorem incomeTax_timber_spec (year ordinary retirement timber : Nat) :
    100 * (incomeTax year ordinary retirement timber).timberTax =
      Tax.Income.timberTaxCentsSpec (Tax.taxBase timber) := by
  exact (Tax.Income.tax5_timber timber).1

theorem incomeTax_surtax_and_totals (year ordinary retirement timber : Nat) :
    let r := incomeTax year ordinary retirement timber
    r.incomeTax = r.ordinaryTax + r.retirementTax + r.timberTax ∧
    r.reconstructionTax =
      (if year ≤ 2012 then 0
       else if year ≤ 2026 then r.incomeTax * 21 / 1000
       else if year ≤ 2047 then r.incomeTax * 11 / 1000
       else 0) ∧
    r.defenseTax =
      (if year ≤ 2026 then 0 else r.incomeTax * 10 / 1000) ∧
    r.total = r.incomeTax + r.reconstructionTax + r.defenseTax ∧
    r.payable ≤ r.total ∧
    r.total < r.payable + 100 ∧
    r.payable % 100 = 0 := by
  dsimp only [incomeTax, Tax.Income.compute, Tax.Income.incomeTax, Tax.Income.surtax,
    Tax.Income.reconstructionPermille, Tax.Income.defensePermille, Tax.finalAmount, Tax.floorTo]
  repeat' split
  all_goals omega

theorem incomeTaxChecked_supported (year ordinary retirement timber : Nat) (h : 2015 ≤ year) :
    incomeTaxChecked year ordinary retirement timber =
      .ok (incomeTax year ordinary retirement timber) := by
  simp only [incomeTaxChecked, ite_eq_right (Nat.not_lt.mpr h)]

theorem incomeTaxChecked_unsupported (year ordinary retirement timber : Nat) (h : year < 2015) :
    match incomeTaxChecked year ordinary retirement timber with
    | .error e => e.code = 254
    | .ok _ => False := by
  simp only [incomeTaxChecked, ite_eq_left h]

end RitsuryoRs.Api
