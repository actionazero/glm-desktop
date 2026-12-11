import type { DotState } from "@glm/shared";

/**
 * Générateur procédural de Dots : même seed = même avatar (§7).
 * Aucun asset externe, tout est déterministe à partir du seed.
 */

export interface DotTraits {
  seed: string;
  body: string;
  accent: string;
  ink: string;
  points: Array<[number, number]>;
  eyeStyle: "round" | "wide" | "sleepy";
  eyeGap: number;
  eyeY: number;
  accessory: "none" | "antenna" | "glasses" | "hat" | "headphones";
  hasCheeks: boolean;
  hasFreckles: boolean;
}

const PALETTES: Array<[string, string]> = [
  ["#ff8a5b", "#ffc857"],
  ["#7c6bff", "#34d3c8"],
  ["#61d7ff", "#7c6bff"],
  ["#ff7ab8", "#8b5cf6"],
  ["#4ade80", "#22d3ee"],
  ["#f9c74f", "#f9844a"],
  ["#a78bfa", "#f472b6"],
  ["#38bdf8", "#34d399"],
];

const ACCESSORIES: DotTraits["accessory"][] = [
  "none",
  "antenna",
  "glasses",
  "hat",
  "headphones",
  "none",
];

/** FNV-1a 32 bits, stable entre plateformes. */
export function hashSeed(seed: string): number {
  let hash = 0x811c9dc5;
  for (let index = 0; index < seed.length; index += 1) {
    hash ^= seed.charCodeAt(index);
    hash = Math.imul(hash, 0x01000193) >>> 0;
  }
  return hash >>> 0;
}

/** PRNG xorshift32 déterministe, utilisé pour les traits. */
function createRandom(seed: number) {
  let state = seed || 0x9e3779b9;
  return () => {
    state ^= state << 13;
    state >>>= 0;
    state ^= state >>> 17;
    state ^= state << 5;
    state >>>= 0;
    return state / 0xffffffff;
  };
}

/** Contour organique : 10 points autour d'un cercle, rayon légèrement perturbé. */
function createBodyPoints(seed: number): Array<[number, number]> {
  const random = createRandom(seed);
  const count = 10;
  const points: Array<[number, number]> = [];
  for (let index = 0; index < count; index += 1) {
    const angle = (index / count) * Math.PI * 2 - Math.PI / 2;
    const radius = 33 + (random() - 0.5) * 5;
    points.push([
      50 + Math.cos(angle) * radius,
      50 + Math.sin(angle) * radius,
    ]);
  }
  return points;
}

export function createDot(seed: string): DotTraits {
  const hash = hashSeed(seed);
  const random = createRandom(hash);
  const [body, accent] = PALETTES[hash % PALETTES.length];
  const accessory = ACCESSORIES[Math.floor(random() * ACCESSORIES.length)];
  const eyeStyleRoll = random();
  const eyeStyle: DotTraits["eyeStyle"] =
    eyeStyleRoll < 0.55 ? "round" : eyeStyleRoll < 0.8 ? "wide" : "sleepy";
  // Les grands yeux ont besoin de plus d'espace pour ne pas se toucher.
  const baseGap = 9 + Math.round(random() * 3);
  const wideGap = eyeStyle === "wide" ? baseGap + 5 : eyeStyle === "sleepy" ? baseGap + 3 : baseGap;
  // Les lunettes ajoutent une monture : on écarte encore les yeux pour que
  // les deux verres restent distincts et ne forment pas un 8.
  const eyeGap =
    accessory === "glasses"
      ? Math.max(wideGap, eyeStyle === "wide" ? 21 : 17)
      : wideGap;

  return {
    seed,
    body,
    accent,
    ink: "#0b0f14",
    points: createBodyPoints(hash),
    eyeStyle,
    eyeGap,
    eyeY: 44 + Math.round(random() * 4),
    accessory,
    hasCheeks: random() > 0.45,
    hasFreckles: random() > 0.7,
  };
}

/** Chemin SVG lissé (Catmull-Rom → bézier cubique) fermé. */
export function smoothPath(points: Array<[number, number]>): string {
  const count = points.length;
  const at = (index: number) => points[(index + count) % count];
  let path = `M${at(0)[0].toFixed(2)} ${at(0)[1].toFixed(2)}`;
  for (let index = 0; index < count; index += 1) {
    const p0 = at(index - 1);
    const p1 = at(index);
    const p2 = at(index + 1);
    const p3 = at(index + 2);
    const c1x = p1[0] + (p2[0] - p0[0]) / 6;
    const c1y = p1[1] + (p2[1] - p0[1]) / 6;
    const c2x = p2[0] - (p3[0] - p1[0]) / 6;
    const c2y = p2[1] - (p3[1] - p1[1]) / 6;
    path += ` C${c1x.toFixed(2)} ${c1y.toFixed(2)} ${c2x.toFixed(2)} ${c2y.toFixed(2)} ${p2[0].toFixed(2)} ${p2[1].toFixed(2)}`;
  }
  return `${path} Z`;
}

const MOUTHS: Record<DotState, string> = {
  idle: "M42 64 Q50 69 58 64",
  thinking: "M45 65 Q50 63 55 65",
  speaking: "M42 63 Q50 70 58 63",
  happy: "M39 62 Q50 73 61 62",
  error: "M42 68 Q50 61 58 68",
};

export function mouthPath(state: DotState): string {
  return MOUTHS[state];
}
