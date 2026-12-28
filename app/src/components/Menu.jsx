import { useEffect, useRef, useState } from "react";

/** Button with a list of actions: `items` are `{ id, icon, label, onSelect }`. */
export default function Menu({ label, title, className = "btn", items, testId, children }) {
  const [open, setOpen] = useState(false);
  const root = useRef(null);

  useEffect(() => {
    if (!open) return;
    const onDown = (e) => !root.current?.contains(e.target) && setOpen(false);
    const onKey = (e) => {
      if (e.key !== "Escape") return;
      // Only the menu closes, not what lies below it.
      e.stopPropagation();
      setOpen(false);
    };
    document.addEventListener("mousedown", onDown);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", onDown);
      document.removeEventListener("keydown", onKey);
    };
  }, [open]);

  return (
    <div ref={root} className="relative" onBlur={(e) => e.relatedTarget && !root.current?.contains(e.relatedTarget) && setOpen(false)}>
      <button
        className={className}
        onClick={() => setOpen(!open)}
        aria-haspopup="menu"
        aria-expanded={open}
        aria-label={label}
        title={title || label}
        data-testid={testId}
      >
        {children}
      </button>
      {open && (
        <div
          role="menu"
          className="absolute right-0 top-full z-40 mt-1 flex min-w-[220px] flex-col rounded-lg border border-line-strong bg-panel p-1"
          style={{ boxShadow: "var(--shadow)" }}
        >
          {items.map(({ id, icon: Icon, label: text, onSelect }) => (
            <button
              key={id}
              role="menuitem"
              className="flex items-center gap-2 whitespace-nowrap rounded-md px-2 py-1.5 text-left text-[12.5px] hover:bg-panel-3"
              onClick={() => {
                setOpen(false);
                onSelect();
              }}
            >
              <Icon size={15} className="shrink-0 text-muted" />
              {text}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
