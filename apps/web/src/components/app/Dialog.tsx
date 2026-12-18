"use client";
import { useEffect, useRef } from "react";
import { cn } from "@/lib/cn";

/** Accessible modal built on <dialog>. Escape closes; focus is trapped by the browser. */
export function Dialog({ open, onClose, title, children, className, labelledBy }: { open: boolean; onClose: () => void; title: string; children: React.ReactNode; className?: string; labelledBy?: string }) {
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const d = ref.current;
    if (!d) return;
    if (open && !d.open) d.showModal();
    if (!open && d.open) d.close();
  }, [open]);
  return (
    <dialog
      ref={ref}
      onClose={onClose}
      onClick={(e) => {
        if (e.target === ref.current) onClose();
      }}
      aria-labelledby={labelledBy ?? "dlg-title"}
      className={cn("m-auto w-[min(92vw,520px)] rounded-2xl border border-line-strong bg-surface p-0 text-fg shadow-2xl backdrop:bg-black/70 backdrop:backdrop-blur-sm", className)}
    >
      {open && (
        <div className="p-5">
          <h2 id={labelledBy ?? "dlg-title"} className="text-base font-semibold">
            {title}
          </h2>
          <div className="mt-3">{children}</div>
        </div>
      )}
    </dialog>
  );
}
