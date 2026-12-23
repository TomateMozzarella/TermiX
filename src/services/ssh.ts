import { invoke } from "@tauri-apps/api/core";
export interface HostProbe { ticket: string; host: string; port: number; algorithm: string; fingerprint: string; previousFingerprint: string | null; status: "known" | "unknown" | "changed" }
export interface SshAuth { username: string; method: "password" | "stored" | "key" | "agent"; password: string; keyPath: string; passphrase: string; savePassword: boolean }
export const sshApi = {
  probe: (host: string, port: number) => invoke<HostProbe>("ssh_probe", { host, port }),
  cancel: (ticket: string) => invoke<void>("ssh_cancel", { ticket }),
  open: (ticket: string, decision: string, confirmation: string, auth: SshAuth) => invoke<string>("ssh_open", { ticket, decision, confirmation, auth, cols: 80, rows: 24 }),
  forget: (host: string, port: number, username: string) => invoke<void>("ssh_forget_password", { host, port, username }),
};

export type TunnelConfig={direction:'local' | 'remote';bindIp:string;bindPort:number;targetHost:string;targetPort:number};
export type TunnelInfo={id:string;config:TunnelConfig;state:string;connections:number;error?:string};

export const tunnelApi = {
  list: (id: string) => invoke<TunnelInfo[]>("tunnel_list", {id}),
  start: (id: string, config: TunnelConfig) => invoke<TunnelInfo>("tunnel_start", {id, config}),
  stop: (id: string) => invoke<void>("tunnel_stop", {id}),
};
export type MonitorSample = {
    cpuTotal: number | null;
    cpuIdle: number | null;
    cpuBusyBasisPoints?: number | null;
    memoryTotal: number;
    memoryUsed: number;
    diskTotal: number;
    diskUsed: number;
    uptime: number;
    received: number | null;
    sent: number | null;
    sshSessions: number | null;
    users: number | null;
    windows?: boolean;
};

export const monitorSample = (id: string) => invoke<MonitorSample>("ssh_monitor", {id});
