import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { Download, ExternalLink, RefreshCw } from "lucide-react";
import type { Language } from "./i18n";
import type { Commands } from "./services/generated";
import { desktopApi } from "./services/desktop";
import { updateApi } from "./services/updates";
import { closeWarnings } from "./windowClosing";

export function UpdatesSettings({language, version, initialRelease, releaseNotifications, setReleaseNotifications, desktopNotifications, setDesktopNotifications, saving}: {
  language: Language; version: string; releaseNotifications: boolean; setReleaseNotifications: (enabled: boolean) => void;
  initialRelease?: NonNullable<Commands["update_check"]["result"]>;
  desktopNotifications: boolean; setDesktopNotifications: (enabled: boolean) => void; saving: boolean;
}) {
  const [release, setRelease] = useState<Commands["update_check"]["result"] | undefined>(initialRelease);
  const [progress, setProgress] = useState<Commands["update_progress"]["result"]>(null);
  const [action, setAction] = useState<"check" | "download" | "install" | "discard">();
  const [error, setError] = useState("");
  const [warnings, setWarnings] = useState<string[]>([]);
  const installAfterDownload = useRef(false);
  const ui = (en: string, de: string) => language === "de" ? de : en;
  const downloading = action === "download" || progress?.state === "downloading";
  const ready = progress?.state === "ready";

  useLayoutEffect(() => () => { installAfterDownload.current = false; }, []);

  useEffect(() => {
    let active = true;
    let timer: ReturnType<typeof setTimeout>;
    async function poll() {
      try {
        const status = await updateApi.progress();
        if (!active) return;
        setProgress(status);
        if (status?.state === "downloading" || action === "download") timer = setTimeout(poll, 350);
      } catch { /* The download command reports errors. */ }
    }
    void poll();
    return () => { active = false; clearTimeout(timer); };
  }, [action]);

  async function run(kind: "check" | "download" | "install" | "discard", work: () => Promise<void>) {
    setError("");
    setWarnings([]);
    setAction(kind);
    try { await work(); }
    catch (error) { setError(String(error)); }
    finally { setAction(undefined); }
  }

  function canRestart() {
    const warnings = closeWarnings();
    setWarnings(warnings);
    return warnings.length === 0;
  }

  function applyUpdate(version: string) {
    if (action || !canRestart()) return;
    const alreadyVerified = ready && progress.version === version;
    installAfterDownload.current = true;
    void run(alreadyVerified ? "install" : "download", async () => {
      try {
        if (!alreadyVerified) {
          await updateApi.download(version);
          if (!installAfterDownload.current) return;
          setProgress(await updateApi.progress());
        }
        if (!installAfterDownload.current || !canRestart()) return;
        setAction("install");
        await updateApi.install(version);
      } finally {
        installAfterDownload.current = false;
      }
    });
  }

  function cancelDownload() {
    installAfterDownload.current = false;
    void updateApi.cancel().catch(e => setError(String(e)));
  }

  const errorLabel = ({
    update_network: ui("GitHub could not be reached or the download was interrupted.", "GitHub war nicht erreichbar oder der Download wurde unterbrochen."),
    update_metadata: ui("The release does not provide valid update metadata.", "Das Release enthält keine gültigen Update-Metadaten."),
    update_signature: ui("The installer signature could not be verified.", "Die Signatur des Installers konnte nicht geprüft werden."),
    update_provenance: ui("The installer’s GitHub provenance could not be verified.", "Der GitHub-Herkunftsnachweis des Installers konnte nicht geprüft werden."),
    update_storage: ui("The temporary installer could not be stored or read.", "Der temporäre Installer konnte nicht gespeichert oder gelesen werden."),
    update_workspace_busy: ui("Finish SFTP transfers and stop SSH tunnels before installing.", "Beende SFTP-Übertragungen und stoppe SSH-Tunnel vor der Installation."),
    update_install_failed: ui("The Windows installer could not start. You can try again or open GitHub.", "Der Windows-Installer konnte nicht starten. Versuche es erneut oder öffne GitHub."),
    update_cancelled: ui("Download cancelled.", "Download abgebrochen."),
    update_too_large: ui("The update exceeds the allowed size.", "Das Update überschreitet die zulässige Größe."),
  } as Record<string, string>)[error] ?? ui("The update is unavailable. Check again or open GitHub.", "Das Update ist nicht verfügbar. Prüfe erneut oder öffne GitHub.");

  return <section className="preference-section update-settings">
    <div className="update-card">
      <div className="update-row">
        <div>
          <h2>{ui("Installed version", "Installierte Version")}</h2>
          <span className="update-version">v{version}</span>
        </div>
        <button className="btn primary" disabled={!!action || downloading} onClick={() => void run("check", async () => setRelease(await updateApi.check()))}>
          <RefreshCw size={16}/>{action === "check" ? ui("Checking…", "Wird geprüft…") : ui("Check for updates", "Nach Updates suchen")}
        </button>
      </div>
      {release === null && <p className="update-status" role="status">{ui("TermiX is up to date.", "TermiX ist auf dem neuesten Stand.")}</p>}
      <div className="update-row update-downloads">
        <p>{ui("Installers, release notes and checksums", "Installer, Versionshinweise und Prüfsummen")}</p>
        <button className="update-link" onClick={() => void desktopApi.openProjectLink("updates").catch(() => setError("update_unavailable"))}>
          {ui("GitHub releases", "GitHub-Releases")}<ExternalLink size={15}/>
        </button>
      </div>
    </div>
    <div className="update-notifications">
      <h2>{ui("Notifications", "Benachrichtigungen")}</h2>
      <label className="check-field"><input type="checkbox" checked={releaseNotifications} disabled={saving}
        onChange={event => setReleaseNotifications(event.target.checked)}/>
        <span>{ui("In-app notifications", "Benachrichtigungen in TermiX")}</span>
      </label>
      <label className="check-field"><input type="checkbox" checked={desktopNotifications} disabled={saving}
        onChange={event => setDesktopNotifications(event.target.checked)}/>
        <span>{ui("Windows notifications", "Windows-Benachrichtigungen")}</span>
      </label>
    </div>
    {release && <div>
      <h2>{ui("Version available", "Verfügbare Version")} · {release.version}</h2>
      {release.notes && <pre className="update-notes">{release.notes}</pre>}
      {!release.installable && <p className="preferences-note">{ui("Download this version from GitHub.", "Lade diese Version über GitHub herunter.")}</p>}
      {release.installable && (!ready || progress.version !== release.version) && <button className="btn primary" disabled={!!action || downloading}
        onClick={() => applyUpdate(release.version)}>
        <Download size={16}/>{ui("Update and restart", "Aktualisieren und neu starten")}
      </button>}
    </div>}
    {downloading && <div className="sftp-progress">
      <p role="status">{ui("Downloading and verifying…", "Wird heruntergeladen und geprüft…")}</p>
      <progress aria-label={ui("Update download progress", "Update-Downloadfortschritt")} max={progress?.total ?? undefined} value={progress?.total ? progress.bytes : undefined}/>
      <button className="btn secondary" onClick={cancelDownload}>{ui("Cancel download", "Download abbrechen")}</button>
    </div>}
    {action === "install" && <p role="status">{ui("Installing and restarting…", "Wird installiert und neu gestartet…")}</p>}
    {ready && <div>
      <p role="status">{ui("Installer verified", "Installer geprüft")} · {progress.version}</p>
      <div className="update-actions">
        <button className="btn primary" disabled={!!action} onClick={() => applyUpdate(progress.version)}>{ui("Install and restart", "Installieren und neu starten")}</button>
        <button className="btn secondary" disabled={!!action} onClick={() => void run("discard", async () => {
          await updateApi.cancel();
          setProgress(null);
        })}>{ui("Discard download", "Download verwerfen")}</button>
      </div>
    </div>}
    {warnings.length > 0 && <div role="alert">
      <p>{ui("Save or close your editor work before installing.", "Speichere oder schließe deine Editor-Änderungen vor der Installation.")}</p>
      <ul>{warnings.map(warning => <li key={warning}>{warning}</li>)}</ul>
    </div>}
    {error && <p role="alert" className="preferences-error">{errorLabel}</p>}
  </section>;
}
