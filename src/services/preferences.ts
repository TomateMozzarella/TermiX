import { invoke } from "./ipc";
import type { Language } from "../i18n";

import type { PreferencesPreferences, WorkspaceWorkspace } from "./generated";

// Values validated by the Rust preference store also drive UI choices.
export type Preferences = Omit<PreferencesPreferences, keyof PreferenceChoices> & PreferenceChoices;
type PreferenceChoices = {
  schemaVersion: 2;
  setupVersion: number;
  language: Language;
  theme: "system" | "dark" | "light";
  editor: "integrated" | "notepad++" | "vscode" | "custom";
  editorOpenMode: "integrated" | "external";
  sftpLayout: "shared" | "panel";
  sftpSide: "left" | "right";
  terminalPalette: "auto" | "dark" | "light";
  accent: string;
  editorPath: string;
  uiScale: number;
  editorHideAfterSave: boolean;
  sftpStart: string;
  sftpOpenOnConnect: boolean;
  sftpScriptButtons: boolean;
  sftpFollowTerminal: boolean;
  externalFileReminders: boolean;
  releaseNotifications: boolean;
  desktopUpdateNotifications: boolean;
};

export const defaults = (shell: string): Preferences => ({ schemaVersion: 2, setupComplete: false, setupVersion: 0, defaultShell: shell, fontSize: 15, language: "en", theme: "system", accent: "#71c9bd", editor: "integrated", editorPath: "", uiScale: 100, editorOpenMode: "integrated", editorHideAfterSave: true, sftpLayout: "shared", sftpSide: "left", sftpStart: ".", sftpOpenOnConnect: true, sftpScriptButtons: true, sftpFollowTerminal: false, externalFileReminders: true, terminalPalette: "auto", releaseNotifications: true, desktopUpdateNotifications: false });

export const getPreferences = () => invoke("get_preferences").then(value => value as Preferences | null);
export const savePreferences = (preferences: Preferences, expected: Preferences | null) => invoke("save_preferences", { preferences, expected }).then(value => value as Preferences);

export type Workspace = WorkspaceWorkspace;
export const getWorkspace = () => invoke("get_workspace");
export const saveWorkspace = (workspace: Workspace, expected: Workspace | null) => invoke("save_workspace", {workspace, expected});
