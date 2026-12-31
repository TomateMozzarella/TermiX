import { invoke } from "./ipc";
import type { SshAuth as WireAuth, SshProbe, TunnelsConfig, TunnelsInfo } from "./generated";

export type HostProbe = Omit<SshProbe, "status"> & {status: "known" | "unknown" | "changed"};
export type SshAuth = WireAuth;
export const sshApi = {
  probe: (host: string, port: number) => invoke("ssh_probe", { host, port }).then(value => value as HostProbe),
  cancel: (ticket: string) => invoke("ssh_cancel", { ticket }),
  open: (ticket: string, decision: string, confirmation: string, auth: SshAuth) => invoke("ssh_open", { ticket, decision, confirmation, auth, cols: 80, rows: 24 }),
  maintenanceEntries: () => invoke("ssh_maintenance_entries"),
  removeMaintenanceEntry: (kind: "credential" | "hostKey", id: string, detail: string) =>
    invoke("ssh_remove_maintenance_entry", {kind, id, detail}),
  forget: (host: string, port: number, username: string) => invoke("ssh_forget_password", { host, port, username }),
};

export type TunnelConfig = TunnelsConfig;
export type TunnelInfo = TunnelsInfo;

export const tunnelApi = {
  list: (id: string) => invoke("tunnel_list", {id}),
  start: (id: string, config: TunnelConfig) => invoke("tunnel_start", {id, config}),
  stop: (id: string) => invoke("tunnel_stop", {id}),
};
export type { MonitorSample } from "./generated";

export const monitorSample = (id: string) => invoke("ssh_monitor", {id});
