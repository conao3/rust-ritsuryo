// Pure form formatting, validation and error parsing helpers for the web UI.

export const DATE_MIN = "0001-01-01";
export const DATE_MAX = "9999-12-31";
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

export function parseInvokeError(error) {
  let failure;
  try {
    failure = JSON.parse(error);
  } catch {
    // Runtime errors may not use the structured CLI error format.
  }
  if (failure && typeof failure === "object" && !Array.isArray(failure)) {
    return {
      code: failure.Code ?? 255,
      message: failure.Message ?? String(error),
    };
  }
  return {
    code: 255,
    message: String(error),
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
