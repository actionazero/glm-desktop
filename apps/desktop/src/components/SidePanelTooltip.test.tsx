import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { SidePanel } from "./SidePanel";
import { useAppStore } from "../store/app";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async () => []),
  isTauri: () => true,
}));

beforeEach(() => {
  useAppStore.setState({
    locale: "fr",
    panelOpen: true,
    panelTab: "artifacts",
    artifact: null,
  });
  Object.defineProperty(window, "innerWidth", {
    value: 420,
    configurable: true,
    writable: true,
  });
});

afterEach(() => cleanup());

describe("Panneau — info-bulle fermer", () => {
  it("clampe l'info-bulle dans le viewport", () => {
    render(<SidePanel />);
    fireEvent.mouseEnter(screen.getByLabelText("Fermer le panneau"));
    const tooltip = screen.getByRole("tooltip");
    expect(tooltip.textContent).toContain("Fermer le panneau");
    expect(Number.parseFloat(tooltip.style.left)).toBeGreaterThanOrEqual(8);
    expect(Number.parseFloat(tooltip.style.width)).toBeLessThanOrEqual(404);
    fireEvent.mouseLeave(screen.getByLabelText("Fermer le panneau"));
    expect(screen.queryByRole("tooltip")).toBeNull();
  });
});
