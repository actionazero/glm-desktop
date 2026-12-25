import type { Locale } from "@glm/shared";
import { pluginHostMessages } from "./host";

export type MessageKey = string;

export function translate(
  locale: Locale,
  key: string,
  vars?: Record<string, string | number>,
): string {
  const messages = pluginHostMessages();
  let value = messages[locale]?.[key] ?? messages.fr?.[key] ?? key;
  if (vars) {
    for (const [name, replacement] of Object.entries(vars)) {
      value = value.replaceAll(`{${name}}`, String(replacement));
    }
  }
  return value;
}
