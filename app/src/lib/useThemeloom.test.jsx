import { describe, expect, it, vi, beforeEach } from "vitest";
import { act, renderHook, waitFor } from "@testing-library/react";
import { setTransport } from "./api";
import { useThemeloom } from "./useThemeloom";

const doc = (dirty) => ({ open: true, dirty, name: "Royale", fileName: "R.msstyles", schemes: [{ id: "NormalColor" }], sizes: [{ id: "NormalSize" }], revision: 1 });

describe("unsaved changes", () => {
  let calls;
  beforeEach(() => {
    calls = [];
    setTransport(async (cmd, args) => {
      calls.push(cmd);
      if (cmd === "summary") return doc(true);
      if (cmd === "open") return { ...doc(false), name: args.path };
      if (cmd === "close") return { open: false, revision: 2 };
      return null;
    });
  });

  it("keeps the document when the user cancels", async () => {
    const confirm = vi.spyOn(window, "confirm").mockReturnValue(false);
    const { result } = renderHook(() => useThemeloom());
    await waitFor(() => expect(result.current.summary?.dirty).toBe(true));
    await act(() => result.current.openPath("/other.msstyles"));
    await act(() => result.current.close());
    expect(confirm).toHaveBeenCalledTimes(2);
    expect(calls).not.toContain("open");
    expect(calls).not.toContain("close");
  });

  it("opens after the user agrees", async () => {
    vi.spyOn(window, "confirm").mockReturnValue(true);
    const { result } = renderHook(() => useThemeloom());
    await waitFor(() => expect(result.current.summary?.dirty).toBe(true));
    await act(() => result.current.openPath("/other.msstyles"));
    expect(calls).toContain("open");
    expect(result.current.summary.dirty).toBe(false);
  });
});
