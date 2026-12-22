import Ritsuryo
import Ritsuryo.Cli.Commands
import Ritsuryo.Cli.Render

/-!
# The functions the Rust crate exports

leanfran compiles this module, with everything it calls in `ritsuryo`, to one Rust module in
`crates/ritsuryo/src/generated/`.

- `invoke` runs a subcommand of the `ritsuryo` CLI on parameters given as a JSON object, through
  the same command table, value checks and computations as the CLI, without IO.
- `describe` gives the command table as JSON, from which the web page builds its forms.
- `isHoliday`, `holidays` and `incomeTax` call the library functions directly, with Rust types.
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

/-- Checks the fields of `params` (keys in PascalCase, as the CLI's JSON output names them)
against the parameters of `sub`, the same way the CLI checks its command line. -/
private def bindJson (sub : Subcommand) (params : Json) : Except CliError Args := do
  let fields ← match params with
    | .obj fields => pure fields
    | .null => pure #[]
    | _ => throw (usageError "パラメータには JSON のオブジェクトを渡す")
  let mut values : Array (String × Json) := #[]
  for (key, v) in fields do
    match sub.params.find? (fun p => p.key == key) with
    | none => throw (usageError s!"{key} は {sub.name} のパラメータではない")
    | some p => values := (values.filter (fun kv => kv.1 != key)).push (key, ← checkValue p v)
  for p in sub.params do
    if p.required && !(values.any (fun kv => kv.1 == p.key)) then
      throw (usageError s!"{p.key} は必須")
  return ⟨values⟩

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

private def paramJson (p : Param) : Json :=
  .obj #[("Name", .str p.name), ("Key", .str p.key), ("Help", .str p.help),
    ("Required", .bool p.required), ("Type", paramTypeJson p.type)]

/-- The command table of the CLI as JSON: the commands, their subcommands and parameters. -/
def describe : String :=
  Json.pretty (.arr (commands.toArray.map fun c =>
    .obj #[("Name", .str c.name), ("Help", .str c.help),
      ("Subcommands", .arr (c.subcommands.toArray.map fun s =>
        .obj #[("Name", .str s.name), ("Help", .str s.help),
          ("Params", .arr (s.params.toArray.map paramJson))]))]))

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

/-- The rows of the holiday table of the year (empty outside the range of the table). -/
def holidays (year : Int) : List HolidayEntry :=
  (Holiday.entriesOf year).map fun e => ⟨e.month, e.day, e.name, kindOf e.kind⟩

/-- 所得税法 第89条 with 復興特別所得税 and 防衛特別所得税, on the taxable incomes in yen. -/
def incomeTax (year ordinary retirement timber : Nat) : Tax.Income.Result :=
  Tax.Income.compute year ordinary retirement timber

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

end RitsuryoRs.Api
