import { useTranslation } from "react-i18next";
import { ChevronDown, FileBox, Folder, FolderOpen, MonitorCog, Package, Palette, Redo2, Save, ShieldCheck, Sparkles, Undo2, X } from "lucide-react";
import Logo from "./Logo";
import Menu from "./Menu";
import { setLanguage } from "../i18n";

function Swatch({ hue }) {
  if (hue == null) return <span className="inline-block h-2.5 w-2.5 rounded-full bg-faint" />;
  return <span className="inline-block h-2.5 w-2.5 rounded-full" style={{ background: `hsl(${hue} 70% 55%)` }} />;
}

/** Opens a drawer below the stage. Narrow windows show only the icon. */
function DrawerButton({ app, id, icon: Icon, label }) {
  const on = app.drawer === id;
  return (
    <button
      className={"btn" + (on ? " is-on" : "")}
      onClick={() => app.setDrawer(on ? null : id)}
      aria-pressed={on}
      aria-label={label}
      title={label}
      data-testid={`${id}-toggle`}
    >
      <Icon size={15} />
      <span className="hidden xl:inline">{label}</span>
    </button>
  );
}

export default function TopBar({ app }) {
  const { t, i18n } = useTranslation();
  const s = app.summary;
  const mod = /Mac|iPhone/.test(navigator.platform) ? "⌘" : "Strg+";
  const current = s?.schemes?.find((x) => x.id === app.scheme);

  return (
    <header
      className="flex h-12 shrink-0 items-center gap-3 border-b border-line bg-panel px-3"
      data-tauri-drag-region
    >
      <div className="flex items-center gap-2 pr-1" data-tauri-drag-region>
        <Logo size={22} />
        <span className={"text-[14px] font-semibold tracking-tight" + (s?.open ? " hidden xl:inline" : "")}>{t("app.name")}</span>
      </div>

      {s?.open && (
        <>
          <div className="h-5 w-px bg-line" />
          <div className="flex min-w-0 items-center gap-2" title={s.path || ""}>
            <span className="truncate font-medium" data-testid="doc-name">
              {s.name || s.fileName}
            </span>
            {s.dirty && <span className="h-1.5 w-1.5 shrink-0 rounded-full bg-accent" title={t("top.unsaved")} />}
            {s.signed && (
              <span className="flex shrink-0 items-center text-muted" title={t("top.signed")}>
                <ShieldCheck size={14} />
              </span>
            )}
          </div>

          <div className="ml-2 flex items-center gap-2">
            <label className="flex items-center gap-2">
              <span className="sr-only">{t("top.scheme")}</span>
              <Swatch hue={current?.hue} />
              <select
                className="select"
                value={app.scheme}
                onChange={(e) => app.setScheme(e.target.value)}
                aria-label={t("top.scheme")}
                data-testid="scheme-select"
              >
                {s.schemes.map((x) => (
                  <option key={x.id} value={x.id}>
                    {x.name}
                  </option>
                ))}
              </select>
            </label>
            <select
              className="select"
              value={app.size}
              onChange={(e) => app.setSize(e.target.value)}
              aria-label={t("top.size")}
            >
              {s.sizes.map((x) => (
                <option key={x.id} value={x.id}>
                  {x.name}
                </option>
              ))}
            </select>
          </div>

          <div className="ml-1 flex items-center gap-0.5">
            <button
              className="btn btn-ghost btn-icon"
              onClick={app.undo}
              disabled={!s.canUndo}
              title={`${t("top.undo")} (${mod}Z)`}
              aria-label={t("top.undo")}
            >
              <Undo2 size={16} />
            </button>
            <button
              className="btn btn-ghost btn-icon"
              onClick={app.redo}
              disabled={!s.canRedo}
              title={`${t("top.redo")} (⇧${mod}Z)`}
              aria-label={t("top.redo")}
            >
              <Redo2 size={16} />
            </button>
          </div>
        </>
      )}

      <div className="flex-1" data-tauri-drag-region />

      {s?.open && (
        <>
          <DrawerButton app={app} id="recolor" icon={Palette} label={t("top.recolor")} />
          <DrawerButton app={app} id="generate" icon={Sparkles} label={t("top.generate")} />
          <button className="btn" onClick={app.openExport} title={`${t("top.export")} (${mod}E)`} aria-label={t("top.export")} data-testid="export-open">
            <Package size={15} />
            <span className="hidden xl:inline">{t("top.export")}</span>
          </button>
          <div className="flex">
            <button className="btn btn-primary rounded-r-none" onClick={app.save} title={`${t("top.save")} (${mod}S)`} data-testid="save">
              <Save size={15} />
              {t("top.save")}
            </button>
            <Menu
              className="btn btn-primary btn-icon w-6 rounded-l-none border-l-black/20"
              label={t("top.saveAs")}
              testId="save-menu"
              items={[
                { id: "project", icon: Folder, label: t("top.saveProject"), onSelect: app.saveProject },
                { id: "style", icon: FileBox, label: t("top.saveStyle"), onSelect: app.saveStyle },
              ]}
            >
              <ChevronDown size={14} />
            </Menu>
          </div>
          <div className="h-5 w-px bg-line" />
          <Menu
            className="btn btn-ghost btn-icon"
            label={t("top.open")}
            testId="open-menu"
            items={[
              { id: "style", icon: FileBox, label: t("welcome.openStyle"), onSelect: app.openDialog },
              { id: "project", icon: FolderOpen, label: t("welcome.openProject"), onSelect: app.openProjectDialog },
            ]}
          >
            <FolderOpen size={16} />
          </Menu>
          <button className="btn btn-ghost btn-icon" onClick={app.close} title={t("top.close")} aria-label={t("top.close")}>
            <X size={16} />
          </button>
        </>
      )}
      <button
        className={"btn btn-ghost " + (s?.open ? "btn-icon" : "ml-auto")}
        onClick={() => app.setXpOpen(true)}
        title={t("xp.title")}
        aria-label={t("xp.button")}
        data-testid="xp-open"
      >
        <MonitorCog size={16} />
        {!s?.open && t("xp.button")}
      </button>
      <select
        className="select w-[62px]"
        value={i18n.language?.slice(0, 2)}
        onChange={(e) => setLanguage(e.target.value)}
        aria-label={t("top.language")}
      >
        <option value="de">DE</option>
        <option value="en">EN</option>
      </select>
    </header>
  );
}
