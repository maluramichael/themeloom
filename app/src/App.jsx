import { useCallback, useEffect } from "react";
import { inTauri } from "./lib/api";
import { SCENES } from "./lib/parts";
import { useThemeloom } from "./lib/useThemeloom";
import TopBar from "./components/TopBar";
import Welcome from "./components/Welcome";
import Sidebar from "./components/Sidebar";
import Stage from "./components/Stage";
import Inspector from "./components/Inspector";
import RecolorDrawer from "./components/RecolorDrawer";
import GeneratorDrawer from "./components/GeneratorDrawer";
import ExportDialog from "./components/ExportDialog";
import Toasts from "./components/Toasts";
import XpDialog from "./components/XpDialog";

export default function App() {
  const app = useThemeloom();
  const { summary } = app;

  // Global shortcuts. Fields keep their own undo.
  useEffect(() => {
    const onKey = (e) => {
      const mod = e.metaKey || e.ctrlKey;
      const typing = /^(INPUT|TEXTAREA|SELECT)$/.test(document.activeElement?.tagName || "");
      const k = e.key.toLowerCase();
      if (mod && k === "o") {
        e.preventDefault();
        if (e.shiftKey) app.openProjectDialog();
        else app.openDialog();
      } else if (mod && k === "s" && summary?.open) {
        e.preventDefault();
        app.save();
      } else if (mod && k === "z" && !typing && summary?.open) {
        e.preventDefault();
        if (e.shiftKey) app.redo();
        else app.undo();
      } else if (mod && k === "y" && !typing && summary?.open) {
        e.preventDefault();
        app.redo();
      } else if (app.xpOpen || app.exportOpen) {
        // The dialog has the keys below for itself.
      } else if (mod && k === "e" && !typing) {
        e.preventDefault();
        app.openExport();
      } else if (e.key === "Escape" && !typing) {
        if (app.drawer) app.setDrawer(null);
        else app.select(null);
      } else if (!mod && !typing && summary?.open && SCENES[Number(e.key) - 1]) {
        app.setScene(SCENES[Number(e.key) - 1]);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [app, summary]);

  // Closing the window with unsaved changes asks first.
  const { confirmDiscard } = app;
  useEffect(() => {
    if (!inTauri) {
      const onBefore = (e) => {
        if (summary?.dirty) e.preventDefault();
      };
      window.addEventListener("beforeunload", onBefore);
      return () => window.removeEventListener("beforeunload", onBefore);
    }
    let unlisten = null;
    let gone = false;
    import("@tauri-apps/api/window").then(({ getCurrentWindow }) =>
      getCurrentWindow()
        .onCloseRequested(async (e) => {
          if (!(await confirmDiscard())) e.preventDefault();
        })
        .then((u) => (gone ? u() : (unlisten = u))),
    );
    return () => {
      gone = true;
      unlisten?.();
    };
  }, [confirmDiscard, summary?.dirty]);

  const { setXpOpen } = app;
  const closeXp = useCallback(() => setXpOpen(false), [setXpOpen]);

  if (!summary) return <div className="h-full bg-bg" />;

  return (
    <div className="flex h-full flex-col">
      <TopBar app={app} />
      {summary.open ? (
        <div className="flex min-h-0 flex-1">
          <Sidebar app={app} />
          <main className="flex min-w-0 flex-1 flex-col">
            <Stage app={app} />
            {app.drawer === "recolor" && <RecolorDrawer app={app} />}
            {app.drawer === "generate" && <GeneratorDrawer app={app} />}
          </main>
          <Inspector app={app} />
        </div>
      ) : (
        <Welcome app={app} />
      )}
      {app.xpOpen && <XpDialog onClose={closeXp} app={app} />}
      {app.exportOpen && <ExportDialog app={app} />}
      <Toasts toasts={app.toasts} onDismiss={app.dismissToast} />
    </div>
  );
}
