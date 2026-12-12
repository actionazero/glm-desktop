import { describe, expect, it } from "vitest";
import type { Skill } from "@glm/shared";
import { resolveSkillCommand } from "./skills";

function skill(overrides: Partial<Skill>): Skill {
  return {
    id: "resume-structure",
    name: "Résumé structuré",
    description: "Résume un document",
    content: "# Résumé",
    path: "/tmp",
    keywords: ["résumé"],
    category: "writing",
    version: "1.0",
    requires: [],
    builtin: true,
    ...overrides,
  };
}

const catalogue = [
  skill({}),
  skill({ id: "revue-securite", name: "Revue de sécurité" }),
];

describe("resolveSkillCommand", () => {
  it("résout un identifiant partiel unique", () => {
    expect(resolveSkillCommand(catalogue, "resume")?.skill.id).toBe(
      "resume-structure",
    );
  });

  it("résout un nom complet avec espaces et garde la demande", () => {
    const result = resolveSkillCommand(
      catalogue,
      "Résumé structuré ce rapport de 40 pages",
    );
    expect(result?.skill.id).toBe("resume-structure");
    expect(result?.request).toBe("ce rapport de 40 pages");
  });

  it("est insensible à la casse", () => {
    expect(resolveSkillCommand(catalogue, "REVUE DE SÉCURITÉ")?.skill.id).toBe(
      "revue-securite",
    );
  });

  it("refuse une invocation ambiguë ou inconnue", () => {
    expect(resolveSkillCommand(catalogue, "r")).toBeNull();
    expect(resolveSkillCommand(catalogue, "inconnue")).toBeNull();
    expect(resolveSkillCommand(catalogue, "  ")).toBeNull();
  });
});
