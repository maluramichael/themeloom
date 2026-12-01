# Themeloom

[![Support me on Ko-fi](https://malura.de/assets/badge/kofi.svg)](https://malura.de/go/kofi?ref=themeloom)
[![Check out my page](https://malura.de/assets/badge/malura.svg)](https://malura.de/go/site?ref=themeloom)

Themeloom is a desktop app for building your own Windows XP visual styles. It runs on macOS and Windows and produces everything a complete XP theme needs: the `.msstyles` file, the start menu and Explorer bar (`shellstyle.dll`), the `.theme` package with wallpaper, cursors and sounds, and the logon screen.

You can open an existing visual style and edit every part of it, shift its colors, or generate a new one from a handful of parameters. A live preview shows windows, the taskbar and the start menu while you work. The same core is available as a command line tool.

## Status

Early, but the editor works for `.msstyles` files:

- Open any XP visual style, including the signed ones from Microsoft.
- Live preview of windows, taskbar and common controls, drawn from the style's own bitmaps. Click a part to select it.
- Inspector for every section: colors, margins, images, flags, with inherited values shown.
- Recolor the whole style with a hue wheel and presets, previewed live before you apply it.
- Replace or export single bitmaps, undo/redo, save as a new file.

Not there yet: start menu preview, `shellstyle.dll`, `.theme` packages, logon screen, generator.

## Using the result on XP

Saved styles are unsigned. Stock Windows XP only loads visual styles signed by Microsoft, so `uxtheme.dll` has to be patched before XP accepts them. Themeloom does not do that for you.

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
