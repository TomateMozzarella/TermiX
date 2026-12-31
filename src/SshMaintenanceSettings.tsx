import { useEffect, useState } from "react";
import { errorText, type Language } from "./i18n";
import { sshApi } from "./services/ssh";

type Entry = Awaited<ReturnType<typeof sshApi.maintenanceEntries>>[number];

export function SshMaintenanceSettings({language, saving}: {language: Language; saving: boolean}) {
  const ui = (en: string, de: string) => language === "de" ? de : en;
  const [entries, setEntries] = useState<Entry[]>();
  const [selected, setSelected] = useState<Entry>();
  const [pending, setPending] = useState(false);
  const [error, setError] = useState<unknown>();

  useEffect(() => {
    let current = true;
    void sshApi.maintenanceEntries().then(value => {
      if (current) setEntries(value);
    }).catch(error => {
      if (current) setError(error);
    });
    return () => { current = false; };
  }, []);

  const remove = async (entry: Entry) => {
    setPending(true);
    setError(undefined);
    try {
      await sshApi.removeMaintenanceEntry(entry.kind, entry.id, entry.detail);
      setSelected(undefined);
      setEntries(await sshApi.maintenanceEntries());
    } catch (error) {
      setError(error);
    } finally {
      setPending(false);
    }
  };

  return <section className="preference-section">
    {error != null && <p role="alert" className="preferences-error">{errorText(error, language)}</p>}
    {!entries && error == null && <p role="status">{ui("Reading saved SSH entries…", "Gespeicherte SSH-Einträge werden geladen …")}</p>}
    {entries?.length === 0 && <p>{ui("No saved SSH entries.", "Keine gespeicherten SSH-Einträge.")}</p>}
    {entries?.map(entry => {
      const hostKey = entry.kind === "hostKey";
      const label = entry.endpoint || ui("Earlier saved password", "Früher gespeichertes Passwort");
      const chosen = selected?.id === entry.id && selected.kind === entry.kind;
      return <div key={entry.kind + entry.id} className="ssh-maintenance-entry">
        <div><strong>{label}</strong>
          <div className="preferences-note">{hostKey ? ui("Trusted host key", "Vertrauter Host-Schlüssel") : ui("Saved password", "Gespeichertes Passwort")} · <code>{entry.detail || entry.id.slice(0, 12)}{!entry.endpoint && entry.detail ? " · " + entry.id.slice(0, 12) : ""}</code></div>
        </div>
        {entry.inUse
          ? <span className="preferences-note">{ui("Used by a saved profile", "Von einem gespeicherten Profil verwendet")}</span>
          : chosen
            ? <div className="ssh-maintenance-confirm">
                <p>{hostKey
                  ? ui("Forget this key? TermiX will ask you to verify it on the next connection.", "Diesen Schlüssel vergessen? TermiX fragt bei der nächsten Verbindung erneut nach.")
                  : ui("Delete this saved password?", "Dieses gespeicherte Passwort löschen?")}</p>
                <div className="preferences-actions">
                  <button type="button" className="btn secondary" disabled={pending || saving} onClick={() => setSelected(undefined)}>{ui("Cancel", "Abbrechen")}</button>
                  <button type="button" className="btn danger" disabled={pending || saving} onClick={() => void remove(entry)}>{ui("Confirm removal", "Entfernen bestätigen")}</button>
                </div>
              </div>
            : <button type="button" className="btn secondary" disabled={pending || saving} onClick={() => setSelected(entry)}>{ui("Remove", "Entfernen")}</button>}
      </div>;
    })}
  </section>;
}
