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

export function shellScriptCommand(path: string): string | undefined {
  if (!safeAbsolutePath(path) || !path.toLowerCase().endsWith(".sh")) return;
  return "sh " + shellQuote(path);
}
