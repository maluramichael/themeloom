# uxtheme.dll signature check: analysis and minimal patch (build 5512)

This document records the reverse-engineering trail for disabling the visual
style signature check in a specific Windows XP SP3 `uxtheme.dll`, without
using any third-party patcher. Everything here was derived from the file
itself plus the official Microsoft symbol server. No Microsoft binary data
is included beyond the small patch byte sequence and short disassembly
excerpts quoted for documentation purposes.

## 1. File identity

| Property | Value |
|---|---|
| File | `uxtheme.dll` (not stored in this repo, fixture only) |
| File version | 6.0.2900.5512 |
| Private build string | `xpsp.080413-2105` |
| File size | 218624 bytes |
| MD5 | `7a2cc3719b255e6b5d74396183b7715b` |
| SHA-256 | `2c4a2d5b42cffe42be72a652d1b0eed43d7eecf7ca3416660a3e0c539aa2ac34` |
| PE machine | 0x14C (i386) |
| Sections | `.text` (RVA 0x1000), `.data` (RVA 0x31000), `.rsrc` (RVA 0x32000), `.reloc` (RVA 0x36000) |
| Original PE checksum (header field) | `0x0004533D` (verified: recomputed from the file and matches the stored header value) |
| ImageBase used for the symbols below | `0x5AD70000` (the base the matching PDB and this build's addresses assume; the file itself is relocatable) |

## 2. Debug info and matching PDB

The PE debug directory contains one CodeView entry:

- Type: `RSDS` (PDB70)
- PDB name: `uxtheme.pdb`
- GUID: `E99E16308F094767B1F07FB5C3E5E246`
- Age: `2`

Symbol server path used: `uxtheme.pdb/E99E16308F094767B1F07FB5C3E5E2462/uxtheme.pdb`
(GUID with age appended, no dashes, per Microsoft's symbol-store convention).

Fetched successfully from `https://msdl.microsoft.com/download/symbols/` with
HTTP 200, 642048 bytes, a valid "MSVC program database ver 7.00" file. The
Microsoft symbol server still serves this particular XP-era PDB as of
2026-12-01. SHA-256 of the downloaded PDB:
`37011a2cab23436abb6f0057a1c9e1e84d66aab7bff49c6ec22378196592eddb`.
Stored outside any repo at
`~/development/projects/themeloom-fixtures/symbols/uxtheme.pdb`.

The PDB carries full public symbol names (mangled, demangled by the tooling
below), which is what made it possible to identify the functions by name
instead of guessing from raw disassembly.

## 3. Tooling used

- `python3` (system Homebrew build) with a short, self-written script to
  parse the PE header, section table, and debug directory by hand (struct
  unpacking only, no third-party package). Run with the DLL path passed as
  an argument, executed from `/tmp`, never from the fixtures directory, and
  the DLL itself was never executed.
- `radare2` 6.2.6 (already installed locally, not installed for this task).
  Used only for static disassembly and PDB symbol import (`idp`), no
  dynamic analysis, no execution of the target file.
- `llvm-objdump` (Xcode toolchain, already present) was available as a
  fallback disassembler but radare2's PDB symbol loading made it unnecessary
  for this task.
- No new package was installed for this task (no pip/uv/cargo install was
  needed), so there is no supply-chain check to report beyond "nothing new
  was added."

## 4. Call path from theme application to the signature check

Using the PDB symbols, the relevant function chain is:

```
_LoadTheme@28                              (exported ordinal 30, stdcall, called when a .theme
                                             file is applied, e.g. via the Display Properties /
                                             "Apply" control-panel path)
  -> CThemeServer::LoadTheme(...)          (0x5AD8A581)
       -> _CheckThemeSignature@4           (exported ordinal 29, 0x5AD89327, a 6-byte thunk:
                                             `jmp CheckThemeFileSignature`)
            -> CheckThemeFileSignature(LPCWSTR)   (0x5AD8A525)
                 -> CThemeSignature::Verify(LPCWSTR, bool)  (0x5AD8A697)
                      -> CryptAcquireContextW / CryptCreateHash / CryptHashData
                      -> CryptVerifySignatureW     (ADVAPI32, the actual crypto check)
```

This was confirmed by following cross-references (`axt` in radare2) from
each named PDB symbol to its caller, not assumed from naming alone:

- `axt @ CheckThemeFileSignature` -> caller is `fcn.5ad8a525`'s own call site
  inside `CThemeSignature::Verify`'s caller, i.e. `CheckThemeFileSignature`
  calls `Verify` at `0x5AD8A53E`.
- `axt @ CThemeSignature::Verify` shows the only caller is
  `CheckThemeFileSignature` at `0x5AD8A53E`.
- `axt @ _CheckThemeSignature@4` (ordinal 29) shows it is a tail-call thunk
  (`jmp`) landing inside `CheckThemeFileSignature`.
- `axt @ CThemeServer::LoadTheme` shows the only caller is the exported
  `_LoadTheme@28` thunk (ordinal 30).

A second, separate function, `CThemeServices::CheckThemeSignature` (exported
as ordinal 8, address `0x5AD9AED1`), was also found via the PDB. It does
**not** call `CryptVerifySignatureW` directly; instead it marshals the
request over an LPC port (`NtRequestWaitReplyPort`) to a separate server
(theme service process), i.e. it is a different, service-side check path
used by other theming surfaces. It was not pursued further because the
`_LoadTheme@28` path above is the one directly reachable inside this single
DLL and is sufficient to answer "does this specific .msstyles signature
check get enforced inside uxtheme.dll itself." Flag: **unverified** whether
the LPC-based `CThemeServices::CheckThemeSignature` path also needs patching
for every theme-application UI surface; this file alone does not show the
server side of that LPC call.

## 5. The check itself (disassembly)

`CheckThemeFileSignature` (file offset `0x19925`, RVA `0x1A525`, VA
`0x5AD8A525` under the PDB's assumed base), 8-byte prologue:

```
0x5AD8A525  8B FF        mov edi, edi      ; hot-patch NOP marker
0x5AD8A527  55           push ebp
0x5AD8A528  8B EC        mov ebp, esp
0x5AD8A52A  83 EC 1C     sub esp, 0x1C
0x5AD8A52D  56           push esi
0x5AD8A52E  8D 4D E4     lea ecx, [ebp-0x1C]
0x5AD8A531  E8 5B 03 00 00   call CThemeSignature::constructor
0x5AD8A536  6A 00        push 0
0x5AD8A538  FF 75 08     push dword [arg_8h]      ; the LPCWSTR path argument
0x5AD8A53B  8D 4D E4     lea ecx, [ebp-0x1C]
0x5AD8A53E  E8 54 01 00 00   call CThemeSignature::Verify   ; <-- the decision
0x5AD8A543  8D 4D E4     lea ecx, [ebp-0x1C]
0x5AD8A546  8B F0        mov esi, eax             ; esi = Verify's return value
0x5AD8A548  E8 AC F8 FF FF   call CThemeSignature::destructor
0x5AD8A54D  8B C6        mov eax, esi             ; eax = return value
0x5AD8A54F  5E           pop esi
0x5AD8A550  C9           leave
0x5AD8A551  C2 04 00     ret 4
```

`CThemeSignature::Verify` (`0x5AD8A697`), the function that actually matters,
ends with:

```
0x5AD8A737  6A 00                push 0                       ; hPubKey
0x5AD8A739  68 80 A7 D8 5A       push "Microsoft Visual Style Signature"
0x5AD8A73E  FF 77 08             push dword [edi+8]
0x5AD8A741  8D 85 7C FF FF FF    lea eax, [hHash]
0x5AD8A747  68 80 00 00 00       push 0x80
0x5AD8A74C  50                   push eax
0x5AD8A74D  FF 77 04             push dword [edi+4]
0x5AD8A750  FF 15 00 10 D7 5A    call CryptVerifySignatureW
0x5AD8A756  85 C0                test eax, eax
0x5AD8A758  0F 84 A0 96 00 00    je 0x5AD93DFE          ; CryptVerifySignatureW == FALSE -> failure path (GetLastError, builds HRESULT)
0x5AD8A75E  33 F6                xor esi, esi           ; CryptVerifySignatureW == TRUE  -> esi = 0 (S_OK)
                                                          ; falls through into the common return/cleanup block
```

The literal string `"Microsoft Visual Style Signature"` at `0x5AD8A780`
(`CThemeSignature::s_szDescription`) is the exact algorithm-description
string `CryptVerifySignatureW` is asked to verify against; its presence at
this address, together with the PDB symbol name, is independent
confirmation that this is the correct function and not a false positive
from name-matching alone.

Conclusion: `CThemeSignature::Verify` returns `0` (S_OK) only if
`CryptVerifySignatureW` succeeds (i.e. the `.msstyles`/theme file carries a
valid Microsoft signature over its embedded hash). Any failure path returns
a non-zero HRESULT-like value built from `GetLastError`.
`CheckThemeFileSignature` passes this value straight through to its caller,
and `CThemeServer::LoadTheme` (reached from the exported `_LoadTheme@28`)
rejects the theme if it is non-zero.

## 6. Minimal patch

Target: `CheckThemeFileSignature`, file offset `0x19925` (8 bytes), because
this is the single choke point reached from the public `_LoadTheme@28` API
and it is a clean function entry (no code elsewhere jumps into the middle
of these 8 bytes, confirmed by the single PDB-named entry point and no other
incoming code xrefs found besides the `_CheckThemeSignature@4` thunk).
Patching here, rather than inside `CThemeSignature::Verify`, avoids touching
the `CryptAcquireContextW`/`CryptCreateHash` resource-handling logic and
keeps the change to "always report success" with the smallest possible
diff. `Verify`'s own stack frame, SEH-ish `___security_cookie` check, and
cleanup path are left completely untouched, which is lower risk than
patching further down.

| | |
|---|---|
| File offset | `0x19925` |
| Length | 8 bytes |
| Original bytes | `8B FF 55 8B EC 83 EC 1C` |
| Disassembly (original) | `mov edi,edi; push ebp; mov ebp,esp; sub esp,0x1C` |
| New bytes | `B8 00 00 00 00 C2 04 00` |
| Disassembly (new) | `mov eax, 0; ret 4` |

This makes `CheckThemeFileSignature` unconditionally return `0` (`S_OK`,
"signature valid") without calling `CThemeSignature::Verify` at all, while
keeping the function's `stdcall` calling convention intact (`ret 4` pops the
one `LPCWSTR` argument, matching the original function's own `ret 4`). The
patch is exactly 8 bytes for 8 bytes, so no other offset in the file shifts,
and the `.reloc`/export/debug directories, which refer to other RVAs, stay
valid.

Side effects / risks:

- Every caller of `_LoadTheme@28`, and transitively anything that calls
  `CThemeServer::LoadTheme`, will accept **any** `.theme` file as validly
  signed, including corrupted or malicious ones. This is the intended
  effect for Themeloom's use case (loading self-made, unsigned
  `.msstyles`), but it is a blanket removal of that check process-wide for
  this DLL, not a per-file allowlist.
- `CThemeSignature::constructor`/`destructor` calls in
  `CheckThemeFileSignature`'s prologue/epilogue are bypassed entirely by the
  `ret 4` short-circuit (they are simply never reached), so no leaked
  handles or partially-constructed state result from this specific patch.
- The separate LPC-based `CThemeServices::CheckThemeSignature` (ordinal 8)
  path is **not** touched by this patch; **unverified** whether any UI
  surface relies on that path instead of `_LoadTheme@28` and would still
  reject an unsigned style.
- **Unverified**: whether `OpenThemeData`/`LoadThemeLibrary` (used when an
  application merely loads a `.msstyles` to render a window, as opposed to
  applying it as the active theme) call the signature check at all. The
  static call graph found no reference from `LoadThemeLibrary` to
  `CheckThemeFileSignature`/`Verify`, suggesting direct loading was already
  unchecked in this build; this patch is specifically about the
  apply/`LoadTheme` path.

## 7. PE checksum after the patch

Algorithm: the standard Microsoft PE checksum (the one `IMAGE_OPTIONAL_HEADER.CheckSum`
stores and `imagehlp`'s `CheckSumMappedFile`/`MapFileAndCheckSum` compute):
sum the file as an array of little-endian 16-bit words with the existing
checksum field itself treated as zero, folding any carry out of bit 16 back
into the low 16 bits after each addition and once more at the end, then add
the file's length in bytes to that 16-bit sum.

This was implemented from scratch (no `imagehlp`/pefile dependency) and
verified against the file's own stored checksum before trusting it:

- Recomputed checksum of the **unpatched** file: `0x0004533D`, which matches
  the value already stored in the PE header at that offset. This confirms
  the algorithm implementation is correct.
- Recomputed checksum after applying the 8-byte patch **in memory only**
  (the fixture file on disk was not modified for this analysis): `0x000455D4`.

This new value must be written into the PE header's `CheckSum` field
(`IMAGE_OPTIONAL_HEADER32.CheckSum`) when the patch is actually applied to a
real copy, otherwise Windows loader/WFP checksum validation will flag the
file as corrupt.

## 8. Windows File Protection (WFP) and replacing an in-use DLL on XP

**Observed on a real XP SP3 machine (2026-12-01):** the patched copy was put
into `system32\dllcache` and `system32\uxtheme.dll` was scheduled with
`MoveFileEx(MOVEFILE_DELAY_UNTIL_REBOOT | MOVEFILE_REPLACE_EXISTING)`. After
the reboot the pending entry and the staged source file were gone, but
`system32\uxtheme.dll` was untouched (still its 2008 creation time and the
original md5), and the System log held no WFP event. With
`HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\AllowProtectedRenames`
set to DWORD 1 before the reboot, the same rename went through and both
copies were patched. Session Manager evidently skips pending renames of
WFP-protected files unless that value is set. ReactOS's smss also reads the
value; no Microsoft documentation for it was found.

This section documents the generally known XP-era mechanism; the exact
restore-order wording and the full `SFCDisable` value table could not be
confirmed against a currently reachable official Microsoft source during
this session (the classic KB222193/KB222473 URLs returned 404, and the
`learn.microsoft.com` WFP pages that are still live only document the
`Winlogon` registry values `SFCDllCacheDir`, `SFCQuota`, `SFCScan`, not the
restore order or `SFCDisable`). Everything below is marked **unverified**
and should be treated as "this is how 2000s-era documentation and the
patcher community describe it," not as freshly confirmed from a live
Microsoft primary source.

- **unverified**: Windows File Protection (`winlogon.exe`'s WFP thread, with
  help from the kernel) monitors a fixed list of protected system files
  (driven by `sfc_os.dll`'s file list / catalogs). When a protected file is
  replaced or modified outside of a trusted installer (hotfix/service
  pack/Windows Update), WFP is documented to restore the original, and the
  commonly described source precedence is: `%windir%\system32\dllcache`
  first (a local cache of protected files, whose location is overridable
  via the `SFCDllCacheDir` registry value, confirmed live on
  `learn.microsoft.com`), then, if the cache copy is itself missing or
  invalid, the Service Pack source files (historically
  `C:\WINDOWS\ServicePackFiles\i386` after a service pack install), then
  finally the original installation source (`i386` on the install media or
  the path recorded in `SourcePath`/`ServicePackSourcePath`), possibly
  prompting for the CD.
- **unverified**: `SFCDisable` (under
  `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon`) is commonly
  documented with values `0` = WFP enabled (default), `1` = WFP disabled
  with a prompt to re-enable at next boot, `2` = WFP disabled until next
  boot only, and a special value `0xFFFFFF9D` used by some OEM/service
  tools to disable WFP without any prompt. These values come from
  community/KB-mirror sources seen during this session's web search, not
  from a page that is still live and official; treat as unverified.
- To replace a protected DLL that is already loaded by running processes
  (which `uxtheme.dll` almost always is), the standard documented Windows
  mechanism is:
  1. The target file cannot simply be overwritten (sharing violation while
     mapped), but on NTFS it can usually be **renamed** while in use
     (existing open handles keep referring to the renamed file by its file
     ID, not its name).
  2. Copy the patched file in under the original name.
  3. Schedule deletion of the renamed-away original with
     `MoveFileExW(oldName, NULL, MOVEFILE_DELAY_UNTIL_REBOOT)`, which writes
     an entry into
     `HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\PendingFileRenameOperations`,
     processed by `smss.exe` very early on the next boot, before most
     services (including WFP) are active.
  4. The same rename-then-replace-then-schedule sequence must be applied to
     `%windir%\system32\dllcache\uxtheme.dll` as well, not just the
     `system32` copy; otherwise the next WFP scan (background scan or an
     explicit `sfc /scannow`) detects the mismatch against the `dllcache`
     copy's hash and restores the unpatched file over the patched one,
     silently undoing the change. **unverified** exact trigger conditions
     for when WFP's background scan runs on XP SP3 vs. only running on
     explicit `sfc` invocation or file-change notification.
  5. Because `ServicePackFiles\i386` and the original install source are
     only consulted when `dllcache` itself is missing or also mismatched,
     patching both `system32\uxtheme.dll` and
     `system32\dllcache\uxtheme.dll` together is normally sufficient; the
     deeper fallback sources are not expected to be consulted unless the
     cache entry is removed entirely.

## 9. Cross-check against public descriptions

A web search for third-party descriptions of this exact patch for build
5512 (`5ad8a525`/`CheckThemeFileSignature`, the `xor eax,eax`/`ret 4` style
patch) did not surface a source with byte-exact offsets for this specific
build to compare against (results were general-purpose UxTheme patcher
download/forum pages, none of which publish raw offsets for 5512). This
patch is therefore derived solely from this session's own disassembly of
the fixture file and the official Microsoft PDB, with no independent
byte-level secondary source for this exact build. The function names
(`CThemeSignature::Verify`, `CheckThemeFileSignature`, `_CheckThemeSignature@4`)
and the general shape of the patch (force the signature-check wrapper to
return success) match how this family of patches is commonly described in
UxTheme-patcher community writeups, which is a plausibility check on the
approach, not a byte-level confirmation.

## 10. Summary of what is verified vs. not

Verified by direct inspection of the file and the official PDB in this
session:
- File identity (version, md5, sha256, PDB GUID/age/name).
- PDB download from the official Microsoft symbol server succeeded for
  this exact GUID/age.
- The call chain `_LoadTheme@28 -> CThemeServer::LoadTheme ->
  _CheckThemeSignature@4 -> CheckThemeFileSignature -> CThemeSignature::Verify
  -> CryptVerifySignatureW`, via cross-reference analysis, not naming alone.
- The exact original bytes at the patch offset and the PE checksum
  algorithm (self-recomputed value matches the file's own stored checksum).
- The patched bytes, patched disassembly, and the resulting checksum
  (computed in memory only; the fixture file was not modified on disk).

Not verified / explicitly flagged above:
- Whether the LPC-based `CThemeServices::CheckThemeSignature` path matters
  for any UI surface Themeloom will actually use.
- Whether `OpenThemeData`/direct `.msstyles` loading is unchecked by design
  in this build (inferred from absence of a call-graph edge, not proven
  negative).
- The precise WFP restore-order wording and the `SFCDisable` value table
  (no live official source found this session).
- No independent byte-level secondary source exists for this exact patch
  on build 5512.
