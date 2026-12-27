import { type CSSProperties, useEffect, useLayoutEffect, useRef, useState } from "react";
import { ArrowLeft, ArrowRight, Check, Command, Terminal, X } from "lucide-react";
import type { Preferences } from "./services/preferences";
import type { ShellProfile } from "./services/terminal";
import { errorText, t, type Message } from "./i18n";
import { useConfirmation } from "./Modal";
import type { ConflictPolicy } from "./SftpPane";
import { chooseEditor, detectEditor } from "./services/editors";
import { UpdatesSettings } from "./UpdatesSettings";

import { defaultShortcuts, shortcutActions, shortcutConflict, workspaceShortcut, type ShortcutAction, type Shortcuts } from "./shortcuts";

function sliderFill(value: number, min: number, max: number): CSSProperties {
  return {"--slider-fill": `${Math.max(0, Math.min(1, (value - min) / (max - min))) * 100}%`} as CSSProperties;
}

const stages: Message[] = ["language", "shell", "appearance", "editor"];
export function PreferencesDialog({ mode, profiles, initial, onSave, onClose, onPreview, shortcuts, sftpSession, version }: {
  version: string;
  shortcuts: Shortcuts;
  sftpSession?: {
    id: string; name: string; folder?: string; follow?: boolean; uploadPolicy: ConflictPolicy;
    startOverride?: string; loadedPath?: string;
    setup: () => Promise<boolean>; resetUploadPolicy: () => void;
  };
  mode: "setup" | "settings"; profiles: ShellProfile[]; initial: Preferences;
  onSave: (value: Preferences, shortcuts?: Shortcuts, sessionFollow?: boolean) => Promise<void>; onClose?: () => void; onPreview: (value: Preferences | null) => void;
}) {
  const [keys, setKeys] = useState(shortcuts);
  const [draft, setDraft] = useState(initial);
  const [needsReload, setNeedsReload] = useState(false);
  const [followChoice, setFollowChoice] = useState<{id: string; value?: boolean}>();
  const [setupStatus, setSetupStatus] = useState<{id: string; status: "sending" | "sent" | "no-report" | "unavailable"}>();
  const sessionFollow = sftpSession && (followChoice?.id === sftpSession.id ? followChoice?.value : sftpSession.follow);
  const [step, setStep] = useState(0), [busy, setBusy] = useState(false), [error, setError] = useState("");
  const [finding, setFinding] = useState(false), [editorNote, setEditorNote] = useState<Message | null>(null);
  const editorRequest = useRef(0);
  const panel = useRef<HTMLDivElement>(null), title = useRef<HTMLHeadingElement>(null);
  const setup = mode === "setup", lang = draft.language, tr = (key: Message) => t(lang, key);
  const confirmation = useConfirmation(lang);
  const tabs = useRef<HTMLDivElement>(null);
  const previousStep = useRef<number>();
  useLayoutEffect(() => {
    const list = tabs.current;
    if (!list) return;
    const buttons = list.querySelectorAll<HTMLButtonElement>('[role="tab"]');
    const active = buttons[step];
    if (!active) return;

    const previous = previousStep.current;
    previousStep.current = step;
    const update = (glide = false) => {
      const bounds = {
        "--tab-x": `${active.offsetLeft}px`,
        "--tab-y": `${active.offsetTop}px`,
        "--tab-width": `${active.offsetWidth}px`,
        "--tab-height": `${active.offsetHeight}px`,
      };
      if (Object.entries(bounds).every(([key, value]) => list.style.getPropertyValue(key) === value)) return;
      list.toggleAttribute("data-glide", glide);
      for (const [key, value] of Object.entries(bounds)) list.style.setProperty(key, value);
    };
    update(previous !== undefined && previous !== step && buttons[previous].offsetTop === active.offsetTop);
    const observer = new ResizeObserver(() => update());
    observer.observe(list);
    for (const button of buttons) observer.observe(button);
    return () => observer.disconnect();
  }, [step, setup, lang]);
  useEffect(() => {
    if (!setupStatus || setupStatus.status !== "sent" || sftpSession?.id !== setupStatus.id || sftpSession.folder) return;
    const timeout = setTimeout(() => setSetupStatus({ id: setupStatus.id, status: "no-report" }), 4000);
    return () => clearTimeout(timeout);
  }, [setupStatus, sftpSession?.id, sftpSession?.folder]);
  async function enableFolderReporting() {
    if (!sftpSession) return;
    const { id, name, setup } = sftpSession;
    if (!await confirmation.confirm(lang === "de"
      ? `Zeigt ${name} gerade eine leere Bash-Eingabeaufforderung? TermiX aktiviert die Ordnerberichte nur in dieser Shell. Es werden keine Dateien geändert.`
      : `Is ${name} at an empty Bash prompt? TermiX enables folder reports for this shell only. No files are changed.`)) return;
    setSetupStatus({ id, status: "sending" });
    const sent = await setup().catch(() => false);
    setSetupStatus({ id, status: sent ? "sent" : "unavailable" });
  }
  useLayoutEffect(() => {
    const previous = document.activeElement as HTMLElement | null;
    return () => { if (mode === "settings") requestAnimationFrame(() => { if (previous?.isConnected) previous.focus(); }); };
  }, []);
  useEffect(() => () => { editorRequest.current++; onPreview(null); }, []);
  useEffect(() => { if (setup || document.activeElement?.getAttribute("role") !== "tab") title.current?.focus(); }, [step]);
  useEffect(() => { onPreview(draft); }, [draft]);
  const edit = (value: Partial<Preferences>) => setDraft(old => ({ ...old, ...value }));
  const findEditor = async (editor: Preferences["editor"]) => {
    const request = ++editorRequest.current; setFinding(true); setEditorNote(null); setError("");
    try { const path = await detectEditor(editor); if (request === editorRequest.current) { if (path) edit({ editorPath: path }); setEditorNote(path ? "editorFound" : "editorNotFound"); } }
    catch (e) { if (request === editorRequest.current) setError(String(e)); }
    finally { if (request === editorRequest.current) setFinding(false); }
  };
  const selectEditor = (editor: Preferences["editor"]) => {
    editorRequest.current++; setFinding(false); setEditorNote(null); edit({ editor, editorPath: "", editorOpenMode: "integrated" });
    if (editor === "notepad++" || editor === "vscode") void findEditor(editor);
  };
  const browseEditor = async () => {
    const request = ++editorRequest.current; setFinding(true); setEditorNote(null); setError("");
    try { const path = await chooseEditor(); if (path && request === editorRequest.current) edit({ editorPath: path }); }
    catch (e) { if (request === editorRequest.current) setError(String(e)); }
    finally { if (request === editorRequest.current) setFinding(false); }
  };
  const save = async () => {
    if (needsReload) return;
    setBusy(true); setError("");
    if (!/^#[a-f0-9]{6}$/i.test(draft.accent)) { setError("invalid_accent"); setBusy(false); return; }
    if (shortcutConflict(keys)) { setError(lang === "de" ? "Jedes Tastenkürzel darf nur einmal belegt sein." : "Each shortcut can only be assigned once."); setBusy(false); return; }
    try { await onSave({ ...draft, schemaVersion: 2, setupComplete: true, setupVersion: 2 }, setup ? undefined : keys, sessionFollow); }
    catch (e) { setError(String(e)); if (String(e) === "preferences_changed") setNeedsReload(true); setBusy(false); }
  };
  const visible = (index: number) => setup ? step === index : step === [0, 1, 0, 2, 3, 4][index];
  return <><div className="preferences-backdrop" onClick={event => { if (event.target === event.currentTarget && !busy && !setup && draft === initial && keys === shortcuts) onClose?.(); }} onKeyDown={event => {
    if (event.key === "Escape" && !busy && !setup) onClose?.();
    if (event.key !== "Tab") return;
    const controls = panel.current?.querySelectorAll<HTMLElement>('button:not([disabled]), input:not([disabled]), select:not([disabled])');
    if (!controls?.length) return;
    const first = controls[0], last = controls[controls.length - 1];
    if (event.shiftKey && (document.activeElement === first || document.activeElement === title.current)) { event.preventDefault(); last.focus(); }
    else if (!event.shiftKey && document.activeElement === last) { event.preventDefault(); first.focus(); }
  }}>
    <div ref={panel} className={`preferences-panel ${setup?"":"settings-fixed"}`} role="dialog" aria-modal="true" aria-labelledby="preferences-title">
      <div className="preferences-brand"><img src="/termix.svg" alt=""/><span>TermiX</span><span className="preferences-eyebrow">{tr(setup ? "firstSteps" : "settings")}</span>{!setup && <button className="icon-button" aria-label={tr("closeSettings")} disabled={busy} onClick={onClose}><X size={18}/></button>}</div>
      {!setup && <div ref={tabs} className="settings-tabs settings-tablist" role="tablist" aria-label={tr("settings")} onKeyDown={e => { if (!["ArrowLeft", "ArrowRight", "Home", "End"].includes(e.key)) return; const buttons = [...e.currentTarget.querySelectorAll<HTMLButtonElement>("[role=tab]")]; const index = buttons.indexOf(e.target as HTMLButtonElement); if (index < 0) return; e.preventDefault(); const next = e.key === "Home" ? 0 : e.key === "End" ? buttons.length - 1 : (index + (e.key === "ArrowRight" ? 1 : buttons.length - 1)) % buttons.length; buttons[next].focus(); setStep(next); }}>{(["appearance", "shell", "editor", "files", "shortcuts", "updates"] as const).map((key, i) => <button role="tab" tabIndex={i === step ? 0 : -1} key={key} aria-selected={i === step} onClick={() => setStep(i)}>{key === "files" ? (lang === "de" ? "Dateien" : "Files") : key === "shortcuts" ? (lang === "de" ? "Tastenkürzel" : "Shortcuts") : key === "updates" ? "Updates" : tr(key)}</button>)}</div>}
      {setup && <div className="setup-progress four-steps">{stages.map((key, i) => <span key={key} className={i === step ? "current" : i < step ? "complete" : ""}>{String(i + 1).padStart(2, "0")} · {tr(key)}</span>)}</div>}
      <div className="preferences-content">
        <h1 ref={title} tabIndex={-1} id="preferences-title">{tr(!setup ? "workspaceSettings" : (["languageTitle", "terminalTitle", "appearanceTitle", "editorTitle"] as Message[])[step])}</h1>
        <p className="preferences-intro">{tr(!setup ? "settingsIntro" : (["languageIntro", "terminalIntro", "appearanceIntro", "editorIntro"] as Message[])[step])}</p>
        {visible(0) && <section className="preference-section"><h2 id="language-label">{tr("language")}</h2><div className="segmented" role="group" aria-labelledby="language-label">{(["en", "de"] as const).map(value => <button key={value} disabled={busy} type="button" aria-pressed={lang === value} onClick={() => edit({ language: value })}>{value === "en" ? "English" : "Deutsch"}</button>)}</div></section>}
        {visible(1) && <section className="preference-section" aria-labelledby="shell-label"><h2 id="shell-label">{tr("shell")}</h2><div className="profile-options">{profiles.map(p => <label key={p.id} className={`profile-card ${draft.defaultShell === p.id ? "selected" : ""}`}>
          <input type="radio" disabled={busy} name="default-shell" value={p.id} checked={draft.defaultShell === p.id} onChange={() => edit({ defaultShell: p.id })}/>
          <div className="profile-symbol">{p.id === "cmd" ? <Command size={22}/> : <Terminal size={22}/>}</div><div className="profile-description"><strong>{p.name}</strong><span>{tr(p.id === "powershell" ? "powershell" : p.id === "cmd" ? "cmd" : "sh")}</span></div><span className="profile-check">{draft.defaultShell === p.id && <Check size={13}/>}</span>
        </label>)}</div></section>}
        {visible(2) && <section className="preference-section">
          <h2 id="terminal-theme-label">{lang === "de" ? "Terminal-Farbschema" : "Terminal colour scheme"}</h2>
          <div className="segmented" role="group" aria-labelledby="terminal-theme-label">{(["auto", "dark", "light"] as const).map(value =>
            <button disabled={busy} key={value} type="button" aria-pressed={draft.terminalPalette === value} onClick={() => edit({ terminalPalette: value })}>{tr(value === "auto" ? "system" : value)}</button>
          )}</div>
          <h2 className="spaced" id="theme-label">{tr("theme")}</h2><div className="segmented" role="group" aria-labelledby="theme-label">{(["system", "dark", "light"] as const).map(value => <button disabled={busy} key={value} type="button" aria-pressed={draft.theme === value} onClick={() => edit({ theme: value })}>{tr(value)}</button>)}</div><p className="preferences-note">{tr("autoNote")}</p>
          <div className="preference-heading spaced"><h2 id="ui-scale-label">{tr("uiScale")}</h2><output>{draft.uiScale}%</output></div><input className="font-slider" disabled={busy} aria-labelledby="ui-scale-label" type="range" min="100" max="150" step="5" value={draft.uiScale} style={sliderFill(draft.uiScale, 100, 150)} onChange={e => edit({ uiScale: Number(e.target.value) })}/><p className="preferences-note">{tr("uiScaleNote")}</p>
          <h2 className="spaced" id="accent-label">{tr("accent")}</h2><div className="accent-options">{["#71c9bd", "#5b9cf5", "#b692f6", "#ef9b63", "#e87da7"].map(colour => <button disabled={busy} key={colour} className="colour-swatch" aria-label={colour} aria-pressed={draft.accent.toLowerCase() === colour} style={{ background: colour }} onClick={() => edit({ accent: colour })}>{draft.accent.toLowerCase() === colour && <Check size={15}/>}</button>)}<label className="custom-colour">{tr("customColour")}<input disabled={busy} aria-label={tr("customColour")} type="color" value={/^#[a-f0-9]{6}$/i.test(draft.accent) ? draft.accent : "#71c9bd"} onChange={e => edit({ accent: e.target.value })}/></label></div>
          <div className="preference-heading spaced"><h2 id="font-label">{tr("font")}</h2><output>{draft.fontSize} px</output></div><input className="font-slider" disabled={busy} aria-labelledby="font-label" type="range" min="11" max="22" value={draft.fontSize} style={sliderFill(draft.fontSize, 11, 22)} onChange={e => edit({ fontSize: Number(e.target.value) })}/><div className="font-scale"><span>{tr("compact")}</span><span>{tr("spacious")}</span></div>
          <div className="terminal-preview" style={{ fontSize: draft.fontSize }} aria-label={tr("preview")}><div><span className="preview-prompt">{draft.defaultShell === "cmd" ? "C:\\Workspace>" : draft.defaultShell === "sh" ? "$" : "PS C:\\Workspace>"}</span> echo {tr("hello")}</div><div className="preview-output">{tr("hello")}</div><div><span className="preview-cursor"/></div></div>
        </section>}
        {!setup && visible(2) && <>
          <label className="check-field"><input type="checkbox" disabled={busy} checked={draft.releaseNotifications ?? true}
            aria-describedby="release-notifications-note" onChange={e => edit({releaseNotifications: e.target.checked})}/>
            <span>{lang === "de" ? "Über neue Versionen benachrichtigen" : "Notify me about new releases"}</span>
          </label>
          <p className="preferences-note" id="release-notifications-note">{lang === "de"
            ? "TermiX fragt GitHub nach neuen stabilen Versionen. Du entscheidest, wann du eine Version herunterlädst."
            : "TermiX checks GitHub for new stable releases. You decide when to download an update."}</p>
        </>}
        {visible(3) && <label className="check-field"><input type="checkbox" disabled={busy} checked={draft.externalFileReminders ?? true} onChange={e=>edit({externalFileReminders:e.target.checked})}/><span>{lang==="de"?"Hinweis auf offene externe Dateien anzeigen":"Show open external file reminders"}</span></label>}
        {visible(3) && <section className="preference-section"><label className="field"><span>{tr("editor")}</span><select aria-label={tr("editor")} disabled={busy || finding} value={draft.editor} onChange={e => selectEditor(e.target.value as Preferences["editor"])}><option value="integrated">{tr("integrated")}</option><option value="notepad++">Notepad++</option><option value="vscode">Visual Studio Code</option><option value="custom">{tr("customEditor")}</option></select></label>
          {draft.editor !== "integrated" && <><label className="field"><span>{tr("editorPath")}</span><input disabled={busy} value={draft.editorPath} placeholder="C:\Tools\Editor.exe" onChange={e => { editorRequest.current++; setFinding(false); setEditorNote(null); edit({ editorPath: e.target.value }); }}/></label><div className="editor-actions"><button className="btn secondary" disabled={busy || finding} onClick={() => void browseEditor()}>{tr("browse")}</button>{draft.editor !== "custom" && <button className="btn secondary" disabled={busy || finding} onClick={() => void findEditor(draft.editor)}>{tr("detectEditor")}</button>}</div><p className="preferences-note" role="status">{finding ? tr("detectingEditor") : editorNote ? tr(editorNote) : tr("editorPathNote")}</p></>}
          <label className="check-field"><input type="checkbox" disabled={busy} checked={draft.editorHideAfterSave ?? true} onChange={e => edit({editorHideAfterSave: e.target.checked})}/><span>{lang === "de" ? "Editor nach erfolgreichem Speichern ausblenden" : "Hide editor after successful save"}</span></label>
          <label className="field"><span>{lang === "de" ? "Dateien öffnen mit" : "Open files with"}</span><select aria-label={lang === "de" ? "Dateien öffnen mit" : "Open files with"} value={draft.editorOpenMode} onChange={e => edit({ editorOpenMode: e.target.value as Preferences["editorOpenMode"] })}><option value="integrated">{tr("integrated")}</option><option value="external" disabled={draft.editor === "integrated" || !draft.editorPath}>{lang === "de" ? "Direkt im externen Editor" : "Directly in external editor"}</option></select></label><p className="preferences-note">{tr("editorNote")}</p></section>}
        {!setup && visible(5) && <section className="preference-section">
          <p>{lang === "de" ? "Feld fokussieren und Strg+Umschalt plus Buchstabe drücken. Alt ist optional. Entf löscht die Belegung. Die Kürzel gelten außerhalb von Eingabefeldern und Terminals." : "Focus a field and press Ctrl+Shift and a letter. Alt is optional. Delete clears the binding. Shortcuts apply outside input fields and terminals."}</p>
          {Object.entries(shortcutActions).map(([id, labels]) => <label key={id} className="field"><span>{labels[lang === "de" ? 1 : 0]}</span>
            <input readOnly value={keys[id as ShortcutAction]} disabled={busy} onKeyDown={event => {
              const shortcut = workspaceShortcut(event.nativeEvent);
              if (!shortcut && event.key !== "Delete") return;
              event.preventDefault();
              setKeys(previous => ({...previous, [id]: shortcut}));
            }}/>
          </label>)}
          <button className="btn secondary" disabled={busy} onClick={() => setKeys({...defaultShortcuts})}>{lang === "de" ? "Standardbelegung wiederherstellen" : "Restore default shortcuts"}</button>
        </section>}
        {!setup && visible(4) && <section className="preference-section">
          <label className="check-field"><input type="checkbox" checked={draft.sftpOpenOnConnect} disabled={busy} onChange={e => edit({ sftpOpenOnConnect: e.target.checked })}/><span>{lang === "de" ? "SFTP nach SSH-Verbindung öffnen" : "Open SFTP after connecting via SSH"}</span></label>
          <label className="check-field"><input type="checkbox" checked={draft.sftpFollowTerminal} disabled={busy} onChange={e => edit({ sftpFollowTerminal: e.target.checked })}/><span>{lang === "de" ? "Terminalordner standardmäßig folgen" : "Follow the terminal folder by default"}</span></label>
          <p className="preferences-note">{lang === "de" ? "Wenn die Shell ihren Arbeitsordner meldet, wechselt SFTP automatisch dorthin." : "SFTP follows automatically when the shell reports its working directory."}</p>
          <label className="check-field"><input type="checkbox" checked={draft.sftpScriptButtons} disabled={busy} onChange={e => edit({ sftpScriptButtons: e.target.checked })}/><span>{lang === "de" ? "Skriptstart in SFTP-Dateizeilen anzeigen" : "Show Run script buttons in SFTP file rows"}</span></label>
          <label className="field"><span>{lang === "de" ? "SFTP-Layout" : "SFTP layout"}</span><select aria-label={lang === "de" ? "SFTP-Layout" : "SFTP layout"} value={draft.sftpLayout} onChange={e => edit({ sftpLayout: e.target.value as Preferences["sftpLayout"] })}><option value="shared">{lang === "de" ? "Gemeinsame Seitenleiste" : "Shared sidebar"}</option><option value="panel">{lang === "de" ? "Separater Bereich" : "Separate panel"}</option></select></label>
          <label className="field"><span>{lang === "de" ? "SFTP-Position" : "SFTP position"}</span><select disabled={busy || draft.sftpLayout === "shared"} aria-label={lang === "de" ? "SFTP-Position" : "SFTP position"} value={draft.sftpSide} onChange={e => edit({ sftpSide: e.target.value as "left" | "right" })}><option value="left">{lang === "de" ? "Links" : "Left"}</option><option value="right">{lang === "de" ? "Rechts" : "Right"}</option></select></label>
          <p className="preferences-note">{lang === "de" ? "Die gemeinsame Seitenleiste bleibt links. Links/Rechts gilt für den separaten Bereich." : "The shared sidebar stays on the left. Left/right placement applies to the separate panel."}</p><label className="field"><span>{lang === "de" ? "SFTP-Startverzeichnis" : "SFTP starting directory"}</span><input aria-label={lang === "de" ? "SFTP-Startverzeichnis" : "SFTP starting directory"} value={draft.sftpStart} onChange={e => edit({ sftpStart: e.target.value })}/></label><p className="preferences-note">{lang === "de" ? "Ein Punkt verwendet das Startverzeichnis des SFTP-Servers. Ein absoluter Pfad öffnet dein Wunschverzeichnis." : "A dot uses the SFTP server's starting directory. Enter an absolute path to choose another directory."}</p>
</section>}
        {!setup && visible(4) && sftpSession && <section className="preference-section">
          <h2>{lang === "de" ? "Aktive SSH-Sitzung" : "Active SSH session"} · {sftpSession.name}</h2>
          <p className="preferences-note">
            {sftpSession.startOverride !== undefined
              ? (lang === "de" ? "Startpfad dieser Sitzung" : "Session start path")
              : (lang === "de" ? "Allgemeiner Startpfad" : "Global start path")}
            {" · "}<code>{sftpSession.startOverride ?? initial.sftpStart}</code>
            {sftpSession.loadedPath && <>
              <br/>{lang === "de" ? "Geöffneter SFTP-Ordner" : "Open SFTP folder"}
              {" · "}<code>{sftpSession.loadedPath}</code>
            </>}
          </p>
          <label className="field"><span>{lang === "de" ? "Terminalordner in dieser Sitzung folgen" : "Follow the terminal folder in this session"}</span>
            <select disabled={busy} value={sessionFollow === undefined ? "default" : sessionFollow ? "on" : "off"} onChange={event => {
              const value = event.target.value;
              setFollowChoice({ id: sftpSession.id, value: value === "default" ? undefined : value === "on" });
            }}>
              <option value="default">{lang === "de" ? "Allgemeine Einstellung übernehmen" : "Use global setting"}</option>
              <option value="on">{lang === "de" ? "Ein" : "On"}</option>
              <option value="off">{lang === "de" ? "Aus" : "Off"}</option>
            </select>
          </label>
          {(sessionFollow ?? draft.sftpFollowTerminal) && (sftpSession.folder
            ? <p className="preferences-note">{lang === "de" ? "Gemeldeter Terminalordner" : "Reported terminal folder"} · <code>{sftpSession.folder}</code></p>
            : <>
              <p className="preferences-note">{lang === "de" ? "Die Shell hat noch keinen Ordner gemeldet. Du kannst Ordnerberichte für die laufende Bash-Sitzung aktivieren. Auf dem Server wird dafür nichts installiert." : "The shell has not reported its folder. You can enable folder reporting for this Bash session without installing anything on the server."}</p>
              <button className="btn secondary" type="button" disabled={busy || (setupStatus?.id === sftpSession.id && ["sending", "sent"].includes(setupStatus.status))} onClick={() => void enableFolderReporting()}>{lang === "de" ? "Für diese Bash-Sitzung aktivieren" : "Enable for this Bash session"}</button>
              {setupStatus?.id === sftpSession.id && setupStatus.status !== "sending" && <p className="preferences-note" role="status">{setupStatus.status === "sent"
                ? (lang === "de" ? "Gesendet. Warte auf die erste Ordnerangabe." : "Sent. Waiting for the first folder report.")
                : setupStatus.status === "no-report"
                  ? (lang === "de" ? "Kein Ordner gemeldet. Prüfe, ob Bash auf eine Eingabe wartet." : "No folder reported. Check that Bash is waiting at its prompt.")
                  : (lang === "de" ? "Die SSH-Sitzung ist gerade nicht verfügbar." : "The SSH session is currently unavailable.")}</p>}
            </>)}
          {sftpSession.uploadPolicy !== "ask" && <>
            <p className="preferences-note">{sftpSession.uploadPolicy === "replace"
              ? (lang === "de" ? "Gleichnamige Dateien werden für dieses Serverkonto ersetzt." : "Same-name files are replaced for this server account.")
              : (lang === "de" ? "Gleichnamige Dateien werden für dieses Serverkonto übersprungen." : "Same-name files are skipped for this server account.")}</p>
            <button type="button" className="btn secondary" disabled={busy} onClick={sftpSession.resetUploadPolicy}>{lang === "de" ? "Bei Upload-Konflikten wieder fragen" : "Ask again on upload conflicts"}</button>
          </>}
        </section>}
        {error && <div className="preferences-error" role="alert">{errorText(error, lang)}</div>}
        {needsReload && <button className="btn secondary" onClick={() => {setDraft(initial); setKeys(shortcuts); setNeedsReload(false); setError("");}}>
          {lang === "de" ? "Aktuelle Einstellungen laden" : "Reload latest settings"}
        </button>}
        {!setup && step === 5 && <UpdatesSettings language={lang} version={version} saving={busy}
          desktopNotifications={draft.desktopUpdateNotifications}
          setDesktopNotifications={desktopUpdateNotifications => edit({desktopUpdateNotifications})}/>}
      </div>
      <footer className="preferences-footer"><span>{tr(setup ? "later" : "localSaved")}</span><div className="preferences-actions">
        {setup && step > 0 && <button className="btn secondary" disabled={busy} onClick={() => setStep(v => v - 1)}><ArrowLeft size={15}/>{tr("back")}</button>}
        {!setup && <button className="btn secondary" disabled={busy} onClick={onClose}>{tr("cancel")}</button>}
        <button className="btn primary" disabled={busy || finding || needsReload} onClick={() => setup && step < 3 ? setStep(v => v + 1) : void save()}>{busy ? tr("saving") : tr(setup ? step < 3 ? "next" : "finish" : "saveChanges")}{!busy && (setup && step < 3 ? <ArrowRight size={15}/> : <Check size={15}/>)}</button>
      </div></footer>
    </div>
  </div>{confirmation.dialog}</>;
}
