// Pure form formatting, validation and error parsing helpers for the web UI.

export const DATE_MIN = "0001-01-01";
export const DATE_MAX = "9999-12-31";
export const OUTPUT_FORMATS = ["table", "json", "text"];
export const COPY_DISABLED_REASON = "計算が成功するとコピーできます";
export const LAST_ROW_DISABLED_REASON = "必須項目のため最後の1行は削除できません";

export function shellArgument(value) {
  return /^[A-Za-z0-9_.,=:-]+$/.test(value)
    ? value
    : "'" + value.replaceAll("'", "'\\''") + "'";
}

export function formatCliCommand(argv) {
  return `ritsuryo ${argv.map(shellArgument).join(" ")}`;
}

export function dateValidityMessage(value) {
  return value && !/^\d{4}-\d{2}-\d{2}$/.test(value)
    ? "年は西暦4桁で入力してください。"
    : "";
}

// The bounds of a parameter type, as help text: empty if the type has none.
export function boundsText({ Minimum: min, Maximum: max }) {
  if (min !== undefined && max !== undefined) return `${min} から ${max} まで`;
  if (min !== undefined) return `${min} 以上`;
  if (max !== undefined) return `${max} 以下`;
  return "";
}

// Compares with BigInt, so digits beyond Number.MAX_SAFE_INTEGER are not rounded.
export function natValidityMessage(value, type) {
  if (!/^[0-9]+$/.test(value)) return "";
  const n = BigInt(value);
  const tooSmall = type.Minimum !== undefined && n < BigInt(type.Minimum);
  const tooLarge = type.Maximum !== undefined && n > BigInt(type.Maximum);
  return tooSmall || tooLarge ? `${boundsText(type)}の整数を入力してください。` : "";
}

export function holidayRangeText(commands) {
  const year = commands
    .find((c) => c.Name === "holiday")
    ?.Subcommands.find((s) => s.Name === "list-holidays")
    ?.Params.find((p) => p.Key === "Year")?.Type;
  return year?.Minimum === undefined || year?.Maximum === undefined
    ? ""
    : `祝日表の対応範囲: ${year.Minimum}年から${year.Maximum}年`;
}

// The selection a URL query names; unknown or missing names fall back to the first choice.
export function selectionFromQuery(search, commands) {
  const query = new URLSearchParams(search);
  const command = commands.find((c) => c.Name === query.get("command")) ?? commands[0];
  const subcommand =
    command.Subcommands.find((s) => s.Name === query.get("subcommand")) ?? command.Subcommands[0];
  const output = query.get("output");
  return {
    command: command.Name,
    subcommand: subcommand.Name,
    output: OUTPUT_FORMATS.includes(output) ? output : OUTPUT_FORMATS[0],
  };
}

export function selectionToQuery(search, { command, subcommand, output }) {
  const query = new URLSearchParams(search);
  query.set("command", command);
  query.set("subcommand", subcommand);
  query.set("output", output);
  return `?${query}`;
}

export function invokeFailure(error) {
  return {
    code: error?.code ?? 255,
    message: error?.message ?? String(error),
  };
}

export function defaultParamValues(subcommand, todayValue = "2026-01-01") {
  const values = {};
  for (const p of subcommand.Params) {
    switch (p.Type.Kind) {
      case "flag":
        values[p.Key] = "";
        break;
      case "enum-list":
        values[p.Key] = [];
        break;
      case "struct-list":
        values[p.Key] = p.Required
          ? [
              Object.fromEntries(
                p.Type.Fields.map((f) => [
                  f.Name,
                  f.Type.Kind === "date"
                    ? todayValue
                    : f.Type.Kind === "enum"
                      ? (f.Type.Values[0] ?? "")
                      : "",
                ]),
              ),
            ]
          : [];
        break;
      case "date":
        values[p.Key] = p.Required ? todayValue : "";
        break;
      case "enum":
        values[p.Key] = p.Required ? (p.Type.Values[0] ?? "") : "";
        break;
      default:
        values[p.Key] = "";
        break;
    }
  }
  return values;
}

export function buildSubmission(commandName, subcommand, rawValues, output = "table") {
  const params = {};
  const argv = [commandName, subcommand.Name, "--output", output];
  for (const p of subcommand.Params) {
    const option = `--${p.Name}`;
    const raw = rawValues[p.Key];
    switch (p.Type.Kind) {
      case "flag": {
        if (raw === "true" || raw === true) {
          params[p.Key] = true;
          argv.push(option);
        } else if (raw === "false" || raw === false) {
          params[p.Key] = false;
          argv.push(`--no-${p.Name}`);
        }
        break;
      }
      case "enum-list": {
        const values = Array.isArray(raw) ? raw.filter((v) => v !== "") : [];
        if (values.length > 0) {
          params[p.Key] = values;
          argv.push(option, ...values);
        }
        break;
      }
      case "struct-list": {
        const rows = (Array.isArray(raw) ? raw : []).map((row) =>
          Object.fromEntries(
            p.Type.Fields.map((f) => [f.Name, String(row?.[f.Name] ?? "")]),
          ),
        );
        const nonEmptyRows = rows.filter((row) =>
          p.Type.Fields.some((f) => row[f.Name] !== ""),
        );
        if (nonEmptyRows.length > 0) {
          params[p.Key] = nonEmptyRows;
        }
        const completeRows = nonEmptyRows.filter((row) =>
          p.Type.Fields.every((f) => row[f.Name] !== ""),
        );
        if (completeRows.length > 0) {
          argv.push(
            option,
            ...completeRows.map((row) =>
              p.Type.Fields.map((f) => `${f.Name}=${row[f.Name]}`).join(","),
            ),
          );
        }
        break;
      }
      default: {
        // Lean accepts digit strings, so no integer is rounded through JavaScript Number.
        const value = String(raw ?? "");
        if (value !== "") {
          params[p.Key] = value;
          argv.push(option, value);
        }
        break;
      }
    }
  }
  return { params, argv, output };
}
