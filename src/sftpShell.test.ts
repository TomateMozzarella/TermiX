import { describe, expect, it } from "vitest";
import { parseTerminalFolder, shellScriptCommand } from "./sftpShell";

describe("SFTP shell integration", () => {
  it("uses only absolute decoded file paths from OSC 7", () => {
    expect(parseTerminalFolder("file://server/srv/My%20Folder")).toBe("/srv/My Folder");
    expect(parseTerminalFolder("file:///root")).toBe("/root");
    expect(parseTerminalFolder("file://server/root%0a")).toBeUndefined();
    expect(parseTerminalFolder("https://server/root")).toBeUndefined();
    expect(parseTerminalFolder("file://server")).toBeUndefined();
    expect(parseTerminalFolder("file://server/%")).toBeUndefined();
  });

  it("quotes a shell script path as one argument and rejects control characters", () => {
    expect(shellScriptCommand("/srv/it's $(example).sh")).toBe("sh '/srv/it'\\''s $(example).sh'");
    expect(shellScriptCommand("/srv/not-a-script.txt")).toBeUndefined();
    expect(shellScriptCommand("relative.sh")).toBeUndefined();
    expect(shellScriptCommand("/srv/new\nline.sh")).toBeUndefined();
  });
});
