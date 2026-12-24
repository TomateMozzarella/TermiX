import { useEffect, useMemo, useRef, useState } from "react";
import { ChevronDown, ChevronUp, X } from "lucide-react";
import * as Monaco from "monaco-editor/esm/vs/editor/editor.api";
import type { Language } from "./i18n";
import { useConfirmation } from "./Modal";
import RegexWorker from "./editorRegex.worker?worker";
import type { RegexRequest, RegexResult } from "./editorRegex.worker";

export type SearchMode = "find" | "replace" | "line";
type SearchDocument = {path: string; local?: boolean; model?: Monaco.editor.ITextModel; external?: boolean};
const emptyDocuments: readonly SearchDocument[] = [];
const editorByteLimit = 2 * 1024 * 1024;
const utf8 = new TextEncoder();

function fitsInEditor(model: Monaco.editor.ITextModel, edits: readonly {range: Monaco.IRange; text: string}[]) {
  let bytes = utf8.encode(model.getValue()).length;
  for (const {range, text} of edits) {
    bytes -= utf8.encode(model.getValueInRange(range)).length;
    bytes += utf8.encode(text.replace(/\r\n|\r|\n/g, model.getEOL())).length;
  }
  return bytes <= editorByteLimit;
}

export function EditorSearch({ mode, editor, language, revision, readOnly, documents = emptyDocuments, onClose }: {
  mode: SearchMode;
  editor?: Monaco.editor.IStandaloneCodeEditor;
  language: Language;
  revision: string;
  readOnly?: boolean;
  documents?: readonly SearchDocument[];
  onClose: () => void;
}) {
  const tr = (en: string, de: string) => language === "de" ? de : en;
  const [query, setQuery] = useState(""), [replacement, setReplacement] = useState("");
  const [caseSensitive, setCase] = useState(false), [wholeWord, setWholeWord] = useState(false);
  const [wrap, setWrap] = useState(true), [index, setIndex] = useState(-1);
  const [regex, setRegex] = useState(false), [allFiles, setAllFiles] = useState(false);
  const [replacing, setReplacing] = useState(false), [notice, setNotice] = useState("");
  const [line, setLine] = useState("");
  const confirmation = useConfirmation(language);
  const revisionRef = useRef(revision);
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => { input.current?.focus(); input.current?.select(); }, [mode]);
  const model = editor?.getModel();
  const separators = wholeWord && editor ? editor.getOption(Monaco.editor.EditorOption.wordSeparators) : null;
  const editable = useMemo(() => documents.flatMap(doc => !doc.local && !doc.external && doc.model
    ? [{path: doc.path, model: doc.model}] : []), [documents]);
  const batchMode = mode === "replace" && allFiles && editable.length > 1;
  const request = useMemo<RegexRequest | null>(() => {
    if (!regex || !query || mode === "line" || !model) return null;
    const models = new Set([model, ...(batchMode ? editable.map(doc => doc.model) : [])]);
    return {
      query, replacement: mode === "replace" ? replacement : "", caseSensitive, wordSeparators: separators,
      documents: Array.from(models, candidate => ({id: candidate.id, text: candidate.getValue()})),
    };
  }, [regex, query, mode, model, batchMode, editable, replacement, caseSensitive, separators, revision]);
  const [response, setResponse] = useState<{request: RegexRequest; result: RegexResult | "timeout"}>();
  useEffect(() => {
    if (!request) return;
    const worker = new RegexWorker();
    const timeout = setTimeout(() => {
      worker.terminate();
      setResponse({request, result: "timeout"});
    }, 2000);
    worker.onmessage = ({data}: MessageEvent<RegexResult>) => {
      clearTimeout(timeout);
      worker.terminate();
      setResponse({request, result: data});
    };
    worker.postMessage(request);
    return () => { clearTimeout(timeout); worker.terminate(); };
  }, [request]);
  const result = response?.request === request ? response?.result : undefined;
  const regexError = result === "timeout" ? tr("This pattern took too long.", "Die Auswertung dieses Musters dauerte zu lange.")
    : result?.error === "invalid" ? tr("Invalid regular expression.", "Ungültiger regulärer Ausdruck.")
    : result?.error === "large" ? tr("The replacement result is too large.", "Das Ergebnis der Ersetzung ist zu groß.") : "";
  function editsFor(candidate: Monaco.editor.ITextModel) {
    if (!query || mode === "line") return [];
    if (!regex) return candidate.findMatches(query, false, false, caseSensitive, separators, false, 10001)
      .map(match => ({range: match.range, text: replacement}));
    if (!result || result === "timeout") return [];
    return (result.matches[candidate.id] ?? []).map(({offset, length, replacement}) => {
      const start = candidate.getPositionAt(offset);
      const end = candidate.getPositionAt(offset + length);
      return {range: Monaco.Range.fromPositions(start, end), text: replacement};
    });
  }
  const matches = model ? editsFor(model) : [];
  const capped = matches.length > 10000;
  const batch = batchMode ? editable.map(doc => ({...doc, edits: editsFor(doc.model)})).filter(doc => doc.edits.length) : [];
  const batchCount = batch.reduce((sum, doc) => sum + doc.edits.length, 0);
  const selected = revisionRef.current === revision ? index : -1;
  const tooLarge = tr("Replacement would exceed the 2 MiB limit for an editor file.",
    "Die Ersetzung würde das Limit von 2 MiB pro Editor-Datei überschreiten.");

  function go(backwards: boolean) {
    if (!matches.length || !editor) return;
    let next = selected < 0 ? (backwards ? matches.length - 1 : 0) : selected + (backwards ? -1 : 1);
    if (next < 0 || next >= matches.length) {
      if (!wrap) return;
      next = (next + matches.length) % matches.length;
    }
    revisionRef.current = revision;
    setIndex(next);
    editor.setSelection(matches[next].range);
    editor.revealRangeInCenterIfOutsideViewport(matches[next].range);
  }

  function replace(all: boolean) {
    if (!editor || !model || readOnly || !matches.length || capped) return;
    const targets = all ? matches : [matches[Math.max(0, selected)]];
    if (!fitsInEditor(model, targets)) { setNotice(tooLarge); return; }
    setNotice("");
    editor.pushUndoStop();
    editor.executeEdits("termix-replace", targets);
    editor.pushUndoStop();
    setIndex(-1);
  }
  async function replaceAcrossFiles() {
    if (!batchCount || batchCount > 10000 || replacing) return;
    if (batch.some(doc => !fitsInEditor(doc.model, doc.edits))) { setNotice(tooLarge); return; }
    setReplacing(true);
    setNotice("");
    const snapshots = batch.map(doc => ({...doc, version: doc.model.getVersionId()}));
    try {
      const details = snapshots.map(doc => `${doc.path} (${doc.edits.length})`).join("\n");
      const accepted = await confirmation.confirm(
        tr(`Replace ${batchCount} matches in ${snapshots.length} open editor buffers? Save each file to apply its changes on the server.`,
          `${batchCount} Treffer in ${snapshots.length} offenen Editor-Tabs ersetzen? Speichere jede Datei, um die Änderungen auf dem Server zu übernehmen.`) + "\n\n" + details);
      if (!accepted) return;
      if (snapshots.some(doc => doc.model.isDisposed() || doc.model.getVersionId() !== doc.version)) {
        setNotice(tr("A file changed before replacement. Review the matches and retry.", "Eine Datei hat sich vor dem Ersetzen geändert. Prüfe die Treffer und versuche es erneut."));
        return;
      }
      for (const {model, edits} of snapshots) {
        model.pushStackElement();
        model.pushEditOperations(null, edits, () => null);
        model.pushStackElement();
      }
      setNotice(tr("Buffers updated. Changes still need to be saved.", "Editor-Tabs aktualisiert. Die Änderungen müssen noch gespeichert werden."));
    } finally {
      setReplacing(false);
    }
  }

  return <section className="editor-search-panel" aria-label={tr("Editor search", "Editorsuche")} onKeyDown={event => {
    if (event.key === "Escape") { event.stopPropagation(); onClose(); editor?.focus(); }
  }}>
    {mode === "line" ? <form className="editor-search-row" onSubmit={event => {
      event.preventDefault();
      if (!editor || !model) return;
      const lineNumber = Math.min(Number(line), model.getLineCount());
      if (!Number.isInteger(lineNumber) || lineNumber < 1) return;
      editor.setPosition({lineNumber, column: 1});
      editor.revealLineInCenter(lineNumber);
      onClose();
      editor.focus();
    }}>
      <input ref={input} type="number" min="1" required aria-label={tr("Line number", "Zeilennummer")} placeholder={tr("Line number", "Zeilennummer")} value={line} onChange={event => setLine(event.target.value)}/>
      <button className="btn secondary">{tr("Go", "Springen")}</button>
    </form> : <>
      <form className="editor-search-row" onSubmit={event => { event.preventDefault(); go(false); }}>
        <input ref={input} maxLength={4096} aria-label={tr("Find text", "Suchtext")} placeholder={tr("Find text", "Suchtext")} value={query} onChange={event => {setQuery(event.target.value); setIndex(-1);}}/>
        <output aria-live="polite">{query && (regexError || (request && !result ? tr("Searching…", "Suche läuft …") : `${selected >= 0 ? `${selected + 1} / ` : ""}${capped ? "10,000+" : matches.length} ${tr("matches", "Treffer")}`))}</output>
        <button type="button" className="icon-button" aria-label={tr("Previous match", "Vorheriger Treffer")} disabled={!matches.length} onClick={() => go(true)}><ChevronUp size={17}/></button>
        <button className="icon-button" aria-label={tr("Next match", "Nächster Treffer")} disabled={!matches.length}><ChevronDown size={17}/></button>
      </form>
      <div className="editor-search-options">
        <label><input type="checkbox" checked={caseSensitive} onChange={event => { setCase(event.target.checked); setIndex(-1); }}/>{tr("Match case", "Groß-/Kleinschreibung")}</label>
        <label><input type="checkbox" checked={wholeWord} onChange={event => { setWholeWord(event.target.checked); setIndex(-1); }}/>{tr("Whole words", "Ganze Wörter")}</label>
        <label><input type="checkbox" checked={wrap} onChange={event => setWrap(event.target.checked)}/>{tr("Wrap around", "Am Ende von vorne")}</label>
        <label><input type="checkbox" checked={regex} onChange={event => {setRegex(event.target.checked); setIndex(-1);}}/>{tr("Regular expression", "Regulärer Ausdruck")}</label>
        {mode === "replace" && editable.length > 1 && <label><input type="checkbox" checked={allFiles} onChange={event => setAllFiles(event.target.checked)}/>{tr("All open editable server files", "Alle offenen bearbeitbaren Serverdateien")}</label>}
      </div>
      {mode === "replace" && <div className="editor-search-row">
        <input maxLength={4096} aria-label={tr("Replacement text", "Ersatztext")} placeholder={tr("Replacement text", "Ersatztext")} value={replacement} onChange={event => setReplacement(event.target.value)}/>
        <button className="btn secondary" disabled={readOnly || !matches.length || capped || replacing} onClick={() => replace(false)}>{tr("Replace match", "Treffer ersetzen")}</button>
        <button className="btn secondary" disabled={replacing || (batchMode ? !batchCount || batchCount > 10000 : readOnly || !matches.length || capped)}
          onClick={() => batchMode ? void replaceAcrossFiles() : replace(true)}>{batchMode ? tr("Review replacement", "Ersetzung prüfen") : tr("Replace all", "Alle ersetzen")}</button>
      </div>}
      {batchMode && <small aria-live="polite">{batchCount > 10000
        ? tr("Too many matches. Narrow your search.", "Zu viele Treffer. Grenze die Suche ein.")
        : tr(`${batchCount} matches in ${batch.length} editable server files`, `${batchCount} Treffer in ${batch.length} bearbeitbaren Serverdateien`)}</small>}
      {notice && <small role="status">{notice}</small>}
      {confirmation.dialog}
    </>}
    <button className="icon-button editor-search-close" aria-label={tr("Close search", "Suche schließen")} onClick={() => { onClose(); editor?.focus(); }}><X size={17}/></button>
  </section>;
}

