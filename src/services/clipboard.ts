import { invoke } from "@tauri-apps/api/core";

export const clipboardApi = {
  read: () => invoke<string>("read_terminal_clipboard"),
  write: (text: string) => invoke<void>("write_terminal_clipboard", {text}),
};
