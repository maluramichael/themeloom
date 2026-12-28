import { useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { ChevronRight, Search } from "lucide-react";
import { call } from "../lib/api";
import { groupSections } from "../lib/parts";
import { useBitmap } from "../lib/useBitmap";

function useIni(app) {
  const [ini, setIni] = useState(null);
  const rev = app.summary?.revision;
  useEffect(() => {
    if (!app.scheme || !app.size) return;
    let alive = true;
    call("ini", { scheme: app.scheme, size: app.size })
      .then((d) => alive && setIni(d))
      .catch(() => alive && setIni(null));
    return () => {
      alive = false;
    };
  }, [app.scheme, app.size, rev]);
  return ini;
}

function PartsList({ app, filter }) {
  const { t } = useTranslation();
  const ini = useIni(app);
  const [closed, setClosed] = useState({});
  const groups = useMemo(() => {
    if (!ini) return [];
    const f = filter.trim().toLowerCase();
    return groupSections(ini.sections)
      .map((g) => ({ ...g, items: f ? g.items.filter((i) => i.name.toLowerCase().includes(f)) : g.items }))
      .filter((g) => g.items.length);
  }, [ini, filter]);
  const sel = app.selection?.section?.toLowerCase();

  if (ini && groups.length === 0) return <div className="px-3 py-4 text-muted">{t("parts.empty")}</div>;

  return (
    <div className="pb-4" data-testid="parts-list">
      {groups.map((g) => {
        const isClosed = closed[g.id] && !filter;
        return (
          <div key={g.id} className="mt-1">
            <button
              className="flex w-full items-center gap-1 px-2 py-1 text-left text-[12px] font-semibold text-muted hover:text-text"
              onClick={() => setClosed((c) => ({ ...c, [g.id]: !c[g.id] }))}
              aria-expanded={!isClosed}
            >
              <ChevronRight size={13} className={"transition-transform " + (isClosed ? "" : "rotate-90")} />
              <span className="flex-1">{t(`parts.areas.${g.id}`)}</span>
              <span className="text-[11px] font-normal text-faint">{g.items.length}</span>
            </button>
            {!isClosed && (
              <ul>
                {g.items.map((item) => {
                  const active = sel === item.name.toLowerCase();
                  return (
                    <li key={item.name}>
                      <button
                        className={
                          "flex w-full items-center gap-2 py-[3px] pl-7 pr-2 text-left font-mono text-[11.5px] " +
                          (active ? "bg-accent-soft text-text" : "text-muted hover:bg-panel-2 hover:text-text")
                        }
                        onClick={() => app.select({ section: item.name, state: "" })}
                        title={item.name}
                      >
                        <span className="min-w-0 flex-1 truncate">{item.name}</span>
                        {item.states.length > 0 && (
                          <span className="shrink-0 rounded bg-panel-3 px-1 text-[10px] text-faint">+{item.states.length}</span>
                        )}
                      </button>
                    </li>
                  );
                })}
              </ul>
            )}
          </div>
        );
      })}
    </div>
  );
}

function Thumb({ name, revision, selected, onClick }) {
  const ref = useRef(null);
  const [visible, setVisible] = useState(false);
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const io = new IntersectionObserver(([e]) => e.isIntersecting && setVisible(true), { rootMargin: "200px" });
    io.observe(el);
    return () => io.disconnect();
  }, []);
  const { data } = useBitmap(name, revision, { enabled: visible });
  return (
    <button
      ref={ref}
      onClick={onClick}
      className={
        "flex w-full items-center gap-2 px-2 py-1 text-left " +
        (selected ? "bg-accent-soft" : "hover:bg-panel-2")
      }
      title={name}
    >
      <span className="checker flex h-9 w-12 shrink-0 items-center justify-center overflow-hidden rounded border border-line">
        {data && <img src={data.png} alt="" className="pixelated max-h-full max-w-full" draggable={false} />}
      </span>
      <span className="min-w-0 flex-1">
        <span className="block truncate font-mono text-[11px]">{name}</span>
        {data && (
          <span className="block text-[10.5px] text-faint">
            {data.width}×{data.height} · {data.bpp} bit
          </span>
        )}
      </span>
    </button>
  );
}

function BitmapList({ app, filter }) {
  const { t } = useTranslation();
  const [list, setList] = useState([]);
  const rev = app.summary?.revision;
  useEffect(() => {
    let alive = true;
    call("bitmaps")
      .then((l) => alive && setList(l))
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, [rev]);
  const f = filter.trim().toLowerCase();
  const shown = f ? list.filter((b) => b.name.toLowerCase().includes(f)) : list;
  if (shown.length === 0) return <div className="px-3 py-4 text-muted">{t("parts.empty")}</div>;
  return (
    <div className="pb-4" data-testid="bitmap-list">
      {shown.map((b) => (
        <Thumb
          key={b.name}
          name={b.name}
          revision={rev}
          selected={app.bitmap === b.name}
          onClick={() => app.selectBitmap(b.name)}
        />
      ))}
    </div>
  );
}

export default function Sidebar({ app }) {
  const { t } = useTranslation();
  const [tab, setTab] = useState("parts");
  const [filter, setFilter] = useState("");
  return (
    <aside className="flex w-[210px] shrink-0 flex-col border-r xl:w-[260px] border-line bg-panel">
      <div className="flex gap-1 px-2 pt-2" role="tablist">
        {[
          ["parts", t("parts.title")],
          ["bitmaps", `${t("parts.bitmaps")} · ${app.summary.bitmapCount}`],
        ].map(([id, label]) => (
          <button
            key={id}
            role="tab"
            aria-selected={tab === id}
            onClick={() => setTab(id)}
            className={
              "flex-1 rounded-md px-2 py-1.5 text-[12.5px] font-medium " +
              (tab === id ? "bg-panel-3 text-text" : "text-muted hover:text-text")
            }
          >
            {label}
          </button>
        ))}
      </div>
      <div className="relative px-2 py-2">
        <Search size={14} className="pointer-events-none absolute left-4 top-1/2 -translate-y-1/2 text-faint" />
        <input
          className="field w-full pl-7"
          placeholder={t("parts.search")}
          value={filter}
          onChange={(e) => setFilter(e.target.value)}
          aria-label={t("parts.search")}
        />
      </div>
      <div className="min-h-0 flex-1 overflow-y-auto">
        {tab === "parts" ? <PartsList app={app} filter={filter} /> : <BitmapList app={app} filter={filter} />}
      </div>
    </aside>
  );
}
