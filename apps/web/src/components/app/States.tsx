import { AlertTriangle, Inbox, Loader2, PlugZap } from "lucide-react";
import { cn } from "@/lib/cn";
import type { ApiError } from "@/lib/api";

export function Skeleton({ className }: { className?: string }) {
  return <div aria-hidden className={cn("animate-pulse rounded-md bg-white/[0.05]", className)} />;
}

export function LoadingBlock({ label = "Loading…", className }: { label?: string; className?: string }) {
  return (
    <div role="status" className={cn("flex items-center gap-2 p-6 text-sm text-fg-muted", className)}>
      <Loader2 className="size-4 animate-spin" aria-hidden /> {label}
    </div>
  );
}

export function EmptyState({ title, body, action, icon }: { title: string; body?: React.ReactNode; action?: React.ReactNode; icon?: React.ReactNode }) {
  return (
    <div className="flex flex-col items-center justify-center gap-3 rounded-xl border border-dashed border-line-strong px-6 py-12 text-center">
      <div className="grid size-10 place-items-center rounded-full bg-white/[0.04] text-fg-subtle">{icon ?? <Inbox className="size-5" aria-hidden />}</div>
      <div>
        <p className="text-sm font-medium text-fg">{title}</p>
        {body && <div className="mx-auto mt-1 max-w-md text-[13px] text-fg-muted">{body}</div>}
      </div>
      {action}
    </div>
  );
}

export function ErrorState({ error, retry, className }: { error: ApiError | Error | null; retry?: () => void; className?: string }) {
  if (!error) return null;
  const offline = (error as ApiError).code === "api_unreachable";
  return (
    <div role="alert" className={cn("flex items-start gap-3 rounded-xl border border-negative/30 bg-negative-soft p-4 text-sm", className)}>
      {offline ? <PlugZap className="mt-0.5 size-4 shrink-0 text-negative" aria-hidden /> : <AlertTriangle className="mt-0.5 size-4 shrink-0 text-negative" aria-hidden />}
      <div className="min-w-0 flex-1">
        <p className="font-medium text-fg">{offline ? "API offline" : "Something went wrong"}</p>
        <p className="mt-0.5 text-fg-muted">{error.message}</p>
        {(error as ApiError).code && !offline && <p className="mt-1 font-mono text-[11px] text-fg-subtle">{(error as ApiError).code}{(error as ApiError).requestId ? ` · ${(error as ApiError).requestId}` : ""}</p>}
      </div>
      {retry && (
        <button type="button" onClick={retry} className="rounded-md px-2 py-1 text-[13px] text-fg-muted hover:bg-white/5 hover:text-fg">
          Retry
        </button>
      )}
    </div>
  );
}
