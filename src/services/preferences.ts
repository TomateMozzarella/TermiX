import { invoke } from "@tauri-apps/api/core";
import type { Language } from "../i18n";

export interface Preferences {
  schemaVersion: 2;
  setupComplete: boolean;
  defaultShell: string;
  fontSize: number;
  setupVersion: number;
  language: Language;
  theme: "system" | "dark" | "light";
  accent: string;
  editor: "integrated" | "notepad++" | "vscode" | "custom";
  editorPath: string;
  uiScale: number;
  editorOpenMode: "integrated" | "external";
  editorHideAfterSave: boolean;
  sftpLayout: "shared" | "panel";
  sftpSide: "left" | "right";
  sftpStart: string;
  sftpOpenOnConnect: boolean;
  sftpScriptButtons: boolean;
  sftpFollowTerminal: boolean;
  externalFileReminders: boolean;
  terminalPalette: "auto" | "dark" | "light";
}

export const defaults = (shell: string): Preferences => ({ schemaVersion: 2, setupComplete: false, setupVersion: 0, defaultShell: shell, fontSize: 15, language: "en", theme: "system", accent: "#71c9bd", editor: "integrated", editorPath: "", uiScale: 100, editorOpenMode: "integrated", editorHideAfterSave: true, sftpLayout: "shared", sftpSide: "left", sftpStart: ".", sftpOpenOnConnect: true, sftpScriptButtons: true, sftpFollowTerminal: false, externalFileReminders: true, terminalPalette: "auto" });

export const getPreferences = () => invoke<Preferences | null>("get_preferences");
export const savePreferences = (preferences: Preferences, expected: Preferences | null) => invoke<Preferences>("save_preferences", { preferences, expected });

export type Workspace = {schemaVersion: 1; tabs: {sessionId: string | null; profile: string | null; pinned: boolean; color: string | null}[]; active: number; sidebarWidth: number; filesWidth: number; verticalSplit: boolean; splitLayout?: {tabs: number[]; column: number; columnSecond?: number; row: number}};
export const getWorkspace = () => invoke<Workspace | null>("get_workspace");
export const saveWorkspace = (workspace: Workspace, expected: Workspace | null) => invoke<void>("save_workspace", {workspace, expected});
