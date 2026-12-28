import { fontStack } from "../lib/parts";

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
          textDecoration: tx.font.underline ? "underline" : "none",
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

/** A scene from the backend: the image, and the texts on top of it. */
export default function ScenePicture({ scene, pixelated = false }) {
  return (
    <>
      <img
        src={scene.png}
        width={scene.width}
        height={scene.height}
        alt=""
        draggable={false}
        className={pixelated ? "pixelated block" : "block"}
      />
      <TextLayer texts={scene.texts} />
    </>
  );
}
