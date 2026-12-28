import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Check, X } from "lucide-react";
import HueWheel from "./HueWheel";
import Slider from "./Slider";
import { PRESETS } from "../lib/parts";

export default function RecolorDrawer({ app }) {
  const { t } = useTranslation();
  const scheme = app.summary.schemes.find((s) => s.id === app.scheme);
  // The source hue is fixed when the drawer opens; the summary already shows
  // the preview while sliders move.
  const [source] = useState(() => (app.summary.previewing ? null : scheme?.hue ?? null));
  const [p, setP] = useState(() => ({
    target: source != null ? Math.round(source) : 275,
    band: 40,
    saturation: 1,
    lightness: 0,
    allHues: false,
  }));
  const [stats, setStats] = useState(null);
  const [busy, setBusy] = useState(false);
  const touched = useRef(false);
  const committed = useRef(false);
  const seq = useRef(0);

  // Live preview, debounced.
  useEffect(() => {
    if (!touched.current) return;
    const my = ++seq.current;
    setBusy(true);
    const timer = setTimeout(async () => {
      const res = await app.previewRecolor({
        targetHue: p.target,
        band: p.band,
        saturation: p.saturation,
        lightness: p.lightness,
        allHues: p.allHues,
      });
      if (my === seq.current) {
        setBusy(false);
        if (res) setStats(res);
      }
    }, 70);
    return () => clearTimeout(timer);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [p]);

  // Closing without applying discards the preview.
  useEffect(
    () => () => {
      if (!committed.current && touched.current) app.cancelPreview();
    },
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [],
  );

  const update = (patch) => {
    touched.current = true;
    setP((x) => ({ ...x, ...patch }));
  };

  const apply = async () => {
    committed.current = true;
    await app.commitPreview();
    app.setDrawer(null);
  };
  const discard = () => app.setDrawer(null);

  return (
    <div
      className="rise @container shrink-0 border-t border-line bg-panel px-4 py-3"
      role="dialog"
      aria-label={t("recolor.title")}
      data-testid="recolor-drawer"
    >
      <div className="grid grid-cols-[auto_minmax(0,1fr)] items-start gap-x-6 gap-y-3 @3xl:grid-cols-[auto_minmax(200px,1fr)_minmax(240px,300px)]">
        <div className="flex flex-col items-center gap-2">
          <HueWheel
            source={source}
            target={p.target}
            band={p.band}
            allHues={p.allHues}
            onChange={(target) => update({ target })}
            label={t("recolor.target")}
          />
          <div className="flex gap-3 whitespace-nowrap text-[12px]">
            <div className="flex items-center gap-2">
              <span className="h-3 w-3 rounded-full border-2 border-white" style={{ background: source != null ? `hsl(${source} 70% 50%)` : "var(--faint)" }} />
              <span className="text-muted">{t("recolor.source")}</span>
              <span className="tabular-nums">{source != null ? `${Math.round(source)}°` : "?"}</span>
            </div>
            <div className="flex items-center gap-2">
              <span className="h-3 w-3 rounded-full" style={{ background: `hsl(${p.target} 80% 55%)` }} />
              <span className="text-muted">{t("recolor.target")}</span>
              <span className="tabular-nums">{p.target}°</span>
            </div>
          </div>
        </div>

        <div className="flex flex-col gap-3 pt-1">
          <Slider
            label={t("recolor.band")}
            hint={t("recolor.bandHint")}
            value={p.band}
            min={10}
            max={120}
            step={1}
            onChange={(band) => update({ band })}
            format={(v) => `± ${v}°`}
          />
          <Slider
            label={t("recolor.saturation")}
            value={p.saturation}
            min={0}
            max={2}
            step={0.01}
            onChange={(saturation) => update({ saturation })}
            format={(v) => `${Math.round(v * 100)} %`}
          />
          <Slider
            label={t("recolor.lightness")}
            value={p.lightness}
            min={-0.5}
            max={0.5}
            step={0.01}
            onChange={(lightness) => update({ lightness })}
            format={(v) => `${v > 0 ? "+" : ""}${Math.round(v * 100)}`}
          />
          <label className="flex items-center gap-2 text-[12px] text-muted">
            <input type="checkbox" checked={p.allHues} onChange={(e) => update({ allHues: e.target.checked })} />
            {t("recolor.allHues")}
          </label>
        </div>

        <div className="col-span-2 flex flex-col gap-2.5 self-stretch @3xl:col-span-1">
          <div className="section-title">{t("recolor.presets")}</div>
          <div className="flex flex-wrap gap-1.5">
            {PRESETS.map((pr) => {
              const hue = pr.hue ?? source ?? 220;
              return (
                <button
                  key={pr.id}
                  className="btn h-7 px-2"
                  onClick={() =>
                    update({
                      target: pr.hue ?? (source != null ? Math.round(source) : p.target),
                      saturation: pr.saturation ?? 1,
                      lightness: pr.lightness ?? 0,
                    })
                  }
                >
                  <span
                    className="h-3 w-3 rounded-full"
                    style={{ background: pr.saturation != null && pr.saturation < 0.3 ? "#7a7a85" : `hsl(${hue} 75% ${50 + (pr.lightness ?? 0) * 60}%)` }}
                  />
                  {t(`recolor.presetNames.${pr.id}`)}
                </button>
              );
            })}
          </div>
          <div className="min-h-[18px] text-[12px] text-muted" aria-live="polite">
            {busy ? (
              <span className="flex items-center gap-2">
                <span className="busy-dot h-2 w-2 rounded-full bg-accent" />
                {t("recolor.working")}
              </span>
            ) : stats ? (
              t("recolor.stats", { bitmaps: stats.bitmapsChanged, values: stats.valuesChanged })
            ) : null}
          </div>
          <div className="mt-auto flex justify-end gap-2">
            <button className="btn" onClick={discard}>
              <X size={14} />
              {t("recolor.discard")}
            </button>
            <button className="btn btn-primary" onClick={apply} disabled={!stats || busy} data-testid="recolor-apply">
              <Check size={14} />
              {t("recolor.apply")}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
