import { describe, expect, it } from "vitest";
import {
  areaOf,
  baseSection,
  fontStack,
  groupSections,
  hexHue,
  hexToIni,
  imageResourceName,
  iniToHex,
  parseMargins,
  propKind,
  regionAt,
  splitSection,
} from "./parts";

describe("sections", () => {
  it("splits app, class, part and state", () => {
    expect(splitSection("TaskBand::Toolbar.Button(hot)")).toEqual({ app: "TaskBand", cls: "Toolbar", part: "Button", state: "hot" });
    expect(splitSection("Window")).toEqual({ app: "", cls: "Window", part: "", state: "" });
    expect(baseSection("Window.Caption(active)")).toBe("Window.Caption");
  });

  it("sorts sections into areas", () => {
    expect(areaOf("Window.CloseButton")).toBe("window");
    expect(areaOf("Start::Button")).toBe("start");
    expect(areaOf("StartPanel.UserPane")).toBe("start");
    expect(areaOf("TaskBar.BackgroundBottom")).toBe("taskbar");
    expect(areaOf("TrayNotifyHoriz::TrayNotify.Background")).toBe("taskbar");
    expect(areaOf("button.pushbutton(disabled)")).toBe("buttons");
    expect(areaOf("SysMetrics")).toBe("system");
    expect(areaOf("ExplorerBar.NormalGroupHead")).toBe("explorer");
    expect(areaOf("Something.Odd")).toBe("other");
  });

  it("folds states into their base section", () => {
    const groups = groupSections([
      { name: "Window.Caption", entries: [1, 2] },
      { name: "Window.Caption(active)", entries: [1] },
      { name: "button.pushbutton", entries: [1] },
    ]);
    const win = groups.find((g) => g.id === "window").items[0];
    expect(win).toMatchObject({ name: "Window.Caption", states: ["active"], count: 3 });
    expect(groups.map((g) => g.id)).toEqual(["window", "buttons"]);
  });
});

describe("values", () => {
  it("converts INI colors", () => {
    expect(iniToHex("51 94 168")).toBe("#335ea8");
    expect(iniToHex("300 0 0")).toBeNull();
    expect(iniToHex("Royale\\x.bmp")).toBeNull();
    expect(hexToIni("#335EA8")).toBe("51 94 168");
    expect(hexToIni("nope")).toBeNull();
  });

  it("picks editors", () => {
    expect(propKind("ImageFile", "Blue\\button.bmp")).toBe("image");
    expect(propKind("ImageFile3", "x.bmp")).toBe("image");
    expect(propKind("SizingMargins", "8, 8, 9, 9")).toBe("margins");
    expect(propKind("Transparent", "TRUE")).toBe("bool");
    expect(propKind("TextColor", "0 0 0")).toBe("color");
    expect(propKind("CaptionFont", "Trebuchet MS, 10, bold")).toBe("font");
    expect(propKind("ImageCount", "8")).toBe("text");
  });

  it("mirrors the core's image resource names", () => {
    expect(imageResourceName("Royale\\CloseButton.bmp")).toBe("ROYALE_CLOSEBUTTON_BMP");
    expect(imageResourceName(" Blue/start bar-x.bmp ")).toBe("BLUE_START_BAR_X_BMP");
  });

  it("parses margins and hues", () => {
    expect(parseMargins("5, 5, 1, 2")).toEqual([5, 5, 1, 2]);
    expect(parseMargins("garbage")).toEqual([0, 0, 0, 0]);
    expect(Math.round(hexHue("#335ea8"))).toBe(218);
    expect(hexHue("#808080")).toBeNull();
  });

  it("maps XP fonts to installed stacks", () => {
    expect(fontStack("Trebuchet MS")).toMatch(/^"Trebuchet MS"/);
    expect(fontStack("Franklin Gothic Medium")).toContain("Arial");
  });
});

describe("hit testing", () => {
  it("returns the topmost region", () => {
    const regions = [
      { x: 0, y: 0, w: 100, h: 100, section: "SysMetrics" },
      { x: 10, y: 10, w: 20, h: 20, section: "Window.CloseButton" },
    ];
    expect(regionAt(regions, 15, 15).section).toBe("Window.CloseButton");
    expect(regionAt(regions, 50, 50).section).toBe("SysMetrics");
    expect(regionAt(regions, 200, 5)).toBeNull();
  });
});
