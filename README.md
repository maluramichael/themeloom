# Themeloom

[![Support me on Ko-fi](https://malura.de/assets/badge/kofi.svg)](https://malura.de/go/kofi?ref=themeloom)
[![Check out my page](https://malura.de/assets/badge/malura.svg)](https://malura.de/go/site?ref=themeloom)

Themeloom is a desktop app for building your own Windows XP visual styles. It runs on macOS and Windows and produces everything a complete XP theme needs: the `.msstyles` file, the start menu and Explorer bar (`shellstyle.dll`), the `.theme` package with wallpaper, cursors and sounds, and the logon screen.

You can open an existing visual style and edit every part of it, shift its colors, or generate a new one from a handful of parameters. A live preview shows windows, the taskbar and the start menu while you work. The same core is available as a command line tool.

![Recoloring Royale to violet with a live preview](docs/screenshots/02-recolor.png)

## Status

Early, but the editor works for `.msstyles` files:

- Open any XP visual style, including the signed ones from Microsoft.
- Live preview of windows, taskbar and common controls, drawn from the style's own bitmaps. Click a part to select it.
- Inspector for every section: colors, margins, images, flags, with inherited values shown.
- Recolor the whole style with a hue wheel and presets, previewed live before you apply it.
- Replace or export single bitmaps, undo/redo, save as a new file.

| Inspector | Common controls | Bitmaps |
|---|---|---|
| ![Inspector with the close button selected](docs/screenshots/01-editor.png) | ![Buttons, checkboxes, scrollbars and tabs in every state](docs/screenshots/03-controls.png) | ![Start button bitmap at pixel level](docs/screenshots/04-bitmap.png) |

The violet result running on a real Windows XP SP3 machine:

![Explorer window and taskbar on Windows XP with the recolored style](docs/screenshots/06-xp-violet.png)

Not there yet: start menu preview, `shellstyle.dll`, `.theme` packages, logon screen, generator.

## Using the result on XP

Saved styles are unsigned. Stock Windows XP only loads visual styles signed by Microsoft, so `uxtheme.dll` has to be patched first. Themeloom does that on a copy: **Prepare XP** in the app (or `themeloom patch-uxtheme in.dll out.dll`) recognises the DLL, refuses anything it has not been verified against (currently 6.0.2900.5512, XP SP3) and writes a patched copy with a correct PE checksum. How the patch was derived: [docs/uxtheme-patch.md](docs/uxtheme-patch.md).

Getting the copy onto XP: put it into `system32\dllcache` first, then replace `system32\uxtheme.dll` at boot. A delayed `MoveFileEx` only works on this protected file if `AllowProtectedRenames` (DWORD 1) is set under `HKLM\SYSTEM\CurrentControlSet\Control\Session Manager`.

## Building

You need Rust (stable) and Node.js.

```sh
cd app
npm ci
npx tauri dev        # desktop app
npm test             # frontend tests
cargo test --workspace
```

The command line tool:

```sh
cargo run --release -p themeloom-cli -- info Some.msstyles
cargo run --release -p themeloom-cli -- recolor In.msstyles Out.msstyles --hue 275 --name "My Style"
cargo run --release -p themeloom-cli -- preview Out.msstyles preview.png
```

For working on the UI in a regular browser, `npm run devserver` starts the backend over HTTP on port 5175 and `npm run dev` serves the frontend.

## License

MIT, see [LICENSE](LICENSE).
