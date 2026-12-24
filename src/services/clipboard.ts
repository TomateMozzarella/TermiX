import { invoke } from "./ipc";

export const clipboardApi = {
  read: () => invoke("read_terminal_clipboard"),
  write: (text: string) => invoke("write_terminal_clipboard", {text}),
};
