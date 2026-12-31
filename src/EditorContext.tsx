import { useState, type MouseEvent } from "react";
import { ClipboardPaste, Copy, ListOrdered, Redo2, Replace, ScanText, Scissors, Search, Undo2 } from "lucide-react";
import type { editor } from "monaco-editor";
import { ContextMenu } from "./ContextMenu";
import type { SearchMode } from "./EditorSearch";
import type { Language } from "./i18n";
import { clipboardApi } from "./services/clipboard";

type Target = { x: number; y: number; view: editor.ICodeEditor; readOnly: boolean };

export function useEditorContext(language: Language, showSearch?: (mode: SearchMode) => void) {
  const ui = (en: string, de: string) => language === "de" ? de : en;
  const [target, setTarget] = useState<Target>();
  const [notice, setNotice] = useState("");
  const open = (event: MouseEvent, view: editor.ICodeEditor | undefined, readOnly: boolean) => {
    event.preventDefault();
    if (!view?.getModel()) return;
    setNotice("");
    setTarget({x: event.clientX, y: event.clientY, view, readOnly});
  };

  function clipboard(view: editor.ICodeEditor, operation: "copy" | "cut" | "paste") {
    const model = view.getModel(), selection = view.getSelection();
    if (!model || !selection) return;
    const version = model.getVersionId();
    const update = (text: string) => {
      if (model.isDisposed() || view.getModel() !== model || model.getVersionId() !== version) return;
      view.pushUndoStop();
      view.executeEdits("termix.clipboard", [{range: selection, text}]);
      view.pushUndoStop();
      view.focus();
    };
    void (async () => {
      if (operation === "paste") {
        const text = await clipboardApi.read();
        if (text) update(text);
        else setNotice(ui("The clipboard contains no text.", "Die Zwischenablage enthält keinen Text."));
      } else {
        const text = model.getValueInRange(selection);
        if (!text) return;
        await clipboardApi.write(text);
        if (operation === "cut") update("");
        else if (!model.isDisposed() && view.getModel() === model) view.focus();
      }
    })().catch(() => setNotice(ui("Clipboard operation failed.", "Zugriff auf die Zwischenablage fehlgeschlagen.")));
  }

  const menu = target ? <ContextMenu x={target.x} y={target.y} onClose={() => setTarget(undefined)} items={[
    {label: ui("Clipboard", "Zwischenablage"), heading: true},
    {icon: Copy, label: ui("Copy", "Kopieren"), shortcut: "Ctrl+C", disabled: target.view.getSelection()?.isEmpty(), action: () => clipboard(target.view, "copy")},
    {icon: Scissors, label: ui("Cut", "Ausschneiden"), shortcut: "Ctrl+X", disabled: target.readOnly || target.view.getSelection()?.isEmpty(), action: () => clipboard(target.view, "cut")},
    {icon: ClipboardPaste, label: ui("Paste", "Einfügen"), shortcut: "Ctrl+V", disabled: target.readOnly, action: () => clipboard(target.view, "paste")},
    {icon: ScanText, label: ui("Select all", "Alles auswählen"), shortcut: "Ctrl+A", action: () => {
      const model = target.view.getModel();
      if (model) target.view.setSelection(model.getFullModelRange());
      target.view.focus();
    }},
    ...(!target.readOnly ? [
      {label: ui("Edit", "Bearbeiten"), heading: true},
      {icon: Undo2, label: ui("Undo", "Rückgängig"), shortcut: "Ctrl+Z", action: () => target.view.trigger("termix.context", "undo", null)},
      {icon: Redo2, label: ui("Redo", "Wiederholen"), shortcut: "Ctrl+Y", action: () => target.view.trigger("termix.context", "redo", null)},
    ] : []),
    ...(showSearch ? [
      {label: ui("Search", "Suche"), heading: true},
      {icon: Search, label: ui("Find", "Suchen"), shortcut: "Ctrl+F", action: () => showSearch("find")},
      ...(!target.readOnly ? [{icon: Replace, label: ui("Replace", "Ersetzen"), shortcut: "Ctrl+H", action: () => showSearch("replace")}] : []),
      {icon: ListOrdered, label: ui("Go to line", "Zu Zeile springen"), shortcut: "Ctrl+G", action: () => showSearch("line")},
    ] : []),
  ]}/> : null;
  return {open, menu, notice: notice && <button type="button" className="editor-clipboard-notice" onClick={() => setNotice("")} role="status">{notice}</button>};
}
