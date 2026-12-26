import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { CopyBlock } from "./CopyBlock";

describe("CopyBlock", () => {
  it("copies the text and says so", async () => {
    const user = userEvent.setup();
    render(<CopyBlock label="Request" text="GET /regression" />);

    await user.click(screen.getByRole("button", { name: "Copy Request" }));
    expect(await navigator.clipboard.readText()).toBe("GET /regression");
    expect(screen.getByRole("status")).toHaveTextContent("Copied");
  });

  it("says when the browser refuses", async () => {
    const user = userEvent.setup();
    vi.spyOn(navigator.clipboard, "writeText").mockRejectedValue(new Error("denied"));
    render(<CopyBlock label="Request" text="GET /regression" />);

    await user.click(screen.getByRole("button", { name: "Copy Request" }));
    expect(await screen.findByText(/did not allow copying/)).toBeInTheDocument();
  });
});
