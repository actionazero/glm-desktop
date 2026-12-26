import { useSettingsContext } from "./context";

export function SettingsShortcuts() {
  const { t } = useSettingsContext();

  return (
    <>
      <h3>{t("settings.section.shortcuts")}</h3>
      <p className="settings-footnote">{t("settings.shortcuts.intro")}</p>
      <table className="shortcut-table">
        <tbody>
          {[
            ["Ctrl + ,", t("settings.title")],
            ["Ctrl + L", t("settings.shortcuts.composer")],
            ["Entrée / Maj + Entrée", t("settings.shortcuts.enter")],
            ["Ctrl + Shift + Entrée", t("agent.resume")],
            ["Ctrl + `", t("terminal.title")],
            ["Ctrl + Shift + P", t("topbar.model")],
            ["Ctrl + B", t("nav.bots")],
            ["Ctrl + M", t("nav.memory")],
            ["Ctrl + Shift + M", t("nav.mcp")],
            ["Ctrl + Shift + K", t("nav.skills")],
            ["Ctrl + Shift + W", t("web.title")],
            ["Ctrl + Shift + C", t("nav.connections")],
            ["Ctrl + Shift + F", t("nav.fleet")],
            ["Ctrl + Shift + T", t("panel.tasks")],
            ["Ctrl + Shift + U", t("panel.preview")],
            ["Ctrl + Shift + N", t("settings.shortcuts.newChat")],
            ["Ctrl + Shift + S", t("nav.search")],
          ].map(([keys, action]) => (
            <tr key={keys}>
              <td>
                <kbd>{keys}</kbd>
              </td>
              <td>{action}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <p className="settings-footnote">{t("settings.shortcuts.rebind")}</p>
    </>
  );
}
