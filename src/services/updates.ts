import { invoke } from "./ipc";

export const updateApi = {
  check: () => invoke("update_check"),
  progress: () => invoke("update_progress"),
  download: (version: string) => invoke("update_download", {version}),
  cancel: () => invoke("update_cancel"),
  install: (version: string) => invoke("update_install", {version}),
  notify: (version: string) => invoke("update_notify", {version}),
};
