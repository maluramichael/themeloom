import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import Welcome from "./Welcome";

describe("Welcome", () => {
  it("opens recent files and the file picker", async () => {
    const app = { recent: ["/x/Royale.msstyles", "/x/mytheme"], openPath: vi.fn(), openDialog: vi.fn(), openProjectDialog: vi.fn(), busy: false };
    render(<Welcome app={app} />);
    await userEvent.click(screen.getByText("Royale.msstyles"));
    expect(app.openPath).toHaveBeenCalledWith("/x/Royale.msstyles");
    await userEvent.click(screen.getByText("mytheme"));
    expect(app.openPath).toHaveBeenCalledWith("/x/mytheme");
    await userEvent.click(screen.getByTestId("open-drop"));
    expect(app.openDialog).toHaveBeenCalled();
    await userEvent.click(screen.getByTestId("open-project"));
    expect(app.openProjectDialog).toHaveBeenCalled();
    expect(screen.getByText("Visual Styles für Windows XP")).toBeTruthy();
  });
});
