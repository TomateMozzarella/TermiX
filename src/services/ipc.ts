import { invoke as tauriInvoke } from "@tauri-apps/api/core";

export async function invoke<T>(...args: Parameters<typeof tauriInvoke>): Promise<T> {
  try {
    return await tauriInvoke<T>(...args);
  } catch (error) {
    if (error && typeof error === "object" && "code" in error && typeof error.code === "string") {
      // Service callers still use the existing localized command codes.
      throw "detail" in error && typeof error.detail === "string" ? error.detail : error.code;
    }
    throw error;
  }
}
