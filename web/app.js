import {
  COPY_DISABLED_REASON,
  DATE_MAX,
  DATE_MIN,
  LAST_ROW_DISABLED_REASON,
  buildSubmission,
  dateValidityMessage,
  formatCliCommand,
  parseInvokeError,
} from "./form-logic.js";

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

function setCopyEnabled(enabled) {
  copyButton.disabled = !enabled;
  if (enabled) copyButton.removeAttribute("title");
  else copyButton.title = COPY_DISABLED_REASON;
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

function scalarInput(type, field, required) {
  switch (type.Kind) {
    case "date": {
      const input = el("input", {
        type: "date",
        "data-field": field,
        min: DATE_MIN,
        max: DATE_MAX,
        required,
        value: required ? today() : undefined,
      });
      const syncDateValidity = () => {
        input.setCustomValidity(dateValidityMessage(input.value));
      };
      input.addEventListener("input", syncDateValidity);
      input.addEventListener("change", syncDateValidity);
      return input;
    }
    case "nat":
      return el("input", {
        type: "text",
        "data-field": field,
        inputmode: "numeric",
        pattern: "[0-9]+",
        title: "0以上の整数を半角数字で入力してください。",
        required,
      });
    case "decimal":
      return el("input", {
        type: "text",
        "data-field": field,
        inputmode: "decimal",
        pattern: "[0-9]+(\\.[0-9])?",
        title: "小数第1位までの数を半角数字で入力してください。",
        required,
      });
    case "enum": {
      const s = el("select", { "data-field": field, required });
      if (!required) s.append(el("option", { value: "", text: "（指定しない）" }));
      for (const v of type.Values) s.append(el("option", { value: v, text: v }));
      return s;
    }
    default:
      return el("input", { type: "text", "data-field": field, required });
  }
}

function structRow(fields, onRemove) {
  const row = el("div", { class: "struct-row" });
  for (const f of fields) {
    row.append(
      el("label", {}, [
        el("span", { text: f.Name }),
        scalarInput(f.Type, f.Name, true),
      ]),
    );
  }
  const remove = el("button", {
    type: "button",
    class: "ghost",
    text: "削除",
    "aria-label": "この行を削除",
  });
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
      const input = el("select", {
        id,
        "data-field": p.Key,
        required: p.Required,
        "aria-describedby": helpId,
      });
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
      const syncEnumListValidity = () => {
        if (!p.Required) return;
        const first = box.querySelector("input");
        if (first && box.querySelector("input:checked")) {
          first.setCustomValidity("");
        }
      };
      for (const v of p.Type.Values) {
        const checkbox = el("input", { type: "checkbox", "data-field": p.Key, value: v });
        checkbox.addEventListener("change", syncEnumListValidity);
        box.append(el("label", { class: "check" }, [checkbox, v]));
      }
      wrap.setAttribute("aria-describedby", helpId);
      wrap.append(el("legend", {}, [label]), box, help);
      return wrap;
    }
    case "struct-list": {
      const rows = el("div", { class: "struct-rows" });
      const add = el("button", { type: "button", class: "ghost", text: "行を足す" });
      function updateRemoveButtons() {
        const locked = p.Required && rows.children.length === 1;
        for (const button of rows.querySelectorAll("button")) {
          button.disabled = locked;
          if (locked) button.title = LAST_ROW_DISABLED_REASON;
          else button.removeAttribute("title");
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
  const sub = currentSubcommand();
  const rawValues = {};
  for (const [i, p] of sub.Params.entries()) {
    const wrap = paramsBox.children[i];
    switch (p.Type.Kind) {
      case "flag":
        rawValues[p.Key] = wrap.querySelector("select").value;
        break;
      case "enum-list":
        rawValues[p.Key] = [...wrap.querySelectorAll("input:checked")].map(
          (input) => input.value,
        );
        break;
      case "struct-list":
        rawValues[p.Key] = [...wrap.querySelectorAll(".struct-row")].map((row) =>
          Object.fromEntries(
            p.Type.Fields.map((f) => [
              f.Name,
              row.querySelector(`[data-field="${f.Name}"]`).value,
            ]),
          ),
        );
        break;
      default:
        rawValues[p.Key] = wrap.querySelector("input, select").value;
        break;
    }
  }
  return buildSubmission(
    commandSelect.value,
    sub,
    rawValues,
    form.elements.output.value,
  );
}

function update() {
  if (!currentSubcommand()) return;
  if (!resultBox.hidden || statusText.textContent === invalidMessage) {
    resultBox.hidden = true;
    resultBox.textContent = "";
    resultBox.classList.remove("error");
    setCopyEnabled(false);
    statusText.textContent = readyMessage;
  }
  const { argv } = collect();
  cliText.textContent = formatCliCommand(argv);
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
    resultBox.textContent = invoke(
      commandSelect.value,
      subcommandSelect.value,
      JSON.stringify(params),
      output,
    );
    const ms = (performance.now() - started).toFixed(1);
    resultBox.classList.remove("error");
    setCopyEnabled(true);
    statusText.textContent = `計算しました（${ms} ms）`;
  } catch (e) {
    const failure = parseInvokeError(e);
    resultBox.textContent = failure.message;
    resultBox.classList.add("error");
    setCopyEnabled(false);
    statusText.textContent = `計算できませんでした（終了コード ${failure.code}）`;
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
form.addEventListener("change", update);
form.addEventListener("submit", (ev) => {
  ev.preventDefault();
  run();
});

try {
  const wasm = await import("./pkg/ritsuryo_wasm.js");
  await wasm.default();
  commands = JSON.parse(wasm.describe());
  commandSelect.replaceChildren(
    ...commands.map((c) => el("option", { value: c.Name, text: `${c.Name} - ${c.Help}` })),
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
