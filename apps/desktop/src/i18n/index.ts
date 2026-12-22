import type { Locale } from "@glm/shared";
import { fr, type MessageKey } from "./fr";
import { en } from "./en";

export type { MessageKey } from "./fr";

export const dictionaries: Record<Locale, Record<MessageKey, string>> = {
  fr,
  en,
};

export function translate(
  locale: Locale,
  key: MessageKey,
  vars?: Record<string, string | number>,
): string {
  let value = dictionaries[locale][key] ?? dictionaries.fr[key] ?? key;
  if (vars) {
    for (const [name, replacement] of Object.entries(vars)) {
      value = value.replaceAll(`{${name}}`, String(replacement));
    }
  }
  return value;
}
