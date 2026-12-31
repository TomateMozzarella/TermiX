import { useEffect, useState } from "react";
import { Modal } from "./Modal";
import { normalizeSessionAddress, type Endpoint } from "./services/sessions";
import { errorText, t, type Language } from "./i18n";
import type { Session, SessionFolder, SessionKind } from "./types";
import type { ShellProfile } from "./services/terminal";

export function SessionDialog({ initial, editing, folders, profiles, language, onSave, onClose }: { initial: Session; editing: boolean; folders: SessionFolder[]; profiles: ShellProfile[]; language: Language; onSave: (value: Session) => Promise<void>; onClose: () => void }) {
  const [draft, setDraft] = useState(initial), [port, setPort] = useState(String(initial.port)), [busy, setBusy] = useState(false), [error, setError] = useState("");
  const tr = (key: Parameters<typeof t>[1]) => t(language, key);
  const edit = (value: Partial<Session>) => setDraft(old => ({ ...old, ...value }));
  const network = draft.kind === "ssh" || draft.kind === "rdp";
  const [preview, setPreview] = useState<{host: string; port: string; result: Endpoint | {error: unknown}} | null>(null);
  useEffect(() => {
    if (!network || !draft.host.trim()) return;
    let active = true;
    const input = draft.host, fallback = port;
    const timer = setTimeout(() => {
      void normalizeSessionAddress(input, Number(fallback))
        .then(result => { if (active) setPreview({host: input, port: fallback, result}); })
        .catch(error => { if (active) setPreview({host: input, port: fallback, result: {error}}); });
    }, 75);
    return () => {active = false; clearTimeout(timer);};
  }, [network, draft.host, port]);
  const endpoint = network && preview?.host === draft.host && preview.port === port ? preview.result : null;
  const save = async () => {
    setBusy(true); setError("");
    try {
      const normalized = network ? await normalizeSessionAddress(draft.host, Number(port)) : { host: "", port: 22 };
      if (draft.kind === "ssh" && !draft.username.trim()) throw "invalid_username";
      await onSave({ ...draft, ...normalized, name: draft.name.trim() || normalized.host || tr("localTerminal"), username: draft.kind === "rdp" ? "" : draft.username.trim(), authMethod: draft.kind === "rdp" ? undefined : draft.authMethod, keyPath: draft.kind === "rdp" ? undefined : draft.keyPath, sftpStart: draft.kind === "ssh" ? draft.sftpStart?.trim() || undefined : undefined, sftpFollow: draft.kind === "ssh" ? draft.sftpFollow : undefined });
    } catch (e) { setError(String(e)); setBusy(false); }
  };
  return <Modal title={tr(editing ? "editSession" : "newConnection")} closeLabel={tr("closeDialog")} onClose={onClose} busy={busy} footer={<div className="modal-actions"><button className="btn secondary" disabled={busy} onClick={onClose}>{tr("cancel")}</button><button className="btn primary" disabled={busy} onClick={() => void save()}>{tr(busy ? "saving" : "saveSession")}</button></div>}>
    <p className="preferences-intro">{tr(editing ? "sessionEditNote" : "connectionIntro")}</p>
    <div className="form-row"><label className="field grow"><span>{tr("connectionType")}</span><select aria-label={tr("connectionType")} disabled={busy} value={draft.kind} onChange={e => { const kind = e.target.value as SessionKind; edit({kind}); setPort(kind === "rdp" ? "3389" : "22"); }}><option value="ssh">SSH</option><option value="rdp">RDP</option><option value="local">{tr("localTerminal")}</option>{!["ssh", "local", "rdp"].includes(draft.kind) && <option value={draft.kind}>{draft.kind.toUpperCase()} · {tr("planned")}</option>}</select></label><label className="field grow"><span>{tr("folder")}</span><select aria-label={tr("folder")} disabled={busy} value={draft.group} onChange={e => edit({ group: e.target.value })}><option value="">{tr("unassigned")}</option>{folders.map(f => <option key={f.id} value={f.id}>{f.name}</option>)}</select></label></div>
    <label className="field"><span>{tr("displayName")}</span><input disabled={busy} value={draft.name} maxLength={120} onChange={e => edit({ name: e.target.value })} placeholder="Proxmox"/></label>
    {network && <><div className="form-row"><label className="field grow"><span>{tr("hostname")}</span><input disabled={busy} value={draft.host} aria-describedby="session-address-feedback" aria-invalid={Boolean(endpoint && "error" in endpoint)} onChange={e => edit({ host: e.target.value })} onBlur={() => { if (endpoint && !("error" in endpoint)) { edit({ host: endpoint.host }); setPort(String(endpoint.port)); } }} placeholder="server.example" autoComplete="off"/></label><label className="field port"><span>{tr("port")}</span><input disabled={busy} value={port} aria-describedby="session-address-feedback" onChange={e => setPort(e.target.value)} inputMode="numeric"/></label></div>
      <p id="session-address-feedback" className="address-preview">
        {endpoint
          ? "error" in endpoint
            ? <strong>{errorText(endpoint.error, language)}</strong>
            : <>{draft.kind === "rdp" ? "RDP" : tr("addressPreview")}: <strong>{endpoint.host.includes(":") ? `[${endpoint.host}]` : endpoint.host}:{endpoint.port}</strong></>
          : draft.kind === "rdp"
            ? (language === "de" ? "Öffnet die gespeicherte Verbindung im Windows-Remotedesktop." : "Opens the saved connection in Windows Remote Desktop.")
            : tr("addressNote")}
      </p>
    </>}
    {draft.kind === "ssh" && <>
      <label className="field"><span>{tr("username")}</span><input disabled={busy} value={draft.username} onChange={e => edit({ username: e.target.value })} autoComplete="username" maxLength={256}/></label>
      <label className="field"><span>{language === "de" ? "SFTP-Startverzeichnis" : "SFTP starting directory"}</span><input disabled={busy} value={draft.sftpStart ?? ""} maxLength={1024} placeholder={tr("useDefault")} onChange={e => edit({ sftpStart: e.target.value })}/></label>
      <p className="preferences-note">{language === "de" ? "Leer übernimmt den globalen Wert. Ein Punkt verwendet den Serverstandard. Alternativ gib einen absoluten Pfad an." : "Leave blank to inherit the global setting. Use a dot for the server default or enter an absolute path."}</p>
      <label className="field"><span>{language === "de" ? "Terminalordner folgen" : "Follow terminal folder"}</span>
        <select disabled={busy} value={draft.sftpFollow === undefined ? "default" : draft.sftpFollow ? "on" : "off"}
          onChange={event => edit({sftpFollow: event.target.value === "default" ? undefined : event.target.value === "on"})}>
          <option value="default">{tr("useDefault")}</option>
          <option value="on">{language === "de" ? "Ein" : "On"}</option>
          <option value="off">{language === "de" ? "Aus" : "Off"}</option>
        </select>
      </label>
      <label className="field"><span>{tr("authentication")}</span><select aria-label={tr("authentication")} disabled={busy} value={draft.authMethod ?? "agent"} onChange={e => edit({ authMethod: e.target.value as Session["authMethod"] })}><option value="agent">{tr("agent")}</option><option value="password">{tr("password")}</option><option value="key">{tr("keyFile")}</option><option value="stored">{tr("savedPassword")}</option></select></label>
      {draft.authMethod === "key" && <label className="field"><span>{tr("keyPath")}</span><input disabled={busy} value={draft.keyPath ?? ""} onChange={e => edit({ keyPath: e.target.value })}/></label>}{draft.authMethod === "stored" && <p className="preferences-note">{tr("credentialReference")}</p>}
    </>}
    {draft.kind !== "rdp" && <section className="session-defaults"><h2>{tr("connectionDefaults")}</h2><div className="form-row">{draft.kind === "local" && <label className="field grow"><span>{tr("shell")}</span><select aria-label={tr("shell")} disabled={busy} value={draft.shellProfile ?? ""} onChange={e => edit({ shellProfile: e.target.value || undefined })}><option value="">{tr("useDefault")}</option>{profiles.map(p => <option key={p.id} value={p.id}>{p.name}</option>)}</select></label>}<label className="field grow"><span>{tr("font")}</span><select aria-label={tr("font")} disabled={busy} value={draft.fontSize ?? ""} onChange={e => edit({ fontSize: e.target.value ? Number(e.target.value) : undefined })}><option value="">{tr("useDefault")}</option>{Array.from({ length: 12 }, (_, i) => i + 11).map(n => <option key={n} value={n}>{n} px</option>)}</select></label></div></section>}
    <p className="preferences-note">{tr("metadataOnly")}</p>{error && <div className="preferences-error" role="alert">{errorText(error, language)}</div>}
  </Modal>;
}
