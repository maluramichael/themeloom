# Neonloom

A neon synthwave visual style for Windows XP, built with Themeloom on top of Royale. Window frames, caption buttons, start button, taskbar, tray and start menu are drawn from scratch; the remaining controls are Royale recolored to violet.

![Neonloom on Windows XP SP3 with the start menu open](screenshots/start-menu.png)

| | |
|---|---|
| ![Active caption with round neon buttons](screenshots/detail-caption.png) | ![Start menu and slanted start button](screenshots/detail-start.png) |
| ![Display Properties dialog with the Neon color scheme](screenshots/detail-dialog.png) | ![Explorer windows and taskbar](screenshots/desktop.png) |

## Download

[Neonloom.msstyles](https://github.com/maluramichael/themeloom/raw/master/themes/neonloom/Neonloom.msstyles) (2.6 MB, Windows XP SP3)

## Install

1. The style is unsigned, so XP needs a patched `uxtheme.dll` first. Themeloom writes one for you (**Prepare XP** in the app, or `themeloom patch-uxtheme`), see the [main README](../../README.md#using-the-result-on-xp).
2. Copy `Neonloom.msstyles` to `C:\WINDOWS\Resources\Themes\Neonloom\`.
3. Double-click it. Display Properties opens on the Appearance tab with the color scheme **Neon**. Click OK.

The file also carries Royale Noir's original "Royale Noir" scheme; pick **Neon** for the neon look.

## Build it yourself

`generate.py` draws the new bitmaps, `neonloom.ini` holds the colors. You need a copy of Royale Noir:

```sh
themeloom extract RoyalNoir.msstyles /tmp/royale
uv run --with 'pillow>=13' generate.py /tmp/royale /tmp/neon
themeloom compose RoyalNoir.msstyles Neonloom.msstyles --hue 285 \
    --bitmaps /tmp/neon --ini neonloom.ini --name Neonloom --scheme-name Neon
```
