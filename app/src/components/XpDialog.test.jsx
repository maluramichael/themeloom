import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { setTransport } from "../lib/api";
import XpDialog from "./XpDialog";

describe("XpDialog", () => {
  it("inspects the chosen DLL and writes a patched copy", async () => {
    const calls = [];
    setTransport(async (cmd, args) => {
      calls.push([cmd, args]);
      if (cmd === "uxtheme_inspect") return { version: "6.0.2900.5512", label: "Windows XP SP3", patched: false };
      if (cmd === "uxtheme_patch") return { version: "6.0.2900.5512", label: "Windows XP SP3", patched: true, output: args.output };
    });
    vi.spyOn(window, "prompt").mockReturnValueOnce("/xp/uxtheme.dll").mockReturnValueOnce("/xp/uxtheme-patched.dll");
    const app = { fail: vi.fn() };
    render(<XpDialog open onClose={() => {}} app={app} />);
    await userEvent.click(screen.getByTestId("xp-pick"));
    expect(await screen.findByText("Original")).toBeTruthy();
    await userEvent.click(screen.getByTestId("xp-write"));
    expect(await screen.findByTestId("xp-done")).toBeTruthy();
    expect(calls[1]).toEqual(["uxtheme_patch", { input: "/xp/uxtheme.dll", output: "/xp/uxtheme-patched.dll", restore: false }]);
    expect(app.fail).not.toHaveBeenCalled();
  });

  it("reports unknown files", async () => {
    setTransport(async () => {
      throw new Error("unknown uxtheme.dll build");
    });
    vi.spyOn(window, "prompt").mockReturnValueOnce("/x.dll");
    const app = { fail: vi.fn() };
    render(<XpDialog open onClose={() => {}} app={app} />);
    await userEvent.click(screen.getByTestId("xp-pick"));
    expect(app.fail).toHaveBeenCalled();
  });
});
