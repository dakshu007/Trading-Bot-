import { cn } from "@/lib/cn";

export type Status = "ok" | "warn" | "error" | "idle";

const colors: Record<Status, string> = {
  ok: "bg-positive",
  warn: "bg-warning",
  error: "bg-negative",
  idle: "bg-fg-subtle",
};

const labels: Record<Status, string> = { ok: "Healthy", warn: "Degraded", error: "Down", idle: "Idle" };

export interface StatusDotProps {
  status: Status;
  /** Visible label; defaults to a status word so colour is never the only signal. */
  label?: string;
  pulse?: boolean;
  className?: string;
  hideLabel?: boolean;
}

export function StatusDot({ status, label, pulse = status === "ok", className, hideLabel = false }: StatusDotProps) {
  const text = label ?? labels[status];
  return (
    <span className={cn("inline-flex items-center gap-2 text-xs text-fg-muted", className)}>
      <span className="relative inline-flex h-2 w-2" aria-hidden="true">
        {pulse && <span className={cn("absolute inset-0 rounded-full opacity-60 animate-ping", colors[status])} />}
        <span className={cn("relative inline-flex h-2 w-2 rounded-full", colors[status])} />
      </span>
      {hideLabel ? <span className="sr-only">{text}</span> : <span>{text}</span>}
    </span>
  );
}
