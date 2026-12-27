import { useEffect, useRef, useState } from "react";
import { Download, X } from "lucide-react";
import { desktopApi } from "./services/desktop";
import type { Language } from "./i18n";

const latestRelease = "https://api.github.com/repos/TomateMozzarella/TermiX/releases/latest";
const checkInterval = 6 * 60 * 60 * 1000;
const seenKey = "termix.lastReleaseNotice";
const stableTag = /^(0|[1-9]\d{0,8})\.(0|[1-9]\d{0,8})\.(0|[1-9]\d{0,8})$/;

function isNewer(candidate: string, current: string): boolean {
  const next = stableTag.exec(candidate);
  const installed = stableTag.exec(current);
  if (!next || !installed) return false;
  for (let part = 1; part <= 3; part++) {
    const difference = Number(next[part]) - Number(installed[part]);
    if (difference) return difference > 0;
  }
  return false;
}

export function ReleaseNotice({ version, language }: { version: string; language: Language }) {
  const [available, setAvailable] = useState("");
  const [openFailed, setOpenFailed] = useState(false);
  const seen = useRef("");

  useEffect(() => {
    const lifetime = new AbortController();
    try {
      const last = localStorage.getItem(seenKey) ?? "";
      if (stableTag.test(last)) seen.current = last;
    } catch { /* storage unavailable */ }

    async function check() {
      try {
        const signal = AbortSignal.any([lifetime.signal, AbortSignal.timeout(8000)]);
        const response = await fetch(latestRelease, {
          signal, credentials: "omit", redirect: "error", referrerPolicy: "no-referrer",
        });
        if (!response.ok) return;
        const details = await response.json();
        if (signal.aborted || details?.draft !== false || details?.prerelease !== false) return;
        const tag = typeof details.tag_name === "string" && details.tag_name.startsWith("v")
          ? details.tag_name.slice(1) : "";
        if (!isNewer(tag, version) || (seen.current && !isNewer(tag, seen.current))) return;
        setAvailable(current => !current || isNewer(tag, current) ? tag : current);
      } catch { /* retry on the next scheduled check */ }
    }

    void check();
    const timer = window.setInterval(() => void check(), checkInterval);
    return () => { lifetime.abort(); window.clearInterval(timer); };
  }, [version]);

  function acknowledge(tag: string) {
    if (!seen.current || isNewer(tag, seen.current)) {
      seen.current = tag;
      try { localStorage.setItem(seenKey, tag); } catch { /* storage unavailable */ }
    }
    setAvailable(current => current === tag ? "" : current);
  }

  if (!available) return null;
  const de = language === "de";
  const label = de ? `Version ${available} verfügbar` : `Version ${available} available`;
  return <div className="release-notice" role="status">
    <button className="btn secondary" onClick={() => {
      setOpenFailed(false);
      void desktopApi.openProjectLink("updates").then(() => acknowledge(available)).catch(() => setOpenFailed(true));
    }}><Download size={15} aria-hidden="true"/>{label}</button>
    <button className="icon-button" aria-label={de ? "Update-Hinweis schließen" : "Dismiss release notice"}
      onClick={() => acknowledge(available)}><X size={15} aria-hidden="true"/></button>
    {openFailed && <span>{de ? "GitHub konnte nicht geöffnet werden." : "Could not open GitHub."}</span>}
  </div>;
}
