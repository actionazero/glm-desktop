import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { startDotAnimation } from "./dotAnimation";

describe("ordonnanceur des animations d'avatars", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    document.body.className = "";
  });

  afterEach(() => {
    vi.useRealTimers();
    document.body.className = "";
  });

  it("respire, cligne et anime les états actifs sans animation SVG", () => {
    const stop = startDotAnimation();
    expect(document.body.classList.contains("dots-inhale")).toBe(true);

    // Respiration : inversion toutes les 4,5 s.
    vi.advanceTimersByTime(4500);
    expect(document.body.classList.contains("dots-inhale")).toBe(false);
    vi.advanceTimersByTime(4500);
    expect(document.body.classList.contains("dots-inhale")).toBe(true);

    // État actif (thinking/speaking) : oscillation rapide.
    const dot = document.createElement("span");
    dot.className = "dot dot--speaking";
    document.body.appendChild(dot);
    vi.advanceTimersByTime(900);
    expect(document.body.classList.contains("dots-tick")).toBe(true);

    // Clignement bref quand un avatar est présent (t = 10 s).
    vi.advanceTimersByTime(100);
    expect(document.body.classList.contains("dots-blink")).toBe(true);
    vi.advanceTimersByTime(100);
    expect(document.body.classList.contains("dots-blink")).toBe(false);

    stop();
    expect(document.body.classList.contains("dots-inhale")).toBe(false);
    expect(document.body.classList.contains("dots-blink")).toBe(false);
    expect(document.body.classList.contains("dots-tick")).toBe(false);
    dot.remove();
  });

  it("ne fait rien si les animations sont désactivées", () => {
    document.body.classList.add("no-animations");
    const stop = startDotAnimation();
    expect(document.body.classList.contains("dots-inhale")).toBe(false);
    vi.advanceTimersByTime(10000);
    expect(document.body.classList.contains("dots-blink")).toBe(false);
    stop();
  });
});
