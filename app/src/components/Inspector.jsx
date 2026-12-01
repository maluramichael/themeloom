import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { Download, ImageUp, Plus, RotateCcw } from "lucide-react";
import { call } from "../lib/api";
import { hexToIni, imageResourceName, iniToHex, parseMargins, propKind, splitSection } from "../lib/parts";
import { useBitmap } from "../lib/useBitmap";

/** Text input that commits on Enter or blur, not on every keystroke. */
function CommitInput({ value, onCommit, className = "", ...rest }) {
  const [v, setV] = useState(value);
  useEffect(() => setV(value), [value]);
  const commit = () => {
    if (v !== value) onCommit(v);
  };
  return (
    <input
      className={"field " + className}
      value={v}
      onChange={(e) => setV(e.target.value)}
      onBlur={commit}
      onKeyDown={(e) => {
        if (e.key === "Enter") e.currentTarget.blur();
        if (e.key === "Escape") {
          setV(value);
          e.currentTarget.blur();
        }
      }}
      {...rest}
    />
  );
}

function ColorEditor({ value, onCommit, label, compact = false }) {
  const hex = iniToHex(value) || "#000000";
  const [live, setLive] = useState(hex);
  useEffect(() => setLive(hex), [hex]);
  return (
    <div className="flex items-center gap-2">
      <label className="relative h-6 w-9 shrink-0 cursor-pointer overflow-hidden rounded-md border border-line-strong" title={label}>
        <span className="absolute inset-0" style={{ background: live }} />
        <input
          type="color"
          className="absolute inset-0 cursor-pointer opacity-0"
          value={live}
          onChange={(e) => setLive(e.target.value)}
          onBlur={() => live !== hex && onCommit(hexToIni(live))}
          aria-label={label}
        />
      </label>
      <CommitInput
        value={hex}
        className="mono w-[86px]"
        onCommit={(v) => {
          const ini = hexToIni(v);
          if (ini) onCommit(ini);
        }}
        aria-label={`${label} hex`}
      />
      {!compact && <span className="truncate font-mono text-[11px] text-faint">{value}</span>}
    </div>
  );
}

function MarginsEditor({ value, onCommit }) {
  const { t } = useTranslation();
  const m = parseMargins(value);
  const names = t("inspector.margins", { returnObjects: true });
  return (
    <div className="grid grid-cols-4 gap-1">
      {m.map((n, i) => (
        <label key={i} className="flex flex-col gap-0.5">
          <CommitInput
            value={String(n)}
            type="number"
            min={0}
            className="w-full px-1.5 text-center"
            onCommit={(v) => {
              const next = [...m];
              next[i] = Math.max(0, parseInt(v, 10) || 0);
              onCommit(next.join(", "));
            }}
            aria-label={names[i]}
          />
          <span className="text-center text-[10px] text-faint">{names[i]}</span>
        </label>
      ))}
    </div>
  );
}

function ImageEditor({ app, value, count }) {
  const { t } = useTranslation();
  const name = imageResourceName(value);
  const { data, error } = useBitmap(name, app.summary.revision);
  return (
    <div className="flex flex-col gap-1.5">
      <button
        className="checker flex h-24 items-center justify-center overflow-hidden rounded-lg border border-line hover:border-accent"
        onClick={() => app.selectBitmap(name)}
        title={name}
      >
        {data ? (
          <img src={data.png} alt={name} className="pixelated max-h-[88px] max-w-full" style={{ imageRendering: "pixelated" }} draggable={false} />
        ) : (
          <span className="text-[12px] text-bad">{error ? t("inspector.missingImage") : ""}</span>
        )}
      </button>
      <div className="flex items-center gap-1">
        <span className="min-w-0 flex-1 truncate font-mono text-[11px] text-muted" title={value}>
          {value}
        </span>
        {data && (
          <span className="shrink-0 text-[11px] text-faint">
            {data.width}×{data.height}
            {count > 1 ? ` · ${t("inspector.frames", { count })}` : ""}
          </span>
        )}
      </div>
      {data && (
        <div className="flex gap-1">
          <button className="btn h-6 flex-1 justify-center text-[12px]" onClick={() => app.exportBitmap(name)}>
            <Download size={13} />
            {t("inspector.export")}
          </button>
          <button className="btn h-6 flex-1 justify-center text-[12px]" onClick={() => app.replaceBitmap(name)}>
            <ImageUp size={13} />
            {t("inspector.replace")}
          </button>
        </div>
      )}
    </div>
  );
}

function PropRow({ app, prop, target, allSizes, count }) {
  const { t } = useTranslation();
  const inherited = prop.from.toLowerCase() !== target.toLowerCase();
  const kind = propKind(prop.key, prop.value);
  const commit = (v) => app.setValue(target, prop.key, v, { allSizes: allSizes && kind === "color" });
  let editor;
  if (kind === "color") editor = <ColorEditor value={prop.value} onCommit={commit} label={prop.key} />;
  else if (kind === "margins") editor = <MarginsEditor value={prop.value} onCommit={commit} />;
  else if (kind === "image") editor = <ImageEditor app={app} value={prop.value} count={count} />;
  else if (kind === "bool")
    editor = (
      <button
        role="switch"
        aria-checked={/^true$/i.test(prop.value)}
        onClick={() => commit(/^true$/i.test(prop.value) ? "false" : "true")}
        className={
          "relative h-5 w-9 shrink-0 rounded-full p-0 transition-colors " + (/^true$/i.test(prop.value) ? "bg-accent" : "bg-line-strong")
        }
        aria-label={prop.key}
      >
        <span
          className={
            "absolute left-0 top-0.5 h-4 w-4 rounded-full bg-white shadow transition-transform " +
            (/^true$/i.test(prop.value) ? "translate-x-[18px]" : "translate-x-0.5")
          }
        />
      </button>
    );
  else editor = <CommitInput value={prop.value} onCommit={commit} className="mono w-full" aria-label={prop.key} />;

  return (
    <div className={"border-b border-line px-3 py-2 " + (inherited ? "opacity-60 hover:opacity-100" : "")}>
      <div className="mb-1 flex items-center gap-2">
        <span className="font-mono text-[11.5px] font-medium">{prop.key}</span>
        {inherited && (
          <span className="truncate rounded bg-panel-3 px-1.5 text-[10.5px] text-faint" title={t("inspector.inherited", { from: prop.from })}>
            {t("inspector.inherited", { from: prop.from })}
          </span>
        )}
      </div>
      {editor}
    </div>
  );
}

function AddProp({ onAdd }) {
  const { t } = useTranslation();
  const [k, setK] = useState("");
  const [v, setV] = useState("");
  return (
    <form
      className="flex flex-col gap-1.5 px-3 py-3"
      onSubmit={(e) => {
        e.preventDefault();
        if (k.trim()) {
          onAdd(k.trim(), v.trim());
          setK("");
          setV("");
        }
      }}
    >
      <div className="section-title">{t("inspector.addProp")}</div>
      <div className="flex gap-1">
        <input className="field mono w-1/2" placeholder={t("inspector.key")} value={k} onChange={(e) => setK(e.target.value)} />
        <input className="field mono w-1/2" placeholder={t("inspector.value")} value={v} onChange={(e) => setV(e.target.value)} />
      </div>
      <button className="btn h-7 justify-center" disabled={!k.trim()}>
        <Plus size={14} />
        {t("inspector.add")}
      </button>
    </form>
  );
}

function SectionInspector({ app }) {
  const { t } = useTranslation();
  const [data, setData] = useState(null);
  const [allSizes, setAllSizes] = useState(true);
  const { section, state } = app.selection;
  const [stateSel, setStateSel] = useState(state || "");
  useEffect(() => setStateSel(state || ""), [section, state]);
  const target = stateSel ? `${section}(${stateSel})` : section;
  const rev = app.summary.revision;

  useEffect(() => {
    let alive = true;
    call("section", { scheme: app.scheme, size: app.size, section, state: stateSel })
      .then((d) => alive && setData(d))
      .catch((e) => alive && app.fail(t("errors.generic"), e));
    return () => {
      alive = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [app.scheme, app.size, section, stateSel, rev]);

  // States that exist as their own sections, for the state picker.
  const [states, setStates] = useState([]);
  useEffect(() => {
    let alive = true;
    call("ini", { scheme: app.scheme, size: app.size }).then((ini) => {
      if (!alive) return;
      const base = section.toLowerCase();
      const found = ini.sections
        .map((s) => s.name)
        .filter((n) => n.toLowerCase().startsWith(base + "("))
        .map((n) => splitSection(n).state);
      const all = [...new Set([...(state ? [state] : []), ...found])];
      setStates(all);
    });
    return () => {
      alive = false;
    };
  }, [app.scheme, app.size, section, state, rev]);

  const count = useMemo(() => {
    const p = data?.props.find((x) => /^imagecount$/i.test(x.key));
    return p ? parseInt(p.value, 10) || 1 : 1;
  }, [data]);

  if (!data) return null;
  const own = data.props.filter((p) => p.from.toLowerCase() === target.toLowerCase());
  const inherited = data.props.filter((p) => p.from.toLowerCase() !== target.toLowerCase());

  return (
    <div className="flex flex-col">
      <div className="border-b border-line px-3 py-3">
        <div className="break-all font-mono text-[13px] font-semibold" data-testid="inspector-section">
          {section}
        </div>
        {states.length > 0 && (
          <label className="mt-2 flex items-center gap-2 text-[12px] text-muted">
            {t("inspector.state")}
            <select className="select h-7 flex-1" value={stateSel} onChange={(e) => setStateSel(e.target.value)}>
              <option value="">{t("inspector.allStates")}</option>
              {states.map((s) => (
                <option key={s} value={s}>
                  {s}
                </option>
              ))}
            </select>
          </label>
        )}
        <label className="mt-2 flex items-center gap-2 text-[12px] text-muted">
          <input type="checkbox" checked={allSizes} onChange={(e) => setAllSizes(e.target.checked)} />
          {t("inspector.allSizes")}
        </label>
        {!data.exists && <p className="mt-2 text-[12px] text-warn">{t("inspector.noSection")}</p>}
      </div>
      {own.map((p) => (
        <PropRow key={p.key} app={app} prop={p} target={target} allSizes={allSizes} count={count} />
      ))}
      {inherited.map((p) => (
        <PropRow key={p.key + p.from} app={app} prop={p} target={target} allSizes={allSizes} count={count} />
      ))}
      <AddProp onAdd={(k, v) => app.setValue(target, k, v, { allSizes })} />
    </div>
  );
}

const SYSTEM_COLORS = [
  "ActiveCaption",
  "GradientActiveCaption",
  "InactiveCaption",
  "GradientInactiveCaption",
  "CaptionText",
  "Window",
  "WindowText",
  "Btnface",
  "Highlight",
  "HighlightText",
  "Hilight",
  "MenuHilight",
  "Menu",
  "MenuBar",
  "Background",
  "GrayText",
  "BtnShadow",
  "BtnHighlight",
];

function ThemeInspector({ app }) {
  const { t } = useTranslation();
  const s = app.summary;
  const scheme = s.schemes.find((x) => x.id === app.scheme);
  const [sys, setSys] = useState(null);
  useEffect(() => {
    let alive = true;
    call("section", { scheme: app.scheme, size: app.size, section: "SysMetrics", state: "" })
      .then((d) => alive && setSys(d))
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, [app.scheme, app.size, s.revision]);
  const colors = (sys?.props || [])
    .filter((p) => propKind(p.key, p.value) === "color")
    .sort((a, b) => {
      const ia = SYSTEM_COLORS.findIndex((k) => k.toLowerCase() === a.key.toLowerCase());
      const ib = SYSTEM_COLORS.findIndex((k) => k.toLowerCase() === b.key.toLowerCase());
      return (ia < 0 ? 99 : ia) - (ib < 0 ? 99 : ib);
    });

  return (
    <div className="flex flex-col">
      <div className="flex flex-col gap-3 border-b border-line px-3 py-3">
        <div className="section-title">{t("inspector.theme")}</div>
        <label className="flex flex-col gap-1">
          <span className="text-[12px] text-muted">{t("inspector.themeName")}</span>
          <CommitInput value={s.name} onCommit={(v) => app.setNames({ name: v })} data-testid="theme-name" />
        </label>
        <label className="flex flex-col gap-1">
          <span className="text-[12px] text-muted">{t("inspector.schemeName")}</span>
          <CommitInput
            value={scheme?.name || ""}
            onCommit={(v) => app.setNames({ scheme: app.scheme, schemeName: v })}
          />
        </label>
      </div>
      <div className="px-3 pb-1 pt-3">
        <div className="section-title">{t("inspector.systemColors")}</div>
      </div>
      {colors.map((p) => (
        <div key={p.key} className="flex items-center gap-2 px-3 py-1.5">
          <span className="w-[120px] shrink-0 truncate font-mono text-[11px] text-muted" title={p.key}>
            {p.key}
          </span>
          <ColorEditor compact value={p.value} label={p.key} onCommit={(v) => app.setValue("SysMetrics", p.key, v, { allSizes: true })} />
        </div>
      ))}
      <p className="px-3 py-4 text-[12px] text-faint">{t("inspector.pickHint")}</p>
    </div>
  );
}

export default function Inspector({ app }) {
  const { t } = useTranslation();
  return (
    <aside className="flex w-[300px] shrink-0 flex-col border-l border-line bg-panel" aria-label={t("inspector.title")}>
      <div className="flex h-10 shrink-0 items-center justify-between border-b border-line px-3">
        <span className="section-title">{t("inspector.title")}</span>
        {app.selection && (
          <button className="btn btn-ghost h-6 px-1.5 text-[12px]" onClick={() => app.select(null)} title="Esc">
            <RotateCcw size={13} />
            {t("inspector.theme")}
          </button>
        )}
      </div>
      <div className="min-h-0 flex-1 overflow-y-auto">
        {app.selection ? <SectionInspector key={app.selection.section} app={app} /> : <ThemeInspector app={app} />}
      </div>
    </aside>
  );
}
