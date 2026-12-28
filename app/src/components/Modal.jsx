import { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import { X } from "lucide-react";

/** Dialog above everything else. Escape and a click outside close it. */
export default function Modal({ icon: Icon, title, intro, onClose, testId, children }) {
  const { t } = useTranslation();
  const box = useRef(null);

  useEffect(() => {
    const onKey = (e) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    box.current?.focus();
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-6"
      onMouseDown={(e) => e.target === e.currentTarget && onClose()}
    >
      <div
        ref={box}
        tabIndex={-1}
        role="dialog"
        aria-modal="true"
        aria-labelledby={`${testId}-title`}
        className="rise flex max-h-full w-full max-w-[560px] flex-col rounded-2xl border border-line bg-panel outline-none"
        style={{ boxShadow: "var(--shadow)" }}
        data-testid={testId}
      >
        <div className="flex items-start gap-3 p-5 pb-3">
          <div className="mt-0.5 rounded-lg bg-accent-soft p-2 text-accent">
            <Icon size={18} />
          </div>
          <div className="min-w-0 flex-1">
            <h2 id={`${testId}-title`} className="text-[15px] font-semibold">
              {title}
            </h2>
            <p className="mt-1 text-muted">{intro}</p>
          </div>
          <button className="btn btn-ghost btn-icon" onClick={onClose} aria-label={t("dialog.close")}>
            <X size={16} />
          </button>
        </div>
        <div className="min-h-0 overflow-y-auto px-5 pb-5">{children}</div>
      </div>
    </div>
  );
}
