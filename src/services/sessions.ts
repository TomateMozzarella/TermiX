import { invoke } from "./ipc";
import type { Session, SessionCatalog, SessionFolder } from "../types";

export const listSessions = () => invoke("list_sessions").then(values => values.map(sessionRecord));
export const saveSession = (session: Session) => invoke("save_session", { session }).then(sessionRecord);
export const deleteSession = (id: string) => invoke("delete_session", { id });
export const getCatalog = () => invoke("get_catalog").then(catalog);
export const reloadCatalog = () => invoke("reload_catalog").then(catalog);
export const saveFolder = (folder: SessionFolder) => invoke("save_folder", { folder }).then(catalog);
export const deleteFolder = (id: string) => invoke("delete_folder", { id }).then(catalog);
export const touchSession = (id: string) => invoke("touch_session", { id }).then(catalog);
export const pickSessionImport = () => invoke("pick_session_import").then(value => value && catalog(value));
export const importSessions = (value: SessionCatalog) => invoke("import_sessions", { catalog: value }).then(catalog);
export const exportSessions = (scope?: {sessionId?: string; folderId?: string}) => invoke("export_sessions", scope);


import type { AddressEndpoint, ModelsCatalog, ModelsSession } from "./generated";
export type Endpoint = AddressEndpoint;
export async function normalizeSessionAddress(input: string, fallback: number): Promise<Endpoint> {
  if (!Number.isInteger(fallback) || fallback < 1 || fallback > 65535) throw "invalid_host";
  return invoke("normalize_session_address", {input, fallback});
}
export type { SessionImportFormat as ImportFormat } from "./generated";
import type { SessionImportFormat as ImportFormat } from "./generated";
export const parseSessionImport = (format: ImportFormat, contents: ArrayBuffer, group: string) =>
  invoke("parse_session_import", {format, contents: Array.from(new Uint8Array(contents)), group}).then(values => values.map(sessionRecord));

export const openRdpSession = (id: string) => invoke("open_rdp_session", {id});
export const takeLaunchSession = () => invoke("take_launch_session").then(value => value && sessionRecord(value));
export const createSessionShortcut = (id: string) => invoke("create_session_shortcut", {id});
export const pingSession = (id: string) => invoke("ping_session", {id});

function sessionRecord(value: ModelsSession): Session {
  // The catalog validates authentication values before returning records.
  return value as Session;
}

function catalog(value: ModelsCatalog): SessionCatalog {
  return {...value, revision: value.revision ?? 0, sessions: value.sessions.map(sessionRecord)};
}
