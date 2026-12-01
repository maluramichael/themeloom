import { useRef } from "react";

const R_OUT = 72;
const R_IN = 54;
const C = 80;

function polar(hue, r) {
  const a = ((hue - 90) * Math.PI) / 180;
  return [C + r * Math.cos(a), C + r * Math.sin(a)];
}

function arc(from, to, r) {
  const [x1, y1] = polar(from, r);
  const [x2, y2] = polar(to, r);
  const large = (to - from + 360) % 360 > 180 ? 1 : 0;
  return `M ${x1} ${y1} A ${r} ${r} 0 ${large} 1 ${x2} ${y2}`;
}

/** Color ring: drag the knob to pick the target hue. Shows the source hue
 * and the band of hues that will be recolored. 0° is at the top. */
export default function HueWheel({ source, target, band, allHues, onChange, label }) {
  const ref = useRef(null);
  const pick = (e) => {
    const r = ref.current.getBoundingClientRect();
    const x = ((e.clientX - r.left) / r.width) * 160 - C;
    const y = ((e.clientY - r.top) / r.height) * 160 - C;
    const hue = (Math.atan2(y, x) * 180) / Math.PI + 90;
    onChange(Math.round((hue + 360) % 360));
  };
  const [kx, ky] = polar(target, (R_OUT + R_IN) / 2);
  const [sx, sy] = source != null ? polar(source, (R_OUT + R_IN) / 2) : [0, 0];
  const conic =
    "conic-gradient(from 0deg, hsl(0 85% 55%), hsl(60 85% 55%), hsl(120 85% 45%), hsl(180 85% 45%), hsl(240 85% 60%), hsl(300 85% 55%), hsl(360 85% 55%))";
  return (
    <div
      className="relative h-[160px] w-[160px] shrink-0 cursor-pointer touch-none select-none"
      ref={ref}
      onPointerDown={(e) => {
        e.currentTarget.setPointerCapture(e.pointerId);
        pick(e);
      }}
      onPointerMove={(e) => e.buttons === 1 && pick(e)}
      role="slider"
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={359}
      aria-valuenow={Math.round(target)}
      tabIndex={0}
      onKeyDown={(e) => {
        const step = e.shiftKey ? 10 : 1;
        if (e.key === "ArrowRight" || e.key === "ArrowUp") onChange((target + step) % 360);
        if (e.key === "ArrowLeft" || e.key === "ArrowDown") onChange((target - step + 360) % 360);
      }}
    >
      <div
        className="absolute rounded-full"
        style={{
          inset: C - R_OUT,
          background: conic,
          WebkitMask: `radial-gradient(circle, transparent ${R_IN - 0.5}px, #000 ${R_IN}px)`,
          mask: `radial-gradient(circle, transparent ${R_IN - 0.5}px, #000 ${R_IN}px)`,
        }}
      />
      <svg viewBox="0 0 160 160" className="pointer-events-none absolute inset-0">
        {source != null && !allHues && (
          <path d={arc(source - band, source + band, R_OUT + 5)} stroke="var(--muted)" strokeWidth="2.5" fill="none" strokeLinecap="round" />
        )}
        {source != null && (
          <>
            <circle cx={sx} cy={sy} r="5" fill="none" stroke="#fff" strokeWidth="2" />
          </>
        )}
        <circle cx={kx} cy={ky} r="9" fill={`hsl(${target} 80% 55%)`} stroke="#fff" strokeWidth="3" />
      </svg>
      <div className="pointer-events-none absolute inset-0 flex flex-col items-center justify-center">
        <span className="text-[18px] font-semibold tabular-nums">{Math.round(target)}°</span>
      </div>
    </div>
  );
}
