import { CheckCircle2, AlertTriangle, X } from "lucide-react";

export default function Toasts({ toasts, onDismiss }) {
  return (
    <div className="pointer-events-none fixed bottom-4 right-4 z-50 flex w-[360px] flex-col gap-2" aria-live="polite">
      {toasts.map((t) => (
        <div
          key={t.id}
          role={t.kind === "error" ? "alert" : "status"}
          className="rise pointer-events-auto flex gap-3 rounded-xl border border-line bg-panel p-3 pr-2"
          style={{ boxShadow: "var(--shadow)" }}
        >
          {t.kind === "error" ? (
            <AlertTriangle size={18} className="mt-0.5 shrink-0 text-bad" />
          ) : (
            <CheckCircle2 size={18} className="mt-0.5 shrink-0 text-ok" />
          )}
          <div className="min-w-0 flex-1">
            <div className="font-medium">{t.text}</div>
            {t.detail && <div className="mt-0.5 break-words text-[12px] text-muted">{t.detail}</div>}
          </div>
          <button className="btn btn-ghost btn-icon h-6 w-6" onClick={() => onDismiss(t.id)} aria-label="×">
            <X size={14} />
          </button>
        </div>
      ))}
    </div>
  );
}
