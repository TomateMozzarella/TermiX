import { invoke } from "./ipc";
export const desktopApi = {
  setTitleBarAppearance: (dark: boolean, custom: boolean) => invoke("set_title_bar_appearance", {dark, custom}),
  ready: () => invoke("ui_ready"),
  openProjectLink: (page: string) => invoke("open_project_link", {page}),
};
