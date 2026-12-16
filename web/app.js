const $ = (id) => document.getElementById(id);

const commandSelect = $("command");
const subcommandSelect = $("subcommand");
const paramsBox = $("params");
const helpText = $("help");
const form = $("form");
const runButton = $("run");
const statusText = $("status");
const resultBox = $("result");
const copyButton = $("copy-result");
const cliText = $("cli");
const readyMessage = "パラメータを入れて「計算する」を押してください";

const invalidMessage = "入力内容を確認してください。";

let commands = [];
let invoke;

function el(tag, attrs = {}, children = []) {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) {
    if (k === "class") e.className = v;
    else if (k === "text") e.textContent = v;
    else if (v === true) e.setAttribute(k, "");
    else if (v !== false && v !== undefined) e.setAttribute(k, v);
  }
  for (const c of children) e.append(c);
  return e;
}

function today() {
  const d = new Date();
  const p = (n) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`;
}

function currentCommand() {
  return commands.find((c) => c.Name === commandSelect.value);
}

function currentSubcommand() {
  return currentCommand()?.Subcommands.find((s) => s.Name === subcommandSelect.value);
}

function scalarInput(type, name, required) {
  switch (type.Kind) {
    case "date": {
      const input = el("input", { type: "date", name, required, value: required ? today() : undefined });
      input.addEventListener("input", () => {
        input.setCustomValidity(input.value && !/^\d{4}-\d{2}-\d{2}$/.test(input.value)
          ? "年は西暦4桁で入力してください。" : "");
      });
      return input;
    }
    case "nat":
      return el("input", { type: "text", name, inputmode: "numeric", pattern: "[0-9]+",
        title: "0以上の整数を半角数字で入力してください。", required });
    case "decimal":
      return el("input", { type: "text", name, inputmode: "decimal", pattern: "[0-9]+(\\.[0-9])?",
        title: "小数第1位までの数を半角数字で入力してください。", required });
    case "enum": {
      const s = el("select", { name, required });
      if (!required) s.append(el("option", { value: "", text: "（指定しない）" }));
      for (const v of type.Values) s.append(el("option", { value: v, text: v }));
      return s;
    }
    default:
      return el("input", { type: "text", name, required });
  }
}

function structRow(fields, onRemove) {
  const row = el("div", { class: "struct-row" });
  for (const f of fields) {
    row.append(el("label", {}, [
      el("span", { text: f.Name }),
      scalarInput(f.Type, f.Name, true),
    ]));
  }
  const remove = el("button", { type: "button", class: "ghost", text: "削除", "aria-label": "この行を削除" });
  remove.addEventListener("click", () => onRemove(row));
  row.append(remove);
  return row;
}

function paramField(p) {
  const id = `p-${p.Name}`;
  const helpId = `${id}-help`;
  const label = el("span", { class: "param-name" }, [
    el("code", { text: `--${p.Name}` }),
    p.Required ? el("span", { class: "required", text: "必須" }) : "",
  ]);
  const help = el("small", { id: helpId, class: "param-help", text: p.Help });
  const grouped = ["enum-list", "struct-list"].includes(p.Type.Kind);
  const wrap = el(grouped ? "fieldset" : "div", { class: "param" });

  switch (p.Type.Kind) {
    case "flag": {
      const input = el("select", { id, required: p.Required, "aria-describedby": helpId });
      input.append(
        el("option", { value: "", text: "（既定値）" }),
        el("option", { value: "true", text: "有効" }),
        el("option", { value: "false", text: "無効" }),
      );
      wrap.append(el("label", { for: id }, [label]), input, help);
      return wrap;
    }
    case "enum-list": {
      const box = el("div", { class: "choices" });
      for (const v of p.Type.Values) {
        box.append(el("label", { class: "check" }, [el("input", { type: "checkbox", value: v }), v]));
      }
      wrap.setAttribute("aria-describedby", helpId);
      wrap.append(el("legend", {}, [label]), box, help);
      return wrap;
    }
    case "struct-list": {
      const rows = el("div", { class: "struct-rows" });
      const add = el("button", { type: "button", class: "ghost", text: "行を足す" });
      function updateRemoveButtons() {
        for (const button of rows.querySelectorAll("button")) {
          button.disabled = p.Required && rows.children.length === 1;
        }
      }
      function removeRow(row) {
        const next = row.nextElementSibling ?? row.previousElementSibling;
        row.remove();
        updateRemoveButtons();
        (next?.querySelector("input, select") ?? add).focus();
        update();
      }
      add.addEventListener("click", () => {
        const row = structRow(p.Type.Fields, removeRow);
        rows.append(row);
        updateRemoveButtons();
        row.querySelector("input, select")?.focus();
        update();
      });
      if (p.Required) rows.append(structRow(p.Type.Fields, removeRow));
      updateRemoveButtons();
      wrap.setAttribute("aria-describedby", helpId);
      wrap.append(el("legend", {}, [label]), rows, add, help);
      return wrap;
    }
    default: {
      const input = scalarInput(p.Type, p.Key, p.Required);
      input.id = id;
      input.setAttribute("aria-describedby", helpId);
      wrap.append(el("label", { for: id }, [label]), input, help);
      return wrap;
    }
  }
}

function collect() {
  const params = {};
  const output = form.elements.output.value;
  const argv = [commandSelect.value, subcommandSelect.value, "--output", output];
  for (const [i, p] of currentSubcommand().Params.entries()) {
    const wrap = paramsBox.children[i];
    const option = `--${p.Name}`;
    switch (p.Type.Kind) {
      case "flag": {
        const value = wrap.querySelector("select").value;
        if (value !== "") {
          params[p.Key] = value === "true";
          argv.push(params[p.Key] ? option : `--no-${p.Name}`);
        }
        break;
      }
      case "enum-list": {
        const values = [...wrap.querySelectorAll("input:checked")].map((input) => input.value);
        if (values.length) {
          params[p.Key] = values;
          argv.push(option, ...values);
        }
        break;
      }
      case "struct-list": {
        const rows = [...wrap.querySelectorAll(".struct-row")].map((row) =>
          Object.fromEntries(p.Type.Fields.map((f) => [f.Name, row.querySelector(`[name="${f.Name}"]`).value])),
        );
        if (rows.length) {
          params[p.Key] = rows;
          argv.push(option, ...rows.map((r) => Object.entries(r).map(([k, v]) => `${k}=${v}`).join(",")));
        }
        break;
      }
      default: {
        // Lean accepts digit strings, so no integer is rounded through JavaScript Number.
        const value = wrap.querySelector("input, select").value;
        if (value !== "") {
          params[p.Key] = value;
          argv.push(option, value);
        }
      }
    }
  }
  return { params, argv, output };
}

function shellArgument(value) {
  return /^[A-Za-z0-9_.,=:-]+$/.test(value) ? value : "'" + value.replaceAll("'", "'\\''") + "'";
}

function update() {
  if (!currentSubcommand()) return;
  if (!resultBox.hidden || statusText.textContent === invalidMessage) {
    resultBox.hidden = true;
    resultBox.textContent = "";
    resultBox.classList.remove("error");
    copyButton.disabled = true;
    statusText.textContent = readyMessage;
  }
  const { argv } = collect();
  cliText.textContent = `ritsuryo ${argv.map(shellArgument).join(" ")}`;
}

function renderParams() {
  const sub = currentSubcommand();
  helpText.textContent = sub.Help;
  paramsBox.replaceChildren(...sub.Params.map(paramField));
  update();
}

function renderSubcommands() {
  const cmd = currentCommand();
  subcommandSelect.replaceChildren(
    ...cmd.Subcommands.map((s) => el("option", { value: s.Name, text: s.Name })),
  );
  renderParams();
}

function run() {
  if (!invoke) return;
  for (const [i, p] of currentSubcommand().Params.entries()) {
    if (p.Type.Kind === "enum-list" && p.Required) {
      const wrap = paramsBox.children[i];
      wrap.querySelector("input")?.setCustomValidity(
        wrap.querySelector("input:checked") ? "" : "1つ以上選択してください。",
      );
    }
  }
  if (!form.reportValidity()) {
    statusText.textContent = invalidMessage;
    return;
  }
  const { params, output } = collect();
  resultBox.hidden = false;
  try {
    const started = performance.now();
    resultBox.textContent = invoke(commandSelect.value, subcommandSelect.value, JSON.stringify(params), output);
    const ms = (performance.now() - started).toFixed(1);
    resultBox.classList.remove("error");
    copyButton.disabled = false;
    statusText.textContent = `計算しました（${ms} ms）`;
  } catch (e) {
    let failure;
    try {
      failure = JSON.parse(e);
    } catch {
      // Runtime errors may not use the structured CLI error format.
    }
    resultBox.textContent = failure?.Message ?? String(e);
    resultBox.classList.add("error");
    copyButton.disabled = true;
    statusText.textContent = `計算できませんでした（終了コード ${failure?.Code ?? 255}）`;
  }
}

copyButton.addEventListener("click", async () => {
  if (copyButton.disabled) return;
  const result = resultBox.textContent;
  let message;
  try {
    await navigator.clipboard.writeText(result);
    message = "結果をコピーしました。";
  } catch {
    message = "コピーできませんでした。結果を選択して手動でコピーしてください。";
  }
  if (!copyButton.disabled && resultBox.textContent === result) statusText.textContent = message;
});
commandSelect.addEventListener("change", renderSubcommands);
subcommandSelect.addEventListener("change", renderParams);
form.addEventListener("input", update);
form.addEventListener("submit", (ev) => {
  ev.preventDefault();
  run();
});

try {
  const wasm = await import("./pkg/ritsuryo_wasm.js");
  await wasm.default();
  commands = JSON.parse(wasm.describe());
  commandSelect.replaceChildren(
    ...commands.map((c) => el("option", { value: c.Name, text: `${c.Name} — ${c.Help}` })),
  );
  renderSubcommands();
  invoke = wasm.invoke;
  commandSelect.disabled = false;
  subcommandSelect.disabled = false;
  runButton.disabled = false;
  statusText.textContent = readyMessage;
} catch (e) {
  statusText.textContent = `WebAssembly を読み込めませんでした: ${e}`;
}
