import { invoke } from "./ipc";
import type { TerminalTransport } from "./generated";

export type { TerminalShellProfile as ShellProfile } from "./generated";
export type TerminalOutput =
  | { type: "data"; bytes: Uint8Array | number[] }
  | { type: "pending" }
  | { type: "exit"; code: number | null }
  | { type: "error"; message: string };

export function decodeTerminalOutput(buffer: ArrayBuffer): TerminalOutput {
  const bytes = new Uint8Array(buffer);
  switch (bytes[0]) {
    case 0:
      if (bytes.length === 1) return {type: "pending"};
      break;
    case 1:
      return {type: "data", bytes: bytes.subarray(1)};
    case 2:
      if (bytes.length === 1) return {type: "exit", code: null};
      if (bytes.length === 5) return {type: "exit", code: new DataView(buffer).getUint32(1, true)};
      break;
    case 3:
      return {type: "error", message: new TextDecoder().decode(bytes.subarray(1))};
  }
  throw new Error("Invalid terminal response");
}

export const terminalApi = (transport: TerminalTransport) => ({
  profiles: () => invoke("terminal_profiles"),
  open: (profile: string, cols: number, rows: number) => invoke("open_terminal", { profile, cols, rows }),
  read: (id: string) => invoke("read_terminal", { id, transport }).then(decodeTerminalOutput),
  write: (id: string, data: number[]) => invoke("write_terminal", { id, transport, data }),
  resize: (id: string, cols: number, rows: number) => invoke("resize_terminal", { id, transport, cols, rows }),
  close: (id: string) => invoke("close_terminal", { id, transport }),
});

export type TerminalApi = ReturnType<typeof terminalApi>;

// Separate the asynchronous process lifecycle from React. A tab can unmount
// while startup is pending (including React StrictMode); the late PTY is closed.
export function connectTerminal(api: TerminalApi, profile: string, cols: number, rows: number,
  output: (bytes: Uint8Array) => Promise<void>, ended: (message: string) => void,
  format?: (kind: "exit" | "error", value: unknown) => string, onReady?: () => void) {
  let disposed = false;
  let id: string | undefined;
  let inputBytes = 0;
  let input = Promise.resolve();
  let desiredSize = { cols, rows };
  let resizing = false;

  const fail = (error: unknown) => {
    if (!disposed) ended(format ? format("error", error) : `Terminalfehler: ${String(error)}`);
    dispose();
  };
  const resize = async () => {
    if (!id || disposed || resizing) return;
    resizing = true;
    try {
      let sent;
      do { sent = desiredSize; await api.resize(id, sent.cols, sent.rows); }
      while (!disposed && sent !== desiredSize);
    } catch (e) { fail(e); }
    finally { resizing = false; }
  };
  const ready = api.open(profile, cols, rows).then(async opened => {
    id = opened;
    if (disposed) { await api.close(opened); return; }
    onReady?.();
    // Start draining immediately: ConPTY can request a cursor-position reply
    // during startup. Waiting for resize first can block that handshake.
    void resize();
    while (!disposed) {
      const result = await api.read(opened);
      if (disposed) break;
      if (result.type === "data") await output(result.bytes instanceof Uint8Array ? result.bytes : new Uint8Array(result.bytes));
      else if (result.type === "error") throw new Error(result.message);
      else if (result.type === "exit") {
        ended(format ? format("exit", result.code) : `Shell beendet${result.code === null ? "" : ` (Exit ${result.code})`}`);
        dispose();
      }
    }
  }).catch(fail);

  function dispose() {
    if (disposed) return;
    disposed = true;
    if (id) void api.close(id).catch(() => { /* app shutdown / already closed */ });
  }

  return {
    ready,
    dispose,
    resize(cols: number, rows: number) {
      desiredSize = { cols, rows };
      void resize();
    },
    write(text: string) {
      if (disposed || !id) return Promise.resolve(false);
      const bytes = new TextEncoder().encode(text);
      // Bound pending paste/input and preserve keystroke order across IPC calls.
      if (inputBytes + bytes.length > 256 * 1024) { fail("Eingabe überschreitet 256 KiB"); return Promise.resolve(false); }
      inputBytes += bytes.length;
      const sent = input.then(async () => {
        for (let offset = 0; offset < bytes.length && !disposed; offset += 8192) {
          await api.write(id!, Array.from(bytes.subarray(offset, offset + 8192)));
        }
        return !disposed;
      }).catch(error => { fail(error); return false; }).finally(() => { inputBytes -= bytes.length; });
      input = sent.then(() => {});
      return sent;
    },
  };
}
