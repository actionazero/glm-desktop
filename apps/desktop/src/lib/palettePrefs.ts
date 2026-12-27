const FAVORITES_KEY = "glm-palette-favorites";
const RECENT_KEY = "glm-palette-recent";
const RECENT_MAX = 5;

function readStringList(key: string): string[] {
  if (typeof window === "undefined") return [];
  try {
    const raw = window.localStorage.getItem(key);
    if (!raw) return [];
    const parsed: unknown = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    return parsed.filter((entry): entry is string => typeof entry === "string" && entry.length > 0);
  } catch {
    return [];
  }
}

function writeStringList(key: string, values: string[]) {
  if (typeof window === "undefined") return;
  try {
    window.localStorage.setItem(key, JSON.stringify(values));
  } catch {
    // Stockage indisponible : préférences en mémoire uniquement.
  }
}

export function loadPaletteFavorites(): string[] {
  return [...new Set(readStringList(FAVORITES_KEY))];
}

export function savePaletteFavorites(favorites: string[]): string[] {
  const unique = [...new Set(favorites)];
  writeStringList(FAVORITES_KEY, unique);
  return unique;
}

export function togglePaletteFavorite(favorites: string[], id: string): string[] {
  const next = favorites.includes(id)
    ? favorites.filter((entry) => entry !== id)
    : [...favorites, id];
  return savePaletteFavorites(next);
}

export function loadPaletteRecent(): string[] {
  return [...new Set(readStringList(RECENT_KEY))].slice(0, RECENT_MAX);
}

export function recordPaletteRecent(recent: string[], id: string): string[] {
  const next = [id, ...recent.filter((entry) => entry !== id)].slice(0, RECENT_MAX);
  writeStringList(RECENT_KEY, next);
  return next;
}
