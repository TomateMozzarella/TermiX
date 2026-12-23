import { invoke } from "@tauri-apps/api/core";
export type Command = {
    id: string;
    name: string;
    text: string;
    recorded?: boolean;
};
export type Library = {
    schemaVersion: 1;
    entries: Command[];
};

export const commandsApi = {
  get: () => invoke<Library>("get_snippets"),
  save: (library: Library, expected: Library) => invoke<Library>("save_snippets", {library, expected}),
  pickImport: () => invoke<Library | null>("pick_snippet_import"),
  import: (library: Library) => invoke<Library>("import_snippets", {library}),
  export: () => invoke<boolean>("export_snippets"),
};
