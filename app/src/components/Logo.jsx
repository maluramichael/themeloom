/** The woven window mark (same drawing as app/icon.svg, without the tile). */
export default function Logo({ size = 22 }) {
  const v = [292, 460, 628];
  const over = [
    [292, 292],
    [628, 292],
    [460, 460],
    [292, 628],
    [628, 628],
  ];
  return (
    <svg width={size} height={size} viewBox="180 180 664 664" aria-hidden="true">
      {v.map((x) => (
        <rect key={"v" + x} x={x} y="196" width="104" height="632" rx="52" fill="#3b82f6" />
      ))}
      {v.map((y) => (
        <rect key={"h" + y} x="196" y={y} width="632" height="104" rx="52" fill="#8b5cf6" />
      ))}
      {over.map(([x, y]) => (
        <rect key={`o${x}-${y}`} x={x} y={y} width="104" height="104" fill="#3b82f6" />
      ))}
    </svg>
  );
}
