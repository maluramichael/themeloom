import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { call } from "./api";
import {
  baseName,
  confirmDialog,
  folderOf,
  pickDesktopFile,
  pickImage,
  pickImageSave,
  pickProject,
  pickSave,
  pickStyle,
  pickTarget,
  recentFiles,
  rememberFile,
  ZIP_FILTER,
} from "./files";

let toastId = 0;

/** File name for a document, without characters Windows refuses. */
const fileNameOf = (s) => (s.name || "").replace(/[\\/:*?"<>|]+/g, "").trim() || "Theme";

/** All document state and actions of the app in one place. */
export function useThemeloom() {
  const { t } = useTranslation();
  const [summary, setSummary] = useState(null);
  const [scheme, setScheme] = useState("");
  const [size, setSize] = useState("");
  const [scene, setScene] = useState("desktop");
  const [selection, setSelection] = useState(null); // { section, state }
  const [bitmap, setBitmap] = useState(null); // resource name
  const [drawer, setDrawer] = useState(null); // "recolor" or "generate"
  const [exportOpen, setExportOpen] = useState(false);
  const [looks, setLooks] = useState(null);
  const [look, setLook] = useState(null); // settings of the generator
  const [xpOpen, setXpOpen] = useState(false);
  const [toasts, setToasts] = useState([]);
  const [recent, setRecent] = useState(recentFiles);
  const [busy, setBusy] = useState(false);
  const summaryRef = useRef(null);
  summaryRef.current = summary;

  const toast = useCallback((kind, text, detail) => {
    const id = ++toastId;
    setToasts((l) => [...l.slice(-3), { id, kind, text, detail }]);
    setTimeout(() => setToasts((l) => l.filter((x) => x.id !== id)), kind === "error" ? 9000 : 4500);
  }, []);

  const dismissToast = useCallback((id) => setToasts((l) => l.filter((x) => x.id !== id)), []);

  const fail = useCallback(
    (title, e) => {
      const msg = String(e?.message || e);
      const offline = /Failed to fetch|NetworkError|HTTP 5/.test(msg);
      toast("error", title, offline ? t("errors.backend") : msg);
    },
    [t, toast],
  );

  /** Runs a command that returns a summary and stores it. */
  const run = useCallback(
    async (cmd, args, title = t("errors.generic")) => {
      try {
        const s = await call(cmd, args);
        if (s && typeof s === "object" && "revision" in s && "open" in s) setSummary(s);
        return s;
      } catch (e) {
        fail(title, e);
        return null;
      }
    },
    [fail, t],
  );

  // Initial state (the backend may already have a document after a reload).
  useEffect(() => {
    call("summary")
      .then(setSummary)
      .catch((e) => {
        setSummary({ open: false });
        fail(t("errors.generic"), e);
      });
    call("looks")
      .then((l) => {
        setLooks(l);
        setLook((old) => old || l?.presets[0].look || null);
      })
      // Without a backend the summary has already said so.
      .catch(() => {});
  }, [fail, t]);

  // Keep scheme/size valid for the open document.
  useEffect(() => {
    if (!summary?.open) return;
    if (!summary.schemes.some((s) => s.id === scheme)) setScheme(summary.schemes[0]?.id || "");
    if (!summary.sizes.some((s) => s.id === size)) setSize(summary.sizes[0]?.id || "");
  }, [summary, scheme, size]);

  /** True if there is nothing to lose or the user agreed to discard it. */
  const confirmDiscard = useCallback(async () => {
    const s = summaryRef.current;
    if (!s?.open || !s.dirty) return true;
    return confirmDialog(
      t("confirm.discardTitle"),
      t("confirm.discardBody", { name: s.name || s.fileName }),
      t("confirm.discardOk"),
      t("confirm.discardCancel"),
    );
  }, [t]);

  const showNew = useCallback(() => {
    setSelection(null);
    setBitmap(null);
    setDrawer(null);
    setScene("desktop");
  }, []);

  const openPath = useCallback(
    async (path) => {
      if (!path) return;
      if (!(await confirmDiscard())) return;
      setBusy(true);
      const s = await run("open", { path }, t("errors.open"));
      setBusy(false);
      if (s?.open) {
        // The backend's path: a theme.toml stands for its folder.
        setRecent(rememberFile(s.path || path));
        showNew();
      }
    },
    [confirmDiscard, run, showNew, t],
  );

  /** Draws a new style with the settings of the generator. */
  const generate = useCallback(
    async (name) => {
      if (!(await confirmDiscard())) return;
      setBusy(true);
      const s = await run("generate", { name, look });
      setBusy(false);
      if (s?.open) showNew();
    },
    [confirmDiscard, look, run, showNew],
  );

  const openDialog = useCallback(async () => {
    const p = await pickStyle(t("welcome.title"));
    if (p) await openPath(p);
  }, [openPath, t]);

  const openProjectDialog = useCallback(async () => {
    const p = await pickProject(t("welcome.projectTitle"));
    if (p) await openPath(p);
  }, [openPath, t]);

  const close = useCallback(async () => {
    if (!(await confirmDiscard())) return;
    await run("close");
    showNew();
  }, [confirmDiscard, run, showNew]);

  const undo = useCallback(() => run("undo"), [run]);
  const redo = useCallback(() => run("redo"), [run]);

  /** Only what is applied can be written, so an open preview counts as applied. */
  const applyPreview = useCallback(async () => {
    if (summaryRef.current?.previewing) await run("commit_preview");
  }, [run]);

  const writeProject = useCallback(
    async (path) => {
      await applyPreview();
      const s = await run("save_project", { path }, t("errors.save"));
      if (!s) return;
      setRecent(rememberFile(path));
      toast("ok", t("save.done", { file: baseName(path) }));
    },
    [applyPreview, run, t, toast],
  );

  const saveProject = useCallback(async () => {
    const s = summaryRef.current;
    if (!s?.open) return;
    const path = await pickTarget(t("save.projectTitle"), folderOf(s.path) + fileNameOf(s));
    if (path) await writeProject(path);
  }, [t, writeProject]);

  const saveStyle = useCallback(async () => {
    const s = summaryRef.current;
    if (!s?.open) return;
    const path = await pickSave(t("save.title"), `${folderOf(s.path)}${fileNameOf(s)}.msstyles`);
    if (!path) return;
    await applyPreview();
    try {
      const res = await call("save_style", { path });
      setSummary(res.summary);
      // A copy can be opened later just as well.
      setRecent(rememberFile(path));
      toast("ok", t("save.done", { file: baseName(path) }), t("save.unsignedHint"));
      if (res.withoutExplorerBar) toast("error", t("save.withoutExplorerBar"), t("save.withoutExplorerBarHint"));
      if (res.withoutDesktop && !res.copy) toast("error", t("save.withoutDesktop"), t("save.withoutDesktopHint"));
    } catch (e) {
      fail(t("errors.save"), e);
    }
  }, [applyPreview, fail, t, toast]);

  /** A project is saved where it is. A style always asks for a file name, so
   * nobody overwrites an original by accident. */
  const save = useCallback(async () => {
    const s = summaryRef.current;
    if (!s?.open) return;
    if (s.kind !== "project") await saveStyle();
    else if (s.path) await writeProject(s.path);
    else await saveProject();
  }, [saveProject, saveStyle, writeProject]);

  const openExport = useCallback(() => setExportOpen(true), []);
  const closeExport = useCallback(() => setExportOpen(false), []);

  const setDesktop = useCallback((args) => run("set_desktop", args), [run]);
  const pickDesktop = useCallback(
    async (slot, key) => {
      const path = await pickDesktopFile(t(`export.pick.${slot}`), slot);
      if (path) await setDesktop({ slot, key, path });
    },
    [setDesktop, t],
  );

  const exportTheme = useCallback(
    async ({ zip, installer }) => {
      const s = summaryRef.current;
      const target = folderOf(s.path) + fileNameOf(s) + (zip ? ".zip" : ` ${t("export.folderSuffix")}`);
      const picked = await pickTarget(t(zip ? "export.zipTitle" : "export.folderTitle"), target, zip ? [ZIP_FILTER] : []);
      if (!picked) return;
      // The ending decides what gets written.
      const path = zip && !/\.zip$/i.test(picked) ? `${picked}.zip` : picked;
      await applyPreview();
      setBusy(true);
      try {
        await call("export_theme", { path, installer });
        setExportOpen(false);
        toast("ok", t("export.done", { file: baseName(path) }), t(installer ? "export.doneInstaller" : "export.doneByHand"));
      } catch (e) {
        fail(t("export.failed"), e);
      } finally {
        setBusy(false);
      }
    },
    [applyPreview, fail, t, toast],
  );

  const setValue = useCallback(
    (section, key, value, { allSizes = false } = {}) =>
      run("set_value", { scheme, size, section, key, value, allSizes }),
    [run, scheme, size],
  );

  const setExplorerValue = useCallback((args) => run("set_explorer_value", { scheme, ...args }), [run, scheme]);

  const setNames = useCallback((args) => run("set_names", args), [run]);

  /** Live recolor preview; resolves to the stats or null on error. */
  const previewRecolor = useCallback(
    async (args) => {
      try {
        const res = await call("preview_recolor", { scheme, ...args });
        setSummary(res.summary);
        return res;
      } catch (e) {
        fail(t("errors.generic"), e);
        return null;
      }
    },
    [fail, scheme, t],
  );
  const previewLook = useCallback((l) => run("preview_generate", { look: l }), [run]);
  const commitPreview = useCallback(() => run("commit_preview"), [run]);
  const cancelPreview = useCallback(() => run("cancel_preview"), [run]);

  const replaceBitmap = useCallback(
    async (name) => {
      const path = await pickImage(t("bitmap.replaceTitle"));
      if (path) await run("replace_bitmap", { name, path });
    },
    [run, t],
  );

  const exportBitmap = useCallback(
    async (name) => {
      const path = await pickImageSave(t("bitmap.exportTitle"), `${name.toLowerCase()}.png`);
      if (!path) return;
      try {
        await call("export_bitmap", { name, path });
        toast("ok", t("save.done", { file: baseName(path) }));
      } catch (e) {
        fail(t("errors.generic"), e);
      }
    },
    [fail, t, toast],
  );

  const select = useCallback((sel) => {
    setSelection(sel);
    if (sel) setBitmap(null);
  }, []);

  const selectBitmap = useCallback((name) => {
    setBitmap(name);
    if (name) setScene("bitmap");
  }, []);

  return {
    summary,
    scheme,
    setScheme,
    size,
    setSize,
    scene,
    setScene,
    selection,
    select,
    bitmap,
    selectBitmap,
    drawer,
    setDrawer,
    looks,
    look,
    setLook,
    generate,
    previewLook,
    exportOpen,
    openExport,
    closeExport,
    exportTheme,
    setDesktop,
    pickDesktop,
    xpOpen,
    setXpOpen,
    toasts,
    toast,
    dismissToast,
    fail,
    recent,
    busy,
    confirmDiscard,
    run,
    openPath,
    openDialog,
    openProjectDialog,
    close,
    undo,
    redo,
    save,
    saveStyle,
    saveProject,
    setValue,
    setExplorerValue,
    setNames,
    previewRecolor,
    commitPreview,
    cancelPreview,
    replaceBitmap,
    exportBitmap,
  };
}
