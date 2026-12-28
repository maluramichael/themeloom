# Themeloom

[![Support me on Ko-fi](https://malura.de/assets/badge/kofi.svg)](https://malura.de/go/kofi?ref=themeloom)
[![Check out my page](https://malura.de/assets/badge/malura.svg)](https://malura.de/go/site?ref=themeloom)
[![Join the Discord](https://malura.de/assets/badge/discord.svg)](https://malura.de/go/discord?ref=themeloom)

Themeloom is a desktop app for building your own Windows XP visual styles. It runs on macOS and Windows and produces everything a complete XP theme needs: the `.msstyles` file, the start menu and Explorer bar (`shellstyle.dll`), the `.theme` package with wallpaper, cursors and sounds, and the logon screen.

You can open an existing visual style and edit every part of it, shift its colors, or generate a new one from a handful of parameters. A live preview shows windows, the taskbar and the start menu while you work. The same core is available as a command line tool.

![The generator in the editor: a neon style drawn from color, gloss, corner radius and glow](docs/screenshots/08-generator.png)

## Status

Early, but the app covers the way from an empty start page to a theme you can install on XP:

- Open any XP visual style, including the signed ones from Microsoft, or a [project folder](#theme-projects-in-git). Save as either.
- Draw a new style from color, gloss, corner radius and glow, with a live preview. No style has to be open for that.
- Live preview of windows, taskbar, the open start menu and common controls, drawn from the style's own bitmaps. Click a part to select it.
- The [Explorer bar](#explorer-bar) as a scene of its own: click a part to see its rules, change its colors. Recoloring includes it.
- Inspector for every section: colors, margins, images, flags, with inherited values shown.
- Recolor the whole style with a hue wheel and presets, previewed live before you apply it.
- Replace or export single bitmaps, undo/redo.
- The [logon screen](#logon-screen) of your own XP as part of a project, on the command line.
- Export a [complete theme](#complete-themes) as a folder or ZIP, with wallpaper, cursors, sounds and an installer for XP.

| Inspector | Common controls | Bitmaps |
|---|---|---|
| ![Inspector with the close button selected](docs/screenshots/01-editor.png) | ![Buttons, checkboxes, scrollbars and tabs in every state](docs/screenshots/03-controls.png) | ![Start button bitmap at pixel level](docs/screenshots/04-bitmap.png) |

| Start page | Recoloring | Export |
|---|---|---|
| ![Start page with the generator](docs/screenshots/09-start.png) | ![Recoloring a style with the hue wheel](docs/screenshots/02-recolor.png) | ![Export dialog with wallpaper, cursors, sounds and format](docs/screenshots/10-export.png) |

A style recolored to violet, running on a real Windows XP SP3 machine:

![Explorer window and taskbar on Windows XP with the recolored style](docs/screenshots/06-xp-violet.png)

The [command line tool](#building) does the same without a window.

Not there yet: a preview and an editor for the logon screen. Desktop icons and the screen saver of a theme can only be set in the project folder, not in the app.

## Theme projects in git

`unpack` turns a visual style into a folder of text and PNG files, `build` turns the folder back into a style:

```sh
themeloom unpack Some.msstyles mytheme
themeloom build mytheme MyTheme.msstyles
```

| Path | Content |
|---|---|
| `theme.toml` | name, version, color schemes, sizes, string table, color depth of every bitmap |
| `ini/*.ini` | colors, margins and image references per scheme and size, as UTF-8 |
| `bitmaps/*.png` | every image, indexed, RGB or RGBA like the bitmap in the style |
| `resources/` | anything Themeloom does not interpret, byte for byte (only if there is any) |
| `logonui/` | the [logon screen](#logon-screen), if the project has one |
| `desktop/` | wallpaper, cursors, sounds, icons and screen saver, see [Complete themes](#complete-themes) |
| `shellstyle/<Scheme>/` | the Explorer bar of a color scheme: `shellstyle.toml`, layout and colors in `uifile/*.txt`, its own `bitmaps/` and `resources/` |

Nothing gets lost on the way: unpack and build give the same images, properties and strings again, only the file's version strings are written anew. PNGs may be saved in any color type, `build` converts them back to the depth in `theme.toml` and refuses transparency where the style has no alpha channel. To add an image, put it into `bitmaps/` and name it in an INI file.

`info`, `recolor`, `compose`, `preview` and `extract` also take a project folder. `recolor` and `compose` can save into one, and only touch the files that change:

```sh
themeloom recolor mytheme mytheme --hue 275
```

A project unpacked from a Microsoft style contains Microsoft's artwork, so keep it private.

## Explorer bar

The task pane at the left of XP's Explorer is not part of the `.msstyles` file. Each color scheme has its own `shellstyle.dll` in a `Shell` folder next to the style:

```
Luna.msstyles
Shell/NormalColor/shellstyle.dll
```

If that folder is there, every command that reads the style reads the Explorer bar too, and the output gets a `Shell` folder of its own. `recolor` changes both with the same settings. Since a `Shell` folder can only belong to one style, write the output to a folder without another `.msstyles` file: otherwise only the style is written, and Themeloom says so.

```sh
themeloom recolor Luna/Luna.msstyles Violet/Violet.msstyles --hue 275
themeloom preview Violet/Violet.msstyles pane.png --scene explorerbar
```

`preview --scene explorerbar` also takes a `shellstyle.dll` directly.

## Logon screen

XP's welcome screen with the user pictures is a program, `logonui.exe`. Themeloom can put its images, colors, layout and texts into a project. Because the program is Microsoft's, you need the file from your own XP (`C:\WINDOWS\system32\logonui.exe`):

```sh
themeloom logon mytheme logonui.exe
```

The project then has a folder `logonui/` with `uifile/1000.txt` (rules and layout), `bitmaps/` and the texts in `logonui.toml`. `recolor` changes it together with the first color scheme, `build` writes a `logonui.exe` next to the style, and `export` puts it into the theme. The app keeps and recolors the logon screen of a project, but cannot show it yet.

Nothing in `system32` is replaced. An exported theme brings `logon.cmd`, which points the registry value `UIHost` to the copy and back again; the installer asks before it does that. This was worked out from the code of XP SP3 and has not been tried on a real machine yet: [docs/logonui.md](docs/logonui.md).

A project or theme with a logon screen contains Microsoft's program, so keep it to yourself.

## Complete themes

A visual style only covers windows and controls. Wallpaper, cursors, sounds, desktop icons and the screen saver go into the folder `desktop/` of a project, and `theme.toml` says what they are for. Everything in this table is optional:

```toml
[desktop]
wallpaper = "hills.jpg"          # .bmp or .jpg
wallpaper_position = "stretch"   # or "center", "tile"
screen_saver = "stars.scr"

[desktop.cursors]                # .cur or .ani
Arrow = "arrow.cur"
Wait = "busy.ani"

[desktop.sounds]                 # .wav, by event name in the registry
SystemStart = "hello.wav"
"Explorer/EmptyRecycleBin" = "crumple.wav"

[desktop.icons]                  # .ico
my_computer = "computer.ico"
recycle_bin_full = "full.ico"
recycle_bin_empty = "empty.ico"
```

The other cursors are `Help`, `AppStarting`, `NWPen`, `No`, `SizeNS`, `SizeWE`, `Crosshair`, `IBeam`, `SizeNWSE`, `SizeNESW`, `SizeAll`, `UpArrow` and `Hand`, the other icons `my_documents` and `network_places`.

```sh
themeloom export mytheme MyTheme.zip   # or a new folder
```

The result has the layout of `C:\WINDOWS\Resources\Themes`, plus an installer:

```
MyTheme.theme
MyTheme/MyTheme.msstyles
MyTheme/Shell/NormalColor/shellstyle.dll
MyTheme/Wallpaper, Cursors, Sounds, Icons, ScreenSaver
MyTheme/logonui.exe, logon.cmd
MyTheme/MyTheme.inf, uninstall.cmd
install.cmd
README.txt
```

**Export** in the app writes the same files and can leave out the installer. On XP, unpack the ZIP and start `install.cmd` as an administrator. It copies the files, adds an entry to Add or Remove Programs and opens the theme in Display Properties. The installer is plain text and leaves `uxtheme.dll` alone, so [XP has to be prepared once](#using-the-result-on-xp). The same version of Themeloom always writes the same ZIP for the same project, byte for byte.

## Generating a style

The generator draws a complete style from a few parameters, without a base style. In the app it is on the start page and, for an open style, behind **Generator**. On the command line `generate` does it. The result is a project folder you can go on editing:

```sh
themeloom generate mytheme --color "#c02040" --gloss 0.6 --radius 5 --glow 0.2 --dark
themeloom build mytheme MyTheme.msstyles
```

| Option | Meaning |
|---|---|
| `--preset` | look to start from: `glass` (default), `flat` or `neon`; the other options change it |
| `--color` | main color, everything else is derived from it |
| `--gloss` | shine of the surfaces, 0 (flat) to 1 (glass) |
| `--radius` | corner radius of windows in pixels, 0 to 12 |
| `--glow` | light around active parts, 0 to 1 |
| `--dark`, `--light` | light text on dark windows, or the other way round |
| `--name` | name of the style, otherwise the name of the folder |

It covers windows, taskbar, start menu and all common controls in XP's three font sizes, and the [Explorer bar](#explorer-bar) with the category view of the Control Panel. Text keeps a contrast of at least 4.5:1 whatever the color. The same parameters always give the same files. Generated styles have not been tried on a real XP machine so far.

## Building on another style

`compose` takes a base style, optionally shifts its hue, then swaps in your own bitmaps (PNG files named after the resource, at the original size) and sets INI values in every size of a color scheme. [themes/neonloom](themes/neonloom) is a full example: a Python script draws new window chrome, round caption buttons, a slanted start button, taskbar, tray and a dark start menu on top of Royale.

```sh
themeloom extract Royale.msstyles /tmp/royale
uv run --with 'pillow>=13' themes/neonloom/generate.py /tmp/royale /tmp/neon
themeloom compose Royale.msstyles Neonloom.msstyles --scheme NormalColor --hue 285 \
    --bitmaps /tmp/neon --ini themes/neonloom/neonloom.ini --name Neonloom --scheme-name Neon
```

Neonloom is also ready to download, with screenshots from a real XP machine: [themes/neonloom](themes/neonloom).

![Neonloom: dark neon window frames with round caption buttons and a slanted start button](docs/screenshots/07-neonloom.png)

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

Some tests run against real Windows XP files. Those belong to Microsoft and are not in this repository, so `cargo test` lists these tests as ignored. If you have the files, put them in a folder `themeloom-fixtures` next to the repository, or point `THEMELOOM_FIXTURES` at them, and run everything:

```sh
THEMELOOM_FIXTURES=/path/to/files cargo test --workspace -- --include-ignored
```

A missing file then fails its test. Needed: `luna.msstyles`, `RoyalNoir.msstyles`, `luna-normalcolor-shellstyle.dll`, `logonui-5512.exe` and `uxtheme-5512.dll` (the last two from XP SP3, build 5512).

GitHub Actions runs the tests on macOS and Windows for every change and keeps the desktop builds of each run as artifacts for 14 days. They are not signed with a certificate, so both systems warn on the first start.

The command line tool:

```sh
cargo run --release -p themeloom-cli -- info Some.msstyles
cargo run --release -p themeloom-cli -- recolor In.msstyles Out.msstyles --hue 275 --name "My Style"
cargo run --release -p themeloom-cli -- preview Out.msstyles preview.png
```

For working on the UI in a regular browser, `npm run devserver` starts the backend over HTTP on port 5175 and `npm run dev` serves the frontend.

Bugs, questions, ideas: come to the [Discord](https://malura.de/go/discord?ref=themeloom).

## Built with Themeloom

- [msstyles-studio](https://github.com/ycrrongos/msstyles-studio) by ycrrongos: a visual editor for Windows 10 and 11 themes. Its PE resource reader is ported from `themeloom-pe`.

Built something with this? Open an issue and I will add it.

## License

MIT, see [LICENSE](LICENSE).
