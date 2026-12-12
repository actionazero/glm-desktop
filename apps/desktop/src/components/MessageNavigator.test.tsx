import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { MessageNavigator } from "./MessageNavigator";
import { useAppStore } from "../store/app";

beforeEach(() => {
  useAppStore.setState({ locale: "fr" });
});

afterEach(() => {
  cleanup();
  document.body.innerHTML = "";
});

describe("MessageNavigator", () => {
  it("ne rend rien quand il est masqué", () => {
    const { container } = render(
      <MessageNavigator
        visible={false}
        position={1}
        total={2}
        onPrevious={() => undefined}
        onNext={() => undefined}
      />,
    );
    expect(container.firstChild).toBeNull();
  });

  it("affiche la position n / total", () => {
    render(
      <MessageNavigator
        visible
        position={3}
        total={12}
        onPrevious={() => undefined}
        onNext={() => undefined}
      />,
    );
    expect(screen.getByText("3 / 12")).toBeTruthy();
    expect(screen.getByRole("group", { name: "Navigation entre les messages" })).toBeTruthy();
  });

  it("désactive la flèche précédente sur le premier message", () => {
    render(
      <MessageNavigator
        visible
        position={1}
        total={5}
        onPrevious={() => undefined}
        onNext={() => undefined}
      />,
    );
    expect(
      (screen.getByLabelText("Message précédent") as HTMLButtonElement).disabled,
    ).toBe(true);
  });

  it("propose « sauter au plus récent » sur le dernier message", () => {
    const onNext = vi.fn();
    render(
      <MessageNavigator
        visible
        position={5}
        total={5}
        onPrevious={() => undefined}
        onNext={onNext}
      />,
    );
    fireEvent.click(screen.getByLabelText("Aller au message le plus récent"));
    expect(onNext).toHaveBeenCalledTimes(1);
  });

  it("appelle les callbacks précédent et suivant", () => {
    const onPrevious = vi.fn();
    const onNext = vi.fn();
    render(
      <MessageNavigator
        visible
        position={2}
        total={4}
        onPrevious={onPrevious}
        onNext={onNext}
      />,
    );
    fireEvent.click(screen.getByLabelText("Message précédent"));
    fireEvent.click(screen.getByLabelText("Message suivant"));
    expect(onPrevious).toHaveBeenCalledTimes(1);
    expect(onNext).toHaveBeenCalledTimes(1);
  });
});
