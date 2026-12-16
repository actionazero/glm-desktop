import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { Markdown } from "./Markdown";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async () => undefined),
  isTauri: () => true,
}));

afterEach(() => {
  cleanup();
  vi.mocked(invoke).mockClear();
});

describe("Markdown — liens externes", () => {
  it("ouvre un lien Markdown via le backend Tauri sans naviguer la WebView", async () => {
    render(<Markdown content="Voir [le blog](https://example.com/article) maintenant." />);
    const link = screen.getByRole("link", { name: "le blog" });
    const event = new MouseEvent("click", { bubbles: true, cancelable: true });
    link.dispatchEvent(event);
    expect(event.defaultPrevented).toBe(true);
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("open_external_url", {
        url: "https://example.com/article",
      }),
    );
  });

  it("gère aussi les URL nues (autolink GFM) et les liens mailto", async () => {
    render(<Markdown content="https://example.org/page et [écrire](mailto:test@example.com)" />);
    const bare = screen.getByRole("link", { name: "https://example.org/page" });
    fireEvent.click(bare);
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("open_external_url", {
        url: "https://example.org/page",
      }),
    );
    vi.mocked(invoke).mockClear();
    fireEvent.click(screen.getByRole("link", { name: "écrire" }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("open_external_url", {
        url: "mailto:test@example.com",
      }),
    );
  });

  it("n'ouvre pas les schémas dangereux", () => {
    const { container } = render(<Markdown content="[danger](javascript:alert(1))" />);
    const link = container.querySelector("a");
    expect(link).not.toBeNull();
    expect(link?.getAttribute("href") ?? "").not.toMatch(/^javascript:/i);
    fireEvent.click(link!);
    expect(invoke).not.toHaveBeenCalled();
  });
});
