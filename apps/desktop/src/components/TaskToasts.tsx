import { useEffect } from "react";
import { CheckCircle2, TriangleAlert, X, XCircle } from "lucide-react";
import { useTasksStore, type TaskToast } from "../store/tasks";
import { useCostStore, type CostToast } from "../store/costs";
import { useAppStore } from "../store/app";
import { translate } from "../i18n";

function Toast({ toast }: { toast: TaskToast }) {
  const dismiss = useTasksStore((state) => state.dismissToast);

  useEffect(() => {
    const timer = window.setTimeout(() => dismiss(toast.id), 7000);
    return () => window.clearTimeout(timer);
  }, [dismiss, toast.id]);

  return (
    <div className={`task-toast is-${toast.kind}`} role="status">
      {toast.kind === "done" ? <CheckCircle2 size={15} /> : <XCircle size={15} />}
      <div className="task-toast-body">
        <strong>{toast.title}</strong>
        <span>{toast.body}</span>
      </div>
      <button
        type="button"
        className="icon-button"
        onClick={() => dismiss(toast.id)}
        aria-label="Fermer"
      >
        <X size={13} />
      </button>
    </div>
  );
}

function CostToastItem({ toast }: { toast: CostToast }) {
  const dismiss = useCostStore((state) => state.dismissToast);
  const locale = useAppStore((state) => state.locale);

  useEffect(() => {
    const timer = window.setTimeout(() => dismiss(toast.id), 7000);
    return () => window.clearTimeout(timer);
  }, [dismiss, toast.id]);

  const title = translate(
    locale,
    toast.level === "exceeded" ? "cost.toast.exceededTitle" : "cost.toast.warningTitle",
  );
  const body = translate(locale, "cost.toast.body", {
    name: toast.providerName,
    spent: toast.spentUsd.toFixed(2),
    budget: toast.budgetUsd.toFixed(2),
    percent: toast.percent,
  });

  return (
    <div
      className={`task-toast cost-toast is-${toast.level === "exceeded" ? "failed" : "warning"}`}
      role="alert"
    >
      <TriangleAlert size={15} />
      <div className="task-toast-body">
        <strong>{title}</strong>
        <span>{body}</span>
      </div>
      <button
        type="button"
        className="icon-button"
        onClick={() => dismiss(toast.id)}
        aria-label={translate(locale, "common.close")}
      >
        <X size={13} />
      </button>
    </div>
  );
}

export function TaskToasts() {
  const toasts = useTasksStore((state) => state.toasts);
  const costToasts = useCostStore((state) => state.toasts);
  if (toasts.length === 0 && costToasts.length === 0) return null;
  return (
    <div className="task-toasts" aria-live="polite">
      {toasts.map((toast) => (
        <Toast key={toast.id} toast={toast} />
      ))}
      {costToasts.map((toast) => (
        <CostToastItem key={toast.id} toast={toast} />
      ))}
    </div>
  );
}
