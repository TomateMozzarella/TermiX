const controls = /[\x00-\x1f\x7f-\x9f\u2028\u2029]/;

function safeAbsolutePath(path: string): boolean {
  return path.startsWith("/") && path.length <= 4096 && !path.includes("\\") && !controls.test(path);
}

export function parseTerminalFolder(value: string): string | undefined {
  if (value.length > 4096 || controls.test(value)) return;
  const encoded = /^file:\/\/[^/?#]*(\/[^?#]*)$/.exec(value)?.[1];
  if (!encoded) return;
  try {
    const path = decodeURIComponent(encoded);
    if (safeAbsolutePath(path)) return path;
  } catch {
    // Invalid escapes from the remote shell.
  }
}

function shellQuote(value: string): string {
  return "'" + value.replace(/'/g, "'\\''") + "'";
}

// Keep Bash-only syntax inside the guard. The evaluated code is fixed and
// never contains a path, server response, or other interpolated input.
const bashFolderSetup = [
  "__termix_report_folder() {",
  " local status=$? path=\"$PWD\";",
  " case \"$path\" in *[[:cntrl:]]*) return \"$status\";; esac;",
  " path=\"${path//%/%25}\"; path=\"${path//#/%23}\"; path=\"${path//\\?/%3F}\";",
  " printf '\\033]7;file://%s\\007' \"$path\"; return \"$status\";",
  "};",
  // Older Bash evaluates only the first entry. Prefix it, keep later entries,
  // and return the original status from our hook to the existing prompt code.
  "case \"${PROMPT_COMMAND[0]-}\" in",
  " __termix_report_folder|__termix_report_folder$'\\n'*) ;;",
  " *) PROMPT_COMMAND[0]=$'__termix_report_folder\\n'\"${PROMPT_COMMAND[0]-}\";; esac;",
  "__termix_report_folder",
].join(" ");

export const bashFolderSetupCommand =
  'if [ -n "${BASH_VERSION-}" ] && [ -n "${PS1-}" ]; then eval ' + shellQuote(bashFolderSetup)
  + "; else printf '%s\\n' 'TermiX: folder setup requires an interactive Bash prompt.'; fi";

export function shellScriptCommand(path: string): string | undefined {
  if (!safeAbsolutePath(path) || !path.toLowerCase().endsWith(".sh")) return;
  return "sh " + shellQuote(path);
}
