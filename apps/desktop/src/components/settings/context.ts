import { createContext, useContext } from "react";
import type { useSettingsState } from "./useSettingsState";

export type SettingsContextValue = ReturnType<typeof useSettingsState>;

export const SettingsContext = createContext<SettingsContextValue | null>(null);

export function useSettingsContext(): SettingsContextValue {
  const value = useContext(SettingsContext);
  if (!value) throw new Error("SettingsContext manquant");
  return value;
}
