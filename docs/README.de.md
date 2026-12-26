# TermiX

Im aktuellen Entwicklungsstand lassen sich laufende Terminals abtrennen und SFTP-Downloads nach einer Unterbrechung wieder aufnehmen. Wiederholte Ordneruploads überspringen bytegleiche vorhandene Dateien. Das SSH-Monitoring unterstützt Linux, FreeBSD, macOS und Windows.

**Terminal, Server und Dateien in einem übersichtlichen Arbeitsplatz.**

TermiX verbindet lokale Terminals, SSH, SFTP und einen integrierten Editor in einer modernen Oberfläche. Windows 11 steht zuerst im Fokus; Englisch und Deutsch, heller/dunkler Modus und eigene Akzentfarben sind verfügbar.

[Windows herunterladen](https://github.com/TomateMozzarella/TermiX/releases) · [Funktionsumfang und GIF-Demo](../README.md) · [Roadmap](ROADMAP.md)

![TermiX](media/workspace-dark.png)

## Funktionen

[v0.14.0](releases/v0.14.0.md) verbessert die Terminal-Datenübertragung und macht externe Arbeitskopien nach dem Neustart wieder auffindbar. [Beispielansicht](media/recovered-files.png)

[v0.13.0](releases/v0.13.0.md) verbessert das atomare Ersetzen per SFTP. Nach erfolgreichem Speichern aktualisiert sich der Dateibrowser und der Editor wird standardmäßig ausgeblendet. Das Verhalten ist in den Editor-Einstellungen abschaltbar.

[v0.12.2](releases/v0.12.2.md) bringt eine eigene Editorsuche, einen klareren Dateivergleich und schreibgeschützte lokale Datei-Tabs.

[v0.12.1](releases/v0.12.1.md) bringt Makroaufzeichnung direkt im Terminal, erhaltene Editor-Tabs, frei wählbare Vergleichsdateien und eine durchsuchbare lokale SFTP-Ansicht.

- Sitzungen und Ordner per Rechtsklick verwalten und gezielt als JSON importieren oder exportieren. Bei SSH kannst du dich mit einem anderen Benutzernamen verbinden oder SFTP öffnen.
- Terminal-Tabs sortieren, umbenennen, mit einer eigenen Farbe markieren und anheften. Bis zu sechs Terminals gleichzeitig anzeigen und Befehle per Multi-Execute an die bestätigten Ziele senden.
- Mit Strg+F im Terminal suchen. Rechtsklick öffnet das Menü mit Kopieren, Einfügen und Suchen.
- Dateien über die geprüfte SSH-Verbindung per SFTP übertragen und bearbeiten. Eine optionale Tabelle zeigt Besitzer, Gruppe, Rechte und Änderungszeit. Nach einem Upload aktualisiert sich der Dateibrowser automatisch.
- Im integrierten Editor mit regulären Ausdrücken suchen, Treffer in geöffneten Serverdateien gemeinsam ersetzen und Dateien vergleichen. Die Ersetzung zeigt vorab die betroffenen Tabs. Gespeichert wird pro Datei. Terminalausgaben öffnen sich im eingestellten Editor. Nach einem Neustart zeigt TermiX wiederherstellbare externe Arbeitskopien an.
- Benannte Befehle in der Seitenleiste speichern, ausführen und als JSON importieren oder exportieren.
- Lokale und entfernte TCP-Weiterleitungen über eine geprüfte SSH-Verbindung einrichten.
- CPU, RAM, Speicherplatz und weitere Werte für Linux, FreeBSD, macOS und Windows beobachten. Die verfügbaren Werte hängen vom Zielsystem ab.

[Änderungen in v0.11.2](releases/v0.11.2.md) · [Veröffentlichte Windows-Versionen](https://github.com/TomateMozzarella/TermiX/releases)

Für v0.12.0 kommen der überarbeitete TermiX Editor, die Anzeige externer Dateien in der Statusleiste und gespeicherte RDP-Verbindungen für Windows-Remotedesktop hinzu. [Änderungen in v0.12.0](releases/v0.12.0.md)

![Deutschsprachige Hilfe mit Projektlinks und Bedienhinweisen](media/help-de-dark.png)

## Installation oder portable Nutzung

Unter Releases findest du EXE-Installer, MSI und portable ZIP. Für die portable Nutzung das ZIP entpacken und TermiX.exe starten. Beim Aktualisieren den danebenliegenden data-Ordner behalten. WebView2 wird benötigt; die Builds sind derzeit nicht signiert.

Die Bilder und die GIF-Demo zeigen die echte Oberfläche mit Beispieldaten und simulierten Verbindungen. Sie enthalten keine privaten Serverdaten. Weitere technische Angaben stehen in der [englischen Projektübersicht](../README.md) und den [Sicherheitshinweisen](SECURITY.md).

## Entwicklung und Lizenz

TermiX wurde überwiegend mit KI-Unterstützung entwickelt. Für das Projekt gilt die [PolyForm Noncommercial License 1.0.0](../LICENSE). Kommerzielle Nutzung und Weiterverkauf erfordern eine gesonderte Erlaubnis. Drittanbieter-Komponenten behalten ihre eigenen Lizenzen.

[Übersicht der Lizenzoptionen](LICENSING.md)
