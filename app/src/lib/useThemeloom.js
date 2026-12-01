import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { call } from "./api";
import { baseName, confirmDialog, pickImage, pickImageSave, pickSave, pickStyle, recentFiles, rememberFile } from "./files";

let toastId = 0;

/** All document state and actions of the app in one place. */
export function useThemeloom() {
  const { t } = useTranslation();
  const [summary, setSummary] = useState(null);
  const [scheme, setScheme] = useState("");
  const [size, setSize] = useState("");
  const [scene, setScene] = useState("desktop");
  const [selection, setSelection] = useState(null); // { section, state }
  const [bitmap, setBitmap] = useState(null); // resource name
  const [recolorOpen, setRecolorOpen] = useState(false);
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

  const openPath = useCallback(
    async (path) => {
      if (!path) return;
      if (!(await confirmDiscard())) return;
      setBusy(true);
      const s = await run("open", { path }, t("errors.open"));
      setBusy(false);
      if (s?.open) {
        setRecent(rememberFile(path));
        setSelection(null);
        setBitmap(null);
        setRecolorOpen(false);
        setScene("desktop");
      }
    },
    [confirmDiscard, run, t],
  );

  const openDialog = useCallback(async () => {
    const p = await pickStyle(t("welcome.title"));
    if (p) openPath(p);
  }, [openPath, t]);

  const close = useCallback(async () => {
    if (!(await confirmDiscard())) return;
    await run("close");
    setSelection(null);
    setBitmap(null);
    setRecolorOpen(false);
  }, [confirmDiscard, run]);

  const undo = useCallback(() => run("undo"), [run]);
  const redo = useCallback(() => run("redo"), [run]);

  const save = useCallback(async () => {
    const s = summaryRef.current;
    if (!s?.open) return;
    const suggested = (s.name || "Theme").replace(/[\\/:*?"<>|]+/g, "") + ".msstyles";
    const dir = s.path ? s.path.replace(/[\\/][^\\/]*$/, "") : "";
    const path = await pickSave(t("save.title"), dir ? `${dir}/${suggested}` : suggested);
    if (!path) return;
    if (s.previewing) await call("commit_preview").catch(() => {});
    const res = await run("save", { path });
    if (res) {
      setRecent(rememberFile(path));
      toast("ok", t("save.done", { file: baseName(path) }), t("save.unsignedHint"));
    }
  }, [run, t, toast]);

  const setValue = useCallback(
    (section, key, value, { allSizes = false } = {}) =>
      run("set_value", { scheme, size, section, key, value, allSizes }),
    [run, scheme, size],
  );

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
    recolorOpen,
    setRecolorOpen,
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
    close,
    undo,
    redo,
    save,
    setValue,
    setNames,
    previewRecolor,
    commitPreview,
    cancelPreview,
    replaceBitmap,
    exportBitmap,
  };
}
