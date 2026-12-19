"use client";
import { useState } from "react";
import { OctagonX, ShieldCheck } from "lucide-react";
import { api, ApiError } from "@/lib/api";
import { useApi } from "@/lib/hooks";
import { Button, StatusDot } from "@/components/ui";
import { Dialog } from "./Dialog";
import { cn } from "@/lib/cn";

interface StopState {
  emergencyStop: boolean;
}

/** Persistent workspace emergency stop. Server-side durable state; reachable from every product page. */
export function EmergencyStopButton() {
  const { data, reload } = useApi<StopState>("/workspace/emergency-stop", { pollMs: 5000 });
  const [open, setOpen] = useState(false);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const [reason, setReason] = useState("");
  const engaged = !!data?.emergencyStop;

  async function submit() {
    setBusy(true);
    setErr(null);
    try {
      await api("/workspace/emergency-stop", { body: { engaged: !engaged, confirm: true, reason: reason || undefined } });
      await reload();
      setOpen(false);
      setReason("");
      window.dispatchEvent(new Event("studio:emergency-changed"));
    } catch (e) {
      setErr((e as ApiError).message);
    } finally {
      setBusy(false);
    }
  }

  return (
    <>
      <button type="button"
        onClick={() => setOpen(true)}
        data-testid="emergency-stop"
        aria-pressed={engaged}
        className={cn(
          "inline-flex h-8 items-center gap-1.5 rounded-lg px-2.5 text-[12.5px] font-semibold transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-negative",
          engaged ? "bg-negative text-white shadow-[0_0_0_3px_rgb(242_85_90/0.25)]" : "text-negative ring-1 ring-inset ring-negative/40 hover:bg-negative-soft",
        )}
      >
        <OctagonX className="size-4" aria-hidden />
        <span className="hidden sm:inline">{engaged ? "Emergency stop ON" : "Emergency stop"}</span>
      </button>
      <Dialog open={open} onClose={() => setOpen(false)} title={engaged ? "Release the emergency stop?" : "Engage the workspace emergency stop?"}>
        {engaged ? (
          <div className="space-y-3 text-[13px] text-fg-muted">
            <p>New order creation will be allowed again across this workspace. Paused or stopped sessions stay paused or stopped — you resume each one separately.</p>
          </div>
        ) : (
          <div className="space-y-3 text-[13px] text-fg-muted">
            <p>
              This <strong className="text-fg">immediately blocks new order creation and signing</strong> for every strategy and session in this workspace. The stop is stored on the server and survives restarts.
            </p>
            <p>It does not close positions. Simulated orders already submitted may still settle. A stopped engine is not the same as a flat portfolio.</p>
            <label className="block">
              <span className="mb-1 block text-[12px] text-fg-muted">Reason (optional, recorded in the audit log)</span>
              <input value={reason} onChange={(e) => setReason(e.target.value)} maxLength={300} className="h-9 w-full rounded-lg border border-line-strong bg-bg/60 px-3 text-[13px] text-fg focus:border-accent/60 focus:outline-none" />
            </label>
          </div>
        )}
        {err && <p className="mt-3 text-[13px] text-negative">{err}</p>}
        <div className="mt-5 flex justify-end gap-2">
          <Button variant="ghost" size="sm" onClick={() => setOpen(false)}>
            Cancel
          </Button>
          <Button variant={engaged ? "secondary" : "danger"} size="sm" onClick={submit} disabled={busy} data-testid="emergency-confirm">
            {engaged ? <ShieldCheck className="size-4" aria-hidden /> : <OctagonX className="size-4" aria-hidden />}
            {engaged ? "Release stop" : "Engage emergency stop"}
          </Button>
        </div>
      </Dialog>
    </>
  );
}

interface Health {
  status: string;
  mode: string;
  liveTradingEnabled: boolean;
}

export function HealthChip() {
  const { data, error } = useApi<Health>("/health", { pollMs: 10000 });
  if (error) return <StatusDot status="error" label="API offline" />;
  if (!data) return <StatusDot status="idle" label="Connecting…" />;
  return <StatusDot status="ok" label="Engine healthy · live trading off" pulse />;
}
