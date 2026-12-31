import { invoke as tauriInvoke } from "@tauri-apps/api/core";
import type { Commands } from "./generated";

type CommandArgs<C extends keyof Commands> = undefined extends Commands[C]["args"]
  ? [args?: Commands[C]["args"]]
  : {} extends Commands[C]["args"] ? [args?: Commands[C]["args"]] : [args: Commands[C]["args"]];

export class IpcError extends Error {
  constructor(readonly code: string, readonly detail?: string) {
    super(detail ?? code);
    this.name = "IpcError";
  }

  toString() { return this.message; }
}

export function errorCode(error: unknown): string {
  return error instanceof IpcError ? error.code : String(error);
}

export async function invoke<C extends keyof Commands>(command: C, ...args: CommandArgs<C>): Promise<Commands[C]["result"]> {
  try {
    return await tauriInvoke<Commands[C]["result"]>(command, args[0]);
  } catch (error) {
    if (error && typeof error === "object" && "code" in error && typeof error.code === "string") {
      throw new IpcError(error.code, "detail" in error && typeof error.detail === "string" ? error.detail : undefined);
    }
    throw error;
  }
}
