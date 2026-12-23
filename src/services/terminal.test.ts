import { describe, expect, it, vi } from "vitest";
import { connectTerminal, decodeTerminalOutput, type TerminalApi, type TerminalOutput } from "./terminal";

function mockApi() {
  return {
    profiles: vi.fn().mockResolvedValue([]), open: vi.fn().mockResolvedValue("pty-1"),
    read: vi.fn<() => Promise<TerminalOutput>>().mockResolvedValue({ type: "exit", code: 0 }),
    write: vi.fn().mockResolvedValue(undefined), resize: vi.fn().mockResolvedValue(undefined),
    close: vi.fn().mockResolvedValue(undefined),
  } satisfies TerminalApi;
}

describe("PTY connection lifecycle", () => {
  it("drains startup output even while a resize is pending", async () => {
    const api = mockApi();
    let finishResize!: () => void;
    api.resize.mockReturnValue(new Promise<void>(done => { finishResize = done; }));
    api.read.mockResolvedValueOnce({ type: "data", bytes: [27, 91, 54, 110] });
    const output = vi.fn().mockResolvedValue(undefined);
    const connection = connectTerminal(api, "cmd", 80, 24, output, vi.fn());
    await connection.ready;
    expect(output).toHaveBeenCalledWith(new Uint8Array([27, 91, 54, 110]));
    finishResize();
  });
  it("closes a process whose startup resolves after unmount", async () => {
    const api = mockApi();
    let resolve!: (value: string) => void;
    api.open.mockReturnValue(new Promise<string>(done => { resolve = done; }));
    const connection = connectTerminal(api, "cmd", 80, 24, async () => {}, vi.fn());
    connection.dispose(); resolve("late"); await connection.ready;
    expect(api.close).toHaveBeenCalledExactlyOnceWith("late");
    expect(api.read).not.toHaveBeenCalled();
  });

  it("waits for terminal parsing before pulling more output and preserves bytes", async () => {
    const api = mockApi();
    api.read.mockResolvedValueOnce({ type: "data", bytes: [0xe2, 0x82] })
      .mockResolvedValueOnce({ type: "data", bytes: [0xac] });
    let release!: () => void;
    const output = vi.fn().mockImplementationOnce(() => new Promise<void>(done => { release = done; }))
      .mockResolvedValue(undefined);
    const ended = vi.fn();
    const connection = connectTerminal(api, "cmd", 80, 24, output, ended);
    await vi.waitFor(() => expect(output).toHaveBeenCalledTimes(1));
    expect(api.read).toHaveBeenCalledTimes(1); release(); await connection.ready;
    expect(output.mock.calls.map(c => Array.from(c[0]))).toEqual([[0xe2, 0x82], [0xac]]);
    expect(ended).toHaveBeenCalledWith("Shell beendet (Exit 0)");
    expect(api.close).toHaveBeenCalledTimes(1);
  });

  it("orders input, chunks paste, resizes, and isolates connections", async () => {
    const api = mockApi();
    let finish!: (value: TerminalOutput) => void;
    api.read.mockReturnValue(new Promise<TerminalOutput>(done => { finish = done; }));
    const connection = connectTerminal(api, "cmd", 80, 24, async () => {}, vi.fn());
    await vi.waitFor(() => expect(api.read).toHaveBeenCalled());
    connection.write("a".repeat(9000)); connection.write("ö"); connection.resize(100, 40);
    await vi.waitFor(() => expect(api.write).toHaveBeenCalledTimes(3));
    expect(api.write.mock.calls.map(c => c[1].length)).toEqual([8192, 808, 2]);
    expect(api.resize).toHaveBeenLastCalledWith("pty-1", 100, 40);
    connection.dispose(); finish({ type: "exit", code: 0 }); await connection.ready;
  });

  it("reports startup failure and never sends input to a missing shell", async () => {
    const api = mockApi(); api.open.mockRejectedValue(new Error("Cannot launch local shell"));
    const ended = vi.fn();
    const connection = connectTerminal(api, "cmd", 80, 24, async () => {}, ended);
    connection.write("echo test"); await connection.ready;
    expect(ended).toHaveBeenCalledWith(expect.stringContaining("Cannot launch"));
    expect(api.write).not.toHaveBeenCalled();
  });
});


describe("binary terminal IPC", () => {
  it("preserves arbitrary raw bytes and exit/error status", () => {
    const packet = (...bytes: number[]) => Uint8Array.of(...bytes).buffer;
    expect(decodeTerminalOutput(packet(0))).toEqual({type: "pending"});
    expect(decodeTerminalOutput(packet(1, 0, 255, 0xe2, 0x82))).toEqual({type: "data", bytes: Uint8Array.of(0, 255, 0xe2, 0x82)});
    expect(decodeTerminalOutput(packet(2))).toEqual({type: "exit", code: null});
    expect(decodeTerminalOutput(packet(2, 0x78, 0x56, 0x34, 0x12))).toEqual({type: "exit", code: 0x12345678});
    expect(decodeTerminalOutput(packet(3, ...new TextEncoder().encode("SSH failed")))).toEqual({type: "error", message: "SSH failed"});
    expect(() => decodeTerminalOutput(packet(2, 1))).toThrow("Invalid terminal response");
  });
});
