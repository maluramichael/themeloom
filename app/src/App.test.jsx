import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { setTransport } from "./lib/api";
import App from "./App";

const glass = { color: "#2670d6", gloss: 0.85, radius: 8, glow: 0.35, dark: false };
const neon = { color: "#be3cff", gloss: 0.4, radius: 12, glow: 1, dark: true };
const LOOKS = { presets: [{ id: "glass", look: glass }, { id: "neon", look: neon }], maxRadius: 12 };
const closed = { open: false, kind: "project", revision: 0, schemes: [], sizes: [] };
const doc = (more) => ({
  open: true,
  kind: "project",
  path: null,
  name: "Mine",
  dirty: true,
  bitmapCount: 0,
  revision: 1,
  schemes: [{ id: "NormalColor", name: "Default", hue: 210, explorerBar: true }],
  sizes: [{ id: "NormalSize", name: "Normal" }],
  desktop: { wallpaper: null, wallpaperPosition: "stretch", cursors: {}, sounds: {} },
  ...more,
});
const scene = { width: 520, height: 360, png: "data:,", regions: [], texts: [] };

globalThis.ResizeObserver ??= class {
  constructor(cb) {
    this.cb = cb;
  }
  observe() {
    this.cb([{ contentRect: { width: 800, height: 600 } }]);
  }
  disconnect() {}
};

/** Starts the app on a backend whose answers `replies` override. */
function start(replies = {}) {
  const calls = [];
  const answers = {
    summary: closed,
    looks: LOOKS,
    render_look: scene,
    render: scene,
    ini: { sections: [] },
    section: { props: [], chain: [], exists: true },
    bitmaps: [],
    ...replies,
  };
  setTransport(async (cmd, args) => {
    calls.push([cmd, args]);
    const a = answers[cmd];
    return typeof a === "function" ? a(args) : a;
  });
  render(<App />);
  return { calls, sent: (cmd) => calls.filter(([c]) => c === cmd).map(([, args]) => args) };
}

const paths = (...list) => list.reduce((spy, p) => spy.mockReturnValueOnce(p), vi.spyOn(window, "prompt"));

beforeEach(() => {
  localStorage.clear();
  vi.restoreAllMocks();
});

describe("without an open style", () => {
  it("draws a new style with the generator", async () => {
    const { sent } = start({ generate: doc() });
    await userEvent.click(await screen.findByTestId("preset-neon"));
    await waitFor(() => expect(sent("render_look").at(-1)?.look).toEqual(neon));
    await userEvent.type(screen.getByLabelText("Name des Styles"), "Nacht");
    await userEvent.click(screen.getByTestId("generator-create"));
    expect(sent("generate")).toEqual([{ name: "Nacht", look: neon }]);
    expect((await screen.findByTestId("doc-name")).textContent).toBe("Mine");
  });

  it("exports a project that is opened from the dialog", async () => {
    const { sent } = start({ open: doc({ path: "/p/mine", dirty: false }), export_theme: { name: "Mine", files: [] } });
    await userEvent.click(await screen.findByTestId("welcome-export"));
    paths("/p/mine", "/p/Mine.zip");
    await userEvent.click(screen.getByTestId("export-open-project"));
    expect(sent("open")).toEqual([{ path: "/p/mine" }]);
    await userEvent.click(await screen.findByTestId("export-run"));
    expect(sent("export_theme")).toEqual([{ path: "/p/Mine.zip", installer: true }]);
    expect(await screen.findByText("Exportiert: Mine.zip")).toBeTruthy();
    expect(screen.queryByTestId("export-dialog")).toBeNull();
    expect(JSON.parse(localStorage.getItem("themeloom.recent"))).toEqual(["/p/mine"]);
  });
});

describe("with an open document", () => {
  it("saves a project in place and asks where to put anything else", async () => {
    const { sent } = start({ summary: doc({ path: "/p/mine" }), save_project: doc({ path: "/p/mine", dirty: false }) });
    const prompt = vi.spyOn(window, "prompt");
    await userEvent.click(await screen.findByTestId("save"));
    expect(prompt).not.toHaveBeenCalled();
    expect(sent("save_project")).toEqual([{ path: "/p/mine" }]);

    paths("/p/other");
    await userEvent.click(screen.getByTestId("save-menu"));
    await userEvent.click(screen.getByText("Als Projektordner speichern …"));
    expect(prompt).toHaveBeenCalledWith("Projektordner speichern", "/p/Mine");
    expect(sent("save_project").at(-1)).toEqual({ path: "/p/other" });
  });

  it("says what a style file cannot hold", async () => {
    const style = doc({ kind: "style", path: "/x/A.msstyles" });
    const { sent } = start({
      summary: style,
      save_style: { summary: style, copy: false, withoutExplorerBar: true, withoutDesktop: true },
    });
    paths("/x/B.msstyles");
    await userEvent.click(await screen.findByTestId("save"));
    expect(sent("save_style")).toEqual([{ path: "/x/B.msstyles" }]);
    expect(await screen.findByText("Ohne Explorer-Leiste gespeichert")).toBeTruthy();
    expect(screen.getByText("Ohne Hintergrundbild, Mauszeiger und Sounds gespeichert")).toBeTruthy();
  });

  it("previews a generated style and takes it back", async () => {
    const { sent } = start({
      summary: doc(),
      preview_generate: doc({ previewing: true, revision: 2 }),
      cancel_preview: doc({ revision: 3 }),
    });
    await userEvent.click(await screen.findByTestId("generate-toggle"));
    await waitFor(() => expect(screen.getByTestId("generator-apply").disabled).toBe(false));
    expect(sent("preview_generate")).toEqual([{ look: glass }]);
    await userEvent.click(within(screen.getByTestId("generator-drawer")).getByText("Verwerfen"));
    await waitFor(() => expect(sent("cancel_preview")).toHaveLength(1));
    expect(sent("commit_preview")).toHaveLength(0);
  });

  it("chooses and removes the files of a theme", async () => {
    const desktop = { wallpaper: "hills.bmp", wallpaperPosition: "stretch", cursors: {}, sounds: { "Own/Event": "x.wav" } };
    const { sent } = start({ summary: doc({ desktop }), set_desktop: doc({ desktop }) });
    await userEvent.click(await screen.findByTestId("export-open"));
    const dialog = within(screen.getByTestId("export-dialog"));
    expect(dialog.getByText("Own/Event")).toBeTruthy();
    paths("/c/a.cur");
    await userEvent.click(dialog.getByTestId("pick-cursor-Arrow"));
    await userEvent.click(dialog.getByLabelText("Hintergrundbild: Entfernen"));
    await userEvent.selectOptions(dialog.getByLabelText("Position des Hintergrundbilds"), "tile");
    expect(sent("set_desktop")).toEqual([
      { slot: "cursor", key: "Arrow", path: "/c/a.cur" },
      { slot: "wallpaper", path: null },
      { slot: "position", value: "tile" },
    ]);
  });

  it("shows the Explorer bar and edits the part under the mouse", async () => {
    const region = { x: 0, y: 0, w: 520, h: 360, section: "sectionss.button#header", state: "selected" };
    const value = "gradient(rgb(1,2,3), rgb(4,5,6), 1)";
    const { sent } = start({
      summary: doc(),
      render: { ...scene, regions: [region] },
      explorer_part: { props: [{ key: "background", value, colors: ["#010203", "#040506"] }] },
      set_explorer_value: doc({ revision: 2 }),
    });
    await screen.findByTestId("doc-name");
    await userEvent.keyboard("4");
    await waitFor(() => expect(sent("render").at(-1).scene).toBe("explorerbar"));
    await userEvent.click(await screen.findByTestId("scene"));
    const field = await screen.findByLabelText("background 2 hex");
    expect(sent("explorer_part").at(-1)).toEqual({ scheme: "NormalColor", section: region.section, state: "selected" });
    await userEvent.clear(field);
    await userEvent.type(field, "#ff0000{Enter}");
    expect(sent("set_explorer_value")).toEqual([
      { scheme: "NormalColor", section: region.section, state: "selected", key: "background", value: "#ff0000", index: 1 },
    ]);
  });

  it("explains a missing Explorer bar instead of failing", async () => {
    const schemes = [{ id: "Metallic", name: "Silver", hue: null, explorerBar: false }];
    const { sent } = start({ summary: doc({ schemes }) });
    await screen.findByTestId("doc-name");
    await act(() => userEvent.click(screen.getByText("Explorer-Leiste", { selector: "[role=tab]" })));
    expect(await screen.findByTestId("no-explorer-bar")).toBeTruthy();
    expect(sent("render").some((a) => a.scene === "explorerbar")).toBe(false);
  });
});
