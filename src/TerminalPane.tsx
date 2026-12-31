import { clipboardApi } from "./services/clipboard";
import { useEffect, useRef, useState, type KeyboardEvent as ReactKeyboardEvent } from "react";
import { ChevronDown, ChevronUp, ClipboardPaste, Copy, CopyCheck, Eraser, FileText, RotateCcw, ScanText, Search, X, ZoomIn, ZoomOut } from "lucide-react";
import { Terminal } from "@xterm/xterm";
import { parseTerminalFolder } from "./sftpShell";
import { terminalHighlights } from "./terminalHighlights";
import { SearchAddon } from "@xterm/addon-search";
import { useConfirmation } from "./Modal";
import { ContextMenu } from "./ContextMenu";
import { FitAddon } from "@xterm/addon-fit";
import { connectTerminal, terminalApi } from "./services/terminal";
import type { TerminalTab } from "./types";
import { terminalTheme, type ResolvedTheme } from "./appearance";
import { errorText, t, type Language } from "./i18n";

export type TerminalWriter = (value: string, requestFocus?: boolean) => Promise<boolean>;

export function TerminalPane({ tab, active, focusOnActivate, fontSize, theme, accent, language, onReconnect, onInputReady, onOpenOutput, onUserInput, onWorkingDirectory, onTerminalProcess }: { tab: TerminalTab; active: boolean; focusOnActivate: boolean; fontSize: number; theme: ResolvedTheme; accent: string; language: Language; onReconnect: () => void; onOpenOutput: (text: string) => void; onUserInput?: (text: string) => void; onWorkingDirectory?: (path: string) => void; onTerminalProcess?: (pid: number) => void; onInputReady?: (write: TerminalWriter | null) => void }) {
  const confirmation = useConfirmation(language);
  const tr = (en: string, de: string) => language === "de" ? de : en;
  const [context, setContext] = useState<{x: number; y: number} | null>(null), [searchOpen, setSearchOpen] = useState(false), [query, setQuery] = useState(""), [found, setFound] = useState(true), [notice, setNotice] = useState(""), [sizeOffset, setSizeOffset] = useState(0);
  const userInput = useRef(onUserInput); userInput.current = onUserInput;
  const workingDirectory = useRef(onWorkingDirectory); workingDirectory.current = onWorkingDirectory;
  const terminalProcess = useRef(onTerminalProcess); terminalProcess.current = onTerminalProcess;
  const controls = useRef<{ terminal: Terminal; search: SearchAddon }>();
  const pasteBusy = useRef(false), inputReady = useRef(false);
  const rememberedPaste = useRef<string>();
  const pasteSession = tab.transportId ?? tab.id;
  const profile = tab.connection;
  const pasteKey = tab.sessionId && !tab.temporary && (tab.kind !== "ssh" || tab.hostFingerprint && profile)
    ? "termix-multiline-paste:" + JSON.stringify([
      tab.sessionId, tab.kind, profile?.host, profile?.port, profile?.username, tab.hostFingerprint,
    ])
    : undefined;

  function terminalStorage() {
    try { return host.current?.ownerDocument.defaultView?.localStorage; } catch { return undefined; }
  }

  function rememberMultilinePaste(storage: Storage | undefined, remember: boolean) {
    rememberedPaste.current = remember ? pasteSession : undefined;
    if (!pasteKey) return;
    try {
      if (remember) storage?.setItem(pasteKey, "allow");
      else storage?.removeItem(pasteKey);
    } catch { /* Storage is optional for the current terminal. */ }
  }

  function allowsMultilinePaste(storage: Storage | undefined) {
    if (rememberedPaste.current === pasteSession) return true;
    try { return !!pasteKey && storage?.getItem(pasteKey) === "allow"; } catch { return false; }
  }
  const [ended, setEnded] = useState(false);
  const visual = useRef({ theme, accent, language }); visual.current = { theme, accent, language };
  const host = useRef<HTMLDivElement>(null);
  const searchInput = useRef<HTMLInputElement>(null);
  const focus = useRef<(requestFocus: boolean) => void>(() => {});
  const appearance = useRef<(size: number, theme: ResolvedTheme, accent: string) => void>(() => {});
  useEffect(() => {
    if (!host.current) return;
    const element = host.current;
    const terminal = new Terminal({ cursorBlink: true, cursorStyle:"block",cursorInactiveStyle:"outline",allowProposedApi:true,scrollback: 5000,
      // Respect ANSI backgrounds while ensuring ordinary text remains readable.
      minimumContrastRatio: 4.5,
      fontFamily: '"Cascadia Code", Consolas, monospace', fontSize,
      theme: terminalTheme(visual.current.theme, visual.current.accent) });
    const fit = new FitAddon(); terminal.loadAddon(fit); const search = new SearchAddon(); terminal.loadAddon(search); controls.current = { terminal, search }; terminal.open(element);const highlights=terminalHighlights(terminal,()=>visual.current);
    const fitVisible = () => {
      if (element.clientWidth && element.clientHeight) fit.fit();
    };
    fitVisible();
    appearance.current = (size, theme, accent) => { terminal.options.fontSize = size; terminal.options.theme = terminalTheme(theme, accent); fitVisible(); highlights.refresh(); };
    if (tab.kind !== "local" && !(tab.kind === "ssh" && tab.transportId)) {
      terminal.writeln(t(visual.current.language, "unavailable"));
      return () => { appearance.current = () => {}; highlights.dispose();terminal.dispose(); };
    }
    if(tab.kind==="ssh"&&tab.connection){const c=tab.connection;const clean=(s:string)=>s.replace(/[\x00-\x1f\x7f]/g,"").slice(0,200);terminal.writeln("\x1b[1;36mTermiX · SSH\x1b[0m");terminal.writeln("\x1b[32m"+clean(c.username)+"@"+clean(c.host)+":"+c.port+"\x1b[0m · "+(visual.current.language==="de"?"Hostschlüssel geprüft":"Host key verified"));terminal.writeln(visual.current.language==="de"?"Dateien bei Bedarf über SFTP öffnen.\r\n":"Open files through SFTP when needed.\r\n");}
    const folderHandler = terminal.parser.registerOscHandler(7, value => {
      const folder = tab.transportId && parseTerminalFolder(value);
      if (folder) workingDirectory.current?.(folder);
      return true;
    });
    let processReported = false;
    const processHandler = terminal.parser.registerOscHandler(777, value => {
      const pid = /^termix-cwd-pid=([1-9][0-9]{0,9})$/.exec(value)?.[1];
      if (!pid) return false;
      if (tab.transportId && !processReported && Number(pid) <= 0xffffffff) {
        processReported = true;
        terminalProcess.current?.(Number(pid));
      }
      return true;
    });
    setEnded(false);
    let alive = true;
    const api = terminalApi(tab.kind);
    const transportId = tab.transportId;
    if (tab.kind === "ssh" && transportId) api.open = async () => transportId;
    const connection = connectTerminal(api, tab.profile ?? "powershell",
      terminal.cols, terminal.rows,
      bytes => new Promise<void>(resolve => { if (alive) terminal.write(bytes, resolve); else resolve(); }),
      message => { if (alive) { terminal.writeln(`\r\n[${message}]`); setEnded(true); inputReady.current = false; onInputReady?.(null); } },
      (kind, value) => kind === "exit" ? `${t(visual.current.language, "end")}${value === null ? "" : ` (Exit ${value})`}` : `${t(visual.current.language, "terminalError")}: ${errorText(value, visual.current.language)}`,
      () => { inputReady.current = true; onInputReady?.((value, requestFocus = true) => {
        if (requestFocus) terminal.focus();
        return connection.write(value);
      }); });
    const input = terminal.onData(text => {
      userInput.current?.(text);
      void connection.write(text);
    });
    const resized = terminal.onResize(({ cols, rows }) => connection.resize(cols, rows));
    const observer = new ResizeObserver(fitVisible); observer.observe(element);
    const moved = () => { confirmation.dismiss(); fitVisible(); terminal.refresh(0, terminal.rows - 1); terminal.focus(); };
    element.addEventListener("termix-terminal-moved", moved);
    focus.current = requestFocus => { fitVisible(); if (requestFocus) terminal.focus(); };
    return () => {
      inputReady.current = false; onInputReady?.(null); alive = false; controls.current = undefined; focus.current = () => {};
      appearance.current = () => {};
      element.removeEventListener("termix-terminal-moved", moved);
      observer.disconnect(); folderHandler.dispose(); processHandler.dispose(); input.dispose(); resized.dispose(); connection.dispose(); terminal.dispose();
    };
  }, [tab.id, tab.kind, tab.profile, tab.transportId]);
  useEffect(() => { if (active) focus.current(focusOnActivate); }, [active, focusOnActivate]);
  useEffect(() => { appearance.current(Math.max(11, Math.min(32, fontSize + sizeOffset)), theme, accent); }, [fontSize, theme, accent, sizeOffset]);
  function scrollback(terminal: Terminal) {
    const buffer = terminal.buffer.active;
    return Array.from({length: buffer.length}, (_, index) => buffer.getLine(index)?.translateToString(true) ?? "").join("\n");
  }
  async function copy(all = false) {
    const terminal = controls.current?.terminal;
    if (!terminal) return;
    const value = all ? scrollback(terminal) : terminal.getSelection();
    if (!value) return;
    try {
      await clipboardApi.write(value);
    } catch (error) {
      setNotice(String(error).includes("clipboard_too_large")
        ? tr("Select less text to copy.", "Wähle weniger Text zum Kopieren aus.")
        : tr("Cannot write to the Windows clipboard.", "Schreiben in die Windows-Zwischenablage fehlgeschlagen."));
    }
  }
  async function paste() {
    const terminal = controls.current?.terminal;
    const owner = host.current?.ownerDocument;
    if (!terminal || !owner || !inputReady.current || pasteBusy.current) return;
    pasteBusy.current = true;
    setNotice("");
    const permissionKey = "termix-terminal-clipboard-consent";
    try {
      const storage = owner.defaultView?.localStorage;
      let trusted = false;
      try { trusted = storage?.getItem(permissionKey) === "allow"; } catch { }
      if (!trusted && !await confirmation.confirm(
        tr("Allow TermiX to read text from the Windows clipboard when you paste into the terminal?", "Darf TermiX Text aus der Windows-Zwischenablage lesen, wenn du ihn ins Terminal einfügst?"),
        owner,
        {
          title: tr("Allow clipboard access?", "Zugriff auf die Zwischenablage erlauben?"),
          allow: tr("Allow", "Erlauben"),
          label: tr("Always allow for terminal pastes", "Beim Einfügen ins Terminal immer erlauben"),
          remember: () => { try { storage?.setItem(permissionKey, "allow"); } catch { } },
        },
      )) return;
      if (controls.current?.terminal !== terminal || !inputReady.current) return;
      const value = await clipboardApi.read();
      if (!value) { setNotice(tr("The clipboard contains no text.", "Die Zwischenablage enthält keinen Text.")); return; }
      if (/[\r\n]/.test(value) && !allowsMultilinePaste(storage) && !await confirmation.confirm(
        tr("Paste multiple lines into ", "Mehrere Zeilen einfügen in ") + tab.title + "?", owner,
        {
          title: tr("Paste multiple lines?", "Mehrere Zeilen einfügen?"),
          allow: tr("Paste", "Einfügen"),
          label: pasteKey ? tr("Remember for this profile", "Für dieses Profil merken")
            : tr("Remember for this terminal", "Für dieses Terminal merken"),
          remember: () => rememberMultilinePaste(storage, true),
        },
      )) return;
      if (controls.current?.terminal === terminal && inputReady.current) {
        terminal.focus();
        terminal.paste(value);
      }
    } catch (error) {
      setNotice(String(error).includes("clipboard_too_large")
        ? tr("Paste exceeds 256 KiB.", "Einfügen überschreitet 256 KiB.")
        : tr("Cannot read the Windows clipboard. Try copying the text again.", "Die Windows-Zwischenablage ist nicht lesbar. Kopiere den Text erneut."));
    } finally {
      pasteBusy.current = false;
    }
  }
  const canReconnect = tab.kind === "ssh" && (ended || !tab.transportId);
  useEffect(() => {
    if (!canReconnect) return;
    const layer = host.current?.closest(".terminal-window-surface");
    const retry = (event: Event) => {
      if (!active && layer?.ownerDocument === document) return;
      const key = event as KeyboardEvent;
      if (key.key.toLowerCase() !== "r" || key.ctrlKey || key.altKey || key.metaKey || key.repeat) return;
      // The integrated editor keeps hidden dialogs mounted to retain buffers.
      // Only a visible dialog or menu should prevent terminal shortcuts.
      if (Array.from(layer?.ownerDocument.querySelectorAll("[role=dialog], [role=menu]") ?? [])
          .some(element => element.getClientRects().length > 0)) return;
      if ((key.target as HTMLElement)?.closest("input, select, [contenteditable], textarea:not(.xterm-helper-textarea)")) return;
      key.preventDefault();
      key.stopPropagation();
      onReconnect();
    };
    layer?.addEventListener("keydown", retry, true);
    return () => layer?.removeEventListener("keydown", retry, true);
  }, [canReconnect, active, onReconnect]);
  const find = (previous = false) => { if (!query) return; setFound(!!(previous ? controls.current?.search.findPrevious(query) : controls.current?.search.findNext(query))); };
  const openSearch = () => {
    setSearchOpen(true);
    searchInput.current?.focus();
    searchInput.current?.select();
  };
  const handleSearchShortcut = (event: ReactKeyboardEvent) => {
    if (!event.ctrlKey || event.altKey || event.metaKey || event.nativeEvent.isComposing || event.key.toLowerCase() !== "f") return;
    event.preventDefault();
    event.stopPropagation();
    openSearch();
  };
  const closeSearch = () => {
    setSearchOpen(false);
    setFound(true);
    controls.current?.search.clearDecorations();
    focus.current(true);
  };
  return <>{confirmation.dialog}
    {searchOpen && <form className="terminal-search" role="search" aria-label={tr("Terminal search", "Terminalsuche")}
      onSubmit={e => { e.preventDefault(); find(); }}
      onKeyDown={e => {
        handleSearchShortcut(e);
        if (e.key !== "Escape") return;
        e.preventDefault();
        e.stopPropagation();
        closeSearch();
      }}>
      <label className="terminal-search-field">
        <Search size={15} aria-hidden="true"/>
        <input ref={searchInput} autoFocus aria-label={tr("Find in terminal", "Im Terminal suchen")}
          placeholder={tr("Find in terminal", "Im Terminal suchen")}
          value={query} onChange={e => { setQuery(e.target.value); setFound(true); }}/>
      </label>
      <div className="terminal-search-actions">
        <button type="button" className="icon-button" aria-label={tr("Previous", "Zurück")}
          title={tr("Previous", "Zurück")} onClick={() => find(true)}><ChevronUp size={16}/></button>
        <button type="submit" className="icon-button" aria-label={tr("Next", "Weiter")}
          title={tr("Next", "Weiter")}><ChevronDown size={16}/></button>
        <button type="button" className="icon-button" aria-label={tr("Close", "Schließen")}
          title={tr("Close", "Schließen")} onClick={closeSearch}><X size={16}/></button>
      </div>
      {!found && <span className="terminal-search-status" role="status">{tr("No match", "Kein Treffer")}</span>}
    </form>}
    {notice && <button className="terminal-notice terminal-toast" role="status" onClick={() => setNotice("")}>{notice}</button>}{context && <ContextMenu {...context} owner={host.current?.ownerDocument} onClose={() => setContext(null)} items={[{label: tr("Clipboard", "Zwischenablage"), heading:true}, {icon: Copy, label: tr("Copy", "Kopieren"), action: () => void copy()}, {icon: CopyCheck, label: tr("Copy all", "Alles kopieren"), action: () => void copy(true)}, {icon: ClipboardPaste, label: tr("Paste", "Einfügen"), action: () => void paste(), disabled: ended}, ...(allowsMultilinePaste(terminalStorage()) ? [{label: tr("Ask before pasting multiple lines", "Vor mehrzeiligem Einfügen fragen"), action: () => rememberMultilinePaste(terminalStorage(), false)}] : []), {icon: ScanText, label: tr("Select all", "Alles auswählen"), action: () => controls.current?.terminal.selectAll()}, {label: tr("Search", "Suche"), heading:true}, {icon: Search, label: tr("Find", "Suchen"), shortcut: "Ctrl+F", action: openSearch}, {label: tr("Appearance", "Darstellung"), heading:true}, {icon: ZoomIn, label: tr("Increase font size", "Schrift vergrößern"), action: () => setSizeOffset(v => Math.min(32 - fontSize, v + 1))}, {icon: ZoomOut, label: tr("Decrease font size", "Schrift verkleinern"), action: () => setSizeOffset(v => Math.max(11 - fontSize, v - 1))}, {icon: RotateCcw, label: tr("Reset font size", "Schrift zurücksetzen"), action: () => setSizeOffset(0)}, {label: tr("History", "Verlauf"), heading:true}, {icon: FileText, label: tr("Open output in editor", "Ausgabe im Editor öffnen"), action: () => {
    const terminal = controls.current?.terminal;
    if (terminal) onOpenOutput(scrollback(terminal));
  }}, {icon: Eraser, label: tr("Clear scrollback", "Scrollback leeren"), action: async () => { if (await confirmation.confirm(tr("Clear this terminal's visible scrollback?", "Sichtbaren Scrollback dieses Terminals leeren?"), host.current?.ownerDocument)) controls.current?.terminal.clear(); }}]}/>} {tab.kind === "ssh" && (ended || !tab.transportId) && <div className="terminal-reconnect"><button className="btn secondary" onClick={onReconnect} aria-keyshortcuts="R">{t(language, "reconnect")} <kbd aria-hidden="true">R</kbd></button></div>}<div ref={host} className="terminal-host" onPasteCapture={event => { event.preventDefault(); event.stopPropagation(); }} onKeyDownCapture={e => {
    if (e.ctrlKey && !e.altKey && e.key.toLowerCase() === "c" && controls.current?.terminal.hasSelection()) {
      e.preventDefault();
      e.stopPropagation();
      if (!e.repeat) void copy();
      return;
    }
    if ((e.ctrlKey && !e.altKey && e.key.toLowerCase() === "v") || (e.shiftKey && e.key === "Insert")) {
      e.preventDefault();
      e.stopPropagation();
      if (!e.repeat) void paste();
      return;
    }
    handleSearchShortcut(e);
  }} onContextMenu={e => {
    e.preventDefault();
    setContext({ x: e.clientX, y: e.clientY });
  }} /></>;
}
