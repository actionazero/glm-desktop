import type { Skill } from "@glm/shared";

/**
 * Résout `/skill <nom ou id> [demande]` : le nom peut contenir des espaces.
 * On prend le préfixe le plus long qui correspond à une compétence connue.
 */
export function resolveSkillCommand(
  skills: Skill[],
  input: string,
): { skill: Skill; request: string } | null {
  const value = input.trim();
  const needle = value.toLowerCase();
  if (!needle) return null;

  const exact = skills.find(
    (skill) =>
      skill.name.toLowerCase() === needle || skill.id.toLowerCase() === needle,
  );
  if (exact) return { skill: exact, request: "" };

  const candidates = skills
    .flatMap((skill) => {
      const keys = [skill.name.toLowerCase(), skill.id.toLowerCase()];
      const prefix = keys.find(
        (key) => needle === key || needle.startsWith(`${key} `),
      );
      return prefix ? [{ skill, prefix }] : [];
    })
    .sort((left, right) => right.prefix.length - left.prefix.length);
  if (candidates.length > 0) {
    return {
      skill: candidates[0].skill,
      request: value.slice(candidates[0].prefix.length).trim(),
    };
  }

  const partial = skills.filter(
    (skill) =>
      skill.name.toLowerCase().startsWith(needle) ||
      skill.id.toLowerCase().startsWith(needle),
  );
  return partial.length === 1 ? { skill: partial[0], request: "" } : null;
}
