# Themeloom: Steckbrief

Stand: 01.12.2026

## Worum es geht

Eigene Windows-XP-Visual-Styles bauen, zuerst für den Retro-PC usagi (XP SP3, aktuell Royale). Anlass: eine violette Variante statt des Royale-Blaus und eigene Designs, die Michael zusammen mit Claude entwirft. Ein fertiger Builder existiert nicht mehr (TGTSoft StyleBuilder ist tot, msstyleEditor kann nichts neu anlegen und zielt auf Vista bis 11), also bauen wir ihn selbst und veröffentlichen ihn.

## Entscheidungen aus dem Interview

| Frage | Antwort |
|---|---|
| Form | Schöne Desktop-App für Windows und macOS, beide gleichwertig unterstützt |
| Bauweise | Tauri 2: Rust-Kern als eigene Bibliothek, Oberfläche als Web-UI, dazu eine CLI auf demselben Kern |
| Umfang v1 | Visual Style (.msstyles, enthält auch Startmenü und Taskleiste), Explorer-Aufgabenleiste (shellstyle.dll), Theme-Paket (.theme mit Wallpaper, Mauszeigern, Sounds, Icons, Bildschirmschoner), Anmeldebildschirm (logonui.exe) |
| Startpunkt | Alles kombiniert: vorhandene .msstyles importieren und jedes Teil bearbeiten, Farbton-Shift auf importierte Themes, Generator, der aus wenigen Parametern alle Grafiken prozedural erzeugt |
| uxtheme-Signaturprüfung | Eigener Patch-Schritt statt fremdem Patcher: Byte-Patch der SP3-uxtheme.dll mit Sicherung und Rückweg, Windows File Protection und dllcache berücksichtigt; auf usagi als Op im xpserver (Repo xpctl) |
| Name | Themeloom |

## Ambition

Klein-public (abgeleitet, nicht gefragt): öffentliches GitHub-Repo, Releases für Windows und macOS, kein großes Marketing. Eine Projektseite auf malura.de kommt später (Backlog), bis dahin bleibt die GitHub-Homepage leer.

## Abgeleitete Vorgaben

- **Keine Microsoft-Dateien im Repo.** Luna, Royale, Zune und Co. sind urheberrechtlich geschützt. Themeloom importiert sie vom Rechner des Nutzers, liefert sie aber nie mit. Mitgelieferte Beispiel-Themes und Generator-Vorlagen sind eigene Arbeit.
- **Keine GPL-Assets übernehmen.** SunXP (GPL-3.0) und die ReactOS-Themes dienen nur als Referenz für das Format, ihre Bitmaps kommen nicht ins MIT-Repo.
- **Zielsystem** ist Windows XP SP2/SP3 32 Bit (Server 2003 als Nebenziel). Ausgegebene Dateien müssen dort ohne weitere Werkzeuge laufen, nur die uxtheme-Signaturprüfung braucht den Patch.
- **Bauen ohne Windows-Toolchain.** Der Rust-Kern schreibt die Ressourcen-DLLs selbst (PE-Format), damit der Build auf macOS genauso funktioniert wie auf Windows. Kein windres, kein llvm-rc, kein MSVC als Laufzeitvoraussetzung.
- **Vorschau ohne XP.** Die App rendert Fenster, Taskleiste, Startmenü, Explorer-Leiste und Anmeldebildschirm aus denselben Bitmaps und Eigenschaften, die auch in die Datei wandern. Auf usagi wird nur noch bestätigt.
- **Ausrollen generisch.** Export als Ordner, ZIP und als Installer für XP. Die Anbindung an usagi über xpctl ist ein optionaler Zusatz, nicht der einzige Weg.
- **uxtheme-Patch ist riskant.** Ein falscher Patch macht den Themes-Dienst kaputt. Pflicht: Versionserkennung der uxtheme.dll, Sicherung, Rückweg, Test zuerst in einer VM oder mit Wiederherstellungspunkt.
- **Sprachen** Deutsch und Englisch ab dem ersten Tag, Deutsch als Standard. README und Repo-Texte englisch.
- **Signing:** macOS-Build signiert und notarisiert (Team 9XCGGAFET4). Windows-Code-Signing ins Backlog.

## Namensprüfung

Geprüft am 01.12.2026 per Websuche, GitHub-Suche und Instagram-Handle (Kontroll-Handle zeigte korrekt "frei"). Websuche ist keine Registerrecherche.

| Kandidat | Ergebnis |
|---|---|
| **Themeloom** | gewählt: Instagram frei, keine Firma oder App gefunden, auf GitHub nur ein kleines WordPress-Widget-Plugin |
| msforge | Instagram frei, aber GitHub-Projekt gleichen Namens (Windows-Build-Tool), "ms" erinnert an Microsoft |
| uxforge | Instagram frei, aber 11 GitHub-Repos und UXPin Forge im selben Feld |
| Lacquer, Glosswork, Stylesmith, Chromasmith, Bevelbox, Retrogloss, Styleloom, Glossloom | Instagram-Handle vergeben |
| Glanzlicht | Instagram-Handle vergeben |

## Nicht gefragt, weil gesetzt

Git-Remote auf vault (`git@vault:maluramichael/themeloom.git`) plus öffentlicher GitHub-Spiegel, Branch `master`, Autor Michael Malura, Tests auf zwei Ebenen (Unit und E2E), Quick Wins aus Audits direkt umsetzen, keine erfundenen Platzhalter.
