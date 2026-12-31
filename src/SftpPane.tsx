import { errorCode } from "./services/ipc";
import { useEffect, useRef, useState } from "react";
import { sftpApi, type Entry, type Listing, type LocalListing, type ConflictPolicy } from "./services/sftp";
import type { Commands } from "./services/generated";
import { ArrowRight, ArrowUp, Download, File, Folder, FolderSync, RefreshCw, Upload, X, Pencil, FolderPlus, FolderUp, FilePlus, Trash2, Eye, EyeOff, Play, ListTree } from "lucide-react";
import { Modal, useConfirmation } from "./Modal";
import { ContextMenu } from "./ContextMenu";
import { shellScriptCommand } from "./sftpShell";
import { symbolicPermissions } from "./sftpPermissions";
import { remoteText, type RemoteKey } from "./remoteText";
import type { Language } from "./i18n";
export type TerminalFolderReport = { path: string };
export type SftpViewState = {
  listing?: Listing;
  startPath?: string;
  follow?: boolean;
  lastFollowed?: TerminalFolderReport;
  refreshedTransfer?: string;
  deleting?: boolean;
};
const DROP_LIMIT = 8 * 1024 * 1024;
export type { ConflictPolicy } from './services/sftp';
export function SftpPane({
  id, language, initialPath, viewState, terminalFolder: reportedFolder, terminalProcess, refreshRevision, onListingSettled, defaultFollow, scriptButtons, scriptTarget, onRunScript, onEdit, onClose, showHidden, onShowHiddenChange, conflictPolicy, canRememberConflict, onRememberConflict,
}: {
  id: string;
  language: Language;
  initialPath: string;
  viewState: SftpViewState;
  terminalFolder?: TerminalFolderReport;
  terminalProcess?: number;
  refreshRevision: number;
  onListingSettled: () => void;
  defaultFollow: boolean;
  showHidden: boolean;
  conflictPolicy: ConflictPolicy;
  canRememberConflict: boolean;
  onRememberConflict: (value: ConflictPolicy) => void;
  onShowHiddenChange: (value: boolean) => void;
  scriptButtons: boolean;
  scriptTarget: string;
  onRunScript: (command: string) => Promise<boolean>;
  theme: "light" | "dark";
  onEdit: (path: string) => void;
  onClose: () => void;
}) {
  const confirmation = useConfirmation(language);
  const [details, setDetails] = useState(() => {
    try { return localStorage.getItem("termix-sftp-details") === "true"; } catch { return false; }
  });

  const [selected,setSelected]=useState<Entry|null>(null),[newFile,setNewFile]=useState<string|null>(null);
  const [context, setContext] = useState<{ x: number; y: number; entry?: Entry } | null>(null), [newFolder, setNewFolder] = useState<string | null>(null);
  const [rename, setRename] = useState<{entry: Entry; name: string} | null>(null);
  const [renameError, setRenameError] = useState("");
  const tr = (key: RemoteKey) => remoteText(language, key);
  const [listing, setListing] = useState<Listing>(() => viewState.listing ?? { path: initialPath, entries: [] }), [input, setInput] = useState(listing.path), [busy, setBusy] = useState(false), [error, setError] = useState("");
  const [queue, setQueue] = useState<Commands["sftp_queue"]["result"]>({active: null, queued: [], recent: []});
  const progress = queue.active ?? queue.recent[0];
  const latestResult = queue.recent[0];
  const [rememberConflict, setRememberConflict] = useState(false);
  const [selectedConflict, setSelectedConflict] = useState("");
  const [resolvingConflict, setResolvingConflict] = useState(false);
  const [conflictError, setConflictError] = useState("");
  const currentConflict = progress?.conflict;
  useEffect(() => { setRememberConflict(false); setConflictError(""); }, [currentConflict?.id]);
  const [tree, setTree] = useState<Record<string, Entry[]>>({}), [expanded, setExpanded] = useState<Record<string, boolean>>({});
  const [followOverride, setFollowOverride] = useState(viewState.follow);
  const follow = followOverride ?? defaultFollow;
  const followEnabled = useRef(follow);
  followEnabled.current = follow;
  const [processFolder, setProcessFolder] = useState<TerminalFolderReport>();
  const [processUnavailable, setProcessUnavailable] = useState(false);
  const terminalFolder = reportedFolder ?? processFolder;
  const attemptedFolder = useRef<TerminalFolderReport>();
  const failedFollow = useRef<TerminalFolderReport>();
  const refreshedRevision = useRef(refreshRevision);
  const previousDetails = useRef(details);
  const [script, setScript] = useState<{ path: string; command: string } | null>(null);
  const [scriptPending, setScriptPending] = useState(false);
  const scriptBusy = useRef(false);
  const history=useRef<string[]>([]),returning=useRef(false);
  const epoch = useRef(0), alive = useRef(true), currentPath = useRef(listing.path);
  const navigating = useRef(false);
  useEffect(() => {
    setProcessUnavailable(false);
    if (!follow || reportedFolder || !terminalProcess) return;
    const pid = terminalProcess;
    let active = true;
    let timer: ReturnType<typeof setTimeout>;
    async function readDirectory() {
      try {
        const path = await sftpApi.terminalDirectory({id, pid});
        if (!active) return;
        // Keep the configured SFTP start path until the shell actually changes
        // directory. An explicit click to enable follows the current directory.
        if (!viewState.lastFollowed && initialPath !== "." && followOverride === undefined) {
          viewState.lastFollowed = {path};
        }
        setProcessFolder(current => current?.path === path ? current : {path});
      } catch (error) {
        if (!active) return;
        if (errorCode(error) !== "sftp_busy") {
          setProcessUnavailable(true);
          return;
        }
      }
      if (active) timer = setTimeout(readDirectory, 850);
    }
    void readDirectory();
    return () => { active = false; clearTimeout(timer); };
  }, [follow, followOverride, id, initialPath, reportedFolder, terminalProcess, viewState]);
  const failure = (value: unknown) => { if (alive.current) setError(String(value)); };
  async function navigate(path: string, report?: TerminalFolderReport, following = false, clearError = true) {
    const request = ++epoch.current; navigating.current = true; setBusy(true); if (clearError) setError("");
    failedFollow.current = undefined;
    try {
      for (let attempt = 0; alive.current && epoch.current === request; attempt++) {
        let result: Listing;
        try {
          result = await sftpApi.list({ id, path, details });
        } catch (error) {
          if (errorCode(error) !== "sftp_busy" || attempt >= 19) throw error;
          await new Promise(resolve => setTimeout(resolve, 150));
          continue;
        }
        if (!alive.current || epoch.current !== request || (following && !followEnabled.current)) return;
        if (!returning.current && viewState.listing && currentPath.current !== result.path) {
          history.current.push(currentPath.current);
        }
        returning.current = false;
        viewState.listing = result;
        viewState.startPath = initialPath;
        if (report) viewState.lastFollowed = report;
        setSelected(null);
        setTree({});
        setExpanded({});
        setListing(result);
        setInput(result.path);
        currentPath.current = result.path;
        return;
      }
    }
    catch (e) {
      if (epoch.current === request) {
        if (!following || followEnabled.current) {
          if (following) failedFollow.current = report;
          failure(e);
        }
      }
    }
    finally {
      if (alive.current && epoch.current === request) {
        navigating.current = false;
        setBusy(false);
        onListingSettled();
      }
    }
  }
  useEffect(() => {
    alive.current = true;
    const startChanged = viewState.startPath !== undefined && viewState.startPath !== initialPath;
    const useExplicitStart = initialPath !== "." && !viewState.listing;
    if (startChanged || useExplicitStart) {
      // A configured start path wins over a report received during login.
      attemptedFolder.current = terminalFolder;
      void navigate(initialPath, terminalFolder);
    } else if (!(follow && terminalFolder && viewState.lastFollowed?.path !== terminalFolder.path)) {
      void navigate(viewState.listing?.path ?? initialPath);
    }
    let timer: ReturnType<typeof setTimeout>;
    let polling = true;
    const poll = async () => { try { const value = await sftpApi.queue({ id }); if (!polling) return; setQueue(value); setDeleting(Boolean(viewState.deleting)); } catch (e) { if (polling) failure(e); } if (polling) timer = setTimeout(poll, 600); };
    void poll(); return () => { polling = false; alive.current = false; ++epoch.current; clearTimeout(timer); };
  }, [id, initialPath]);
  useEffect(()=>{const back=(event:MouseEvent)=>{if(event.button===3){event.preventDefault();const previous=history.current.pop();if(previous){returning.current=true;void navigate(previous);}}};window.addEventListener("mouseup",back);const block=(e:MouseEvent)=>{if(e.button===3)e.preventDefault();};window.addEventListener("mousedown",block);window.addEventListener("auxclick",block);return()=>{window.removeEventListener("mouseup",back);window.removeEventListener("mousedown",block);window.removeEventListener("auxclick",block);};},[id]);
  const [localOpen, setLocalOpen] = useState(false);
  const [local, setLocal] = useState<LocalListing | null>(null);
  const [localBusy, setLocalBusy] = useState(false);
  const [localError, setLocalError] = useState("");
  const [localPath, setLocalPath] = useState("");
  const [localQuery, setLocalQuery] = useState("");
  const localEntries = local?.entries.filter(entry => entry.name.toLocaleLowerCase(language).includes(localQuery.trim().toLocaleLowerCase(language))) ?? [];
  async function browseLocal(action: "choose" | "up" | "refresh" | "path", token?: string) {
    setLocalBusy(true);
    setLocalError("");
    try {
      const result = action === "choose"
        ? await sftpApi.localOpen({id})
        : await sftpApi.localList({id, token: token ?? null, up: action === "up", ...(action === "path" ? {path: localPath.trim()} : {})});
      if (alive.current && result) {
        if (result.path !== local?.path) setLocalQuery("");
        setLocal(result);
        setLocalPath(result.path);
      }
    } catch (error) {
      if (alive.current) setLocalError(String(error));
    } finally {
      if (alive.current) setLocalBusy(false);
    }
  }
  const ui = (english: string, german: string) => language === "de" ? german : english;
  const date = new Intl.DateTimeFormat(language, { dateStyle: "short", timeStyle: "short" });

  const [deleting, setDeleting] = useState(Boolean(viewState.deleting));
  const paused = progress?.state === "paused";
  const running = progress?.state === "running" || paused;
  const folderDeletion = progress?.direction === "delete";
  const [cancelledTask, setCancelledTask] = useState<string>();
  const blocked = running || deleting || queue.queued.length > 0;
  const resultRows = queue.active ? queue.recent : queue.recent.slice(1);
  const [dropped, setDropped] = useState<{file: File; directory: string} | null>(null);
  async function resolveConflict(action: ConflictPolicy | "cancel") {
    if (!currentConflict || !progress || resolvingConflict) return;
    const { id: conflictId, directory } = currentConflict;
    setResolvingConflict(true);
    setConflictError("");
    try {
      const cancelled = action === "cancel";
      if (cancelled) await sftpApi.cancel({ id, transfer: progress.id });
      else await sftpApi.resolveConflict({
        id, transfer: progress.id, conflict: conflictId, replace: action === "replace",
      });
      if (!alive.current) return;
      if (!cancelled && rememberConflict && !directory) onRememberConflict(action);
      setSelectedConflict(conflictId);
      setRememberConflict(false);
    } catch (error) {
      if (alive.current) setConflictError(String(error));
    } finally {
      if (alive.current) setResolvingConflict(false);
    }
  }
  useEffect(() => {
    if (!follow) {
      viewState.lastFollowed = undefined;
      attemptedFolder.current = undefined;
      failedFollow.current = undefined;
      return;
    }
    if (!terminalFolder || busy || navigating.current || viewState.lastFollowed?.path === terminalFolder.path
      || attemptedFolder.current === terminalFolder) return;
    attemptedFolder.current = terminalFolder;
    if (terminalFolder.path === currentPath.current && viewState.listing) {
      viewState.lastFollowed = terminalFolder;
    } else {
      void navigate(terminalFolder.path, terminalFolder, true);
    }
  }, [follow, terminalFolder, busy]);

  function refreshDirectory(path: string) {
    if (follow && terminalFolder && terminalFolder === failedFollow.current && path === currentPath.current) {
      return navigate(terminalFolder.path, terminalFolder, true);
    }
    return navigate(path);
  }

  useEffect(() => {
    if (busy || blocked || navigating.current || refreshedRevision.current === refreshRevision) return;
    refreshedRevision.current = refreshRevision;
    void navigate(currentPath.current);
  }, [refreshRevision, busy, blocked]);

  useEffect(() => {
    if (!latestResult || busy || navigating.current || viewState.refreshedTransfer === latestResult.id) return;
    viewState.refreshedTransfer = latestResult.id;
    void navigate(currentPath.current);
  }, [latestResult, busy]);

  useEffect(() => {
    if (busy || navigating.current || previousDetails.current === details) return;
    previousDetails.current = details;
    if (details) void navigate(currentPath.current);
  }, [details, busy]);

  const deletionRefresh = useRef(Boolean(viewState.deleting));
  useEffect(() => {
    if (deleting) { deletionRefresh.current = true; return; }
    if (busy || navigating.current || !deletionRefresh.current) return;
    deletionRefresh.current = false;
    void navigate(currentPath.current, undefined, false, false);
  }, [deleting, busy]);
  const eligibleScript = (entry?: Entry) =>
    entry?.regular && !entry.directory && !entry.link
      ? shellScriptCommand(entry.path)
      : undefined;
  function runScript(entry: Entry) {
    const command = eligibleScript(entry);
    if (command && !busy && !running) setScript({ path: entry.path, command });
  }
  async function confirmScript() {
    if (!script || busy || blocked || scriptBusy.current) return;
    scriptBusy.current = true;
    setScriptPending(true);
    setError("");
    try {
      if (!await onRunScript(script.command)) throw "sftp_script_unavailable";
    } catch {
      failure("sftp_script_unavailable");
    } finally {
      scriptBusy.current = false;
      if (alive.current) {
        setScriptPending(false);
        setScript(null);
      }
    }
  }

  async function confirmDrop() {
    if (!dropped || busy) return;
    const {file, directory} = dropped;
    setDropped(null);
    setBusy(true);
    setError("");
    try {
      const bytes = new Uint8Array(await file.arrayBuffer());
      if (!alive.current) return;
      if (bytes.length > DROP_LIMIT) throw "sftp_drop_size";
      const parts: string[] = [];
      for (let offset = 0; offset < bytes.length; offset += 24576) {
        parts.push(btoa(String.fromCharCode(...bytes.subarray(offset, offset + 24576))));
      }
      await sftpApi.uploadDropped({id, directory, overwrite: false, conflictPolicy, name: file.name, encoded: parts.join("")});
    } catch (error) { failure(error); }
    finally { if (alive.current) setBusy(false); }
  }
  async function uploadLocal(token: string, folder = false) {
    setBusy(true);
    setLocalError("");
    try { await sftpApi.uploadLocal({id, token, directory: listing.path, overwrite: false, conflictPolicy, ...(folder ? {folder} : {})}); }
    catch (error) { if (alive.current) setLocalError(String(error)); }
    finally { if (alive.current) setBusy(false); }
  }
  async function upload() { setBusy(true); setError(""); try { await sftpApi.upload({ id, directory: listing.path, overwrite: false, conflictPolicy }); } catch (e) { failure(e); } finally { if (alive.current) setBusy(false); } }
  async function uploadFolder(){setBusy(true);setError("");try{await sftpApi.uploadFolder({id, directory: listing.path, overwrite: false, conflictPolicy});}catch(e){failure(e);}finally{if(alive.current)setBusy(false);}}
  async function download(path: string, useLocalFolder = false) { setBusy(true); setError(""); try { await sftpApi.download({ id, path, ...(useLocalFolder ? {useLocalFolder} : {}) }); } catch (e) { failure(e); } finally { if (alive.current) setBusy(false); } }
  async function deleteEntry(entry: Entry) {
    if (busy || blocked || entry.link) return;
    const prompt = entry.directory
      ? ui("Permanently delete this folder and all of its contents on the server? If you stop the deletion, items already deleted stay deleted.",
          "Diesen Ordner und seinen gesamten Inhalt dauerhaft auf dem Server löschen? Bei einem Abbruch bleiben bereits gelöschte Einträge gelöscht.")
      : ui("Delete this file on the server?", "Diese Datei auf dem Server löschen?");
    if (!await confirmation.confirm(`${prompt} ${entry.path}`) || !alive.current || viewState.deleting) return;
    viewState.deleting = true;
    if (!entry.directory) deletionRefresh.current = true;
    setDeleting(true);
    setError("");
    try {
      if (entry.directory) await sftpApi.startDelete({id, path: entry.path});
      else await sftpApi.fileAction({id, path: entry.path, action: "delete"});
    } catch (error) {
      failure(error);
    } finally {
      viewState.deleting = false;
      if (alive.current) setDeleting(false);
    }
  }
  async function stopDeletion(task: string) {
    setCancelledTask(task);
    try { await sftpApi.cancel({id, transfer: task}); }
    catch (error) { setCancelledTask(undefined); failure(error); }
  }
  async function renameEntry() {
    if (!rename || busy || blocked) return;
    setBusy(true);
    setRenameError("");
    try {
      await sftpApi.fileAction({id, path: rename.entry.path, action: "rename", name: rename.name});
      if (!alive.current) return;
      setRename(null);
      await navigate(currentPath.current);
    } catch (error) {
      if (alive.current) setRenameError(String(error));
    } finally {
      if (alive.current && !navigating.current) setBusy(false);
    }
  }
  async function expand(entry: Entry) {
    if (busy) return;
    if (expanded[entry.path]) { setExpanded(old => ({ ...old, [entry.path]: false })); return; }
    if (tree[entry.path]) { setExpanded(old => ({ ...old, [entry.path]: true })); return; }
    const request = epoch.current; setBusy(true); setError("");
    try { const result = await sftpApi.list({ id, path: entry.path, details }); if (alive.current && epoch.current === request) { if (listing.entries.length + Object.values(tree).reduce((n, entries) => n + entries.length, 0) + result.entries.length > 5000) throw new Error("sftp_too_many"); setTree(old => ({ ...old, [entry.path]: result.entries })); setExpanded(old => ({ ...old, [entry.path]: true })); } }
    catch (e) { failure(e); } finally { if (alive.current) setBusy(false); }
  }
  const rows = (entries: Entry[]) => { const result: {entry: Entry; depth: number}[] = [], seen = new Set<string>(); const visit = (items: Entry[], depth: number) => { for (const entry of items) { if (result.length >= 5000) break; if (seen.has(entry.path) || (!showHidden && entry.name.startsWith("."))) continue; seen.add(entry.path); result.push({entry, depth}); if (depth < 12 && expanded[entry.path]) visit(tree[entry.path] ?? [], depth + 1); } }; visit(entries, 0); return result; };
  const visibleRows = rows(listing.entries);
  const message = (code: string) => remoteText(language, code as RemoteKey);
  function entryActions(entry?: Entry) {
    if (!entry || entry.link) return [];
    return [
      {label: entry.directory ? ui("Selected folder", "Ausgewählter Ordner") : ui("Selected file", "Ausgewählte Datei"), heading: true},
      ...(entry.directory ? [{icon: Folder, label: ui("Open folder", "Ordner öffnen"), action: () => void navigate(entry.path)}] : [
        {icon: Pencil, label: ui("Edit", "Bearbeiten"), disabled: busy || blocked, action: () => onEdit(entry.path)},
        {icon: Download, label: tr("download"), disabled: busy, action: () => void download(entry.path)},
        ...(eligibleScript(entry) ? [{icon: Play, label: ui("Run script", "Skript ausführen"), disabled: busy || blocked, action: () => void runScript(entry)}] : []),
      ]),
      {icon: Pencil, label: entry.directory ? ui("Rename folder", "Ordner umbenennen") : ui("Rename file", "Datei umbenennen"), disabled: busy || blocked,
        action: () => { setRenameError(""); setRename({entry, name: entry.name}); }},
      {icon: Trash2, label: entry.directory ? ui("Delete folder", "Ordner löschen") : ui("Delete file", "Datei löschen"), disabled: busy || blocked,
        action: () => void deleteEntry(entry)},
    ];
  }
  return <section className="sftp-pane" aria-label={tr("files")}>
    {confirmation.dialog}
    {rename && <Modal title={rename.entry.directory ? ui("Rename folder", "Ordner umbenennen") : ui("Rename file", "Datei umbenennen")}
      closeLabel={tr("cancel")} onClose={() => setRename(null)} busy={busy} footer={<>
        <button className="btn secondary" disabled={busy} onClick={() => setRename(null)}>{tr("cancel")}</button>
        <button className="btn primary" type="submit" form="sftp-rename" disabled={busy || blocked || !rename.name.trim() || rename.name === rename.entry.name || /[\\/]/.test(rename.name) || [".", ".."].includes(rename.name)}>{ui("Rename", "Umbenennen")}</button>
      </>}>
      <p className="sftp-conflict-path"><code>{rename.entry.path}</code></p>
      <form id="sftp-rename" onSubmit={event => {
        event.preventDefault();
        if (rename.name.trim() && rename.name !== rename.entry.name && !/[\\/]/.test(rename.name) && ![".", ".."].includes(rename.name)) void renameEntry();
      }}>
        <label className="field">{ui("New name", "Neuer Name")}<input autoFocus maxLength={255} disabled={busy} value={rename.name}
          onChange={event => setRename({...rename, name: event.target.value})}/></label>
      </form>
      {renameError && <p role="alert">{message(renameError)}</p>}
    </Modal>}
    {currentConflict && selectedConflict !== currentConflict.id && <Modal
      title={currentConflict.directory ? ui("Merge folders?", "Ordner zusammenführen?") : ui("Replace existing file?", "Vorhandene Datei ersetzen?")}
      closeLabel={tr("cancel")} busy={resolvingConflict} onClose={() => void resolveConflict("cancel")} footer={<>
        <button className="btn secondary" disabled={resolvingConflict} onClick={() => void resolveConflict("cancel")}>{tr("cancel")}</button>
        <button className="btn secondary" disabled={resolvingConflict} onClick={() => void resolveConflict("skip")}>{ui("Skip", "Überspringen")}</button>
        <button className="btn primary" disabled={resolvingConflict} onClick={() => void resolveConflict("replace")}>{currentConflict.directory ? ui("Merge", "Zusammenführen") : ui("Replace", "Ersetzen")}</button>
      </>}>
      <p className="sftp-conflict-path"><strong>{scriptTarget}</strong><br/><code>{currentConflict.path}</code></p>
      <p>{currentConflict.directory
        ? ui("Files unique to either folder stay in place. Files with the same name follow your upload conflict setting.", "Dateien, die nur in einem der Ordner liegen, bleiben erhalten. Für gleichnamige Dateien gilt deine Einstellung für Upload-Konflikte.")
        : ui("This destination already contains a file with the same name.", "Am Ziel liegt bereits eine gleichnamige Datei.")}</p>
      {!currentConflict.directory && canRememberConflict && <label className="check-field"><input type="checkbox" disabled={resolvingConflict} checked={rememberConflict} onChange={e => setRememberConflict(e.target.checked)}/>{ui("Remember for file uploads to this server and user", "Für Datei-Uploads auf diesem Server und Benutzerkonto merken")}</label>}
      {conflictError && <p role="alert">{message(conflictError)}</p>}
    </Modal>}
    {script && <Modal title={ui("Run script", "Skript ausführen")} closeLabel={tr("cancel")} busy={scriptPending} onClose={() => setScript(null)} footer={<>
      <button className="btn secondary" disabled={scriptPending} onClick={() => setScript(null)}>{tr("cancel")}</button>
      <button className="btn primary" disabled={scriptPending || busy || blocked} onClick={() => void confirmScript()}>{ui("Run script", "Skript ausführen")}</button>
    </>}>
      <p>{ui("The command is sent to this terminal. Confirm only when its shell is at an empty prompt.", "Der Befehl wird an dieses Terminal gesendet. Bestätige nur, wenn die Shell eine leere Eingabeaufforderung zeigt.")}</p>
      <p><strong>{scriptTarget}</strong></p>
      <p><code>{script.path}</code></p>
    </Modal>}
    <header className="sftp-heading"><span><Folder size={18}/> SFTP <small>{tr("sameConnection")}</small></span><div className="sftp-heading-actions">
      <button className="icon-button" aria-pressed={follow} aria-label={ui("Follow terminal folder", "Terminalordner folgen")}
        title={follow && !terminalFolder && !terminalProcess
          ? ui("Waiting for the terminal to report its folder", "Warte auf den Terminalordner")
          : ui("Follow terminal folder in this session", "Terminalordner in dieser Sitzung folgen")}
        onClick={() => {
          viewState.follow = !follow;
          followEnabled.current = !follow;
          if (follow && !reportedFolder) setProcessFolder(undefined);
          setFollowOverride(!follow);
        }}><FolderSync size={18}/></button>
      <button className="icon-button" aria-pressed={details} aria-label={ui("File details", "Dateidetails")} title={ui("File details", "Dateidetails")} onClick={() => {
        setDetails(!details);
        try { localStorage.setItem("termix-sftp-details", String(!details)); } catch { /* unavailable storage */ }
      }}><ListTree size={18}/></button><button className="icon-button" aria-label={tr("closeFiles")} onClick={onClose}><X size={18}/></button></div></header><div className="sftp-body">
    <form className="sftp-path" onSubmit={e => { e.preventDefault(); if (!busy) void navigate(input); }}><button type="button" className="icon-button" disabled={busy} aria-label={tr("parent")} onClick={() => void navigate(`${listing.path}/..`)}><ArrowUp size={18}/></button><input aria-label={tr("remotePath")} value={input} onChange={e => setInput(e.target.value)}/></form>
    <div className="sftp-toolbar" role="toolbar" aria-label={language==="de"?"Dateiaktionen":"File actions"}>
      <div className="sftp-tool-group" role="group" aria-label={ui("Transfers", "Übertragungen")}>
      <button className="icon-button" aria-label={tr("download")} title={tr("download")} disabled={busy||!selected||selected.directory||selected.link} onClick={()=>selected&&void download(selected.path)}><Download size={18}/></button>
      <button className="icon-button" aria-label={tr("upload")} title={tr("upload")} disabled={busy} onClick={()=>void upload()}><Upload size={18}/></button>
      <button className="icon-button" aria-label={language==="de"?"Ordner hochladen":"Upload folder"} title={language==="de"?"Ordner hochladen":"Upload folder"} disabled={busy} onClick={()=>void uploadFolder()}><FolderUp size={18}/></button>
      </div>
      <div className="sftp-tool-group" role="group" aria-label={ui("Create", "Erstellen")}>
      <button className="icon-button" aria-label={language==="de"?"Neue Datei":"New file"} title={language==="de"?"Neue Datei":"New file"} disabled={busy||blocked} onClick={()=>{setError("");setNewFile("");}}><FilePlus size={18}/></button>
      <button className="icon-button" aria-label={language==="de"?"Neuer Ordner":"New folder"} title={language==="de"?"Neuer Ordner":"New folder"} disabled={busy||blocked} onClick={()=>{setError("");setNewFolder("");}}><FolderPlus size={18}/></button>
      </div>
      <div className="sftp-tool-group" role="group" aria-label={ui("Manage", "Verwalten")}>
      <button className="icon-button" aria-label={tr("refresh")} title={tr("refresh")} disabled={busy} onClick={()=>void refreshDirectory(input)}><RefreshCw size={18}/></button>
      <button className="icon-button" aria-label={ui("Delete selected", "Auswahl löschen")} title={ui("Delete selected", "Auswahl löschen")} disabled={busy||blocked||!selected||selected.link} onClick={() => { if (selected) void deleteEntry(selected); }}><Trash2 size={18}/></button>
      </div>
      <div className="sftp-tool-group" role="group" aria-label={ui("Display", "Anzeige")}>
      <button className="icon-button" aria-pressed={showHidden} aria-label={ui("Show hidden files and folders", "Versteckte Dateien und Ordner anzeigen")} title={ui("Show hidden files and folders", "Versteckte Dateien und Ordner anzeigen")} onClick={() => {
        onShowHiddenChange(!showHidden);
        setSelected(null);
      }}>{showHidden ? <Eye size={18}/> : <EyeOff size={18}/>}</button>
      </div>
    </div>
    {follow && !reportedFolder && processUnavailable &&
      <p className="sftp-hint" role="status">{ui("The server does not expose the terminal folder through SFTP.", "Der Server stellt den Terminalordner über SFTP nicht bereit.")}</p>}
    {deleting && <p className="sftp-hint" role="status">{ui("Deleting on server…", "Wird auf dem Server gelöscht …")}</p>}
    {(error || progress?.error && !(folderDeletion && progress.state === "cancelled")) &&
      <p className="sftp-error" role="alert">{message(error || progress!.error!)}</p>}
    <div className={`sftp-list ${details ? "details-list" : ""}`} aria-busy={busy} onContextMenu={e => { e.preventDefault(); if (!busy) setContext({ x: e.clientX, y: e.clientY }); }}>
      <div className={details ? "sftp-detail-table" : undefined}>
      {details && <div className="sftp-detail-header">
        <span>{ui("Name", "Name")}</span><span>{ui("Size", "Größe")}</span><span>{ui("Owner", "Besitzer")}</span><span>{ui("Group", "Gruppe")}</span><span>{ui("Access", "Rechte")}</span><span>{ui("Modified", "Geändert")}</span><span>{ui("Actions", "Aktionen")}</span>
      </div>}{visibleRows.map(({entry, depth}) => <div className={`sftp-row ${details ? "with-details" : ""} ${selected?.path===entry.path?"selected":""}`} onClick={()=>setSelected(entry)} key={entry.path} onContextMenu={e => { e.preventDefault(); e.stopPropagation(); if (!busy) setContext({ x: e.clientX, y: e.clientY, entry }); }} draggable={!entry.directory && !entry.link} onDragStart={e => { e.dataTransfer.setData("application/x-termix-remote", JSON.stringify({ id, path: entry.path })); }}>
      <div className="sftp-row-name" style={{paddingLeft: depth * 16}}>{entry.directory && !entry.link && <button className="icon-button" disabled={busy || depth >= 12} aria-label={`${language === "de" ? "Ordner aufklappen" : "Expand folder"}: ${entry.name}`} aria-expanded={!!expanded[entry.path]} onClick={() => void expand(entry)}>{expanded[entry.path] ? "▾" : "▸"}</button>}<button className="sftp-entry" disabled={busy || entry.link} title={entry.path} aria-pressed={selected?.path === entry.path} onDoubleClick={() => { if (entry.directory) void navigate(entry.path); else if (!blocked) onEdit(entry.path); }} onKeyDown={event => { if (event.key === "Enter") { event.preventDefault(); if (entry.directory) void navigate(entry.path); else if (!blocked) onEdit(entry.path); } }}>{entry.directory ? <Folder size={18}/> : <File size={17}/>}<span>{entry.name}{entry.link ? " ↗" : ""}</span>{!details && <small>{entry.directory ? "" : entry.size?.toLocaleString(language)} {entry.directory ? "" : "B"}</small>}</button></div>
      {details && <span className="sftp-detail-size">{!entry.directory && entry.size != null ? `${entry.size.toLocaleString(language)} B` : ""}</span>}
      {details && <dl className="sftp-details">
        <div><dt>{ui("Owner", "Besitzer")}</dt><dd title={entry.ownerId == null ? undefined : `UID ${entry.ownerId}`}>{entry.ownerName || (entry.ownerId ?? "")}</dd></div>
        <div><dt>{ui("Group", "Gruppe")}</dt><dd title={entry.groupId == null ? undefined : `GID ${entry.groupId}`}>{entry.groupName || (entry.groupId ?? "")}</dd></div>
        <div className="sftp-permissions"><dt>{ui("Permissions", "Rechte")}</dt><dd title={entry.mode == null ? undefined : (entry.mode & 0o7777).toString(8).padStart(4, "0")}>{entry.mode == null ? "" : symbolicPermissions(entry.mode)}</dd></div>
        <div><dt>{ui("Modified", "Geändert")}</dt><dd>{entry.modified != null && Number.isFinite(entry.modified) && Math.abs(entry.modified) <= 8.64e12 ? date.format(entry.modified * 1000) : ""}</dd></div>
      </dl>}
      <div className="sftp-row-actions">{!entry.directory && !entry.link && <button className="icon-button" disabled={busy || blocked} aria-label={`${language === "de" ? "Bearbeiten" : "Edit"}: ${entry.name}`} onClick={() => onEdit(entry.path)}><Pencil size={16}/></button>}{!entry.directory && !entry.link && <button className="icon-button" disabled={busy} aria-label={`${tr("download")}: ${entry.name}`} onClick={() => void download(entry.path)}><Download size={16}/></button>}
      {scriptButtons && eligibleScript(entry) && <button className="icon-button" disabled={busy || blocked} aria-label={`${ui("Run script", "Skript ausführen")}: ${entry.name}`} title={ui("Run script", "Skript ausführen")} onClick={() => void runScript(entry)}><Play size={16}/></button>}
      </div>
    </div>)}</div>{!visibleRows.length && (busy || (viewState.listing && !error)) && <p className="sftp-hint">{busy ? tr("loading") : listing.entries.length ? ui("No visible files or folders.", "Keine sichtbaren Dateien oder Ordner.") : tr("empty")}</p>}</div>
    <section className="sftp-local" aria-label={ui("Local files", "Lokale Dateien")}>
      <button className="btn secondary" aria-expanded={localOpen} onClick={() => setLocalOpen(open => !open)}><Folder size={16}/>{ui("Local files", "Lokale Dateien")}</button>
      {localOpen && <>
        <div className="sftp-local-toolbar">
          <button className="btn secondary" disabled={localBusy} onClick={() => void browseLocal("choose")}>{ui("Choose folder…", "Ordner wählen …")}</button>
          {local && <>
            <button className="icon-button" aria-label={ui("Download selected file to local folder", "Ausgewählte Datei in lokalen Ordner herunterladen")} title={ui("Download selected file to local folder", "Ausgewählte Datei in lokalen Ordner herunterladen")} disabled={localBusy || busy || !selected || selected.directory || selected.link} onClick={() => selected && void download(selected.path, true)}><Download size={16}/></button>
            <button className="icon-button" aria-label={ui("Local parent folder", "Übergeordneter lokaler Ordner")} disabled={localBusy || !local.canGoUp} onClick={() => void browseLocal("up")}><ArrowUp size={16}/></button>
            <button className="icon-button" aria-label={ui("Refresh local folder", "Lokalen Ordner aktualisieren")} disabled={localBusy} onClick={() => void browseLocal("refresh")}><RefreshCw size={16}/></button>
          </>}
        </div>
        {local && <>
          <form className="sftp-path sftp-local-path" onSubmit={event => { event.preventDefault(); if (!localBusy && localPath.trim()) void browseLocal("path"); }}>
            <input aria-label={ui("Local folder path", "Lokaler Ordnerpfad")} title={ui("Enter a path inside the selected folder", "Pfad innerhalb des ausgewählten Ordners eingeben")} value={localPath} onChange={event => setLocalPath(event.target.value)}/>
            <button className="icon-button" disabled={localBusy || !localPath.trim()} aria-label={ui("Open local path", "Lokalen Pfad öffnen")} title={ui("Open local path", "Lokalen Pfad öffnen")}><ArrowRight size={16}/></button>
          </form>
          <input className="local-search" type="search" aria-label={ui("Search local files", "Lokale Dateien suchen")} placeholder={ui("Search this folder…", "Diesen Ordner durchsuchen …")} value={localQuery} onChange={event => setLocalQuery(event.target.value)}/>
          <ul className="sftp-local-entries" aria-busy={localBusy}>
            {localEntries.map(entry => <li key={entry.name}>{entry.directory
              ? <div className="sftp-local-file"><button className="sftp-entry" disabled={localBusy} onClick={() => void browseLocal("refresh", entry.token!)}><Folder size={16}/><span>{entry.name}</span></button>
                {entry.token && <button className="icon-button" aria-label={`${ui("Upload folder", "Ordner hochladen")}: ${entry.name}`} title={ui("Upload folder", "Ordner hochladen")} disabled={busy || localBusy} onClick={() => void uploadLocal(entry.token!, true)}><FolderUp size={16}/></button>}</div>
              : <div className="sftp-local-file"><span className="sftp-entry"><File size={16}/><span>{entry.name}</span><small>{entry.size?.toLocaleString(language)} B</small></span>
                {entry.token && <button className="icon-button" aria-label={`${tr("upload")}: ${entry.name}`} title={tr("upload")} disabled={busy || localBusy} onClick={() => void uploadLocal(entry.token!)}><Upload size={16}/></button>}</div>}</li>)}
          </ul>
          {!localEntries.length && <small>{ui("No visible files or folders.", "Keine sichtbaren Dateien oder Ordner.")}</small>}
          {local.truncated && <small>{ui("Only the first 1,000 directory entries were inspected.", "Es wurden nur die ersten 1.000 Verzeichniseinträge geprüft.")}</small>}
        </>}
        {localError && <p role="alert" className="sftp-error">{message(localError)}</p>}
      </>}
    </section>
    <div className="sftp-drop" onDragOver={event => {
      if (event.dataTransfer.types.includes("Files")) {
        event.preventDefault();
        event.dataTransfer.dropEffect = busy ? "none" : "copy";
      }
    }} onDrop={event => {
      if (!event.dataTransfer.types.includes("Files")) return;
      event.preventDefault();
      if (busy || dropped || listing.path === ".") return;
      const files = event.dataTransfer.files;
      if (files.length !== 1 || event.dataTransfer.items[0]?.webkitGetAsEntry?.()?.isDirectory) {
        failure("sftp_drop_single");
        return;
      }
      const file = files[0];
      if (file.size > DROP_LIMIT) { failure("sftp_drop_size"); return; }
      setDropped({file, directory: listing.path});
    }}><Upload size={17}/>{ui("Drop a local file to upload (up to 8 MiB)", "Lokale Datei zum Hochladen ablegen (bis 8 MiB)")}</div>
    {dropped && <Modal title={ui("Confirm file upload", "Dateiupload bestätigen")} closeLabel={ui("Cancel", "Abbrechen")} onClose={() => setDropped(null)} footer={<>
      <button className="btn secondary" onClick={() => setDropped(null)}>{ui("Cancel", "Abbrechen")}</button>
      <button className="btn primary" disabled={busy} onClick={() => void confirmDrop()}>{tr("upload")}</button>
    </>}>
      <p>{ui("File", "Datei")} · <strong>{dropped.file.name}</strong></p>
      <p>{ui("Server folder", "Serverordner")} · {dropped.directory}</p>

    </Modal>}
    <div className="sftp-drop" onDragOver={e => { if (!blocked && e.dataTransfer.types.includes("application/x-termix-remote")) e.preventDefault(); }} onDrop={e => { e.preventDefault(); try { const item = JSON.parse(e.dataTransfer.getData("application/x-termix-remote")); if (item.id === id && typeof item.path === "string" && !blocked) void download(item.path); } catch { /* unrelated drag */ } }}><Download size={17}/>{tr("dropDownload")}</div>
    </div>{progress && folderDeletion && <div className="sftp-progress">
      <div>
        <div className="sftp-progress-caption" role="status">
          <span title={progress.name}>{progress.name}</span>
          <small>{running ? cancelledTask === progress.id
            ? ui("Stopping deletion…", "Löschung wird abgebrochen …")
            : ui("Deleting on server…", "Wird auf dem Server gelöscht …")
            : progress.state === "done" ? ui("Folder deleted", "Ordner gelöscht") : message(progress.state)}</small>
        </div>
        {running && <button className="btn secondary" disabled={cancelledTask === progress.id}
          onClick={() => void stopDeletion(progress.id)}>{ui("Stop deletion", "Löschen abbrechen")}</button>}
      </div>
      {progress.state === "cancelled" && <small>{tr("sftp_delete_cancelled")}</small>}
    </div>}
    {progress && !folderDeletion && <div className={`sftp-progress${running ? " is-running" : ""}`} role="status"><div><div className="sftp-progress-caption"><span title={progress.name}>{progress.name}</span><small>{currentConflict ? ui("Waiting for your choice", "Warte auf deine Entscheidung") : message(progress.state)}</small></div>{running && !currentConflict && <button className="btn secondary" onClick={() => void sftpApi.pause({id, transfer: progress.id, paused: !paused}).catch(failure)}>{paused ? ui("Resume", "Fortsetzen") : ui("Pause", "Pausieren")}</button>}{running && <button className="btn secondary" onClick={() => void sftpApi.cancel({ id, transfer: progress.id }).catch(failure)}>{tr("cancel")}</button>}</div><progress aria-label={ui("SFTP transfer progress", "SFTP-Übertragungsfortschritt")} max={Math.max(progress.total, progress.bytes, 1)} value={progress.bytes}/><small>{progress.bytes.toLocaleString(language)} / {progress.total.toLocaleString(language)} B</small>{!!progress.skippedLinks && <small>{language==="de"?"Übersprungene Verknüpfungen/Spezialdateien: ":"Skipped links/special files: "}{progress.skippedLinks}</small>}</div>}
    {(queue.queued.length > 0 || resultRows.length > 0) && <details className="sftp-queue" open={queue.queued.length > 0 || undefined}>
      <summary>{ui("Transfer queue", "Übertragungswarteschlange")}{queue.queued.length > 0 && <span>{queue.queued.length} {ui("waiting", "wartend")}</span>}</summary>
      <ul aria-label={ui("Transfers", "Übertragungen")}>
        {queue.queued.map(item => <li key={item.id}>
          <span title={item.name}>{item.name}</span><small>{ui("Queued", "Wartend")}</small>
          <button className="icon-button" aria-label={ui("Cancel queued ", "Aus Warteschlange entfernen: ") + item.name}
            onClick={() => void sftpApi.cancel({id, transfer: item.id}).catch(failure)}><X size={15}/></button>
        </li>)}
        {resultRows.map(item => <li key={item.id} title={item.error ? message(item.error) : undefined}>
          <span title={item.name}>{item.name}</span><small>{message(item.state)}</small>
        </li>)}
      </ul>
    </details>}
    {context && <ContextMenu {...context} onClose={() => setContext(null)} items={[{ label: language === "de" ? "Übertragung" : "Transfer", heading: true }, { icon: FolderPlus, label: language === "de" ? "Neuer Ordner" : "New folder", disabled: busy || blocked, action: () => { setError(""); setNewFolder(""); } }, { icon: Upload, label: tr("upload"), disabled: busy, action: () => void upload() }, {icon: Upload,label:language==="de"?"Ordner hochladen":"Upload folder",disabled:busy,action:()=>void uploadFolder()}, { label: language === "de" ? "Navigation" : "Navigation", heading: true }, { icon: RefreshCw, label: tr("refresh"), action: () => void refreshDirectory(listing.path) }, { icon: Folder, label: ui("Open SFTP start folder", "SFTP-Startordner öffnen"), action: () => void navigate(initialPath) }, ...entryActions(context.entry)]}/>}
    {newFile!==null&&<Modal title={language==="de"?"Neue Datei":"New file"} closeLabel={tr("cancel")} busy={busy} onClose={()=>setNewFile(null)} footer={<button className="btn primary" disabled={busy||!newFile.trim()||(newFile.includes("/")||newFile.includes(String.fromCharCode(92)))||newFile==="."||newFile===".."} onClick={()=>{setBusy(true);setError("");void sftpApi.fileAction({id,path:(listing.path.endsWith("/")?listing.path.slice(0,-1):listing.path)+"/"+newFile,action:"create"}).then(()=>{setNewFile(null);return navigate(listing.path);}).catch(failure).finally(()=>setBusy(false));}}>{language==="de"?"Erstellen":"Create"}</button>}><label className="field"><span>{language==="de"?"Dateiname":"File name"}</span><input value={newFile} maxLength={255} onChange={e=>setNewFile(e.target.value)} autoFocus/></label>{error&&<p role="alert">{message(error)}</p>}</Modal>}
    {newFolder !== null && <Modal title={language === "de" ? "Neuer Ordner" : "New folder"} closeLabel={tr("cancel")} busy={busy} onClose={() => setNewFolder(null)} footer={<button className="btn primary" disabled={busy || !newFolder.trim()} onClick={() => { setBusy(true); setError(""); void sftpApi.mkdir({ id, directory: listing.path, name: newFolder }).then(() => { setNewFolder(null); return navigate(listing.path); }).catch(failure).finally(() => setBusy(false)); }}>{language === "de" ? "Erstellen" : "Create"}</button>}><label className="field"><span>{language === "de" ? "Ordnername" : "Folder name"}</span><input value={newFolder} onChange={e => setNewFolder(e.target.value)} autoFocus/></label>{error && <p className="preferences-error" role="alert">{message(error)}</p>}</Modal>}
  </section>;
}
