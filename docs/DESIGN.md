# Themeloom: Design-Vorgabe der App

Stand: 01.12.2026. Bindend für die Oberfläche. Michael hat das Design freigegeben ("vollgas, bau einfach").

## Grundidee

Ein ruhiges, dunkles Werkzeug, in dem das XP-Theme die einzige laute Farbe ist. Die App selbst tritt zurück wie ein Leuchttisch: graphitfarbene Flächen, feine Linien, eine Akzentfarbe. Alles Bunte auf dem Bildschirm kommt aus dem Theme, das gerade bearbeitet wird.

## Farben (Design-Tokens, CSS-Variablen)

| Token | Dunkel (Standard) | Hell | Verwendung |
|---|---|---|---|
| `--bg` | `#111114` | `#f4f4f7` | Fensterhintergrund |
| `--panel` | `#18181d` | `#ffffff` | Seitenleisten, Inspektor |
| `--panel-2` | `#1f1f26` | `#f0f0f4` | Eingabefelder, Listeneinträge bei Hover |
| `--line` | `#2a2a33` | `#dedee6` | Trennlinien, Rahmen |
| `--text` | `#ececf1` | `#16161b` | Text |
| `--muted` | `#9898a6` | `#62626f` | Nebentext, Beschriftungen |
| `--accent` | `#8b5cf6` | `#7c3aed` | Auswahl, Fokus, Primärknopf (immer vollflächig, kein Verlauf) |
| `--accent-ink` | `#ffffff` | `#ffffff` | Text auf Akzent |
| `--ok` | `#22c55e` | `#16a34a` | Erfolg |
| `--warn` | `#f59e0b` | `#d97706` | Hinweis |
| `--bad` | `#ef4444` | `#dc2626` | Fehler |
| `--stage` | `#0b0b0e` | `#e6e6ec` | Hintergrund der Vorschau-Bühne |

Das helle Schema folgt der Systemeinstellung (`prefers-color-scheme`). Keine Verlaufsknöpfe, nur Vollfarben.

## Typografie

Systemschrift (`-apple-system, "Segoe UI", system-ui, sans-serif`), 13 px Grundgröße, 12 px für Beschriftungen, 11 px Großbuchstaben mit Laufweite für Abschnittstitel. Zahlen in Eingabefeldern `font-variant-numeric: tabular-nums`. Monospace (`ui-monospace, "Cascadia Mono", Menlo`) nur für INI-Schlüssel und Ressourcennamen.

## Aufbau

```
┌──────────────────────────────────────────────────────────────────────────┐
│ ◆ Themeloom   Royale Violet ▾   Schema [Violett ▾]  Größe [Normal ▾]    │
│               ↶ ↷        [Umfärben]  [Exportieren]  [Auf XP testen]     │
├────────────┬─────────────────────────────────────────────┬───────────────┤
│ TEILE      │  Desktop · Steuerelemente · Bitmap           │ INSPEKTOR     │
│ ⌕ Suche    │ ┌─────────────────────────────────────────┐ │ Window.Caption│
│ ▾ Fenster  │ │   XP-Desktop-Vorschau                    │ │ ImageFile     │
│   Caption  │ │   ┌──────────────────────┐               │ │ [Bitmap 2x]   │
│   Rahmen   │ │   │▓▓ Arbeitsplatz  _ □ X│               │ │ SizingMargins │
│ ▾ Taskleiste│ │  │                      │               │ │ TextColor ■   │
│ ▾ Start    │ │   └──────────────────────┘               │ │ ...           │
│ ▾ Knöpfe   │ │ [start]▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒ 12:00 │ │               │
│ ...        │ └─────────────────────────────────────────┘ │               │
│ BITMAPS    │  Zoom 1x 2x 3x   Zustand: aktiv/inaktiv      │               │
└────────────┴─────────────────────────────────────────────┴───────────────┘
```

- **Startbildschirm** ohne geöffnete Datei: links große Drop-Fläche für Style oder Projektordner, "Projektordner öffnen", "Theme exportieren" und zuletzt Geöffnetes, rechts der Generator mit Live-Vorschau.
- **Teile-Liste** (links): Klassen nach Bereichen gruppiert (Fenster, Taskleiste, Startmenü, Explorer-Leiste, Knöpfe, Eingaben, Bildlauf, Register, Fortschritt, Sonstiges), darunter alle Bitmaps mit Vorschaubild. Suche filtert beides.
- **Bühne** (Mitte), Ansichten (Zifferntasten 1 bis 5):
  - *Desktop*: Hintergrund (eigener Verlauf, kein Bliss), ein aktives und ein inaktives Fenster, Taskleiste mit Startknopf, Taskleisten-Knöpfen und Infobereich, optional offenes Startmenü.
  - *Steuerelemente*: Knöpfe in allen Zuständen, Kontrollkästchen, Optionsfelder, Gruppenfeld, Bildlaufleisten, Registerkarten, Fortschrittsbalken, Eingabefeld, Kombinationsfeld.
  - *Startmenü*: das offene Startmenü.
  - *Explorer-Leiste*: aus der `shellstyle.dll` des Farbschemas. Fehlt sie, steht dort, woher sie käme.
  - *Bitmap*: einzelnes Bild mit Pixelraster ab 4x, Zustands-Frames nebeneinander, Sizing-Margins als Hilfslinien.
  Klick auf ein Element in der Vorschau wählt das zugehörige Teil aus.
- **Inspektor** (rechts): Eigenschaften des gewählten Teils mit passenden Editoren (Farbe mit Farbfeld und Hex, Ränder als vier Zahlen, Schrift, Bilddatei mit Vorschau, Austauschen/Exportieren). Geerbte Werte grau, überschriebene in Textfarbe.
- **Umfärben** öffnet eine Schublade über der Bühne: Farbkreis mit Pfeil von der Quellfarbe zur Zielfarbe, Regler für Farbbereich, Sättigung, Helligkeit, Schalter "alle Farbtöne". Vorgaben: Violett, Smaragd, Rubin, Bernstein, Graphit, Mitternacht. Die Vorschau aktualisiert live (entprellt), "Übernehmen" schreibt es in die Historie.
- **Generator** öffnet dieselbe Art Schublade: Vorlage, Farbe, hell oder dunkel, Glanz, Eckenradius, Leuchten. Ersetzt den Style in einem Schritt, der sich rückgängig machen lässt. Hintergrundbild, Mauszeiger und Sounds bleiben.
- **Speichern**: ein Projekt an Ort und Stelle, ein Style fragt immer nach dem Dateinamen, damit kein Original überschrieben wird. Das Menü daneben speichert als Projektordner oder `.msstyles`.
- **Exportieren** (Cmd/Strg+E): Dialog für das Theme-Paket als Ordner oder ZIP, mit oder ohne Installer, mit Feldern für Hintergrundbild, Mauszeiger und Sounds.
- **Auf XP testen** (nur sichtbar, wenn ein xpctl-Ziel eingestellt ist): kopiert das Paket auf den XP-Rechner und wendet es an.

## Verhalten

- Rückgängig/Wiederholen für jede Änderung (Cmd/Strg+Z, Umschalt+Cmd/Strg+Z).
- Alles per Tastatur erreichbar, sichtbarer Fokusring in Akzentfarbe.
- Interaktive Elemente mit `user-select: none`, damit Doppelklicks nichts markieren.
- Texte: Deutsch Standard, Englisch umschaltbar, Ansprache immer "du". Kein hart kodierter Text in Komponenten.
- Leere und Fehlerzustände sind gestaltet (z. B. "Diese Datei ist kein Visual Style", mit Grund).

## App-Symbol

Ein Fensterrahmen aus gewebten Fäden: drei waagerechte und drei senkrechte Bänder in Violett und Blau, die sich abwechselnd über- und unterkreuzen, auf graphitfarbenem abgerundetem Quadrat. Als SVG im Repo (`app/icon.svg`), daraus die Plattform-Icons.
