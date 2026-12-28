import { useState } from "react";
import { useTranslation } from "react-i18next";
import { FileArchive, FileBox, Folder, FolderOpen, Package, X } from "lucide-react";
import { CURSORS, SOUNDS } from "../lib/desktop";
import Modal from "./Modal";

/** One file of the theme: its name, a button to choose it, one to drop it. */
function FileRow({ label, file, onPick, onClear, testId }) {
  const { t } = useTranslation();
  return (
    <div className="flex h-8 items-center gap-2">
      <span className="w-[170px] shrink-0 truncate text-[12.5px]" title={label}>
        {label}
      </span>
      <span className={"min-w-0 flex-1 truncate text-[12px] " + (file ? "font-mono" : "text-faint")} title={file || ""}>
        {file || t("export.default")}
      </span>
      {file && (
        <button className="btn btn-ghost btn-icon h-6 w-6" onClick={onClear} aria-label={`${label}: ${t("export.remove")}`} title={t("export.remove")}>
          <X size={13} />
        </button>
      )}
      <button className="btn h-6 px-2 text-[12px]" onClick={onPick} aria-label={`${label}: ${t("export.choose")}`} data-testid={testId}>
        {t("export.choose")}
      </button>
    </div>
  );
}

/** A list of files that stays folded as long as nobody needs it. */
function FileGroup({ title, slot, names, files, app, labels }) {
  const known = [...names, ...Object.keys(files).filter((k) => !names.includes(k))];
  const count = Object.keys(files).length;
  return (
    <details className="border-t border-line py-1" data-testid={`group-${slot}`}>
      <summary className="flex cursor-pointer items-center justify-between py-1.5 text-[12.5px] font-medium">
        {title}
        <span className="text-[12px] font-normal text-muted">
          {count} / {known.length}
        </span>
      </summary>
      {known.map((key) => (
        <FileRow
          key={key}
          label={labels[key] || key}
          file={files[key]}
          onPick={() => app.pickDesktop(slot, key)}
          onClear={() => app.setDesktop({ slot, key, path: null })}
          testId={`pick-${slot}-${key}`}
        />
      ))}
    </details>
  );
}

function Choice({ name, checked, onChange, icon: Icon, title, hint }) {
  return (
    <label
      className={
        "flex flex-1 cursor-pointer items-start gap-2.5 rounded-xl border p-3 " +
        (checked ? "border-accent bg-accent-soft" : "border-line bg-panel-2 hover:border-line-strong")
      }
    >
      <input type="radio" name={name} checked={checked} onChange={onChange} className="sr-only" />
      <Icon size={18} className={checked ? "text-accent" : "text-muted"} />
      <span>
        <span className="block font-medium">{title}</span>
        <span className="block text-[12px] text-muted">{hint}</span>
      </span>
    </label>
  );
}

function Form({ app }) {
  const { t } = useTranslation();
  const [zip, setZip] = useState(true);
  const [installer, setInstaller] = useState(true);
  const desktop = app.summary.desktop;
  return (
    <div className="flex flex-col gap-4">
      <div>
        <div className="flex h-8 items-center gap-2">
          <div className="min-w-0 flex-1">
            <FileRow
              label={t("export.wallpaper")}
              file={desktop.wallpaper}
              onPick={() => app.pickDesktop("wallpaper")}
              onClear={() => app.setDesktop({ slot: "wallpaper", path: null })}
              testId="pick-wallpaper"
            />
          </div>
          {desktop.wallpaper && (
            <select
              className="select h-6 text-[12px]"
              value={desktop.wallpaperPosition}
              onChange={(e) => app.setDesktop({ slot: "position", value: e.target.value })}
              aria-label={t("export.position")}
            >
              {["stretch", "center", "tile"].map((p) => (
                <option key={p} value={p}>
                  {t(`export.positions.${p}`)}
                </option>
              ))}
            </select>
          )}
        </div>
        <div className="mt-1">
          <FileGroup
            title={t("export.cursors")}
            slot="cursor"
            names={CURSORS}
            files={desktop.cursors}
            labels={t("export.cursorNames", { returnObjects: true })}
            app={app}
          />
          <FileGroup
            title={t("export.sounds")}
            slot="sound"
            names={SOUNDS}
            files={desktop.sounds}
            labels={t("export.soundNames", { returnObjects: true })}
            app={app}
          />
        </div>
        <p className="border-t border-line pt-2 text-[12px] text-faint">{t("export.filesHint")}</p>
      </div>
      <fieldset className="flex gap-2">
        <legend className="section-title mb-2">{t("export.format")}</legend>
        <Choice name="format" checked={zip} onChange={() => setZip(true)} icon={FileArchive} title={t("export.zip")} hint={t("export.zipHint")} />
        <Choice name="format" checked={!zip} onChange={() => setZip(false)} icon={Folder} title={t("export.folder")} hint={t("export.folderHint")} />
      </fieldset>
      <label className="flex items-start gap-2">
        <input type="checkbox" className="mt-0.5" checked={installer} onChange={(e) => setInstaller(e.target.checked)} data-testid="export-installer" />
        <span>
          {t("export.installer")}
          <span className="block text-[12px] text-muted">{t("export.installerHint")}</span>
        </span>
      </label>
      <button
        className="btn btn-primary h-9 justify-center"
        disabled={app.busy}
        onClick={() => app.exportTheme({ zip, installer })}
        data-testid="export-run"
      >
        <Package size={16} />
        {t("export.run")}
      </button>
    </div>
  );
}

/** Exports a complete theme. Without an open document it asks for one first. */
export default function ExportDialog({ app }) {
  const { t } = useTranslation();
  const { open, name } = app.summary;
  return (
    <Modal
      icon={Package}
      title={open ? t("export.titleOf", { name }) : t("export.title")}
      intro={t("export.intro")}
      onClose={app.closeExport}
      testId="export-dialog"
    >
      {open ? (
        <Form app={app} />
      ) : (
        <div className="flex flex-col gap-3 rounded-xl border border-line bg-panel-2 p-3">
          <span className="text-muted">{t("export.source")}</span>
          <div className="flex gap-2">
            <button className="btn" onClick={app.openProjectDialog} disabled={app.busy} data-testid="export-open-project">
              <FolderOpen size={15} />
              {t("welcome.openProject")}
            </button>
            <button className="btn" onClick={app.openDialog} disabled={app.busy} data-testid="export-open-style">
              <FileBox size={15} />
              {t("welcome.openStyle")}
            </button>
          </div>
        </div>
      )}
    </Modal>
  );
}
