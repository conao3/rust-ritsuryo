// Runs the WebAssembly module under Node and compares it with values the Lean CLI prints.
import { spawnSync } from "node:child_process";
import { readFile } from "node:fs/promises";
import assert from "node:assert/strict";
import { initSync, describe, invoke, isHoliday } from "./pkg/ritsuryo_wasm.js";

initSync({ module: await readFile(new URL("./pkg/ritsuryo_wasm_bg.wasm", import.meta.url)) });

const commands = JSON.parse(describe());
assert.ok(commands.some((c) => c.Name === "income-tax"));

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
  (e) => JSON.parse(e).Code === 252,
);
assert.throws(
  () => invoke("holiday", "check-holiday", JSON.stringify({ Date: "2026-02-30" }), "json"),
  (e) => JSON.parse(e).Code === 254,
);

assert.throws(
  () => invoke("income-tax", "compute-tax", '{"TaxYear":2025,"TaxableIncome":01}', "json"),
  (e) => JSON.parse(e).Code === 252,
);
assert.throws(
  () => invoke("income-tax", "compute-tax", '{"TaxYear":2025,"TaxableIncome":-1}', "json"),
  (e) => JSON.parse(e).Message.includes("TaxableIncome"),
);
assert.throws(
  () => invoke("income-tax", "compute-tax", "{}", "xml"),
  (e) => JSON.parse(e).Code === 252,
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

const cli = process.env.RITSURYO_CLI;
if (cli) {
  const cases = [
    ["income-tax", "compute-tax", "text",
      { TaxYear: 2025, TaxableIncome: 5000000 }, ["--tax-year", "2025", "--taxable-income", "5000000"]],
    ["income-tax", "compute-tax", "table",
      { TaxYear: 2025, TaxableIncome: 5000000 }, ["--tax-year", "2025", "--taxable-income", "5000000"]],
    ["consumption-tax", "compute-invoice-tax", "json",
      { Items: [{ Price: "9007199254740993", Rate: "standard" }] },
      ["--items", "Price=9007199254740993,Rate=standard"]],
    ["holiday", "check-holiday", "json",
      { Date: "2024-01-02", NewYearGeneralHoliday: false },
      ["--date", "2024-01-02", "--no-new-year-general-holiday"]],
  ];
  for (const [command, subcommand, format, params, options] of cases) {
    const result = spawnSync(cli, ["--output", format, command, subcommand, ...options], { encoding: "utf8" });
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
      const failure = JSON.parse(e);
      return failure.Code === result.status && result.stderr.trimEnd() === "ritsuryo: error: " + failure.Message;
    },
  );
}

console.log("wasm: ok");
