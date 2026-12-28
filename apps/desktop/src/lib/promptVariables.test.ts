import { beforeEach, describe, expect, it } from "vitest";
import {
  loadPromptVariableValues,
  parsePromptVariables,
  renderPromptTemplate,
  savePromptVariableValues,
} from "./promptVariables";

beforeEach(() => {
  window.localStorage.clear();
});

describe("variables de prompt", () => {
  it("extrait les variables uniques, avec valeur par défaut", () => {
    const variables = parsePromptVariables(
      "Bonjour {{ nom }}, sujet : {{sujet|Résumé}} — encore {{nom}} et {{ vide | }}.",
    );
    expect(variables).toEqual([
      { name: "nom", defaultValue: "" },
      { name: "sujet", defaultValue: "Résumé" },
      { name: "vide", defaultValue: "" },
    ]);
  });

  it("rend le prompt avec les valeurs saisies ou les défauts", () => {
    const rendered = renderPromptTemplate("Bonjour {{nom|client}}, {{sujet|sans sujet}} !", {
      nom: "Alice",
      sujet: "   ",
    });
    expect(rendered).toBe("Bonjour Alice, sans sujet !");
    expect(renderPromptTemplate("Aucune variable", {})).toBe("Aucune variable");
  });

  it("mémorise et recharge les dernières valeurs par prompt", () => {
    savePromptVariableValues("prompt-1", { nom: "Alice", sujet: "Paie" });
    expect(loadPromptVariableValues("prompt-1")).toEqual({ nom: "Alice", sujet: "Paie" });
    expect(loadPromptVariableValues("autre")).toEqual({});
    window.localStorage.setItem("glm.promptVariables.v1:corrompu", "{oops");
    expect(loadPromptVariableValues("corrompu")).toEqual({});
  });
});
