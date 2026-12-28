import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Check, X } from "lucide-react";
import LookControls from "./LookControls";

/** Generator in the editor: the open document gets a newly drawn style. */
export default function GeneratorDrawer({ app }) {
  const { t } = useTranslation();
  const { looks, look } = app;
  const [busy, setBusy] = useState(true);
  const [shown, setShown] = useState(false);
  const committed = useRef(false);
  const seq = useRef(0);
  // A new style has one color scheme. Discarding goes back to the chosen one.
  const [scheme] = useState(app.scheme);

  useEffect(() => {
    if (!look) return;
    const my = ++seq.current;
    setBusy(true);
    const timer = setTimeout(async () => {
      const res = await app.previewLook(look);
      if (my !== seq.current) return;
      setBusy(false);
      setShown(!!res);
    }, 70);
    return () => clearTimeout(timer);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [look]);

  // Closing without applying discards the preview.
  useEffect(
    () => () => {
      seq.current++;
      if (!committed.current) app.cancelPreview().then(() => app.setScheme(scheme));
    },
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [],
  );

  const apply = async () => {
    committed.current = true;
    await app.commitPreview();
    app.setDrawer(null);
  };

  if (!looks || !look) return null;

  return (
    <div
      className="rise @container shrink-0 border-t border-line bg-panel px-4 py-3"
      role="dialog"
      aria-label={t("generator.title")}
      data-testid="generator-drawer"
    >
      <div className="grid items-start gap-4 @3xl:grid-cols-[minmax(0,1fr)_220px] @3xl:gap-6">
        <LookControls looks={looks} look={look} onChange={app.setLook} />
        <div className="flex h-full items-end gap-3 @3xl:flex-col @3xl:items-stretch">
          <p className="text-[12px] text-muted">{t("generator.replaces")}</p>
          <div className="mt-auto flex flex-1 items-center justify-end gap-2 @3xl:flex-none">
            {busy && <span className="busy-dot h-2 w-2 rounded-full bg-accent" aria-label={t("recolor.working")} />}
            <button className="btn" onClick={() => app.setDrawer(null)}>
              <X size={14} />
              {t("recolor.discard")}
            </button>
            <button className="btn btn-primary" onClick={apply} disabled={busy || !shown} data-testid="generator-apply">
              <Check size={14} />
              {t("recolor.apply")}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
