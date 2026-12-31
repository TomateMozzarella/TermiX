import { AlignLeft, ArrowLeftRight, Maximize, GitCompare, ListOrdered, ChevronDown, FolderOpen, Search, Replace, WrapText, WandSparkles } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import * as monaco from "monaco-editor/esm/vs/editor/editor.api";
import "monaco-editor/esm/vs/basic-languages/monaco.contribution";
import "monaco-editor/esm/vs/base/browser/ui/codicons/codicon/codicon.css";
import "monaco-editor/esm/vs/language/json/monaco.contribution";
import "monaco-editor/esm/vs/editor/contrib/format/browser/formatActions";
import "monaco-editor/esm/vs/language/css/monaco.contribution";
import "monaco-editor/esm/vs/language/html/monaco.contribution";
import CssWorker from "monaco-editor/esm/vs/language/css/css.worker?worker";
import HtmlWorker from "monaco-editor/esm/vs/language/html/html.worker?worker";
import JsonWorker from "monaco-editor/esm/vs/language/json/json.worker?worker";
import EditorWorker from "monaco-editor/esm/vs/editor/editor.worker?worker";
import { useCloseGuard } from "./windowClosing";
import { editorApi } from "./services/editors";
import { remoteText, type RemoteKey } from "./remoteText";
import type { Language } from "./i18n";
import { Modal, useConfirmation } from "./Modal";
import { EditorSearch, type SearchMode } from "./EditorSearch";
import { useEditorContext } from "./EditorContext";
import { X } from "lucide-react";
const editorScrollbar = {verticalScrollbarSize: 10, horizontalScrollbarSize: 10, vertical: "auto", horizontal: "auto"} as const;
monaco.languages.json.jsonDefaults.setDiagnosticsOptions({validate: false, enableSchemaRequest: false, schemas: []});
function applyEditorTheme(theme: "light" | "dark") {
  const dark = theme === "dark";
  monaco.editor.defineTheme("termix-editor", {
    base: dark ? "vs-dark" : "vs", inherit: true, rules: [],
    colors: {
      "scrollbarSlider.background": dark ? "#42516999" : "#8294ab88",
      "scrollbarSlider.hoverBackground": dark ? "#677e9cbb" : "#647e9aaa",
      "scrollbarSlider.activeBackground": dark ? "#8196b3cc" : "#516c8bcc",
      "editor.background": dark ? "#10141c" : "#f5f7fa",
      "editor.lineHighlightBackground": dark ? "#1c2635" : "#e7edf5",
      "editor.findMatchBackground": dark ? "#51677b" : "#b6d8f6",
      "editor.findMatchHighlightBackground": dark ? "#354f6855" : "#8bb9e355",
    },
  });
  monaco.editor.setTheme("termix-editor");
}
type Document = { token: string; path: string; text: string; saved: string; external?: boolean; local?: boolean; model?: monaco.editor.ITextModel };
(self as typeof self & { MonacoEnvironment: unknown }).MonacoEnvironment = { getWorker: (_moduleId: string, label: string) => {
  switch (label) {
    case "json": return new JsonWorker();
    case "css": return new CssWorker();
    case "html": return new HtmlWorker();
    default: return new EditorWorker();
  }
} };
export function OutputEditor({ title, text, language, theme, onClose }: { title: string; text: string; language: Language; theme: "light" | "dark"; onClose: () => void }) {
  const host = useRef<HTMLDivElement>(null);
  const editor = useRef<monaco.editor.IStandaloneCodeEditor>();
  const de = language === "de";
  const [search, setSearch] = useState<SearchMode | null>(null);
  const context = useEditorContext(language, setSearch);
  useEffect(() => {
    const view = monaco.editor.create(host.current!, {
      value: text, language: "plaintext", readOnly: true, automaticLayout: true, contextmenu: false, scrollbar: editorScrollbar,
      minimap: { enabled: false }, scrollBeyondLastLine: false, fontSize: 15,
    });
    editor.current = view;
    return () => view.dispose();
  }, [text]);
  useEffect(() => { applyEditorTheme(theme); }, [theme]);
  return <Modal title={`${de ? "Terminalausgabe" : "Terminal output"} · ${title}`}
    closeLabel={de ? "Editor schließen" : "Close editor"} onClose={onClose} className="remote-editor-modal"
    footer={<span>{de ? "Schreibgeschützte Momentaufnahme" : "Read-only snapshot"}</span>}>
    
    <div className="editor-tools">
    <button className="btn secondary" onClick={() => setSearch("find")}>{de ? "Suchen" : "Find"}</button></div>
    {search && <EditorSearch mode={search} editor={editor.current} revision={text} language={language} readOnly onClose={() => setSearch(null)}/>}
    
    <div ref={host} className="monaco-host" onContextMenu={event => context.open(event, editor.current, true)}/>
    {context.menu}{context.notice}
  </Modal>;
}

export function EditorDialog({ id, initialPath, request, visible, onHide, onSaved, language, theme, externalAvailable }: { id: string; initialPath: string; request: string; visible: boolean; onHide: () => void; onSaved: (canHide: boolean) => void; language: Language; theme: "light" | "dark"; externalAvailable: boolean }) {
  const de = language === "de", tr = (en: string, german: string) => de ? german : en;
  const confirmation = useConfirmation(language);
  const [docs, setDocs] = useState<Document[]>([]), [active, setActive] = useState(""), [path, setPath] = useState(initialPath), [busy, setBusy] = useState(false), [error, setError] = useState(""), [note, setNote] = useState("");
  const [search, setSearch] = useState<SearchMode | null>(null);
  const [indent, setIndent] = useState(2);
  const [wrap, setWrap] = useState(false);
  const [fullscreen, setFullscreen] = useState(false), [compare, setCompare] = useState(false), [originalToken, setOriginal] = useState(""), [modifiedToken, setModified] = useState("");
  const diffHost = useRef<HTMLDivElement>(null);
  const diffEditor = useRef<monaco.editor.IStandaloneDiffEditor>();
  const context = useEditorContext(language, showSearch);
  const diffContext = useEditorContext(language);
  const host = useRef<HTMLDivElement>(null), editor = useRef<monaco.editor.IStandaloneCodeEditor>(), live = useRef(true), current = useRef(docs); current.current = docs;
  const saveAction = useRef(() => {});
  const saving = useRef(false);
  const pendingOpen = useRef(Promise.resolve());
  const dirty = (d: Document) => d.text !== d.saved;
  function open(value: string) {
    pendingOpen.current = pendingOpen.current.then(() => live.current ? load(value) : undefined);
  }
  function addDocument(result: {token: string; path: string; text: string; local?: boolean}) {
    const extension = result.path.split(".").pop()?.toLowerCase();
    const languages: Record<string, string> = {js:"javascript", ts:"typescript", json:"json", yaml:"yaml", yml:"yaml", sh:"shell", py:"python", rs:"rust", md:"markdown", css:"css", html:"html", xml:"xml", toml:"ini", conf:"ini", ini:"ini"};
    const model = monaco.editor.createModel(result.text, languages[extension ?? ""] ?? "plaintext");
    model.onDidChangeContent(() => {
      const text = model.getValue(undefined, true);
      setDocs(old => old.map(doc => doc.model === model ? {...doc, text} : doc));
    });
    const text = model.getValue(undefined, true);
    const opened = {...result, text, saved: text, model};
    current.current = [...current.current, opened];
    setDocs(current.current);
    if (!result.local) setPath(result.path);
    setActive(result.token);
  }

  async function readRemoteFile(path: string) {
    const stop = performance.now() + 8500;
    while (live.current) {
      try {
        return await editorApi.open(id, path);
      } catch (error) {
        if (String(error) !== "sftp_busy" || performance.now() >= stop) throw error;
        await new Promise(resolve => setTimeout(resolve, 250));
      }
    }
    return null;
  }

  async function saveRemoteFile(document: Document, text: string) {
    const stop = performance.now() + 8500;
    while (live.current) {
      try {
        await editorApi.save(id, document.token, text);
        return true;
      } catch (error) {
        if (String(error) !== "sftp_busy" || performance.now() >= stop) throw error;
        await new Promise(resolve => setTimeout(resolve, 250));
      }
    }
  }

  async function load(value: string) {
    setBusy(true);
    setError("");
    try {
      const existing = current.current.find(d => !d.local && d.path === value);
      if (existing) { setActive(existing.token); return; }
      const result = await readRemoteFile(value);
      if (!result) return;
      const duplicate = current.current.find(d => !d.local && d.path === result.path);
      if (!live.current || duplicate) {
        void editorApi.close(id, result.token).catch(() => {});
        if (live.current && duplicate) setActive(duplicate.token);
        return;
      }
      addDocument(result);
    } catch (e) {
      setError(String(e));
    } finally {
      if (live.current) setBusy(false);
    }
  }

  async function openLocal() {
    setBusy(true);
    setError("");
    try {
      const result = await editorApi.pickLocal();
      if (!result || !live.current) return;
      const [path, text] = result;
      const existing = current.current.find(d => d.local && d.path === path);
      if (existing) { setActive(existing.token); return; }
      if (current.current.filter(d => d.local).length >= 8) { setError("editor_limit"); return; }
      addDocument({token: crypto.randomUUID(), path, text, local: true});
    } catch (e) {
      setError(String(e));
    } finally {
      if (live.current) setBusy(false);
    }
  }
  useEffect(() => { live.current = true; editor.current = monaco.editor.create(host.current!, { automaticLayout: true, contextmenu: false, scrollbar: editorScrollbar, fontSize: 15, minimap: { enabled: false }, scrollBeyondLastLine: false, theme: theme === "dark" ? "vs-dark" : "vs", model: null }); editor.current.addCommand(monaco.KeyMod.CtrlCmd | monaco.KeyCode.KeyS, () => saveAction.current()); return () => { live.current = false; editor.current?.dispose(); for (const d of current.current) { d.model?.dispose(); if (!d.local && !d.external) void editorApi.close(id, d.token).catch(() => {}); } }; }, [id]);
  useEffect(() => { applyEditorTheme(theme); }, [theme]);
  useEffect(() => { const selected = docs.find(d => d.token === active); editor.current?.setModel(selected?.model ?? null); editor.current?.updateOptions({readOnly: !!selected?.local}); setSearch(null); editor.current?.focus(); }, [active]);
  useCloseGuard(()=>current.current.some(d=>d.text!==d.saved||d.external)?tr("Close TermiX and discard unsaved editor buffers?","TermiX schließen und ungespeicherte Editor-Inhalte verwerfen?"):null);
  useEffect(() => { if (!compare || !diffHost.current) return; const original = docs.find(d => d.token === originalToken)?.model, modified = docs.find(d => d.token === modifiedToken)?.model; if (!original || !modified) return; const diff = monaco.editor.createDiffEditor(diffHost.current, { automaticLayout: true, readOnly: true, originalEditable: false, renderSideBySide: true, contextmenu: false, scrollbar: editorScrollbar, minimap: { enabled: false } }); diffEditor.current = diff; diff.setModel({ original, modified }); return () => { diffEditor.current = undefined; diff.dispose(); }; }, [compare, originalToken, modifiedToken, docs.length]);
  useEffect(() => { setPath(initialPath); if (initialPath) open(initialPath); }, [id, request]);
  useEffect(() => { editor.current?.updateOptions({ wordWrap: wrap ? "on" : "off" }); }, [wrap]);
  useEffect(() => { if (visible) { editor.current?.layout(); editor.current?.focus(); } }, [visible]);
  useEffect(() => { for (const doc of docs) doc.model?.updateOptions({ tabSize: indent }); }, [indent, docs.length]);
  const document = docs.find(d => d.token === active);
  async function save() {
    if (!document || document.local || busy || saving.current || compare || !dirty(document)) return;
    saving.current = true;
    setBusy(true);
    setError("");
    setNote("");
    const text = document.text;
    try {
      const saved = await saveRemoteFile(document, text);
      if (live.current && saved) {
        setDocs(old => old.map(d => d.token === document.token ? {...d, saved: text} : d));
        setNote(tr("Saved to server", "Auf dem Server gespeichert"));
        onSaved(document.model?.getValue(undefined, true) === text);
      }
    } catch (e) {
      if (live.current) setError(String(e));
    } finally {
      saving.current = false;
      if (live.current) setBusy(false);
    }
  }
  saveAction.current = () => void save();
  async function reloadServer() { if (!document || busy || (dirty(document) && !await confirmation.confirm(tr("Discard this buffer and reload the current server file?", "Diesen Inhalt verwerfen und die aktuelle Serverdatei neu laden?")))) return; setBusy(true); setError(""); setNote(""); try { const fresh = await editorApi.reload(id, document.token); document.model?.setValue(fresh.text); setDocs(old => old.map(d => d.token === document.token ? { ...d, text: document.model!.getValue(undefined, true), saved: document.model!.getValue(undefined, true) } : d)); } catch (e) { setError(String(e)); } finally { if (live.current) setBusy(false); } }
  async function closeDocument(token: string) { const doc = docs.find(d => d.token === token); if (!doc || busy || ((dirty(doc) || doc.external) && !await confirmation.confirm(tr("Discard unsaved changes and remove the external working copy?", "Ungespeicherte Änderungen verwerfen und externe Arbeitskopie entfernen?")))) return; doc.model?.dispose(); if (!doc.local) void editorApi.close(id, token, doc.external === true).catch(() => {}); const remaining = docs.filter(d => d.token !== token); setDocs(remaining); setCompare(false); if (active === token) setActive(remaining[remaining.length - 1]?.token ?? ""); }
  async function external(reload: boolean) {
    if (!document || busy) return;
    if ((dirty(document) || (reload && document.external)) && !await confirmation.confirm(tr(
      "Replace the integrated buffer with the external/server copy?",
      "Inhalt des integrierten Editors durch externe/Server-Kopie ersetzen?",
    ))) return;
    setBusy(true);
    setError("");
    try {
      if (reload) {
        const text = await editorApi.reloadExternal(id, document.token);
        document.model?.setValue(text);
      } else {
        const {localPath} = await editorApi.external(id, document.token);
        setDocs(old => old.map(d => d.token === document.token ? { ...d, external: true } : d));
        setNote(tr("Local working copy: ", "Lokale Arbeitskopie: ") + localPath);
      }
    } catch (e) { setError(String(e)); }
    finally { if (live.current) setBusy(false); }
  }
  function showSearch(mode: SearchMode) {
    setCompare(false);
    setSearch(mode);
  }
  return <div hidden={!visible} onKeyDownCapture={event => {
    if (!(event.ctrlKey || event.metaKey) || !document) return;
    const key = event.key.toLowerCase();
    const mode = key === "f" ? "find" : key === "g" ? "line" : key === "h" && !document.local ? "replace" : null;
    if (mode) { event.preventDefault(); event.stopPropagation(); showSearch(mode); }
  }}><Modal title="TermiX Editor" closeLabel={tr("Close editor", "Editor schließen")} footer={<><div className="editor-footer"><span>{document?.path}{document?.local ? tr(" · Local, read-only", " · Lokal, schreibgeschützt") : " · UTF-8"}</span>
    <button className="btn secondary" disabled={!document || document.local || busy || compare} onClick={() => void reloadServer()}>{tr("Reload server file", "Serverdatei neu laden")}</button><button className="btn primary" disabled={!document || document.local || busy || compare || !dirty(document)} onClick={() => void save()}>{tr("Save to server", "Auf Server speichern")}</button>{externalAvailable && 
    <button className="btn secondary" disabled={!document || document.local || busy || compare || document.external || dirty(document)} onClick={() => void external(false)}>{tr("External editor", "Externer Editor")}</button>}{document?.external && 
    <button className="btn secondary" disabled={busy || compare} onClick={() => void external(true)}>{tr("Reload external file", "Externe Datei neu laden")}</button>}</div>{note && <p role="status" className="preferences-note">{note}</p>}{error && <p role="alert" className="preferences-error">{remoteText(language, error as RemoteKey)}</p>}<p className="preferences-note">{tr("Up to 8 open UTF-8 files per connection, 2 MiB each. Ctrl+S saves explicitly; server changes block overwriting. Search: Ctrl+F. Replace: Ctrl+H.", "Bis zu 8 offene UTF-8-Dateien je Verbindung, je 2 MiB. Strg+S speichert ausdrücklich; Änderungen auf dem Server verhindern Überschreiben. Suche: Strg+F. Ersetzen: Strg+H.")}</p></>} busy={busy} onClose={onHide}  className={`remote-editor-modal ${fullscreen ? "editor-fullscreen" : compare ? "editor-comparing" : ""}`}>
    <div className="editor-tools">
    <button className="btn secondary" aria-pressed={wrap} onClick={() => setWrap(v => !v)} aria-label={tr("Word wrap", "Zeilenumbruch")} title={tr("Word wrap", "Zeilenumbruch")}><WrapText size={16}/><span>{tr("Wrap", "Umbruch")}</span></button>
    <button className="btn secondary" disabled={!document} onClick={() => showSearch("line")} aria-label={tr("Go to line", "Zu Zeile springen")} title={tr("Go to line", "Zu Zeile springen")}><ListOrdered size={16}/><span>{tr("Line", "Zeile")}</span></button>
    <button className="btn secondary" disabled={!document} onClick={() => showSearch("find")} aria-label={tr("Find", "Suchen")} title={tr("Find", "Suchen")}><Search size={16}/><span>{tr("Find", "Suchen")}</span></button>
    <button className="btn secondary" disabled={!document || document.local} onClick={() => showSearch("replace")} aria-label={tr("Replace", "Ersetzen")} title={tr("Replace", "Ersetzen")}><Replace size={16}/><span>{tr("Replace", "Ersetzen")}</span></button>
    <button className="btn secondary" disabled={docs.length < 2} aria-pressed={compare} onClick={() => { if (!compare) { setOriginal(docs.find(d => d.token !== active)?.token ?? ""); setModified(active); } setSearch(null); setCompare(v => !v); }} aria-label={compare ? tr("End comparison", "Vergleich beenden") : tr("Compare files", "Dateien vergleichen")} title={compare ? tr("End comparison", "Vergleich beenden") : tr("Compare files", "Dateien vergleichen")}><GitCompare size={16}/><span>{compare ? tr("End comparison", "Vergleich beenden") : tr("Compare", "Vergleichen")}</span></button>
    <button className="btn secondary" aria-pressed={fullscreen} onClick={() => setFullscreen(v => !v)} aria-label={fullscreen ? tr("Restore editor", "Editor verkleinern") : tr("Maximize editor", "Editor maximieren")} title={fullscreen ? tr("Restore editor", "Editor verkleinern") : tr("Maximize editor", "Editor maximieren")}><Maximize size={16}/><span>{fullscreen ? tr("Restore", "Verkleinern") : tr("Maximize", "Maximieren")}</span></button>
    <button className="btn secondary" disabled={busy || compare || document?.local || !["json", "css", "html"].includes(document?.model?.getLanguageId() ?? "")} onClick={() => {
    void editor.current?.getAction("editor.action.formatDocument")?.run().catch(() => setNote(tr("Formatting failed.", "Formatieren fehlgeschlagen.")));
  }} aria-label={tr("Format document", "Dokument formatieren")} title={tr("Format document", "Dokument formatieren")}><WandSparkles size={16}/><span>{tr("Format", "Formatieren")}</span></button>
    <label className="editor-indent" title={tr("Columns used to display a tab character", "Anzahl der Spalten, die ein Tabulatorzeichen einnimmt")}><AlignLeft size={16}/><ChevronDown size={14}/><select aria-label={tr("Tab width", "Tabulatorbreite")} value={indent} onChange={e => setIndent(Number(e.target.value))}>{[2, 4, 8].map(size => <option key={size} value={size}>{tr("Tab", "Tab")} · {size}</option>)}</select></label></div>
  {compare && <div className="editor-compare-controls"><label>{tr("Original", "Original")}<span className="editor-select"><ChevronDown size={16}/><select aria-label={tr("Original", "Original")} value={originalToken} onChange={e => setOriginal(e.target.value)}>{docs.map(d => <option key={d.token} disabled={d.token === modifiedToken} value={d.token}>{d.path}</option>)}</select></span></label><label>{tr("Compare with", "Vergleichen mit")}<span className="editor-select"><ChevronDown size={16}/><select aria-label={tr("Compare with", "Vergleichen mit")} value={modifiedToken} onChange={e => setModified(e.target.value)}>{docs.map(d => <option key={d.token} disabled={d.token === originalToken} value={d.token}>{d.path}</option>)}</select></span></label><button className="icon-button" aria-label={tr("Swap files", "Dateien tauschen")} title={tr("Swap files", "Dateien tauschen")} onClick={() => { setOriginal(modifiedToken); setModified(originalToken); }}><ArrowLeftRight size={17}/></button></div>}
    <form className="editor-path" onSubmit={e => { e.preventDefault(); if (!busy) void open(path); }}>{id && <><input aria-label={tr("Remote file path", "Entfernter Dateipfad")} value={path} onChange={e => setPath(e.target.value)}/>
    <button className="btn secondary" disabled={busy}>{tr("Open file", "Datei öffnen")}</button></>}<button type="button" className="btn secondary" disabled={busy} onClick={() => void openLocal()}><FolderOpen size={16}/>{tr("Open local file", "Lokale Datei öffnen")}</button></form>
    <div className="editor-tabs" role="tablist">{docs.map(d => <div key={d.token} onMouseDown={event => {
      if (event.button === 1) event.preventDefault();
    }} onAuxClick={event => {
      if (event.button !== 1) return;
      event.preventDefault();
      void closeDocument(d.token);
    }}><button role="tab" aria-selected={active === d.token} onClick={() => { if (!d.local) setPath(d.path); setActive(d.token); }} title={d.path}>{d.path.split(/[/\\]/).pop()}{dirty(d) ? " •" : ""}</button><button className="icon-button" aria-label={`${tr("Close file", "Datei schließen")}: ${d.path}`} disabled={busy} onClick={() => closeDocument(d.token)}><X size={15}/></button></div>)}</div>{search && !compare && document && <EditorSearch mode={search} editor={editor.current} revision={document.token + "\0" + document.text} readOnly={document.local} documents={docs} language={language} onClose={() => setSearch(null)}/>}
    <div ref={diffHost} className="monaco-host" style={{ display: compare ? "block" : "none" }} onContextMenu={event => {
      const original = diffEditor.current?.getOriginalEditor();
      const view = original?.getDomNode()?.contains(event.target as Node) ? original : diffEditor.current?.getModifiedEditor();
      diffContext.open(event, view, true);
    }}/>
    <div ref={host} className="monaco-host" style={{ display: compare ? "none" : "block" }}
      onContextMenu={event => context.open(event, editor.current, !document || !!document.local || busy)}/>
    {compare ? <>{diffContext.menu}{diffContext.notice}</> : <>{context.menu}{context.notice}</>}</Modal>{confirmation.dialog}</div>;
}
