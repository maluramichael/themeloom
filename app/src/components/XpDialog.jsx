import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { CheckCircle2, FileCog, ShieldOff, X } from "lucide-react";
import { call } from "../lib/api";
import { baseName, pickDll, pickDllSave } from "../lib/files";

/** Prepares XP for unsigned styles: writes a patched copy of uxtheme.dll. */
export default function XpDialog({ open, onClose, app }) {
  const { t } = useTranslation();
  const [file, setFile] = useState(null); // { path, version, label, patched }
  const [written, setWritten] = useState(null);
  const box = useRef(null);

  useEffect(() => {
    if (!open) return;
    setFile(null);
    setWritten(null);
    const onKey = (e) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    box.current?.focus();
    return () => window.removeEventListener("keydown", onKey);
  }, [open, onClose]);

  if (!open) return null;

  const choose = async () => {
    const path = await pickDll(t("xp.pickTitle"));
    if (!path) return;
    try {
      const info = await call("uxtheme_inspect", { path });
      setFile({ path, ...info });
      setWritten(null);
    } catch (e) {
      app.fail(t("xp.unknown"), e);
    }
  };

  const write = async () => {
    const restore = file.patched;
    const dir = file.path.replace(/[\\/][^\\/]*$/, "");
    const name = restore ? "uxtheme-original.dll" : "uxtheme-patched.dll";
    const output = await pickDllSave(t("xp.saveTitle"), dir ? `${dir}/${name}` : name);
    if (!output) return;
    try {
      const res = await call("uxtheme_patch", { input: file.path, output, restore });
      setWritten(res);
    } catch (e) {
      app.fail(t("errors.generic"), e);
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-6"
      onMouseDown={(e) => e.target === e.currentTarget && onClose()}
    >
      <div
        ref={box}
        tabIndex={-1}
        role="dialog"
        aria-modal="true"
        aria-labelledby="xp-title"
        className="rise w-full max-w-[560px] rounded-2xl border border-line bg-panel p-5 outline-none"
        style={{ boxShadow: "var(--shadow)" }}
        data-testid="xp-dialog"
      >
        <div className="mb-3 flex items-start gap-3">
          <div className="mt-0.5 rounded-lg bg-accent-soft p-2 text-accent">
            <ShieldOff size={18} />
          </div>
          <div className="min-w-0 flex-1">
            <h2 id="xp-title" className="text-[15px] font-semibold">
              {t("xp.title")}
            </h2>
            <p className="mt-1 text-muted">{t("xp.intro")}</p>
          </div>
          <button className="btn btn-ghost btn-icon" onClick={onClose} aria-label={t("xp.close")}>
            <X size={16} />
          </button>
        </div>

        <div className="rounded-xl border border-line bg-panel-2 p-3">
          {!file ? (
            <div className="flex items-center justify-between gap-3">
              <span className="text-muted">{t("xp.where")}</span>
              <button className="btn btn-primary" onClick={choose} data-testid="xp-pick">
                <FileCog size={15} />
                {t("xp.pick")}
              </button>
            </div>
          ) : (
            <div className="flex flex-col gap-3">
              <div className="flex items-center justify-between gap-3">
                <div className="min-w-0">
                  <div className="truncate font-mono text-[12px]" title={file.path}>
                    {baseName(file.path)}
                  </div>
                  <div className="text-[12px] text-muted">
                    {file.version} · {file.label} ·{" "}
                    <span className={file.patched ? "text-ok" : ""}>
                      {file.patched ? t("xp.isPatched") : t("xp.isOriginal")}
                    </span>
                  </div>
                </div>
                <button className="btn btn-ghost" onClick={choose}>
                  {t("xp.other")}
                </button>
              </div>
              <button className="btn btn-primary justify-center" onClick={write} data-testid="xp-write">
                {file.patched ? t("xp.writeOriginal") : t("xp.writePatched")}
              </button>
              {written && (
                <div className="flex items-start gap-2 text-[12.5px]" data-testid="xp-done">
                  <CheckCircle2 size={16} className="mt-px shrink-0 text-ok" />
                  <span>{t("xp.done", { file: baseName(written.output) })}</span>
                </div>
              )}
            </div>
          )}
        </div>

        <h3 className="section-title mb-2 mt-4">{t("xp.stepsTitle")}</h3>
        <ol className="flex list-decimal flex-col gap-1.5 pl-5 text-[12.5px] text-muted">
          {t("xp.steps", { returnObjects: true }).map((s, i) => (
            <li key={i}>{s}</li>
          ))}
        </ol>
        <p className="mt-3 text-[12px] text-faint">{t("xp.note")}</p>
      </div>
    </div>
  );
}
