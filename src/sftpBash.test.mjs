import { spawnSync } from "node:child_process";
import { expect, it } from "vitest";
import { bashFolderSetupCommand } from "./sftpShell.ts";

it.skipIf(process.platform !== "linux")("installs an idempotent Bash prompt hook and reports the real directory", () => {
  const command = [
    "PS1='termix-test> '",
    'existing_prompt() { printf "previous hook status=%s\\n" "$?"; }',
    'PROMPT_COMMAND=(existing_prompt "printf second-hook")',
    bashFolderSetupCommand,
    bashFolderSetupCommand,
    'printf "hooks=%s\\n" "${#PROMPT_COMMAND[@]}"',
    "cd /",
    'cd /proc/this-termix-test-path-does-not-exist 2>/dev/null',
    'eval "${PROMPT_COMMAND[0]}"; eval "${PROMPT_COMMAND[1]}"',
    "PWD='/path with #%?'",
    '__termix_report_folder',
  ].join("\n");
  const result = spawnSync("bash", ["--noprofile", "--norc", "-c", command], { encoding: "utf8" });
  expect(result.error).toBeUndefined();
  expect(result.status).toBe(0);
  expect(result.stderr).toBe("");
  expect(result.stdout).toContain("hooks=2");
  expect(result.stdout).toContain("second-hook");
  expect(result.stdout.match(/previous hook status=/g)).toHaveLength(1);
  expect(result.stdout).toContain("\x1b]7;file:///\x07previous hook status=1");
  expect(result.stdout).toContain("\x1b]7;file:///path with %23%25%3F\x07");
});
