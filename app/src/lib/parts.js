// Pure helpers around INI sections and values. No React, fully unit-tested.

/** Areas shown in the parts list, in display order. `match` gets the
 * lower-cased section name without state. First match wins. */
export const AREAS = [
  { id: "system", match: (s) => s === "sysmetrics" || s === "globals" || s === "documentation" || s === "colorscheme" || s.startsWith("colorscheme.") || s === "size" || s.startsWith("size.") || s === "file" || s.startsWith("file.") },
  { id: "window", match: (s) => s.startsWith("window") },
  { id: "taskbar", match: (s) => /^(taskbar|taskband|taskbandvert|taskbarvert|traynotify|traynotifyhoriz|traynotifyvert|traynotifyhorizopen|traynotifyvertopen|taskbandgroupmenu)(::|\.|$)/.test(s) },
  { id: "start", match: (s) => /^(start|startpanel|startmenu|moreprograms|startpanelpriv)(::|\.|$)/.test(s) },
  { id: "explorer", match: (s) => /^(explorerbar|placesbar|explorer|commandmodule|preview|navbar)(::|\.|$)/.test(s) },
  { id: "buttons", match: (s) => s.startsWith("button") },
  { id: "inputs", match: (s) => /^(edit|combobox|listbox|spin|datepicker)(\.|$)/.test(s) },
  { id: "scrollbars", match: (s) => s.startsWith("scrollbar") || s.startsWith("taskband::scrollbar") },
  { id: "tabs", match: (s) => s.startsWith("tab") },
  { id: "progress", match: (s) => s.startsWith("progress") || s.startsWith("trackbar") },
  { id: "bars", match: (s) => /^(rebar|toolbar|status|header|menu|menuband)(::|\.|$)/.test(s) || s.includes("::toolbar") || s.includes("::rebar") },
  { id: "lists", match: (s) => /^(listview|treeview)(\.|$)/.test(s) },
  { id: "other", match: () => true },
];

/** Splits `App::Class.Part(State)` into its pieces. */
export function splitSection(name) {
  const m = /^\s*(?:([^:]+)::)?([^.(]+)(?:\.([^(]+))?(?:\(([^)]*)\))?\s*$/.exec(name || "");
  if (!m) return { app: "", cls: name, part: "", state: "" };
  return { app: m[1] || "", cls: m[2] || "", part: m[3] || "", state: m[4] || "" };
}

/** Section name without its state suffix. */
export function baseSection(name) {
  return (name || "").replace(/\([^)]*\)\s*$/, "").trim();
}

export function areaOf(section) {
  const s = baseSection(section).toLowerCase();
  return AREAS.find((a) => a.match(s)).id;
}

/** Groups section names (from the `ini` command) by area. States are folded
 * into their base section, which keeps a `states` list. */
export function groupSections(sections) {
  const byBase = new Map();
  for (const sec of sections) {
    const base = baseSection(sec.name);
    const key = base.toLowerCase();
    if (!byBase.has(key)) byBase.set(key, { name: base, states: [], count: 0 });
    const item = byBase.get(key);
    const { state } = splitSection(sec.name);
    if (state) item.states.push(state);
    item.count += sec.entries?.length || 0;
  }
  const groups = AREAS.map((a) => ({ id: a.id, items: [] }));
  for (const item of byBase.values()) {
    groups.find((g) => g.id === areaOf(item.name)).items.push(item);
  }
  for (const g of groups) g.items.sort((a, b) => a.name.localeCompare(b.name));
  return groups.filter((g) => g.items.length > 0);
}

/** `r g b` (XP INI color) to `#rrggbb`, or null. */
export function iniToHex(value) {
  const parts = String(value || "")
    .trim()
    .split(/[\s,]+/)
    .map(Number);
  if (parts.length !== 3 || parts.some((n) => !Number.isInteger(n) || n < 0 || n > 255)) return null;
  return "#" + parts.map((n) => n.toString(16).padStart(2, "0")).join("");
}

export function hexToIni(hex) {
  const m = /^#?([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(String(hex || "").trim());
  if (!m) return null;
  return [m[1], m[2], m[3]].map((x) => parseInt(x, 16)).join(" ");
}

const IMAGE_KEY = /^(imagefile\d*|glyphimagefile|bgimagefile)$/i;
const MARGIN_KEY = /^(sizingmargins|contentmargins|captionmargins)$/i;
const BOOL_VALUE = /^(true|false)$/i;
const FONT_KEY = /font$/i;

/** Editor kind for a property. */
export function propKind(key, value) {
  if (IMAGE_KEY.test(key)) return "image";
  if (MARGIN_KEY.test(key)) return "margins";
  if (FONT_KEY.test(key)) return "font";
  if (BOOL_VALUE.test(String(value).trim())) return "bool";
  if (iniToHex(value) && !/^(offset|minsize|textshadowoffset|truesizestretchmark)$/i.test(key)) return "color";
  return "text";
}

/** Resource name of an image path, as packthem derives it. Mirrors
 * `image_resource_name` in the Rust core. */
export function imageResourceName(path) {
  return String(path || "")
    .trim()
    .replace(/[\\/. -]/g, "_")
    .toUpperCase();
}

export function parseMargins(value) {
  const n = String(value || "")
    .split(",")
    .map((x) => parseInt(x.trim(), 10));
  return n.length === 4 && n.every(Number.isFinite) ? n : [0, 0, 0, 0];
}

/** Hue (0-360) of a hex color, or null for greys. */
export function hexHue(hex) {
  const m = /^#?([0-9a-f]{6})$/i.exec(hex || "");
  if (!m) return null;
  const v = parseInt(m[1], 16);
  const r = ((v >> 16) & 255) / 255,
    g = ((v >> 8) & 255) / 255,
    b = (v & 255) / 255;
  const max = Math.max(r, g, b),
    min = Math.min(r, g, b);
  const d = max - min;
  if (d < 0.04) return null;
  let h;
  if (max === r) h = ((g - b) / d) % 6;
  else if (max === g) h = (b - r) / d + 2;
  else h = (r - g) / d + 4;
  return (h * 60 + 360) % 360;
}

/** Hit test: topmost region containing the point. */
export function regionAt(regions, x, y) {
  for (let i = regions.length - 1; i >= 0; i--) {
    const r = regions[i];
    if (x >= r.x && y >= r.y && x < r.x + r.w && y < r.y + r.h) return r;
  }
  return null;
}

/** Display font stack for an XP font name. Tahoma and Trebuchet ship with
 * macOS and Windows; the rest falls back to close relatives. */
export function fontStack(family) {
  const f = String(family || "").toLowerCase();
  if (f.includes("trebuchet")) return '"Trebuchet MS", Tahoma, Verdana, sans-serif';
  if (f.includes("franklin")) return '"Franklin Gothic Medium", "Franklin Gothic", "Arial Narrow", Arial, sans-serif';
  if (f.includes("verdana")) return "Verdana, Tahoma, sans-serif";
  if (f.includes("arial")) return "Arial, Helvetica, sans-serif";
  if (f.includes("segoe")) return '"Segoe UI", Tahoma, sans-serif';
  return `"${family}", Tahoma, Verdana, "Segoe UI", sans-serif`;
}

/** Views of the stage; the number keys follow this order. */
export const SCENES = ["desktop", "controls", "startmenu", "explorerbar", "bitmap"];

export const PRESETS = [
  { id: "violet", hue: 275 },
  { id: "emerald", hue: 150 },
  { id: "ruby", hue: 350 },
  { id: "amber", hue: 38 },
  { id: "teal", hue: 185 },
  { id: "graphite", hue: null, saturation: 0.08 },
  { id: "midnight", hue: 232, lightness: -0.18, saturation: 0.9 },
];
