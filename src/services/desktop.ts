import { invoke } from "@tauri-apps/api/core";
export const desktopApi = {
  setTitleBarAppearance: (dark: boolean, custom: boolean) => invoke<void>("set_title_bar_appearance", {dark, custom}),
  ready: () => invoke<void>("ui_ready"),
  openProjectLink: (page: string) => invoke<void>("open_project_link", {page}),
};
