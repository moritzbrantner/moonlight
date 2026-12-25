import { Activity } from "lucide-react";
import type { Meta, StoryObj } from "@storybook/react-vite";
import { Metric } from "./Metric";

const meta = {
  title: "Components/Metric",
  component: Metric
} satisfies Meta<typeof Metric>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = {
  args: {
    label: "All",
    value: 42,
    hint: "Every comparison",
    icon: <Activity size={16} aria-hidden="true" />,
    selected: false,
    onSelect: () => undefined
  }
};

export const Selected: Story = {
  args: { ...Default.args, selected: true }
};
