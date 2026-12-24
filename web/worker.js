// Runs the WebAssembly module off the main thread, so a long calculation leaves the page usable.
import init, { describe, invoke } from "./pkg/ritsuryo_wasm.js";

const loaded = init();

self.addEventListener("message", async ({ data: { id, command, subcommand, params, output } }) => {
  try {
    await loaded;
    const started = performance.now();
    const text = invoke(command, subcommand, params, output);
    self.postMessage({ type: "result", id, text, elapsed: performance.now() - started });
  } catch (error) {
    // Structured cloning drops the code of an Error, so it is sent as a plain object.
    self.postMessage({
      type: "error",
      id,
      error: { code: error?.code, message: error?.message ?? String(error) },
    });
  }
});

try {
  await loaded;
  self.postMessage({ type: "ready", commands: JSON.parse(describe()) });
} catch (error) {
  self.postMessage({ type: "load-error", message: String(error) });
}
