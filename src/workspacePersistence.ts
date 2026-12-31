import type { Workspace } from "./services/preferences";
import type { Session, TerminalTab } from "./types";

export function workspaceSession(sessions: Session[], id: string | null) {
  return id === null ? undefined : sessions.find(session =>
    session.id === id && (session.kind === "ssh" || session.kind === "local"));
}

export function workspaceSnapshot(
  sessions: Session[],
  tabs: TerminalTab[],
  active: string,
  defaultShell: string,
  split: string[],
  dimensions: Omit<Workspace, "schemaVersion" | "tabs" | "active" | "splitLayout">,
  boundaries: Omit<NonNullable<Workspace["splitLayout"]>, "tabs">,
): Workspace {
  const saved = new Set(sessions.filter(s => s.kind === "ssh" || s.kind === "local").map(s => s.id));
  const eligible = tabs.filter(tab => !tab.temporary && (tab.sessionId ? saved.has(tab.sessionId) : tab.kind === "local")).slice(0, 16);
  const position = (id: string) => eligible.findIndex(tab => tab.id === id);
  return {
    ...dimensions,
    schemaVersion: 1,
    tabs: eligible.map(tab => ({
      sessionId: tab.sessionId ?? null,
      profile: tab.sessionId ? null : tab.profile ?? defaultShell,
      pinned: !!tab.pinned,
      color: tab.color ?? null,
    })),
    active: Math.max(0, position(active)),
    splitLayout: {...boundaries, tabs: split.map(position).filter(index => index >= 0)},
  };
}
