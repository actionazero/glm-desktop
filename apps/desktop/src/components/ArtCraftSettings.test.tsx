import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { ArtCraftSettings } from "./ArtCraftSettings";
import { useAppStore } from "../store/app";
import { createArtCraftMock, type ArtCraftE2EMock } from "../lib/artcraft";

let mockState: ArtCraftE2EMock;

beforeEach(() => {
  useAppStore.setState({ locale: "fr" });
  mockState = createArtCraftMock();
  (window as unknown as { __glmE2E?: { artcraft?: ArtCraftE2EMock } }).__glmE2E = {
    artcraft: mockState,
  };
});

afterEach(() => {
  cleanup();
  delete (window as unknown as { __glmE2E?: unknown }).__glmE2E;
});

describe("Réglages — ArtCraft", () => {
  it("affiche les 17 apps, la carte Studio non détectée et détaille une app", async () => {
    render(<ArtCraftSettings onNotice={() => undefined} />);
    expect(await screen.findByTestId("artcraft-card-photocraft")).toBeTruthy();
    expect(screen.getByTestId("artcraft-card-craft-anything")).toBeTruthy();
    const studio = screen.getByTestId("artcraft-card-artcraft-studio");
    expect(studio.textContent).toContain("Non détectée");
    const photo = screen.getByTestId("artcraft-card-photocraft");
    expect(photo.textContent).toContain("v0.24.6");
    expect(photo.textContent).toContain("MCP");
    expect(photo.textContent).toContain("12 outils MCP");
  });

  it("ouvre/arrête une app et pilote une action réelle simulée avec artefact", async () => {
    const notice = vi.fn();
    render(<ArtCraftSettings onNotice={notice} />);
    const photo = await screen.findByTestId("artcraft-card-photocraft");
    fireEvent.click(screen.getByTestId("artcraft-open-photocraft"));
    await waitFor(() =>
      expect(photo.textContent).toContain("Arrêter"),
    );
    expect(mockState.calls).toContain("open:photocraft");

    fireEvent.click(screen.getByTestId("artcraft-test-photocraft"));
    expect(await screen.findByTestId("artcraft-artifact-photocraft")).toBeTruthy();
    await waitFor(() =>
      expect(notice).toHaveBeenCalledWith(
        expect.stringContaining("PhotoCraft : 1 artefact"),
      ),
    );
    expect(mockState.calls).toContain("test:photocraft");

    fireEvent.click(screen.getByTestId("artcraft-open-photocraft"));
    await waitFor(() => expect(mockState.calls).toContain("stop:photocraft"));
  });
});
