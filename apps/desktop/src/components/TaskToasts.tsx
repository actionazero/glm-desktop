import { useEffect } from "react";
import { CheckCircle2, X, XCircle } from "lucide-react";
import { useTasksStore, type TaskToast } from "../store/tasks";

function Toast({ toast }: { toast: TaskToast }) {
  const dismiss = useTasksStore((state) => state.dismissToast);

  useEffect(() => {
    const timer = window.setTimeout(() => dismiss(toast.id), 7000);
    return () => window.clearTimeout(timer);
  }, [dismiss, toast.id]);

  return (
    <div className={`task-toast is-${toast.kind}`} role="status">
      {toast.kind === "done" ? (
        <CheckCircle2 size={15} />
      ) : (
        <XCircle size={15} />
      )}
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

export function TaskToasts() {
  const toasts = useTasksStore((state) => state.toasts);
  if (toasts.length === 0) return null;
  return (
    <div className="task-toasts" aria-live="polite">
      {toasts.map((toast) => (
        <Toast key={toast.id} toast={toast} />
      ))}
    </div>
  );
}
