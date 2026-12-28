# The logon screen of Windows XP

XP's welcome screen, the one with the user pictures, is a program of its own: `logonui.exe`. This page says how XP finds it, why Themeloom writes a changed copy instead of replacing the file, and what is inside. Everything here was read from the files of XP SP3 (build 5512). It has not been tried on a real XP machine yet.

## Which program XP starts

`msgina.dll` reads the registry value `UIHost`:

```
HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon
UIHost = logonui.exe        (REG_EXPAND_SZ, set by shgina.dll during setup)
```

| Question | Answer from the disassembly |
|---|---|
| Allowed types | `REG_SZ` and `REG_EXPAND_SZ`, anything else counts as invalid |
| Path | up to 260 characters, variables such as `%SystemRoot%` are expanded |
| Second place | `UIHost` in `HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\policies\system` is read afterwards and wins |
| How it is started | ` /status` (or ` /shutdown`, ` /wait`) is put behind the value, and the result goes to `CreateProcessAsUserW` as the command line, without a separate program name |
| Program cannot be started | the logon host is dropped, and the code goes on without the welcome screen, to the classic logon dialog |

Two things follow from that:

- A copy in any folder works. `logonui.exe` in `system32` does not have to change, so Windows File Protection is not involved.
- A path with spaces has to be in quotes inside the value. Otherwise `C:\WINDOWS\Resources\Themes\My Theme\logonui.exe /status` would first be tried as `C:\WINDOWS\Resources\Themes\My.exe`.

`logon.cmd` in an exported theme sets the value to

```
"%SystemRoot%\Resources\Themes\<Theme>\logonui.exe"
```

and back to `logonui.exe`. It refuses to do anything on other versions of Windows, and `uninstall.cmd` switches back before it removes the files.

The welcome screen has to be on in the User Accounts control panel. Computers in a domain always use the classic dialog.

## What is in the file

Three sections: `.text`, `.data` and `.rsrc`. The resources come last, so they can grow without moving code. `replace_resources` in `themeloom-pe` writes a new `.rsrc`, adjusts the sizes in the headers and the checksum, and leaves code and data byte for byte.

| Resource | Content |
|---|---|
| `UIFILE/1000` | rules in `<style>` blocks as in `shellstyle.dll`, then the element tree: `<logonframe>`, `<logonaccount>` for a user, the password panel |
| `BITMAP/100` | light behind the logo |
| `BITMAP/102` | password field |
| `BITMAP/103`, `104` | button that logs on, normal and focused |
| `BITMAP/105`, `106` | button for the password hint, normal and focused |
| `BITMAP/107`, `108` | turn off, undock |
| `BITMAP/109` to `111` | scroll bar of the user list |
| `BITMAP/112` | background of the selected user |
| `BITMAP/113`, `119` | picture frame, normal and lit, with alpha |
| `BITMAP/114` | picture of a user who has none |
| `BITMAP/123`, `127` | logo |
| `BITMAP/124` to `126` | dividing lines in the middle, at the top and at the bottom |
| `BITMAP/121`, `122` | not used by the `UIFILE` |
| `STRING` | texts, font names and sizes in points |

The German and the English file have the same `UIFILE`; they differ in the texts and the language id.

Element names, `atom()` ids and resource numbers are how the program finds its parts. They have to stay, everything else may change.

## Whose file it is

The code in `logonui.exe` belongs to Microsoft. Themeloom does not come with the file, you take the one of your own XP. A project folder with a logon screen contains the program, and so does an exported theme: that is fine for your own machines, but think twice before you publish it.

Take the file from the same service pack the theme is meant for. The program talks to `msgina.dll`, and only SP3 was looked at.
