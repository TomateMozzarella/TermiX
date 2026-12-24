import { invoke } from "@tauri-apps/api/core";

export type Entry = { name: string; path: string; directory: boolean; link: boolean; regular?: boolean; size?: number; modified?: number | null; ownerId?: number | null; groupId?: number | null; ownerName?: string | null; groupName?: string | null; mode?: number | null };
export type Listing = { path: string; entries: Entry[] };
export type LocalListing = {path: string; canGoUp: boolean; truncated: boolean; entries: {name: string; directory: boolean; size: number | null; token: string | null}[]};
export type ConflictPolicy = "ask" | "replace" | "skip";
export type UploadConflict = { id: string; path: string; directory: boolean };
export type Progress = { id: string; name: string; direction: string; state: string; bytes: number; total: number; error?: string; skippedLinks?:number; conflict?: UploadConflict };

type Target = {id: string};
type Upload = Target & {directory: string; overwrite: boolean; conflictPolicy: ConflictPolicy};
export const sftpApi = {
  list: (args: Target & {path: string; details: boolean}) => invoke<Listing>("sftp_list", args),
  progress: (args: Target) => invoke<Progress | null>("sftp_progress", args),
  localOpen: (args: Target) => invoke<LocalListing | null>("sftp_local_open", args),
  localList: (args: Target & {token: string | null; up: boolean; path?: string}) => invoke<LocalListing>("sftp_local_list", args),
  cancel: (args: Target & {transfer: string}) => invoke<void>("sftp_cancel", args),
  resolveConflict: (args: Target & {transfer: string; conflict: string; replace: boolean}) => invoke<void>("sftp_resolve_upload_conflict", args),
  uploadDropped: (args: Upload & {name: string; encoded: string}) => invoke<string>("sftp_dropped_upload", args),
  uploadLocal: (args: Upload & {token: string; folder?: boolean}) => invoke<string>("sftp_local_upload", args),
  upload: (args: Upload) => invoke<string | null>("sftp_upload", args),
  uploadFolder: (args: Upload) => invoke<string | null>("sftp_upload_folder", args),
  download: (args: Target & {path: string; useLocalFolder?: boolean}) => invoke<string | null>("sftp_download", args),
  fileAction: (args: Target & {path: string} & ({action: "delete" | "delete_tree" | "create"} | {action: "rename"; name: string})) => invoke<void>("sftp_file_action", args),
  pause: (args: Target & {transfer: string; paused: boolean}) => invoke<void>("sftp_pause_transfer", args),
  mkdir: (args: Target & {directory: string; name: string}) => invoke<void>("sftp_mkdir", args),
};
