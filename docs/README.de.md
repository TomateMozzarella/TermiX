# TermiX

**Terminal, Server und Dateien in einem übersichtlichen Arbeitsplatz.**

TermiX verbindet lokale Terminals, SSH, SFTP und einen integrierten Editor in einer modernen Oberfläche. Windows 11 steht zuerst im Fokus; Englisch und Deutsch, heller/dunkler Modus und eigene Akzentfarben sind verfügbar.

[Windows herunterladen](https://github.com/TomateMozzarella/TermiX/releases) · [Funktionsumfang und GIF-Demo](../README.md) · [Roadmap](ROADMAP.md)

![TermiX](media/workspace-dark.png)

## Funktionen

- Sitzungen und Ordner per Rechtsklick verwalten und gezielt als JSON importieren oder exportieren. Bei SSH kannst du dich mit einem anderen Benutzernamen verbinden oder SFTP öffnen.
- Terminal-Tabs sortieren, umbenennen, mit einer eigenen Farbe markieren und anheften. Bis zu sechs Terminals gleichzeitig anzeigen und Befehle per Multi-Execute an die bestätigten Ziele senden.
- Mit Strg+F im Terminal suchen. Rechtsklick öffnet das Menü mit Kopieren, Einfügen und Suchen.
- Dateien und Ordner per SFTP übertragen. Unterbrochene Downloads lassen sich fortsetzen und rekursive Löschvorgänge abbrechen. Die optionale Detailansicht zeigt Besitzer, Gruppe, Rechte und Änderungszeit.
- Im integrierten Editor mit regulären Ausdrücken suchen, Treffer in geöffneten Serverdateien gemeinsam ersetzen und Dateien vergleichen. Die Ersetzung zeigt vorab die betroffenen Tabs. Gespeichert wird pro Datei. Terminalausgaben öffnen sich im eingestellten Editor. Nach einem Neustart zeigt TermiX wiederherstellbare externe Arbeitskopien an.
- Benannte Befehle in der Seitenleiste speichern, ausführen und als JSON importieren oder exportieren.
- Lokale und entfernte TCP-Weiterleitungen über eine geprüfte SSH-Verbindung einrichten.
- CPU, RAM, Speicherplatz und weitere Werte für Linux, FreeBSD, macOS und Windows beobachten. Die verfügbaren Werte hängen vom Zielsystem ab.
- Unter **Einstellungen → Darstellung** Benachrichtigungen für neue stabile Versionen einschalten.

[Versionshinweise](releases) · [Veröffentlichte Windows-Versionen](https://github.com/TomateMozzarella/TermiX/releases)

![Deutschsprachige Hilfe mit Projektlinks und Bedienhinweisen](media/help-de-dark.png)

## Installation oder portable Nutzung

Unter Releases findest du EXE-Installer, MSI und portable ZIP. Für die portable Nutzung das ZIP entpacken und TermiX.exe starten. Beim Aktualisieren den danebenliegenden data-Ordner behalten. WebView2 wird benötigt; die Builds sind derzeit nicht signiert.

Die Bilder und die GIF-Demo zeigen die echte Oberfläche mit Beispieldaten und simulierten Verbindungen. Sie enthalten keine privaten Serverdaten. Weitere technische Angaben stehen in der [englischen Projektübersicht](../README.md) und den [Sicherheitshinweisen](SECURITY.md).

## Entwicklung und Lizenz

TermiX wurde überwiegend mit KI-Unterstützung entwickelt. Für das Projekt gilt die [PolyForm Noncommercial License 1.0.0](../LICENSE). Kommerzielle Nutzung und Weiterverkauf erfordern eine gesonderte Erlaubnis. Drittanbieter-Komponenten behalten ihre eigenen Lizenzen.

[Übersicht der Lizenzoptionen](LICENSING.md)
