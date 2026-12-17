import { invoke } from "@tauri-apps/api/core";
import { Activity, BookOpen } from "lucide-react";
import { errorMessage } from "../../lib/tauri";
import { useSettingsContext } from "./context";

export function SettingsAbout() {
  const { appInfo, stats, setNotice, doctorOutput, setDoctorOutput, t } = useSettingsContext();

  return (
    <>
      <h3>{t("settings.section.about")}</h3>
      <div className="stats-grid">
        <div>
          <span>{t("settings.about.version")}</span>
          <strong>{appInfo?.version ?? "1.1.0"}</strong>
        </div>
        <div>
          <span>{t("settings.about.license")}</span>
          <strong>MIT</strong>
        </div>
      </div>
      <p className="settings-mono">{appInfo?.dataDir ?? stats?.dataDir}</p>
      <div className="about-actions">
        <button
          type="button"
          className="cta-button"
          onClick={async () => {
            try {
              setDoctorOutput(await invoke<string>("run_doctor"));
            } catch (error) {
              setDoctorOutput(errorMessage(error));
            }
          }}
        >
          <Activity size={14} /> glm doctor
        </button>
        <button
          type="button"
          className="cta-button"
          onClick={async () => {
            setNotice(t("settings.about.benchmarkRunning"));
            try {
              setDoctorOutput(await invoke<string>("run_benchmark"));
            } catch (error) {
              setDoctorOutput(errorMessage(error));
            } finally {
              setNotice(null);
            }
          }}
        >
          Benchmark
        </button>
      </div>
      {doctorOutput && <pre className="doctor-output">{doctorOutput}</pre>}
      <p className="settings-footnote">{t("settings.about.update")}</p>
      <p className="settings-footnote">
        <BookOpen size={12} /> README · ARCHITECTURE · PERFORMANCE
      </p>
    </>
  );
}
