import { Activity } from "lucide-react";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { Metric } from "./Metric";

describe("Metric", () => {
  it("shows label, value and hint, and filters when clicked", async () => {
    const user = userEvent.setup();
    const onSelect = vi.fn();
    render(
      <Metric
        label="Only noise"
        value={42}
        hint="The references disagree too"
        icon={<Activity aria-hidden="true" />}
        selected
        onSelect={onSelect}
      />
    );

    const button = screen.getByRole("button", { name: /Only noise.*42.*The references/s });
    expect(button).toHaveAttribute("aria-pressed", "true");
    await user.click(button);
    expect(onSelect).toHaveBeenCalled();
  });
});
