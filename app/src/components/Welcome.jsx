import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { FileBox, Folder, FolderOpen, Package, Upload } from "lucide-react";
import { baseName, isStyleFile, onFileDrop } from "../lib/files";
import GeneratorCard from "./GeneratorCard";
import Logo from "./Logo";

export default function Welcome({ app }) {
  const { t } = useTranslation();
  const [hover, setHover] = useState(false);

  useEffect(() => {
    let unlisten = () => {};
    onFileDrop(app.openPath, setHover).then((u) => (unlisten = u));
    return () => unlisten();
  }, [app.openPath]);

  return (
    <div className="flex min-h-0 flex-1 overflow-auto p-8">
      <div className="m-auto grid w-full max-w-[980px] grid-cols-[minmax(0,1fr)_554px] items-start gap-6">
        <div className="min-w-0">
          <div className="mb-6 flex items-center gap-3">
            <Logo size={40} />
            <div>
              <h1 className="text-[22px] font-semibold tracking-tight">{t("app.name")}</h1>
              <p className="text-muted">{t("app.tagline")}</p>
            </div>
          </div>

          <button
            onClick={app.openDialog}
            disabled={app.busy}
            className={
              "group flex w-full flex-col items-center gap-3 rounded-2xl border-2 border-dashed px-6 py-10 transition-colors " +
              (hover ? "border-accent bg-accent-soft" : "border-line-strong hover:border-accent hover:bg-panel")
            }
            data-testid="open-drop"
          >
            <div className="flex h-12 w-12 items-center justify-center rounded-xl bg-panel-2 text-muted transition-colors group-hover:text-accent">
              <Upload size={22} />
            </div>
            <div className="text-[15px] font-medium">{t("welcome.drop")}</div>
            <div className="text-muted">
              {t("welcome.or")} <span className="text-accent underline-offset-2 group-hover:underline">{t("welcome.open")}</span>
            </div>
          </button>
          <div className="mt-2 flex gap-2">
            <button className="btn flex-1 justify-center" onClick={app.openProjectDialog} disabled={app.busy} data-testid="open-project">
              <FolderOpen size={15} />
              {t("welcome.openProject")}
            </button>
            <button className="btn flex-1 justify-center" onClick={app.openExport} data-testid="welcome-export">
              <Package size={15} />
              {t("welcome.export")}
            </button>
          </div>

          <p className="mt-4 text-[12px] leading-relaxed text-muted">{t("welcome.hint")}</p>

          <div className="mt-6">
            <div className="section-title mb-2">{t("welcome.recent")}</div>
            {app.recent.length === 0 ? (
              <div className="text-muted">{t("welcome.noRecent")}</div>
            ) : (
              <ul className="flex flex-col gap-1">
                {app.recent.map((p) => {
                  const Icon = isStyleFile(p) ? FileBox : Folder;
                  return (
                    <li key={p}>
                      <button
                        onClick={() => app.openPath(p)}
                        className="flex w-full items-center gap-3 rounded-lg px-2 py-1.5 text-left hover:bg-panel"
                        title={p}
                      >
                        <Icon size={16} className="shrink-0 text-muted" />
                        <span className="max-w-[60%] shrink-0 truncate font-medium">{baseName(p)}</span>
                        <span className="min-w-0 flex-1 truncate text-[12px] text-faint">{p}</span>
                      </button>
                    </li>
                  );
                })}
              </ul>
            )}
          </div>
        </div>
        <GeneratorCard app={app} />
      </div>
    </div>
  );
}
