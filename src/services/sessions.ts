import { invoke } from "@tauri-apps/api/core";
import type { Session, SessionCatalog, SessionFolder } from "../types";

export const listSessions = () => invoke<Session[]>("list_sessions");
export const saveSession = (session: Session) => invoke<Session>("save_session", { session });
export const deleteSession = (id: string) => invoke<void>("delete_session", { id });
export const getCatalog = () => invoke<SessionCatalog>("get_catalog");
export const reloadCatalog = () => invoke<SessionCatalog>("reload_catalog");
export const saveFolder = (folder: SessionFolder) => invoke<SessionCatalog>("save_folder", { folder });
export const deleteFolder = (id: string) => invoke<SessionCatalog>("delete_folder", { id });
export const touchSession = (id: string) => invoke<SessionCatalog>("touch_session", { id });
export const pickSessionImport = () => invoke<SessionCatalog | null>("pick_session_import");
export const importSessions = (catalog: SessionCatalog) => invoke<SessionCatalog>("import_sessions", { catalog });
export const exportSessions = (scope?: {sessionId?: string; folderId?: string}) => invoke<boolean>("export_sessions", scope);


export type Endpoint = {host: string; port: number};
export async function normalizeSessionAddress(input: string, fallback: number): Promise<Endpoint> {
  if (!Number.isInteger(fallback) || fallback < 1 || fallback > 65535) throw "invalid_host";
  return invoke<Endpoint>("normalize_session_address", {input, fallback});
}
export type ImportFormat = "openssh" | "putty" | "moba";
export const parseSessionImport = (format: ImportFormat, contents: ArrayBuffer, group: string) =>
  invoke<Session[]>("parse_session_import", {format, contents: Array.from(new Uint8Array(contents)), group});

export const openRdpSession = (id: string) => invoke<void>("open_rdp_session", {id});
export const takeLaunchSession = () => invoke<Session | null>("take_launch_session");
export const createSessionShortcut = (id: string) => invoke<void>("create_session_shortcut", {id});
export const pingSession = (id: string) => invoke<{address: string; roundTripMs: number | null}>("ping_session", {id});
