import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Sparkles } from "lucide-react";
import { call } from "../lib/api";
import LookControls from "./LookControls";
import ScenePicture from "./ScenePicture";

const PREVIEW = { width: 520, height: 360 };

/** Generator of the start page: draws a new style, nothing has to be open. */
export default function GeneratorCard({ app }) {
  const { t } = useTranslation();
  const { looks, look, fail } = app;
  const [name, setName] = useState("");
  const [scene, setScene] = useState(null);
  const seq = useRef(0);

  useEffect(() => {
    if (!look) return;
    const my = ++seq.current;
    const timer = setTimeout(() => {
      call("render_look", { look, scene: "desktop", labels: t("scene", { returnObjects: true }), ...PREVIEW })
        .then((s) => my === seq.current && setScene(s))
        .catch((e) => my === seq.current && fail(t("errors.generic"), e));
    }, 60);
    return () => {
      clearTimeout(timer);
      seq.current++;
    };
  }, [look, fail, t]);

  if (!looks || !look) return null;

  return (
    <section
      className="flex flex-col gap-4 rounded-2xl border border-line bg-panel p-4"
      aria-label={t("generator.title")}
      data-testid="generator-card"
    >
      <div>
        <h2 className="text-[15px] font-semibold">{t("generator.title")}</h2>
        <p className="text-muted">{t("generator.intro")}</p>
      </div>
      <div className="relative mx-auto overflow-hidden rounded-lg bg-stage" style={PREVIEW} data-testid="generator-preview">
        {scene && <ScenePicture scene={scene} />}
      </div>
      <LookControls looks={looks} look={look} onChange={app.setLook} />
      <form
        className="flex items-center gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          app.generate(name.trim() || t("generator.defaultName"));
        }}
      >
        <input
          className="field h-7 flex-1"
          value={name}
          onChange={(e) => setName(e.target.value)}
          placeholder={t("generator.defaultName")}
          aria-label={t("generator.name")}
        />
        <button className="btn btn-primary" disabled={app.busy} data-testid="generator-create">
          <Sparkles size={15} />
          {t("generator.create")}
        </button>
      </form>
    </section>
  );
}
