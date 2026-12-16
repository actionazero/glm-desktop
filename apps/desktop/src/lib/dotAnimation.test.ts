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

  it("anime la bouche quand l'avatar parle, cligne et bouge sans zoom ni animation SVG", () => {
    const stop = startDotAnimation();
    // Aucun zoom avant/arrière au repos : pas de classe de respiration.
    expect(document.body.classList.contains("dots-inhale")).toBe(false);

    // État actif (speaking) : la bouche s'ouvre et se ferme, l'avatar ne zoome pas.
    const dot = document.createElement("span");
    dot.className = "dot dot--speaking";
    document.body.appendChild(dot);
    vi.advanceTimersByTime(160);
    expect(document.body.classList.contains("dots-talk")).toBe(true);
    expect(document.body.classList.contains("dots-inhale")).toBe(false);
    vi.advanceTimersByTime(160);
    expect(document.body.classList.contains("dots-talk")).toBe(false);
    expect(document.body.classList.contains("dots-inhale")).toBe(false);

    // État actif (thinking/speaking) : léger déplacement périodique.
    vi.advanceTimersByTime(580);
    expect(document.body.classList.contains("dots-tick")).toBe(true);

    // Clignement bref quand un avatar est présent (t = 5 s).
    vi.advanceTimersByTime(4100);
    expect(document.body.classList.contains("dots-blink")).toBe(true);
    vi.advanceTimersByTime(100);
    expect(document.body.classList.contains("dots-blink")).toBe(false);

    stop();
    expect(document.body.classList.contains("dots-blink")).toBe(false);
    expect(document.body.classList.contains("dots-talk")).toBe(false);
    expect(document.body.classList.contains("dots-tick")).toBe(false);
    dot.remove();
  });

  it("ne fait rien si les animations sont désactivées", () => {
    document.body.classList.add("no-animations");
    const dot = document.createElement("span");
    dot.className = "dot dot--speaking";
    document.body.appendChild(dot);
    const stop = startDotAnimation();
    expect(document.body.classList.contains("dots-inhale")).toBe(false);
    vi.advanceTimersByTime(10000);
    expect(document.body.classList.contains("dots-blink")).toBe(false);
    expect(document.body.classList.contains("dots-talk")).toBe(false);
    expect(document.body.classList.contains("dots-tick")).toBe(false);
    expect(document.body.classList.contains("dots-inhale")).toBe(false);
    stop();
    dot.remove();
  });
});
