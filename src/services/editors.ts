import { invoke } from "./ipc";
export const chooseEditor = () => invoke("choose_editor");
export const detectEditor = (editor: string) => invoke("detect_editor", { editor });

export type { DocumentView as EditorDocument, DocumentExternalCopy as ExternalCopy, DocumentRecoveryCopy as RecoveredCopy } from "./generated";

export const editorApi = {
  pickLocal: () => invoke("editor_pick_local"),
  reload: (id: string, token: string) => invoke("editor_reload", {id, token}),
  reloadExternal: (id: string, token: string) => invoke("editor_reload_external", {id, token}),
  output: (text: string) => invoke("editor_terminal_output", {text}),
  open: (id: string, path: string) => invoke("editor_open", {id, path}),
  external: (id: string, token: string) => invoke("editor_external", {id, token}),
  state: (id: string, token: string, previousDigest: string) => invoke("editor_external_state", {id, token, previousDigest}),
  save: (id: string, token: string, text: string) => invoke("editor_save", {id, token, text}),
  close: (id: string, token: string, discardExternal = false) => invoke("editor_close", {id, token, discardExternal}),
  recoveryCopies: () => invoke("editor_recovery_copies"),
  discardRecovery: (id: string) => invoke("editor_discard_recovery", {id}),
};
