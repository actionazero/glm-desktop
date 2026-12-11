import { useEffect, useRef, useState } from "react";
import { useAppStore } from "../store/app";

export function ChartArtifact({ code }: { code: string }) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const theme = useAppStore((state) => state.theme);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let chart: { destroy: () => void } | null = null;
    let cancelled = false;

    import("chart.js/auto")
      .then((module) => {
        if (cancelled || !canvasRef.current) return;
        const Chart = module.default;
        const colors =
          theme === "light"
            ? { text: "#0f172a", grid: "rgba(15,23,42,.1)" }
            : { text: "#9aa7b4", grid: "rgba(255,255,255,.09)" };
        Chart.defaults.color = colors.text;
        Chart.defaults.borderColor = colors.grid;
        try {
          const config = JSON.parse(code);
          chart = new Chart(canvasRef.current, config);
        } catch (chartError) {
          setError(chartError instanceof Error ? chartError.message : String(chartError));
        }
      })
      .catch((loadError) => {
        if (!cancelled) setError(String(loadError));
      });

    return () => {
      cancelled = true;
      chart?.destroy();
    };
  }, [code, theme]);

  if (error) {
    return <pre className="code-fallback">{error}</pre>;
  }
  return (
    <div className="artifact-chart">
      <canvas ref={canvasRef} />
    </div>
  );
}
