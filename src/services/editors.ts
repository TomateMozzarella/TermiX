import { invoke } from "./ipc";
export const chooseEditor = () => invoke<string | null>("choose_editor");
export const detectEditor = (editor: string) => invoke<string | null>("detect_editor", { editor });

export type EditorDocument = {token: string; path: string; text: string};
export type ExternalCopy = {digest: string; localPath: string};
export type RecoveredCopy = {id: string; remotePath: string; localPath: string; active: boolean};
export const editorApi = {
  pickLocal: () => invoke<[string, string] | null>("editor_pick_local"),
  reload: (id: string, token: string) => invoke<EditorDocument>("editor_reload", {id, token}),
  reloadExternal: (id: string, token: string) => invoke<string>("editor_reload_external", {id, token}),
  output: (text: string) => invoke<void>("editor_terminal_output", {text}),
  open: (id: string, path: string) => invoke<EditorDocument>("editor_open", {id, path}),
  external: (id: string, token: string) => invoke<ExternalCopy>("editor_external", {id, token}),
  state: (id: string, token: string, previousDigest: string) => invoke<{digest: string; text: string | null}>("editor_external_state", {id, token, previousDigest}),
  save: (id: string, token: string, text: string) => invoke<void>("editor_save", {id, token, text}),
  close: (id: string, token: string, discardExternal = false) => invoke<void>("editor_close", {id, token, discardExternal}),
  recoveryCopies: () => invoke<RecoveredCopy[]>("editor_recovery_copies"),
  discardRecovery: (id: string) => invoke<void>("editor_discard_recovery", {id}),
};
