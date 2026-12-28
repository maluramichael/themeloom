import { expect, it } from "vitest";
import de from "./de.json";
import en from "./en.json";
import { CURSORS, SOUNDS } from "../lib/desktop";

const keys = (o, at = "") =>
  o && typeof o === "object" ? Object.entries(o).flatMap(([k, v]) => keys(v, `${at}/${k}`)) : [at];

it("German and English have the same texts", () => {
  expect(keys(en).sort()).toEqual(keys(de).sort());
});

it("every cursor and sound has a name", () => {
  expect(Object.keys(de.export.cursorNames).sort()).toEqual([...CURSORS].sort());
  expect(Object.keys(de.export.soundNames).sort()).toEqual([...SOUNDS].sort());
});
