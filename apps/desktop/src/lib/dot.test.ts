import { describe, expect, it } from "vitest";
import { createDot, hashSeed, mouthPath, smoothPath } from "./dot";

describe("hashSeed", () => {
  it("est stable et déterministe", () => {
    expect(hashSeed("glm")).toBe(hashSeed("glm"));
    expect(hashSeed("glm")).not.toBe(hashSeed("coder"));
  });

  it("renvoie un entier 32 bits non signé", () => {
    const hash = hashSeed("researcher");
    expect(Number.isInteger(hash)).toBe(true);
    expect(hash).toBeGreaterThanOrEqual(0);
    expect(hash).toBeLessThanOrEqual(0xffffffff);
  });
});

describe("createDot", () => {
  it("génère le même avatar pour le même seed", () => {
    const a = createDot("glm");
    const b = createDot("glm");
    expect(a).toEqual(b);
  });

  it("génère des avatars différents pour des seeds différents", () => {
    const a = createDot("glm");
    const b = createDot("coder");
    expect(JSON.stringify(a)).not.toBe(JSON.stringify(b));
  });

  it("écarte assez les yeux larges et les montures de lunettes", () => {
    for (let index = 0; index < 200; index += 1) {
      const dot = createDot(`seed-${index}`);
      if (dot.eyeStyle === "wide") {
        // Deux yeux larges font 12,8 de large : sans cet écart ils fusionnent.
        expect(dot.eyeGap).toBeGreaterThanOrEqual(14);
      }
      if (dot.accessory === "glasses") {
        // Les deux verres (rayon ≈ 8,4) doivent rester distincts.
        expect(dot.eyeGap).toBeGreaterThanOrEqual(17);
      }
    }
  });

  it("produit 10 points dans le cadre 0-100", () => {
    const dot = createDot("researcher");
    expect(dot.points).toHaveLength(10);
    for (const [x, y] of dot.points) {
      expect(x).toBeGreaterThan(0);
      expect(x).toBeLessThan(100);
      expect(y).toBeGreaterThan(0);
      expect(y).toBeLessThan(100);
    }
  });
});

describe("smoothPath", () => {
  it("produit un chemin SVG fermé et valide", () => {
    const path = smoothPath(createDot("glm").points);
    expect(path.startsWith("M")).toBe(true);
    expect(path.endsWith("Z")).toBe(true);
    expect(path).not.toMatch(/NaN|Infinity/);
    expect(path.split("C")).toHaveLength(11);
  });
});

describe("mouthPath", () => {
  it("change de forme selon l'état du Dot", () => {
    const states = ["idle", "thinking", "speaking", "happy", "error"] as const;
    const paths = new Set(states.map((state) => mouthPath(state)));
    expect(paths.size).toBe(states.length);
  });
});
