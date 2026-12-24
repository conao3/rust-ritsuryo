import {
  COPY_DISABLED_REASON,
  DATE_MAX,
  DATE_MIN,
  LAST_ROW_DISABLED_REASON,
  boundsText,
  buildSubmission,
  dateValidityMessage,
  formatCliCommand,
  holidayRangeText,
  invokeFailure,
  natValidityMessage,
  selectionFromQuery,
  selectionToQuery,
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
const copyCliButton = $("copy-cli");
const holidayRange = $("holiday-range");
const cliText = $("cli");
const readyMessage = "パラメータを入れて「計算する」を押してください";

const invalidMessage = "入力内容を確認してください。";

let commands = [];
let worker;
let ready = false;
let runId = 0;
let running = false;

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
        min: type.Minimum ?? DATE_MIN,
        max: type.Maximum ?? DATE_MAX,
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
    case "nat": {
      const input = el("input", {
        type: "text",
        "data-field": field,
        inputmode: "numeric",
        pattern: "[0-9]+",
        title: "0以上の整数を半角数字で入力してください。",
        required,
      });
      input.addEventListener("input", () => {
        input.setCustomValidity(natValidityMessage(input.value, type));
      });
      return input;
    }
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
  const row = el("div", { class: "struct-row", role: "group" });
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
  const bounds = boundsText(p.Type);
  const help = el("small", {
    id: helpId,
    class: "param-help",
    text: bounds ? `${p.Help}。${bounds}` : p.Help,
  });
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
      function updateRows() {
        const locked = p.Required && rows.children.length === 1;
        for (const [i, row] of [...rows.children].entries()) {
          row.setAttribute("aria-label", `--${p.Name} の${i + 1}行目`);
          row.querySelector("button").setAttribute("aria-label", `${i + 1}行目を削除`);
        }
        for (const button of rows.querySelectorAll("button")) {
          button.disabled = locked;
          if (locked) button.title = LAST_ROW_DISABLED_REASON;
          else button.removeAttribute("title");
        }
      }
      function removeRow(row) {
        const next = row.nextElementSibling ?? row.previousElementSibling;
        row.remove();
        updateRows();
        (next?.querySelector("input, select") ?? add).focus();
        update();
      }
      add.addEventListener("click", () => {
        const row = structRow(p.Type.Fields, removeRow);
        rows.append(row);
        updateRows();
        row.querySelector("input, select")?.focus();
        update();
      });
      if (p.Required) rows.append(structRow(p.Type.Fields, removeRow));
      updateRows();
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

function hideResult() {
  resultBox.hidden = true;
  resultBox.textContent = "";
  resultBox.classList.remove("error");
  setCopyEnabled(false);
}

function setRunning(value) {
  running = value;
  runButton.disabled = !ready || running;
}

function update() {
  if (!currentSubcommand()) return;
  if (running) {
    // A calculation cannot be interrupted from outside, so a new worker replaces the busy one.
    worker.terminate();
    startWorker();
    setRunning(false);
  }
  hideResult();
  statusText.textContent = readyMessage;
  cliText.textContent = formatCliCommand(collect().argv);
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
    ...cmd.Subcommands.map((s) => el("option", { value: s.Name, text: `${s.Name} - ${s.Help}` })),
  );
}

function showSelection({ command, subcommand, output }) {
  const sameForm = commandSelect.value === command && subcommandSelect.value === subcommand;
  form.elements.output.value = output;
  if (sameForm && paramsBox.children.length > 0) {
    update();
    return;
  }
  commandSelect.value = command;
  renderSubcommands();
  subcommandSelect.value = subcommand;
  renderParams();
}

function pushSelection() {
  const query = selectionToQuery(location.search, {
    command: commandSelect.value,
    subcommand: subcommandSelect.value,
    output: form.elements.output.value,
  });
  if (query !== location.search) history.pushState(null, "", query + location.hash);
}

function run() {
  if (!ready || running) return;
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
  hideResult();
  setRunning(true);
  statusText.textContent = "計算しています…";
  runId += 1;
  worker.postMessage({
    id: runId,
    command: commandSelect.value,
    subcommand: subcommandSelect.value,
    params: JSON.stringify(params),
    output,
  });
}

function showResult({ text, elapsed }) {
  resultBox.textContent = text;
  resultBox.hidden = false;
  setCopyEnabled(true);
  statusText.textContent = `計算しました（${elapsed.toFixed(1)} ms）`;
}

function showFailure(error) {
  const failure = invokeFailure(error);
  resultBox.textContent = failure.message;
  resultBox.classList.add("error");
  resultBox.hidden = false;
  statusText.textContent = `計算できませんでした（終了コード ${failure.code}）`;
}

function showLoadFailure(message) {
  ready = false;
  setRunning(false);
  statusText.textContent = `WebAssembly を読み込めませんでした: ${message}`;
}

function enableForm(described) {
  // A replacement worker is ready again, but the form already shows the command table.
  if (ready) return;
  commands = described;
  commandSelect.replaceChildren(
    ...commands.map((c) => el("option", { value: c.Name, text: `${c.Name} - ${c.Help}` })),
  );
  holidayRange.textContent = holidayRangeText(commands);
  showSelection(selectionFromQuery(location.search, commands));
  ready = true;
  commandSelect.disabled = false;
  subcommandSelect.disabled = false;
  copyCliButton.disabled = false;
  setRunning(false);
}

function startWorker() {
  worker = new Worker("worker.js", { type: "module" });
  worker.addEventListener("message", ({ data }) => {
    if (data.type === "ready") enableForm(data.commands);
    else if (data.type === "load-error") showLoadFailure(data.message);
    else if (data.id === runId) {
      setRunning(false);
      if (data.type === "result") showResult(data);
      else showFailure(data.error);
    }
  });
  worker.addEventListener("error", (event) => {
    showLoadFailure(event.message ?? "worker.js を開始できない");
  });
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
copyCliButton.addEventListener("click", async () => {
  const command = cliText.textContent;
  let message;
  try {
    await navigator.clipboard.writeText(command);
    message = "コマンドをコピーしました。";
  } catch {
    message = "コピーできませんでした。コマンドを選択して手動でコピーしてください。";
  }
  if (!running && cliText.textContent === command) statusText.textContent = message;
});
commandSelect.addEventListener("change", () => {
  renderSubcommands();
  renderParams();
  pushSelection();
});
subcommandSelect.addEventListener("change", () => {
  renderParams();
  pushSelection();
});
for (const radio of form.elements.output) radio.addEventListener("change", pushSelection);
window.addEventListener("popstate", () => {
  if (ready) showSelection(selectionFromQuery(location.search, commands));
});
form.addEventListener("input", update);
form.addEventListener("change", update);
form.addEventListener("submit", (ev) => {
  ev.preventDefault();
  run();
});

startWorker();
