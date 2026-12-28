import { useTranslation } from "react-i18next";
import Slider from "./Slider";

const percent = (v) => `${Math.round(v * 100)} %`;

/** Everything the generator can be told, except the name. */
export default function LookControls({ looks, look, onChange }) {
  const { t } = useTranslation();
  const set = (patch) => onChange({ ...look, ...patch });
  const same = (a) => Object.keys(a).every((k) => a[k] === look[k]);
  return (
    <div className="grid grid-cols-2 gap-x-6 gap-y-4">
      <div className="flex flex-col gap-3">
        <div className="flex flex-wrap gap-1.5" role="group" aria-label={t("generator.presets")}>
          {looks.presets.map((p) => (
            <button
              key={p.id}
              className={"btn" + (same(p.look) ? " is-on" : "")}
              aria-pressed={same(p.look)}
              onClick={() => onChange(p.look)}
              data-testid={`preset-${p.id}`}
            >
              <span className="h-3 w-3 rounded-full" style={{ background: p.look.color }} />
              {t(`generator.presetNames.${p.id}`)}
            </button>
          ))}
        </div>
        <label className="flex items-center justify-between gap-3 text-[12px]">
          <span className="text-muted">{t("generator.color")}</span>
          <span className="flex items-center gap-2">
            <span className="font-mono">{look.color}</span>
            <span className="relative h-7 w-14 overflow-hidden rounded-md border border-line-strong">
              <span className="absolute inset-0" style={{ background: look.color }} />
              <input
                type="color"
                className="absolute inset-0 h-full w-full cursor-pointer opacity-0"
                value={look.color}
                onChange={(e) => set({ color: e.target.value })}
                aria-label={t("generator.color")}
                data-testid="look-color"
              />
            </span>
          </span>
        </label>
        <div className="flex rounded-lg bg-panel-2 p-0.5" role="group" aria-label={t("generator.brightness")}>
          {[false, true].map((dark) => (
            <button
              key={String(dark)}
              aria-pressed={look.dark === dark}
              onClick={() => set({ dark })}
              className={
                "flex-1 rounded-md px-3 py-1 text-[12.5px] font-medium " +
                (look.dark === dark ? "bg-panel-3 text-text shadow-sm" : "text-muted hover:text-text")
              }
            >
              {t(dark ? "generator.dark" : "generator.light")}
            </button>
          ))}
        </div>
      </div>
      <div className="flex flex-col gap-3">
        <Slider label={t("generator.gloss")} value={look.gloss} min={0} max={1} step={0.05} onChange={(gloss) => set({ gloss })} format={percent} />
        <Slider
          label={t("generator.radius")}
          value={look.radius}
          min={0}
          max={looks.maxRadius}
          step={1}
          onChange={(radius) => set({ radius })}
          format={(v) => `${v} px`}
        />
        <Slider label={t("generator.glow")} value={look.glow} min={0} max={1} step={0.05} onChange={(glow) => set({ glow })} format={percent} />
      </div>
    </div>
  );
}
