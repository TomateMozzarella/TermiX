import type { ModelsCatalog, ModelsFolder, ModelsSession, ModelsSessionKind } from "./services/generated";

export type SessionKind = ModelsSessionKind;
export type Session = Omit<ModelsSession, "authMethod"> & {authMethod?: "agent" | "password" | "stored" | "key"};
export type SessionFolder = ModelsFolder;
export type SessionCatalog = Omit<ModelsCatalog, "sessions" | "revision"> & {sessions: Session[]; revision: number};

export interface TerminalTab {
  temporary?: boolean;
  pinned?: boolean;
  color?: string;
  transportId?: string;
  hostFingerprint?: string;
  profile?: string;
  fontSize?: number;
  connection?: Session;
  id: string;
  title: string;
  sessionId?: string;
  kind: SessionKind;
}

