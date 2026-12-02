import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Download, ImageUp, Minus, Plus } from "lucide-react";
import { call } from "../lib/api";
import { fontStack, regionAt } from "../lib/parts";
import { useBitmap } from "../lib/useBitmap";

const PT_TO_PX = 96 / 72;

function TextLayer({ texts }) {
  return texts.map((tx, i) => {
    const shadow = tx.shadow ? `${tx.shadow.dx}px ${tx.shadow.dy}px 0 ${tx.shadow.color}` : "none";
    return (
      <div
        key={i}
        className="pointer-events-none absolute flex items-center overflow-hidden whitespace-nowrap"
        style={{
          left: tx.x,
          top: tx.y,
          width: tx.w,
          height: tx.h,
          justifyContent: tx.align === "center" ? "center" : tx.align === "right" ? "flex-end" : "flex-start",
          color: tx.color,
          fontFamily: fontStack(tx.font.family),
          fontSize: tx.font.size * PT_TO_PX,
          fontWeight: tx.font.bold ? 700 : 400,
          fontStyle: tx.font.italic ? "italic" : "normal",
          textShadow: shadow,
          lineHeight: 1,
          // XP draws text without subpixel smoothing; grayscale is closer.
          WebkitFontSmoothing: "antialiased",
        }}
      >
        {tx.text}
      </div>
    );
  });
}

function Outline({ r, strong }) {
  return (
    <div
      className="pointer-events-none absolute"
      style={{
        left: r.x - 1,
        top: r.y - 1,
        width: r.w + 2,
        height: r.h + 2,
        outline: strong ? "2px solid var(--accent)" : "1px dashed var(--accent)",
        outlineOffset: 0,
        boxShadow: strong ? "0 0 0 4px var(--accent-soft)" : "none",
        borderRadius: 2,
      }}
    />
  );
}

function SceneView({ app, kind, zoom }) {
  const { t } = useTranslation();
  const host = useRef(null);
  const [box, setBox] = useState({ w: 0, h: 0 });
  const [scene, setScene] = useState(null);
  const [hover, setHover] = useState(null);
  const [busy, setBusy] = useState(false);
  const seq = useRef(0);
  const labels = t("scene", { returnObjects: true });

  useLayoutEffect(() => {
    const el = host.current;
    if (!el) return;
    const ro = new ResizeObserver(([e]) => {
      const r = e.contentRect;
      setBox({ w: Math.floor(r.width), h: Math.floor(r.height) });
    });
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  const size = useMemo(() => {
    if (kind === "controls") return { w: 560, h: 680 };
    // The open start menu and its "All Programs" menu need about 600x500.
    const min = kind === "startmenu" ? { w: 640, h: 540 } : { w: 480, h: 360 };
    const w = Math.max(min.w, Math.floor((box.w - 48) / zoom));
    const h = Math.max(min.h, Math.floor((box.h - 48) / zoom));
    return { w: Math.min(w, 1600), h: Math.min(h, 1000) };
  }, [box, kind, zoom]);

  const rev = app.summary.revision;
  useEffect(() => {
    if (!box.w || !app.scheme || !app.size) return;
    const my = ++seq.current;
    setBusy(true);
    const timer = setTimeout(() => {
      call("render", {
        scheme: app.scheme,
        size: app.size,
        scene: kind,
        width: size.w,
        height: size.h,
        labels,
      })
        .then((s) => {
          if (my === seq.current) setScene(s);
        })
        .catch((e) => my === seq.current && app.fail(t("errors.generic"), e))
        .finally(() => my === seq.current && setBusy(false));
    }, 50);
    return () => clearTimeout(timer);
    // labels is a fresh object each render; its content only changes with the language
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [app.scheme, app.size, kind, size.w, size.h, rev, box.w > 0, t]);

  const toLocal = useCallback(
    (e) => {
      const r = e.currentTarget.getBoundingClientRect();
      return [(e.clientX - r.left) / zoom, (e.clientY - r.top) / zoom];
    },
    [zoom],
  );

  const sel = app.selection?.section?.toLowerCase();
  const selected = scene && sel ? scene.regions.filter((r) => r.section.toLowerCase() === sel) : [];

  return (
    <div ref={host} className="relative min-h-0 flex-1 overflow-auto bg-stage">
      {scene && (
        <div className="flex min-h-full min-w-full items-center justify-center p-6">
          <div
            className="relative shrink-0 overflow-hidden rounded-[3px]"
            style={{ width: scene.width * zoom, height: scene.height * zoom, boxShadow: "var(--shadow)" }}
          >
            <div
              className="relative cursor-crosshair"
              style={{ width: scene.width, height: scene.height, transform: `scale(${zoom})`, transformOrigin: "0 0" }}
              onMouseMove={(e) => setHover(regionAt(scene.regions, ...toLocal(e)))}
              onMouseLeave={() => setHover(null)}
              onClick={(e) => {
                const r = regionAt(scene.regions, ...toLocal(e));
                // The base section; the inspector offers the states that exist.
                app.select(r ? { section: r.section, state: "" } : null);
              }}
              data-testid="scene"
            >
              <img
                src={scene.png}
                width={scene.width}
                height={scene.height}
                alt=""
                draggable={false}
                className={zoom > 1 ? "pixelated block" : "block"}
              />
              <TextLayer texts={scene.texts} />
              {selected.map((r, i) => (
                <Outline key={"s" + i} r={r} strong />
              ))}
              {hover && hover.section.toLowerCase() !== sel && <Outline r={hover} />}
            </div>
          </div>
        </div>
      )}
      <div className="pointer-events-none absolute bottom-3 left-3 flex items-center gap-2">
        {hover && (
          <span className="rounded-md border border-line bg-panel/90 px-2 py-1 font-mono text-[11px] backdrop-blur">
            {hover.section}
            {hover.state ? <span className="text-faint">({hover.state})</span> : null}
          </span>
        )}
        {busy && <span className="busy-dot h-2 w-2 rounded-full bg-accent" aria-label={t("stage.rendering")} />}
      </div>
    </div>
  );
}

function BitmapView({ app, zoom }) {
  const { t } = useTranslation();
  const [grid, setGrid] = useState(true);
  const { data, error } = useBitmap(app.bitmap, app.summary.revision);
  if (!app.bitmap) {
    return <div className="flex flex-1 items-center justify-center bg-stage text-muted">{t("stage.noBitmap")}</div>;
  }
  const z = Math.max(1, zoom * 4);
  return (
    <div className="flex min-h-0 flex-1 flex-col bg-stage">
      <div className="flex items-center gap-3 border-b border-line bg-panel px-3 py-2">
        <span className="font-mono text-[12px]">{app.bitmap}</span>
        {data && <span className="text-[12px] text-muted">{t("bitmap.info", { w: data.width, h: data.height, bpp: data.bpp })}</span>}
        <div className="flex-1" />
        <label className="flex items-center gap-1.5 text-[12px] text-muted">
          <input type="checkbox" checked={grid} onChange={(e) => setGrid(e.target.checked)} />
          {t("bitmap.grid")}
        </label>
        <button className="btn" onClick={() => app.exportBitmap(app.bitmap)}>
          <Download size={14} />
          {t("inspector.export")}
        </button>
        <button className="btn" onClick={() => app.replaceBitmap(app.bitmap)}>
          <ImageUp size={14} />
          {t("inspector.replace")}
        </button>
      </div>
      <div className="min-h-0 flex-1 overflow-auto">
        <div className="flex min-h-full min-w-full items-center justify-center p-8">
          {error && <div className="text-bad">{error}</div>}
          {data && (
            <div className="checker relative shrink-0" style={{ width: data.width * z, height: data.height * z, boxShadow: "var(--shadow)" }}>
              <img
                src={data.png}
                alt={app.bitmap}
                className="pixelated block"
                style={{ width: data.width * z, height: data.height * z }}
                draggable={false}
              />
              {grid && z >= 6 && (
                <div
                  className="pointer-events-none absolute inset-0"
                  style={{
                    backgroundImage:
                      "linear-gradient(to right, rgb(127 127 127 / .25) 1px, transparent 1px), linear-gradient(to bottom, rgb(127 127 127 / .25) 1px, transparent 1px)",
                    backgroundSize: `${z}px ${z}px`,
                  }}
                />
              )}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}

const ZOOMS = [1, 1.5, 2, 3, 4];

export default function Stage({ app }) {
  const { t } = useTranslation();
  const [zoom, setZoom] = useState(1);
  const step = (d) => setZoom((z) => ZOOMS[Math.min(ZOOMS.length - 1, Math.max(0, ZOOMS.indexOf(z) + d))]);
  const scenes = [
    ["desktop", t("stage.desktop")],
    ["controls", t("stage.controls")],
    ["startmenu", t("stage.startmenu")],
    ["bitmap", t("stage.bitmap")],
  ];
  return (
    <section className="flex min-h-0 flex-1 flex-col">
      <div className="flex h-10 shrink-0 items-center gap-2 border-b border-line bg-panel px-3">
        <div className="flex rounded-lg bg-panel-2 p-0.5" role="tablist">
          {scenes.map(([id, label], i) => (
            <button
              key={id}
              role="tab"
              aria-selected={app.scene === id}
              onClick={() => app.setScene(id)}
              title={`${label} (${i + 1})`}
              className={
                "rounded-md px-3 py-1 text-[12.5px] font-medium " +
                (app.scene === id ? "bg-panel-3 text-text shadow-sm" : "text-muted hover:text-text")
              }
            >
              {label}
            </button>
          ))}
        </div>
        {app.summary.previewing && (
          <span className="rounded-full bg-accent-soft px-2 py-0.5 text-[11.5px] font-medium text-accent">{t("stage.previewBadge")}</span>
        )}
        <div className="flex-1" />
        {app.scene !== "bitmap" && <span className="hidden text-[12px] text-faint xl:inline">{t("stage.clickHint")}</span>}
        <div className="flex items-center gap-1">
          <button className="btn btn-ghost btn-icon" onClick={() => step(-1)} aria-label={`${t("stage.zoom")} −`}>
            <Minus size={14} />
          </button>
          <span className="w-10 text-center text-[12px] tabular-nums text-muted">{Math.round(zoom * 100)}%</span>
          <button className="btn btn-ghost btn-icon" onClick={() => step(1)} aria-label={`${t("stage.zoom")} +`}>
            <Plus size={14} />
          </button>
        </div>
      </div>
      {app.scene === "bitmap" ? <BitmapView app={app} zoom={zoom} /> : <SceneView key={app.scene} app={app} kind={app.scene} zoom={zoom} />}
    </section>
  );
}
