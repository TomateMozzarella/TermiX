import { useEffect, useState } from "react";
import { ClipboardPaste, Copy, Scissors, ScanText } from "lucide-react";
import { invoke } from "@tauri-apps/api/core";
import { ContextMenu } from "./ContextMenu";
import type { Language } from "./i18n";

type Field = HTMLInputElement | HTMLTextAreaElement;
type Selection = { field: Field; start: number; end: number; original: string };
type Menu = {x: number; y: number; selection?: Selection; text?: string};

export function TextContextMenu({ language }: {language: Language}) {
  const [menu, setMenu] = useState<Menu | null>(null);
  const [error, setError] = useState(false);
  const tr = (en: string, de: string) => language === "de" ? de : en;

  useEffect(() => {
    const open = (event: MouseEvent) => {
      if (event.defaultPrevented || !(event.target instanceof Element)) return;
      if (event.target.closest(".monaco-editor, .xterm")) return;
      const field = event.target.closest("input, textarea");
      const editable = field instanceof HTMLTextAreaElement ||
        (field instanceof HTMLInputElement && ["text", "search", "url", "tel", "password"].includes(field.type));
      event.preventDefault();
      setError(false);
      if (editable && field.selectionStart != null && field.selectionEnd != null) {
        const {selectionStart: start, selectionEnd: end} = field;
        // Password values never leave the field through Copy or Cut.
        setMenu({x: event.clientX, y: event.clientY, selection: {
          field, start, end, original: field.type === "password" ? "" : field.value,
        }});
      } else {
        const text = document.getSelection()?.toString();
        setMenu(text ? {x: event.clientX, y: event.clientY, text} : null);
      }
    };
    document.addEventListener("contextmenu", open);
    return () => document.removeEventListener("contextmenu", open);
  }, []);

  const report = () => setError(true);
  function replace(selection: Selection, value: string) {
    const {field, start, end, original} = selection;
    if (!field.isConnected || field.disabled || field.readOnly ||
        (field.type !== "password" && field.value !== original)) return;
    if (field.type !== "textarea") value = value.replace(/[\r\n]/g, "");
    if (field.maxLength >= 0) value = value.slice(0, Math.max(0, field.maxLength - (field.value.length - end + start)));
    const next = field.value.slice(0, start) + value + field.value.slice(end);
    const prototype = field instanceof HTMLTextAreaElement ? HTMLTextAreaElement.prototype : HTMLInputElement.prototype;
    Object.getOwnPropertyDescriptor(prototype, "value")?.set?.call(field, next);
    field.dispatchEvent(new Event("input", {bubbles: true}));
    field.focus();
    field.setSelectionRange(start + value.length, start + value.length);
  }

  const selection = menu?.selection;
  const secret = selection?.field.type === "password";
  const text = selection && !secret ? selection.original.slice(selection.start, selection.end) : menu?.text ?? "";
  const writable = !!selection && !selection.field.disabled && !selection.field.readOnly;
  return <>
    {error && <button className="terminal-notice" onClick={() => setError(false)} role="alert">{tr("Clipboard operation failed.", "Zwischenablage konnte nicht verwendet werden.")}</button>}
    {menu && <ContextMenu x={menu.x} y={menu.y} onClose={() => setMenu(null)} items={[
      {icon: Copy, label: tr("Copy", "Kopieren"), disabled: !text, action: () => void invoke("write_terminal_clipboard", {text}).catch(report)},
      ...(selection ? [
        {icon: Scissors, label: tr("Cut", "Ausschneiden"), disabled: !writable || !text || secret, action: () => void invoke("write_terminal_clipboard", {text}).then(() => replace(selection, "")).catch(report)},
        {icon: ClipboardPaste, label: tr("Paste", "Einfügen"), disabled: !writable, action: () => void invoke<string>("read_terminal_clipboard").then(value => replace(selection, value)).catch(report)},
        {icon: ScanText, label: tr("Select all", "Alles auswählen"), action: () => {selection.field.focus(); selection.field.select();}},
      ] : []),
    ]}/>}
  </>;
}
