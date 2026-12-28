import { inTauri } from "./api";

const STYLE_FILTER = { name: "Visual Style", extensions: ["msstyles"] };
const IMAGE_FILTER = { name: "PNG / BMP", extensions: ["png", "bmp"] };

// In the browser build (development only) the dev server reads paths on the
// local machine, so a path prompt stands in for the native dialogs.
async function dialog() {
  return import("@tauri-apps/plugin-dialog");
}

export async function pickStyle(title) {
  if (!inTauri) return window.prompt(title, localStorage.getItem("themeloom.lastPath") || "") || null;
  const { open } = await dialog();
  const p = await open({ title, multiple: false, directory: false, filters: [STYLE_FILTER] });
  return typeof p === "string" ? p : null;
}

export async function pickProject(title) {
  if (!inTauri) return window.prompt(title, localStorage.getItem("themeloom.lastPath") || "") || null;
  const { open } = await dialog();
  const p = await open({ title, multiple: false, directory: true });
  return typeof p === "string" ? p : null;
}

export async function pickSave(title, defaultPath) {
  return pickTarget(title, defaultPath, [STYLE_FILTER]);
}

/** Where to write something new. A folder has no filter. */
export async function pickTarget(title, defaultPath, filters = []) {
  if (!inTauri) return window.prompt(title, defaultPath) || null;
  const { save } = await dialog();
  return (await save({ title, defaultPath, filters })) || null;
}

export const ZIP_FILTER = { name: "ZIP", extensions: ["zip"] };

/** File types XP takes for wallpaper, cursors and sounds. */
const DESKTOP_FILTERS = {
  wallpaper: { name: "BMP / JPEG", extensions: ["bmp", "jpg", "jpeg"] },
  cursor: { name: "CUR / ANI", extensions: ["cur", "ani"] },
  sound: { name: "WAV", extensions: ["wav"] },
};

export async function pickDesktopFile(title, slot) {
  if (!inTauri) return window.prompt(title, "") || null;
  const { open } = await dialog();
  const p = await open({ title, multiple: false, filters: [DESKTOP_FILTERS[slot]] });
  return typeof p === "string" ? p : null;
}

export async function pickImage(title) {
  if (!inTauri) return window.prompt(title, "") || null;
  const { open } = await dialog();
  const p = await open({ title, multiple: false, filters: [IMAGE_FILTER] });
  return typeof p === "string" ? p : null;
}

export async function pickImageSave(title, defaultPath) {
  if (!inTauri) return window.prompt(title, defaultPath) || null;
  const { save } = await dialog();
  return (await save({ title, defaultPath, filters: [IMAGE_FILTER] })) || null;
}

/** Subscribes to files dropped on the window (Tauri only). Returns unlisten. */
export async function onFileDrop(handler, onHover) {
  if (!inTauri) return () => {};
  const { getCurrentWebview } = await import("@tauri-apps/api/webview");
  return getCurrentWebview().onDragDropEvent((e) => {
    const p = e.payload;
    if (p.type === "over" || p.type === "enter") onHover?.(true);
    else if (p.type === "leave") onHover?.(false);
    else if (p.type === "drop") {
      onHover?.(false);
      const file = p.paths?.find((x) => x.toLowerCase().endsWith(".msstyles")) || p.paths?.[0];
      if (file) handler(file);
    }
  });
}

const RECENT_KEY = "themeloom.recent";

export function recentFiles() {
  try {
    return JSON.parse(localStorage.getItem(RECENT_KEY) || "[]");
  } catch {
    return [];
  }
}

export function rememberFile(path) {
  const list = [path, ...recentFiles().filter((p) => p !== path)].slice(0, 8);
  localStorage.setItem(RECENT_KEY, JSON.stringify(list));
  localStorage.setItem("themeloom.lastPath", path);
  return list;
}

export function baseName(path) {
  return path.split(/[\\/]/).pop();
}

/** Folder of a path, with the separator at its end; empty if it has none. */
export function folderOf(path) {
  return /^.*[\\/]/.exec(path || "")?.[0] || "";
}

export function isStyleFile(path) {
  return /\.msstyles$/i.test(path);
}

/** Yes/no question; native dialog in Tauri. */
export async function confirmDialog(title, body, okLabel, cancelLabel) {
  if (!inTauri) return window.confirm(`${title}\n\n${body}`);
  const { ask } = await dialog();
  return ask(body, { title, kind: "warning", okLabel, cancelLabel });
}

const DLL_FILTER = { name: "uxtheme.dll", extensions: ["dll"] };

export async function pickDll(title) {
  if (!inTauri) return window.prompt(title, "") || null;
  const { open } = await dialog();
  const p = await open({ title, multiple: false, filters: [DLL_FILTER] });
  return typeof p === "string" ? p : null;
}

export async function pickDllSave(title, defaultPath) {
  if (!inTauri) return window.prompt(title, defaultPath) || null;
  const { save } = await dialog();
  return (await save({ title, defaultPath, filters: [DLL_FILTER] })) || null;
}
