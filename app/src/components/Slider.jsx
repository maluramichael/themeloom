export default function Slider({ label, value, min, max, step, onChange, format, hint }) {
  return (
    <label className="flex flex-col gap-1.5" title={hint}>
      <span className="flex items-center justify-between text-[12px]">
        <span className="text-muted">{label}</span>
        <span className="tabular-nums">{format(value)}</span>
      </span>
      <input type="range" min={min} max={max} step={step} value={value} onChange={(e) => onChange(Number(e.target.value))} />
    </label>
  );
}
