import { useEffect, useState } from "react";
import { hexToIni, iniToHex } from "../lib/parts";

/** Text input that commits on Enter or blur, not on every keystroke. */
export function CommitInput({ value, onCommit, className = "", ...rest }) {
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

export function ColorEditor({ value, onCommit, label, compact = false }) {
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
