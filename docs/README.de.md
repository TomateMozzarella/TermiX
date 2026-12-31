# TermiX

**Terminal, Server und Dateien in einem übersichtlichen Arbeitsplatz.**

TermiX verbindet lokale Terminals, SSH, SFTP und einen integrierten Editor in einer modernen Oberfläche. Windows 11 steht zuerst im Fokus; Englisch und Deutsch, heller/dunkler Modus und eigene Akzentfarben sind verfügbar.

[Windows herunterladen](https://github.com/TomateMozzarella/TermiX/releases) · [Funktionsumfang und GIF-Demo](../README.md) · [Roadmap](ROADMAP.md)

![TermiX](media/workspace-dark.png)

## Funktionen

- Sitzungen und Ordner per Rechtsklick verwalten und gezielt als JSON importieren oder exportieren. Bei SSH kannst du dich mit einem anderen Benutzernamen verbinden oder SFTP öffnen. Die SSH-Verwaltung in den Einstellungen zeigt gespeicherte Passwörter und vertraute Schlüssel.
- Terminal-Tabs sortieren, umbenennen, mit einer eigenen Farbe markieren und anheften. Bis zu sechs Terminals gleichzeitig anzeigen und Befehle per Multi-Execute an die bestätigten Ziele senden.
- Mit Strg+F im Terminal suchen. Rechtsklick öffnet das Menü mit Kopieren, Einfügen und Suchen.
- Dateien und Ordner per SFTP übertragen und pro Verbindung in die Warteschlange aufnehmen. Unterbrochene Downloads lassen sich fortsetzen und rekursive Löschvorgänge abbrechen. Der SFTP-Startpfad und das Folgen des Terminalordners sind pro SSH-Profil einstellbar. Die optionale Detailansicht zeigt Besitzer, Gruppe, Rechte und Änderungszeit.
- Im integrierten Editor mit regulären Ausdrücken suchen, Treffer in geöffneten Serverdateien gemeinsam ersetzen und Dateien vergleichen. Die Ersetzung zeigt vorab die betroffenen Tabs. Rechtsklick öffnet das Editor-Menü. Mit der mittleren Maustaste schließt du einen Dokument-Tab. Gespeichert wird pro Datei. Terminalausgaben öffnen sich im eingestellten Editor. Nach einem Neustart zeigt TermiX wiederherstellbare externe Arbeitskopien an.
- Benannte Befehle in der Seitenleiste speichern, ausführen und als JSON importieren oder exportieren.
- Lokale und entfernte TCP-Weiterleitungen über eine geprüfte SSH-Verbindung einrichten.
- CPU, RAM, Speicherplatz und weitere Werte für Linux, FreeBSD, macOS und Windows beobachten. Die verfügbaren Werte hängen vom Zielsystem ab.
- Unter **Einstellungen → Updates** nach neuen Versionen suchen und Benachrichtigungen getrennt einstellen. Ab v0.16.1 kann die installierte EXE neuere Versionen direkt in TermiX prüfen, installieren und neu starten. [Vorschau](media/updates-settings.png).

[Neues in v0.17.0](releases/v0.17.0.md) · [Alle Versionen](https://github.com/TomateMozzarella/TermiX/releases)

![Deutschsprachige Hilfe mit Projektlinks und Bedienhinweisen](media/help-de-dark.png)

## Installation oder portable Nutzung

Unter Releases findest du EXE-Installer, MSI und portable ZIP. Für die portable Nutzung das ZIP entpacken und TermiX.exe starten. Beim Aktualisieren den danebenliegenden data-Ordner behalten. WebView2 wird benötigt; die Builds sind derzeit nicht signiert.

Die Bilder und die GIF-Demo zeigen die echte Oberfläche mit Beispieldaten und simulierten Verbindungen. Sie enthalten keine privaten Serverdaten. Weitere technische Angaben stehen in der [englischen Projektübersicht](../README.md) und den [Sicherheitshinweisen](SECURITY.md).

## Entwicklung und Lizenz

TermiX steht unter der [GNU General Public License, Version 3](../LICENSE) (`GPL-3.0-only`). Drittanbieter-Komponenten behalten ihre eigenen Lizenzen.

[Lizenz und Quellcode](LICENSING.md)
