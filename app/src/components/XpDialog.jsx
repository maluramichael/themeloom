import { useState } from "react";
import { useTranslation } from "react-i18next";
import { CheckCircle2, FileCog, ShieldOff } from "lucide-react";
import { call } from "../lib/api";
import { baseName, pickDll, pickDllSave } from "../lib/files";
import Modal from "./Modal";

/** Prepares XP for unsigned styles: writes a patched copy of uxtheme.dll. */
export default function XpDialog({ onClose, app }) {
  const { t } = useTranslation();
  const [file, setFile] = useState(null); // { path, version, label, patched }
  const [written, setWritten] = useState(null);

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
    <Modal icon={ShieldOff} title={t("xp.title")} intro={t("xp.intro")} onClose={onClose} testId="xp-dialog">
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
    </Modal>
  );
}
