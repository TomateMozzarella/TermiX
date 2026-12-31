import { invoke } from "./ipc";
import type { Commands } from "./generated";
export type { SftpEntry as Entry, SftpListing as Listing, LocalFilesListing as LocalListing, SftpUploadConflict as UploadConflict, SftpProgress as Progress } from "./generated";
export type ConflictPolicy = "ask" | "replace" | "skip";

type Args<C extends keyof Commands> = Commands[C]["args"];
type Upload<C extends keyof Commands> = Omit<Args<C>, "conflictPolicy"> & {conflictPolicy: ConflictPolicy};
export const sftpApi = {
  list: (args: Args<"sftp_list">) => invoke("sftp_list", args),
  terminalDirectory: (args: Args<"sftp_terminal_directory">) => invoke("sftp_terminal_directory", args),
  progress: (args: Args<"sftp_progress">) => invoke("sftp_progress", args),
  queue: (args: Args<"sftp_queue">) => invoke("sftp_queue", args),
  localOpen: (args: Args<"sftp_local_open">) => invoke("sftp_local_open", args),
  localList: (args: Args<"sftp_local_list">) => invoke("sftp_local_list", args),
  cancel: (args: Args<"sftp_cancel">) => invoke("sftp_cancel", args),
  resolveConflict: (args: Args<"sftp_resolve_upload_conflict">) => invoke("sftp_resolve_upload_conflict", args),
  uploadDropped: (args: Upload<"sftp_dropped_upload">) => invoke("sftp_dropped_upload", args),
  uploadLocal: (args: Upload<"sftp_local_upload">) => invoke("sftp_local_upload", args),
  upload: (args: Upload<"sftp_upload">) => invoke("sftp_upload", args),
  uploadFolder: (args: Upload<"sftp_upload_folder">) => invoke("sftp_upload_folder", args),
  download: (args: Args<"sftp_download">) => invoke("sftp_download", args),
  fileAction: (args: Omit<Args<"sftp_file_action">, "action" | "name"> & ({action: "delete" | "create"} | {action: "rename"; name: string})) => invoke("sftp_file_action", args),
  startDelete: (args: Args<"sftp_start_delete">) => invoke("sftp_start_delete", args),
  pause: (args: Args<"sftp_pause_transfer">) => invoke("sftp_pause_transfer", args),
  mkdir: (args: Args<"sftp_mkdir">) => invoke("sftp_mkdir", args),
};
