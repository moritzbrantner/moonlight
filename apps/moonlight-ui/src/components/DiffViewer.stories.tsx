import type { Meta, StoryObj } from "@storybook/react-vite";
import { demoRuns } from "../demoData";
import { runFixture } from "../test/fixtures";
import { differencesOf } from "../utils/run";
import { DiffViewer } from "./DiffViewer";

const meta = {
  title: "Components/DiffViewer",
  component: DiffViewer
} satisfies Meta<typeof DiffViewer>;

export default meta;
type Story = StoryObj<typeof meta>;

export const WithDiffs: Story = {
  args: {
    differences: differencesOf(runFixture),
    hasSecondary: true
  }
};

export const RealAndNoise: Story = {
  args: {
    differences: differencesOf(demoRuns[1]),
    hasSecondary: true
  }
};

export const Empty: Story = {
  args: {
    differences: [],
    hasSecondary: true
  }
};
