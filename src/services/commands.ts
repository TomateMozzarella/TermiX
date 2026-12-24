import { invoke } from "./ipc";
export type { SnippetsSnippet as Command, SnippetsLibrary as Library } from "./generated";
import type { SnippetsLibrary as Library } from "./generated";

export const commandsApi = {
  get: () => invoke("get_snippets"),
  save: (library: Library, expected: Library) => invoke("save_snippets", {library, expected}),
  pickImport: () => invoke("pick_snippet_import"),
  import: (library: Library) => invoke("import_snippets", {library}),
  export: () => invoke("export_snippets"),
};
