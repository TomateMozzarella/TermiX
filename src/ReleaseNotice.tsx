import { useEffect, useRef, useState } from "react";
import { Download, X } from "lucide-react";
import { desktopApi } from "./services/desktop";
import { updateApi } from "./services/updates";
import type { UpdatesReleaseInfo } from "./services/generated";
import type { Language } from "./i18n";

const checkInterval = 6 * 60 * 60 * 1000;
const seenKey = "termix.lastReleaseNotice";
const desktopKey = "termix.lastDesktopUpdateNotice";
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

export function ReleaseNotice({ version, language, inApp, desktop, openUpdateSettings }: {
  version: string; language: Language; inApp: boolean; desktop: boolean;
  openUpdateSettings: (release: UpdatesReleaseInfo) => void;
}) {
  const [available, setAvailable] = useState<UpdatesReleaseInfo>();
  const [openFailed, setOpenFailed] = useState(false);
  const seen = useRef("");
  const desktopSeen = useRef("");

  useEffect(() => {
    let active = true;
    try {
      const last = localStorage.getItem(seenKey) ?? "";
      if (stableTag.test(last)) seen.current = last;
      const lastDesktop = localStorage.getItem(desktopKey) ?? "";
      if (stableTag.test(lastDesktop)) desktopSeen.current = lastDesktop;
    } catch { /* storage unavailable */ }

    async function check() {
      try {
        const release = await updateApi.check();
        if (!active || !release) return;
        const tag = release.version;
        if (!isNewer(tag, version)) return;
        if (desktop && (!desktopSeen.current || isNewer(tag, desktopSeen.current))) {
          if (await updateApi.notify(tag).catch(() => false)) {
            desktopSeen.current = tag;
            try { localStorage.setItem(desktopKey, tag); } catch { /* storage unavailable */ }
          }
        }
        if (!active || (seen.current && !isNewer(tag, seen.current))) return;
        setAvailable(current => !current || isNewer(tag, current.version) ? release : current);
      } catch { /* retry on the next scheduled check */ }
    }

    void check();
    const timer = window.setInterval(() => void check(), checkInterval);
    return () => { active = false; window.clearInterval(timer); };
  }, [version, desktop]);

  function acknowledge(tag: string) {
    if (!seen.current || isNewer(tag, seen.current)) {
      seen.current = tag;
      try { localStorage.setItem(seenKey, tag); } catch { /* storage unavailable */ }
    }
    setAvailable(current => current?.version === tag ? undefined : current);
  }

  if (!available || !inApp) return null;
  const de = language === "de";
  const label = de ? `Version ${available.version} verfügbar` : `Version ${available.version} available`;
  return <div className="release-notice" role="status">
    <button className="btn secondary" onClick={() => {
      setOpenFailed(false);
      if (available.installable) {
        openUpdateSettings(available);
        acknowledge(available.version);
      } else {
        void desktopApi.openProjectLink("updates").then(() => acknowledge(available.version)).catch(() => setOpenFailed(true));
      }
    }}><Download size={15} aria-hidden="true"/>{label}</button>
    <button className="icon-button" aria-label={de ? "Update-Hinweis schließen" : "Dismiss release notice"}
      onClick={() => acknowledge(available.version)}><X size={15} aria-hidden="true"/></button>
    {openFailed && <span>{de ? "GitHub konnte nicht geöffnet werden." : "Could not open GitHub."}</span>}
  </div>;
}
