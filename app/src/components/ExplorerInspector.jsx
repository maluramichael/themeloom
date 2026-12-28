import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { call } from "../lib/api";
import { hexToIni, iniToHex } from "../lib/parts";
import { ColorEditor, CommitInput } from "./editors";

/** Rules of one element of the Explorer bar, from the `shellstyle.dll`. */
export default function ExplorerInspector({ app }) {
  const { t } = useTranslation();
  const [data, setData] = useState(null);
  const { section, state } = app.selection;
  const rev = app.summary.revision;

  useEffect(() => {
    let alive = true;
    call("explorer_part", { scheme: app.scheme, section, state })
      .then((d) => alive && setData(d))
      .catch((e) => alive && app.fail(t("errors.generic"), e));
    return () => {
      alive = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [app.scheme, section, state, rev]);

  if (!data) return null;

  const set = (key, value, index) => app.setExplorerValue({ section, state, key, value, index });
  return (
    <div className="flex flex-col">
      <div className="border-b border-line px-3 py-3">
        <div className="break-all font-mono text-[13px] font-semibold" data-testid="inspector-section">
          {section}
        </div>
        {state && <div className="font-mono text-[12px] text-muted">{state}</div>}
        <p className="mt-2 text-[12px] text-muted">{t("explorer.hint")}</p>
      </div>
      {data.props.length === 0 && <p className="px-3 py-4 text-muted">{t("explorer.noRules")}</p>}
      {data.props.map((p) => (
        <div key={p.key} className="flex flex-col gap-1.5 border-b border-line px-3 py-2">
          <div className="flex items-center gap-2">
            <span className="font-mono text-[11.5px] font-medium">{p.key}</span>
            {p.text && <span className="truncate text-[11px] text-faint">{p.text}</span>}
          </div>
          {p.image && (
            <div className="checker flex h-20 items-center justify-center overflow-hidden rounded-lg border border-line">
              <img src={p.image.png} alt={p.value} className="pixelated max-h-[72px] max-w-full" draggable={false} />
            </div>
          )}
          {p.colors.map((hex, i) => (
            <ColorEditor
              key={i}
              compact
              value={hexToIni(hex)}
              label={p.colors.length > 1 ? `${p.key} ${i + 1}` : p.key}
              onCommit={(v) => set(p.key, iniToHex(v), i)}
            />
          ))}
          <CommitInput value={p.value} onCommit={(v) => set(p.key, v)} className="mono w-full" aria-label={p.key} />
        </div>
      ))}
    </div>
  );
}
