import { useState } from "react";
import { Keyboard, RotateCcw } from "lucide-react";
import {
  DEFAULT_SHORTCUT_BINDINGS,
  SHORTCUT_ACTIONS,
  comboFromEvent,
  findShortcutConflict,
  formatCombo,
} from "../../lib/shortcuts";
import { useShortcutsStore } from "../../store/shortcuts";
import { useSettingsContext } from "./context";

export function SettingsShortcuts() {
  const { t } = useSettingsContext();
  const bindings = useShortcutsStore((state) => state.bindings);
  const setShortcut = useShortcutsStore((state) => state.setShortcut);
  const resetShortcut = useShortcutsStore((state) => state.resetShortcut);
  const resetAll = useShortcutsStore((state) => state.resetAll);
  const [capturing, setCapturing] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  async function captureKey(
    actionId: string,
    event: React.KeyboardEvent<HTMLButtonElement | HTMLInputElement>,
  ) {
    event.preventDefault();
    event.stopPropagation();
    if (event.key === "Escape") {
      setCapturing(null);
      setError(null);
      return;
    }
    const combo = comboFromEvent(event.nativeEvent);
    if (!combo) return;
    const conflict = findShortcutConflict(bindings, actionId, combo);
    if (conflict) {
      const label = t(
        SHORTCUT_ACTIONS.find((action) => action.id === conflict)?.labelKey ??
          "settings.shortcuts.action.settings",
      );
      setError(t("settings.shortcuts.conflict", { combo: formatCombo(combo), action: label }));
      return;
    }
    try {
      const saved = await setShortcut(actionId, combo);
      if (!saved) {
        setError(t("settings.shortcuts.invalid"));
        return;
      }
      setCapturing(null);
      setError(null);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    }
  }

  return (
    <>
      <h3>{t("settings.section.shortcuts")}</h3>
      <p className="settings-footnote">{t("settings.shortcuts.intro")}</p>
      {capturing && (
        <p className="settings-footnote shortcut-capture-hint" role="status">
          {t("settings.shortcuts.captureHint")}
        </p>
      )}
      <table className="shortcut-table">
        <tbody>
          {SHORTCUT_ACTIONS.map((action) => {
            const combo = bindings[action.id] ?? action.defaultCombo;
            const isDefault = combo === DEFAULT_SHORTCUT_BINDINGS[action.id];
            return (
              <tr key={action.id} data-testid={`shortcut-row-${action.id}`}>
                <td>
                  {capturing === action.id ? (
                    <button
                      type="button"
                      className="shortcut-capture"
                      autoFocus
                      onKeyDown={(event) => void captureKey(action.id, event)}
                      onClick={(event) => event.preventDefault()}
                      data-testid="shortcut-capture"
                    >
                      {t("settings.shortcuts.capture")}
                    </button>
                  ) : (
                    <kbd>{formatCombo(combo)}</kbd>
                  )}
                </td>
                <td>{t(action.labelKey)}</td>
                <td className="shortcut-actions">
                  <button
                    type="button"
                    className="text-button"
                    onClick={() => {
                      setError(null);
                      setCapturing(capturing === action.id ? null : action.id);
                    }}
                    data-testid={`shortcut-edit-${action.id}`}
                  >
                    <Keyboard size={13} strokeWidth={1.7} />
                    {t("settings.shortcuts.edit")}
                  </button>
                  {!isDefault && (
                    <button
                      type="button"
                      className="text-button"
                      onClick={() => void resetShortcut(action.id)}
                      data-testid={`shortcut-reset-${action.id}`}
                    >
                      <RotateCcw size={13} strokeWidth={1.7} />
                      {t("settings.shortcuts.reset")}
                    </button>
                  )}
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
      {error && (
        <p className="settings-warning" role="alert" data-testid="shortcut-error">
          {error}
        </p>
      )}
      <div className="shortcut-footer">
        <button
          type="button"
          className="cta-button cta-ghost"
          onClick={() => {
            setCapturing(null);
            setError(null);
            void resetAll();
          }}
          data-testid="shortcut-reset-all"
        >
          <RotateCcw size={13} strokeWidth={1.7} />
          {t("settings.shortcuts.resetAll")}
        </button>
      </div>
    </>
  );
}
