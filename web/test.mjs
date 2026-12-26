// Runs the WebAssembly module and pure form helpers under Node, and optionally compares against the native Lean CLI.
import { spawnSync } from "node:child_process";
import { readFile } from "node:fs/promises";
import assert from "node:assert/strict";
import {
  COPY_DISABLED_REASON,
  DATE_MAX,
  DATE_MIN,
  LAST_ROW_DISABLED_REASON,
  OUTPUT_FORMATS,
  boundsText,
  buildSubmission,
  dateValidityMessage,
  defaultParamValues,
  formatCliCommand,
  holidayRangeText,
  invokeFailure,
  natValidityMessage,
  selectionFromQuery,
  selectionToQuery,
  shellArgument,
} from "./form-logic.js";
import {
  describe,
  holidays,
  incomeTax,
  initSync,
  invoke,
  isHoliday,
  tryIsHoliday,
  yearInRange,
} from "./pkg/ritsuryo_wasm.js";

initSync({ module: await readFile(new URL("./pkg/ritsuryo_wasm_bg.wasm", import.meta.url)) });

// Pure form-logic unit tests (DOM-independent).
assert.equal(DATE_MIN, "0001-01-01");
assert.equal(DATE_MAX, "9999-12-31");
assert.ok(COPY_DISABLED_REASON.length > 0);
assert.ok(LAST_ROW_DISABLED_REASON.length > 0);

assert.equal(shellArgument("income-tax"), "income-tax");
assert.equal(shellArgument("Price=1000,Rate=standard"), "Price=1000,Rate=standard");
assert.equal(shellArgument(""), "''");
assert.equal(shellArgument("two words"), "'two words'");
assert.equal(shellArgument("a'b"), "'a'\\''b'");
assert.equal(shellArgument("勤労感謝の日"), "'勤労感謝の日'");
assert.equal(
  formatCliCommand(["holiday", "check-holiday", "--output", "table", "--date", "2026-11-23"]),
  "ritsuryo holiday check-holiday --output table --date 2026-11-23",
);

assert.equal(dateValidityMessage(""), "");
assert.equal(dateValidityMessage("2026-11-23"), "");
assert.notEqual(dateValidityMessage("20261-11-23"), "");
assert.notEqual(dateValidityMessage("2026-1-3"), "");

assert.deepEqual(
  invokeFailure(Object.assign(new Error("bad input"), { code: 252 })),
  { code: 252, message: "bad input" },
);
assert.deepEqual(invokeFailure(new Error("trap")), { code: 255, message: "trap" });
assert.deepEqual(invokeFailure("plain failure"), { code: 255, message: "plain failure" });

assert.equal(boundsText({ Kind: "nat" }), "");
assert.equal(boundsText({ Kind: "nat", Minimum: 2015 }), "2015 以上");
assert.equal(boundsText({ Kind: "nat", Maximum: 1000 }), "1000 以下");
assert.equal(boundsText({ Kind: "nat", Minimum: 1955, Maximum: 2027 }), "1955 から 2027 まで");
const yearType = { Kind: "nat", Minimum: 1955, Maximum: 2027 };
for (const value of ["", "abc", "1955", "2027"]) assert.equal(natValidityMessage(value, yearType), "");
for (const value of ["1954", "2028", "9".repeat(40)]) assert.notEqual(natValidityMessage(value, yearType), "");
assert.equal(natValidityMessage("9".repeat(40), { Kind: "nat" }), "");

const commands = JSON.parse(describe());
assert.ok(commands.some((c) => c.Name === "income-tax"));
assert.match(holidayRangeText(commands), /^祝日表の対応範囲: 1955年から\d{4}年$/);
assert.equal(holidayRangeText([]), "");

// The URL query names the command, the subcommand and the output format.
const firstSelection = { command: commands[0].Name, subcommand: commands[0].Subcommands[0].Name, output: "table" };
assert.equal(OUTPUT_FORMATS[0], "table");
assert.deepEqual(selectionFromQuery("", commands), firstSelection);
assert.deepEqual(selectionFromQuery("?command=x&subcommand=compute-tax&output=xml", commands), firstSelection);
assert.deepEqual(selectionFromQuery("?command=holiday&subcommand=x", commands), {
  command: "holiday",
  subcommand: "list-holidays",
  output: "table",
});
for (const command of commands) {
  for (const subcommand of command.Subcommands) {
    for (const output of OUTPUT_FORMATS) {
      const selection = { command: command.Name, subcommand: subcommand.Name, output };
      assert.deepEqual(selectionFromQuery(selectionToQuery("", selection), commands), selection);
    }
  }
}
assert.equal(
  selectionToQuery("?lang=ja&output=json", { command: "age", subcommand: "compute-age", output: "text" }),
  "?lang=ja&output=text&command=age&subcommand=compute-age",
);

// Verify flag (--flag / --no-flag) and struct-list formatting.
const checkHolidaySub = commands
  .find((c) => c.Name === "holiday")
  .Subcommands.find((s) => s.Name === "check-holiday");
assert.deepEqual(
  buildSubmission(
    "holiday",
    checkHolidaySub,
    { Date: "2026-01-02", HolidayClasses: ["sunday", "national-holiday"], NewYearGeneralHoliday: "false" },
    "json",
  ),
  {
    params: {
      Date: "2026-01-02",
      HolidayClasses: ["sunday", "national-holiday"],
      NewYearGeneralHoliday: false,
    },
    argv: [
      "holiday",
      "check-holiday",
      "--output",
      "json",
      "--date",
      "2026-01-02",
      "--holiday-classes",
      "sunday",
      "national-holiday",
      "--no-new-year-general-holiday",
    ],
    output: "json",
  },
);
assert.deepEqual(
  buildSubmission(
    "holiday",
    checkHolidaySub,
    { Date: "2026-01-02", HolidayClasses: [], NewYearGeneralHoliday: "true" },
    "table",
  ).argv,
  ["holiday", "check-holiday", "--output", "table", "--date", "2026-01-02", "--new-year-general-holiday"],
);

const invoiceSub = commands
  .find((c) => c.Name === "consumption-tax")
  .Subcommands.find((s) => s.Name === "compute-invoice-tax");
const emptyRowsSubmission = buildSubmission(
  "consumption-tax",
  invoiceSub,
  { Items: [{ Price: "", Rate: "" }] },
  "table",
);
assert.deepEqual(emptyRowsSubmission.params, {});
assert.deepEqual(emptyRowsSubmission.argv, ["consumption-tax", "compute-invoice-tax", "--output", "table"]);

const partialAndCompleteSubmission = buildSubmission(
  "consumption-tax",
  invoiceSub,
  {
    Items: [
      { Price: "", Rate: "standard" },
      { Price: "1000", Rate: "reduced" },
    ],
  },
  "json",
);
assert.equal(partialAndCompleteSubmission.params.Items.length, 2);
assert.deepEqual(partialAndCompleteSubmission.argv, [
  "consumption-tax",
  "compute-invoice-tax",
  "--output",
  "json",
  "--items",
  "Price=1000,Rate=reduced",
]);

// Exercise form collection across every subcommand in describe().
function sampleScalar(paramName, type) {
  switch (type.Kind) {
    case "date":
      return "2026-04-20";
    case "nat":
      if (paramName.endsWith("Year")) return "2026";
      if (paramName === "Age") return "20";
      return "1000";
    case "decimal":
      return "1.4";
    case "enum":
      return type.Values[0];
    default:
      return "1";
  }
}

for (const cmd of commands) {
  for (const sub of cmd.Subcommands) {
    const defaults = defaultParamValues(sub, "2026-04-20");
    const defaultSubmission = buildSubmission(cmd.Name, sub, defaults, "table");
    assert.equal(defaultSubmission.argv[0], cmd.Name);
    assert.equal(defaultSubmission.argv[1], sub.Name);
    const defaultCommand = formatCliCommand(defaultSubmission.argv);
    if (cmd.Name === "holiday" && sub.Name === "check-holiday") {
      assert.equal(defaultCommand, "ritsuryo holiday check-holiday --output table --date 2026-04-20");
    }

    const rawValues = { ...defaults };
    const hasRequired = sub.Params.some((p) => p.Required);
    for (const [idx, p] of sub.Params.entries()) {
      if (!p.Required && (hasRequired || idx > 0)) continue;
      if (p.Type.Kind === "enum-list" && rawValues[p.Key].length === 0) {
        rawValues[p.Key] = [p.Type.Values[0]];
      } else if (p.Type.Kind === "struct-list") {
        rawValues[p.Key] = [
          Object.fromEntries(p.Type.Fields.map((f) => [f.Name, sampleScalar(f.Name, f.Type)])),
        ];
      } else if (p.Type.Kind === "flag") {
        rawValues[p.Key] = "true";
      } else if (rawValues[p.Key] === "") {
        rawValues[p.Key] = sampleScalar(p.Key, p.Type);
      }
    }
    if (cmd.Name === "period" && sub.Name === "compute-expiry") {
      rawValues.Days = "10";
    }
    const submission = buildSubmission(cmd.Name, sub, rawValues, "json");
    const parsed = JSON.parse(invoke(cmd.Name, sub.Name, JSON.stringify(submission.params), submission.output));
    assert.equal(parsed.SchemaVersion, "1", `${cmd.Name} ${sub.Name}`);
  }
}

const tax = JSON.parse(
  invoke("income-tax", "compute-tax", JSON.stringify({ TaxYear: 2025, TaxableIncome: 5000000 }), "json"),
);
assert.equal(tax.Result.IncomeTax, 572500);
assert.equal(tax.Result.Payable, 584500);

const holiday = JSON.parse(invoke("holiday", "check-holiday", JSON.stringify({ Date: "2026-11-23" }), "json"));
assert.equal(holiday.Result.NationalHoliday.Name, "勤労感謝の日");
assert.equal(isHoliday(2026, 11, 23), true);
assert.equal(isHoliday(2026, 11, 24), false);

assert.throws(
  () => invoke("income-tax", "compute-tax", "{}", "json"),
  { name: "RitsuryoError", code: 252 },
);
assert.throws(
  () => invoke("holiday", "check-holiday", JSON.stringify({ Date: "2026-02-30" }), "json"),
  { name: "RitsuryoError", code: 254 },
);

assert.throws(
  () => invoke("income-tax", "compute-tax", '{"TaxYear":2025,"TaxableIncome":01}', "json"),
  { name: "RitsuryoError", code: 252 },
);
assert.throws(
  () => invoke("income-tax", "compute-tax", '{"TaxYear":2025,"TaxableIncome":-1}', "json"),
  { code: 252, message: /TaxableIncome/ },
);
assert.throws(
  () => invoke("income-tax", "compute-tax", "{}", "xml"),
  (e) => e instanceof Error && e.code === 252 && e.message.includes("xml"),
);

const invoice = invoke(
  "consumption-tax",
  "compute-invoice-tax",
  JSON.stringify({ Items: [{ Price: "9007199254740993", Rate: "standard" }] }),
  "json",
);
assert.match(invoice, /"PriceTotal": 9007199254740993[,\n]/);
assert.match(invoice, /"TotalTax": 900719925474099[,\n]/);

for (const [year, month, day] of [
  [2026.5, 11, 23],
  [2026, 11, 23.5],
  [2026 + 2 ** 32, 11, 23],
  [2026, 11 + 2 ** 32, 23],
  [2026, 11, 23 + 2 ** 32],
  [2026, -1, 23],
  [2026, 11, Infinity],
  [NaN, 11, 23],
  [2023, 2, 29],
]) {
  assert.equal(isHoliday(year, month, day), false, [year, month, day].join("-"));
}
assert.equal(isHoliday(2019, 5, 1), true);

assert.equal(tryIsHoliday(2026, 11, 23), true);
assert.equal(tryIsHoliday(2026, 11, 24), false);
for (const [year, month, day] of [
  [1954, 1, 1],
  [2028, 1, 1],
  [2023, 2, 29],
  [2026.5, 11, 23],
  [2026, 11 + 2 ** 32, 23],
  [NaN, 11, 23],
]) {
  assert.throws(() => tryIsHoliday(year, month, day), { name: "RitsuryoError", code: 254 });
}

assert.equal(yearInRange(1955), true);
for (const year of [1954, 2028, 2026.5, 2026 + 2 ** 32, NaN, Infinity]) {
  assert.equal(yearInRange(year), false, String(year));
  assert.deepEqual(holidays(year), [], String(year));
}
assert.deepEqual(
  holidays(2026).find((h) => h.month === 11 && h.day === 23),
  { month: 11, day: 23, name: "勤労感謝の日", kind: "national" },
);

assert.deepEqual(incomeTax(2025, 5000000n, 0n, 0n), {
  ordinaryBase: 5000000n,
  retirementBase: 0n,
  timberBase: 0n,
  ordinaryTax: 572500n,
  retirementTax: 0n,
  timberTax: 0n,
  incomeTax: 572500n,
  reconstructionTax: 12022n,
  defenseTax: 0n,
  total: 584522n,
  payable: 584500n,
});
const u64Max = 2n ** 64n - 1n;
for (const [year, ...amounts] of [
  [2014, 1n, 0n, 0n],
  [2025.5, 1n, 0n, 0n],
  [2025 + 2 ** 32, 1n, 0n, 0n],
  [2025, -1n, 0n, 0n],
  [2025, 0n, u64Max + 1n, 0n],
  [2025, u64Max, u64Max, u64Max],
]) {
  assert.throws(() => incomeTax(year, ...amounts), { name: "RitsuryoError", code: 254 });
}
assert.throws(() => incomeTax(2025, 5000000, 0n, 0n), { name: "RitsuryoError", code: 252 });

// Inputs at the size limit fit in the stack of the WebAssembly module.
const manyItems = Array(8000).fill({ Price: 1, Rate: "standard" });
const manyItemsTax = JSON.parse(
  invoke("consumption-tax", "compute-invoice-tax", JSON.stringify({ Items: manyItems }), "json"),
);
assert.equal(manyItemsTax.Steps.ItemCount, manyItems.length);
assert.throws(
  () => invoke("income-tax", "compute-tax", " ".repeat(2 ** 18 + 1), "json"),
  { name: "RitsuryoError", code: 252 },
);

const declarations = await readFile(new URL("./pkg/ritsuryo_wasm.d.ts", import.meta.url), "utf8");
for (const signature of [
  "export function describe(): string;",
  "export function holidays(year: number): Holiday[];",
  "export function incomeTax(year: number, ordinary: bigint, retirement: bigint, timber: bigint): IncomeTax;",
  "export function invoke(command: string, subcommand: string, params_json: string, output: string): string;",
  "export function isHoliday(year: number, month: number, day: number): boolean;",
  "export function tryIsHoliday(year: number, month: number, day: number): boolean;",
  "export function yearInRange(year: number): boolean;",
  "export interface RitsuryoError extends Error {",
]) {
  assert.ok(declarations.includes(signature), signature);
}

const cli = process.env.RITSURYO_CLI;
if (process.env.REQUIRE_CLI === "1") {
  assert.ok(cli, "RITSURYO_CLI must be set when REQUIRE_CLI=1");
}
if (cli) {
  const cases = [
    ["income-tax", "compute-tax", "text",
      { TaxYear: 2025, TaxableIncome: 5000000 }, ["--tax-year", "2025", "--taxable-income", "5000000"]],
    ["income-tax", "compute-tax", "table",
      { TaxYear: 2025, TaxableIncome: 5000000 }, ["--tax-year", "2025", "--taxable-income", "5000000"]],
    ["period", "compute-expiry", "json",
      {
        EventDate: "2026-01-15",
        Months: 1,
        RolloverRule: "civil-142",
        HolidayClasses: ["sunday", "saturday", "national-holiday"],
        AssumeNoTradeCustom: true,
      },
      [
        "--event-date", "2026-01-15",
        "--months", "1",
        "--rollover-rule", "civil-142",
        "--holiday-classes", "sunday", "saturday", "national-holiday",
        "--assume-no-trade-custom",
      ]],
    ["age", "compute-age", "json",
      { BirthDate: "2006-04-01", AsOf: "2026-03-31" },
      ["--birth-date", "2006-04-01", "--as-of", "2026-03-31"]],
    ["deadline", "compute-appeal-deadline", "table",
      { ServedDate: "2026-04-20" },
      ["--served-date", "2026-04-20"]],
    ["inheritance-tax", "compute-total-tax", "json",
      { TaxableValueTotal: 100000000, Spouse: true, BiologicalChildren: 2 },
      ["--taxable-value-total", "100000000", "--spouse", "--biological-children", "2"]],
    ["consumption-tax", "compute-invoice-tax", "json",
      { Items: [{ Price: "9007199254740993", Rate: "standard" }] },
      ["--items", "Price=9007199254740993,Rate=standard"]],
    ["delinquency-tax", "compute-tax", "json",
      {
        Tax: 1000000,
        LegalDueDate: "2025-03-17",
        PaymentDate: "2025-06-17",
        SpecialBaseRates: [{ Year: 2025, Rate: "1.4" }],
      },
      [
        "--tax", "1000000",
        "--legal-due-date", "2025-03-17",
        "--payment-date", "2025-06-17",
        "--special-base-rates", "Year=2025,Rate=1.4",
      ]],
    ["interest-tax", "compute-tax", "json",
      {
        Tax: 1000000,
        FromDate: "2025-03-17",
        ToDate: "2025-05-31",
        SpecialBaseRates: [{ Year: 2025, Rate: "1.4" }],
      },
      [
        "--tax", "1000000",
        "--from-date", "2025-03-17",
        "--to-date", "2025-05-31",
        "--special-base-rates", "Year=2025,Rate=1.4",
      ]],
    ["penalty-tax", "compute-tax", "text",
      { Kind: "underpayment", Timing: "after-prediction", Tax: 1000000, TimelyTax: 500000, Fraud: false },
      ["--kind", "underpayment", "--timing", "after-prediction", "--tax", "1000000", "--timely-tax", "500000", "--no-fraud"]],
    ["holiday", "check-holiday", "json",
      { Date: "2024-01-02", NewYearGeneralHoliday: false },
      ["--date", "2024-01-02", "--no-new-year-general-holiday"]],
  ];
  for (const [command, subcommand, format, params, options] of cases) {
    const result = spawnSync(cli, [command, subcommand, "--output", format, ...options], { encoding: "utf8" });
    assert.ifError(result.error);
    assert.equal(result.status, 0, result.stderr);
    assert.equal(invoke(command, subcommand, JSON.stringify(params), format), result.stdout);
  }
  const invalidDate = "2023-02-29";
  const result = spawnSync(cli, ["holiday", "check-holiday", "--date", invalidDate], { encoding: "utf8" });
  assert.ifError(result.error);
  assert.equal(result.status, 254);
  assert.throws(
    () => invoke("holiday", "check-holiday", JSON.stringify({ Date: invalidDate }), "json"),
    (e) => {
      return e.code === result.status && result.stderr.trimEnd() === "ritsuryo: error: " + e.message;
    },
  );
}

console.log("wasm: ok");
