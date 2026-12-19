"use client";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useRouter, useSearchParams } from "next/navigation";
import { Braces, FlaskConical, GitCompare, History, LineChart, MessagesSquare, PlayCircle, Save, SlidersHorizontal, Undo2 } from "lucide-react";
import { api, ApiError, postSse } from "@/lib/api";
import { useApi } from "@/lib/hooks";
import { shortHash } from "@/lib/format";
import type { AssistantResult, DiffItem, Meta, Profile, Provenance, Source, StrategyDetail, StrategyDoc, StrategySummary, Template, ValidationReport } from "@/lib/types-studio";
import { Badge, Button } from "@/components/ui";
import { Dialog } from "@/components/app/Dialog";
import { EmptyState, ErrorState } from "@/components/app/States";
import { inputClass } from "@/components/app/Page";
import { cn } from "@/lib/cn";
import { Chat, type ChatMessage } from "./Chat";
import { DiffList } from "./DiffList";
import { RuleEditor, ValidationPanel } from "./RuleEditor";
import { StrategyNav } from "./StrategyNav";
import { blankDoc, clone } from "./docEdit";

interface Base {
  strategyId: string;
  version: number;
  hash: string;
  doc: StrategyDoc;
}

type Tab = "chat" | "rules" | "strategies";

let msgSeq = 1;

export function Studio() {
  const router = useRouter();
  const params = useSearchParams();
  const strategies = useApi<{ strategies: StrategySummary[] }>("/strategies");
  const templates = useApi<{ templates: Template[] }>("/templates");
  const meta = useApi<Meta>("/meta");

  const [detail, setDetail] = useState<StrategyDetail | null>(null);
  const [base, setBase] = useState<Base | null>(null);
  const [draft, setDraft] = useState<StrategyDoc | null>(null);
  const [origin, setOrigin] = useState<{ source: Source; provenance?: Provenance; note?: string }>({ source: "manual" });
  const [history, setHistory] = useState<StrategyDoc[]>([]);
  const [assumptions, setAssumptions] = useState<string[]>([]);
  const [confirmed, setConfirmed] = useState(true);

  const [validation, setValidation] = useState<ValidationReport | null>(null);
  const [diffVsBase, setDiffVsBase] = useState<DiffItem[] | null>(null);
  const [validating, setValidating] = useState(false);

  const [messages, setMessages] = useState<ChatMessage[]>([]);
  const [streaming, setStreaming] = useState(false);
  const [profile, setProfile] = useState<Profile | "auto">("auto");
  const abortRef = useRef<AbortController | null>(null);

  const [tab, setTab] = useState<Tab>("chat");
  const [showJson, setShowJson] = useState(false);
  const [note, setNote] = useState("");
  const [busy, setBusy] = useState<null | "save" | "branch" | "backtest" | "paper">(null);
  const [actionError, setActionError] = useState<ApiError | null>(null);
  const [flash, setFlash] = useState<string | null>(null);
  const [compareOpen, setCompareOpen] = useState(false);
  const [confirmReplace, setConfirmReplace] = useState<null | { label: string; run: () => void }>(null);

  const dirty = !!draft && (!base || !validation?.hash || validation.hash !== base.hash);
  const canSave = !!draft && !!validation?.valid && dirty && (assumptions.length === 0 || confirmed) && !validating;

  // ---------------------------------------------------------------- loading
  const loadStrategy = useCallback(async (id: string, version?: number) => {
    try {
      const r = await api<{ strategy: StrategyDetail }>(`/strategies/${id}`);
      const s = r.strategy;
      const v = (version ? s.versions.find((x) => x.version === version) : undefined) ?? s.versions[s.versions.length - 1]!;
      setDetail(s);
      setBase({ strategyId: s.id, version: v.version, hash: v.hash, doc: v.doc });
      setDraft(clone(v.doc));
      setOrigin({ source: "manual" });
      setHistory([]);
      setAssumptions([]);
      setConfirmed(true);
      setActionError(null);
      return s;
    } catch (e) {
      setActionError(e as ApiError);
      return null;
    }
  }, []);

  const paramStrategy = params.get("strategy");
  const paramVersion = params.get("version");
  useEffect(() => {
    if (paramStrategy) loadStrategy(paramStrategy, paramVersion ? Number(paramVersion) : undefined);
  }, [paramStrategy, paramVersion, loadStrategy]);

  const guard = (label: string, run: () => void) => {
    if (dirty && history.length + (base ? 0 : 1) > 0) setConfirmReplace({ label, run });
    else run();
  };

  // ---------------------------------------------------------------- validation (debounced)
  useEffect(() => {
    if (!draft) {
      setValidation(null);
      setDiffVsBase(null);
      return;
    }
    const c = new AbortController();
    setValidating(true);
    const t = setTimeout(async () => {
      try {
        const r = await api<{ validation: ValidationReport; diff?: DiffItem[] | null }>("/strategies/validate", { body: { doc: draft, against: base?.doc }, signal: c.signal });
        setValidation(r.validation);
        setDiffVsBase(r.diff ?? null);
      } catch (e) {
        if ((e as Error).name !== "AbortError") setActionError(e as ApiError);
      } finally {
        if (!c.signal.aborted) setValidating(false);
      }
    }, 280);
    return () => {
      c.abort();
      clearTimeout(t);
    };
  }, [draft, base]);

  // ---------------------------------------------------------------- editing
  const edit = (d: StrategyDoc) => {
    if (draft) setHistory((h) => [...h.slice(-49), draft]);
    setDraft(d);
  };
  const undo = () => {
    setHistory((h) => {
      const prev = h[h.length - 1];
      if (prev) setDraft(prev);
      return h.slice(0, -1);
    });
  };

  // ---------------------------------------------------------------- assistant
  const send = async (text: string) => {
    const currentValid = draft && validation?.valid ? (validation.canonical ?? draft) : null;
    const userMsg: ChatMessage = { id: msgSeq++, role: "user", text };
    const aid = msgSeq++;
    setMessages((m) => [...m, userMsg, { id: aid, role: "assistant", text: "", streaming: true, hadCurrent: !!currentValid }]);
    setStreaming(true);
    const ctrl = new AbortController();
    abortRef.current = ctrl;
    const update = (f: (m: ChatMessage) => ChatMessage) => setMessages((ms) => ms.map((m) => (m.id === aid ? f(m) : m)));
    try {
      await postSse(
        "/assistant/messages",
        { message: text, current: currentValid ?? undefined, profile: profile === "auto" ? undefined : profile },
        {
          onEvent: (ev, data) => {
            if (ev === "delta") update((m) => ({ ...m, text: m.text + (data as { text: string }).text }));
            else if (ev === "meta") update((m) => ({ ...m, modelId: (data as { provenance?: Provenance }).provenance?.routedModelId }));
            else if (ev === "result") {
              const r = data as AssistantResult;
              update((m) => ({ ...m, result: r, streaming: false, proposal: r.response.proposedStrategy ? "pending" : undefined }));
            }
          },
        },
        ctrl.signal,
      );
      update((m) => ({ ...m, streaming: false }));
    } catch (e) {
      if ((e as Error).name === "AbortError") update((m) => ({ ...m, streaming: false, cancelled: true }));
      else update((m) => ({ ...m, streaming: false, error: (e as Error).message }));
    } finally {
      setStreaming(false);
      abortRef.current = null;
    }
  };

  const accept = (id: number) => {
    const m = messages.find((x) => x.id === id);
    const r = m?.result;
    if (!m || !r?.response.proposedStrategy) return;
    const proposed = r.validation?.canonical ?? r.response.proposedStrategy;
    if (!m.hadCurrent) {
      // A fresh generation starts a new strategy lineage.
      setBase(null);
      setDetail(null);
    }
    edit(clone(proposed));
    setOrigin({ source: "assistant", provenance: r.response.provenance });
    setAssumptions(r.response.assumptions);
    setConfirmed(r.response.assumptions.length === 0);
    setMessages((ms) => ms.map((x) => (x.id === id ? { ...x, proposal: "accepted" } : x.proposal === "pending" ? { ...x, proposal: "discarded" } : x)));
    setTab("rules");
  };
  const discard = (id: number) => setMessages((ms) => ms.map((x) => (x.id === id ? { ...x, proposal: "discarded" } : x)));

  // ---------------------------------------------------------------- persistence
  const save = async (asNew: boolean) => {
    if (!draft || !canSave) return;
    setBusy(asNew ? "branch" : "save");
    setActionError(null);
    try {
      const body = { doc: validation?.canonical ?? draft, source: origin.source, provenance: origin.provenance ?? null, note: note.trim() || undefined, parentVersion: base?.version };
      let sid: string;
      let ver: number;
      if (base && !asNew) {
        const r = await api<{ version: { version: number } }>(`/strategies/${base.strategyId}/versions`, { body });
        sid = base.strategyId;
        ver = r.version.version;
      } else {
        const r = await api<{ strategy: { id: string; versions: { version: number }[] } }>("/strategies", { body: { ...body, note: body.note ?? (base ? `Branched from ${base.strategyId} v${base.version}` : undefined) } });
        sid = r.strategy.id;
        ver = 1;
      }
      await strategies.reload();
      await loadStrategy(sid, ver);
      setNote("");
      setFlash(`Saved ${asNew ? "new strategy" : "version"} v${ver}.`);
      router.replace(`/studio?strategy=${sid}&version=${ver}`, { scroll: false });
    } catch (e) {
      setActionError(e as ApiError);
    } finally {
      setBusy(null);
    }
  };

  const runBacktest = async () => {
    if (!base || dirty) return;
    setBusy("backtest");
    setActionError(null);
    try {
      const r = await api<{ id: string }>("/backtests", { body: { strategyId: base.strategyId, version: base.version, capitalSol: "10" } });
      router.push(`/backtests/${r.id}`);
    } catch (e) {
      setActionError(e as ApiError);
      setBusy(null);
    }
  };
  const startPaper = async () => {
    if (!base || dirty) return;
    setBusy("paper");
    setActionError(null);
    try {
      const r = await api<{ session: { id: string } }>("/paper/sessions", { body: { strategyId: base.strategyId, version: base.version, capitalSol: "10" } });
      router.push(`/paper/${r.session.id}`);
    } catch (e) {
      setActionError(e as ApiError);
      setBusy(null);
    }
  };

  useEffect(() => {
    if (!flash) return;
    const t = setTimeout(() => setFlash(null), 3500);
    return () => clearTimeout(t);
  }, [flash]);

  const costProfiles = meta.data?.costProfiles ?? [];
  const status = useMemo(() => {
    if (!draft) return null;
    if (!dirty && base) return { tone: "positive" as const, text: `Saved · v${base.version}` };
    return { tone: "warning" as const, text: base ? `Unsaved changes · from v${base.version}` : "Unsaved draft" };
  }, [draft, dirty, base]);

  // ---------------------------------------------------------------- render
  const tabs: { id: Tab; label: string; icon: typeof MessagesSquare }[] = [
    { id: "chat", label: "Chat", icon: MessagesSquare },
    { id: "rules", label: "Rules", icon: SlidersHorizontal },
    { id: "strategies", label: "Strategies", icon: History },
  ];

  return (
    <div className="flex min-h-[calc(100dvh-3.5rem)] flex-col lg:h-[calc(100dvh-3.5rem)]">
      {/* Toolbar */}
      <div className="flex flex-wrap items-center gap-2 border-b border-line bg-bg-elevated/50 px-4 py-2">
        <div className="mr-auto flex min-w-0 items-center gap-2">
          <h1 className="truncate text-[15px] font-semibold tracking-tight">{draft ? draft.name || "Untitled strategy" : "Strategy Studio"}</h1>
          {status && (
            <Badge variant={status.tone} data-testid="draft-status">
              {status.text}
            </Badge>
          )}
          {base && !dirty && <span className="hidden font-mono text-[11px] text-fg-subtle md:inline">{shortHash(base.hash)}</span>}
          <Badge variant="demo" className="hidden sm:inline-flex">
            Synthetic data
          </Badge>
        </div>
        <div className="flex flex-wrap items-center gap-1.5">
          <Button variant="ghost" size="sm" onClick={undo} disabled={history.length === 0} aria-label="Undo last change">
            <Undo2 className="size-3.5" aria-hidden /> <span className="hidden xl:inline">Undo</span>
          </Button>
          {detail && detail.versions.length > 1 && (
            <Button variant="ghost" size="sm" onClick={() => setCompareOpen(true)} className="hidden md:inline-flex">
              <GitCompare className="size-3.5" aria-hidden /> Compare
            </Button>
          )}
          <Button variant="secondary" size="sm" onClick={runBacktest} disabled={!base || dirty || !!busy} title={!base || dirty ? "Save a version first: tests always run an immutable revision." : undefined} className={cn(dirty || !base ? "hidden sm:inline-flex" : "")} data-testid="run-backtest">
            <FlaskConical className="size-3.5" aria-hidden /> {busy === "backtest" ? "Starting…" : "Run backtest"}
          </Button>
          <Button variant="secondary" size="sm" onClick={startPaper} disabled={!base || dirty || !!busy} title={!base || dirty ? "Save a version first." : "Replay the synthetic fixture with virtual funds"} className="hidden sm:inline-flex">
            <LineChart className="size-3.5" aria-hidden /> {busy === "paper" ? "Starting…" : "Demo paper"}
          </Button>
          <Button size="sm" onClick={() => save(false)} disabled={!canSave || !!busy} className={cn(!dirty && base ? "hidden sm:inline-flex" : "")} data-testid="save-version">
            <Save className="size-3.5" aria-hidden /> {busy === "save" ? "Saving…" : base ? "Save version" : "Save strategy"}
          </Button>
        </div>
      </div>
      {(actionError || flash) && (
        <div className="px-4 pt-2">
          {actionError && <ErrorState error={actionError} retry={() => setActionError(null)} />}
          {flash && (
            <p role="status" className="rounded-lg border border-positive/30 bg-positive-soft px-3 py-2 text-[13px] text-positive">
              {flash}
            </p>
          )}
        </div>
      )}

      {/* Mobile tabs */}
      <div className="flex border-b border-line lg:hidden" role="tablist" aria-label="Studio panes">
        {tabs.map((t) => (
          <button type="button"
            key={t.id}
            role="tab"
            aria-selected={tab === t.id}
            onClick={() => setTab(t.id)}
            className={cn("flex flex-1 items-center justify-center gap-1.5 border-b-2 py-2.5 text-[13px] font-medium", tab === t.id ? "border-accent text-fg" : "border-transparent text-fg-muted")}
          >
            <t.icon className="size-3.5" aria-hidden /> {t.label}
          </button>
        ))}
      </div>

      <div className="grid min-h-0 flex-1 lg:grid-cols-[248px_minmax(0,1fr)_minmax(360px,420px)]">
        <aside className={cn("min-h-0 overflow-y-auto border-line lg:block lg:border-r", tab === "strategies" ? "block" : "hidden")} aria-label="Strategies and templates">
          <StrategyNav
            strategies={strategies.data?.strategies ?? null}
            loading={strategies.loading}
            templates={templates.data?.templates ?? null}
            current={detail}
            activeVersion={base?.version ?? null}
            onOpenStrategy={(id) => guard("open another strategy", () => { loadStrategy(id); setTab("rules"); })}
            onOpenVersion={(v) => detail && guard(`open v${v}`, () => loadStrategy(detail.id, v))}
            onTemplate={(t) =>
              guard("load a template", () => {
                setBase(null);
                setDetail(null);
                edit(clone(t.validation.canonical ?? t.doc));
                setOrigin({ source: "template" });
                setAssumptions([]);
                setConfirmed(true);
                setTab("rules");
                router.replace("/studio", { scroll: false });
              })
            }
            onBlank={() =>
              guard("start a blank strategy", () => {
                setBase(null);
                setDetail(null);
                edit(blankDoc());
                setOrigin({ source: "manual" });
                setAssumptions([]);
                setConfirmed(true);
                setTab("rules");
                router.replace("/studio", { scroll: false });
              })
            }
            onCompare={() => setCompareOpen(true)}
          />
        </aside>

        <section className={cn("min-h-[70dvh] border-line lg:flex lg:min-h-0 lg:flex-col lg:border-r", tab === "chat" ? "flex flex-col" : "hidden")} aria-label="Assistant">
          <Chat messages={messages} streaming={streaming} onSend={send} onCancel={() => abortRef.current?.abort()} onAccept={accept} onDiscard={discard} profile={profile} setProfile={setProfile} hasDraft={!!draft && !!validation?.valid} />
        </section>

        <section className={cn("min-h-0 overflow-y-auto lg:block", tab === "rules" ? "block" : "hidden")} aria-label="Current rules">
          {!draft ? (
            <div className="p-4">
              <EmptyState
                title="No draft yet"
                body="Describe an idea in the chat, pick a template, or build rules visually. Nothing here touches real funds."
                action={
                  <Button size="sm" variant="secondary" onClick={() => edit(blankDoc())}>
                    Start with the visual builder
                  </Button>
                }
              />
            </div>
          ) : (
            <div className="space-y-5 p-4">
              {assumptions.length > 0 && (
                <div className="rounded-xl border border-warning/30 bg-warning-soft/60 p-3">
                  <p className="text-[12px] font-semibold text-warning">Assumptions the assistant made</p>
                  <ul className="mt-1.5 list-disc space-y-0.5 pl-4 text-[12.5px] text-fg-muted marker:text-warning/60">
                    {assumptions.map((a, i) => (
                      <li key={i}>{a}</li>
                    ))}
                  </ul>
                  <label className="mt-2.5 flex items-center gap-2 text-[12.5px] font-medium text-fg">
                    <input type="checkbox" checked={confirmed} onChange={(e) => setConfirmed(e.target.checked)} className="size-3.5 accent-[var(--color-accent)]" data-testid="confirm-assumptions" />
                    I reviewed these assumptions
                  </label>
                  {!confirmed && <p className="mt-1 text-[11.5px] text-fg-subtle">Saving stays disabled until you confirm or edit them.</p>}
                </div>
              )}

              <div className="rounded-xl border border-line bg-surface/50 p-3">
                <ValidationPanel validation={validation} pending={validating} />
              </div>

              {base && dirty && diffVsBase && (
                <div className="rounded-xl border border-line bg-surface/50 p-3">
                  <p className="mb-2 text-[11px] font-semibold uppercase tracking-[0.12em] text-fg-subtle">Changes since v{base.version}</p>
                  <DiffList items={diffVsBase} />
                </div>
              )}

              <RuleEditor doc={draft} validation={validation} onChange={edit} costProfiles={costProfiles} />

              <div className="space-y-2 rounded-xl border border-line bg-surface/50 p-3">
                <label htmlFor="version-note" className="block text-[12px] font-medium text-fg-muted">
                  Version note (optional)
                </label>
                <input id="version-note" value={note} onChange={(e) => setNote(e.target.value)} maxLength={500} placeholder="What changed and why" className={inputClass} />
                <div className="flex flex-wrap gap-2 pt-1">
                  <Button size="sm" onClick={() => save(false)} disabled={!canSave || !!busy}>
                    <Save className="size-3.5" aria-hidden /> {base ? `Save as v${(detail?.versions.length ?? base.version) + 1}` : "Save strategy"}
                  </Button>
                  {base && (
                    <Button size="sm" variant="secondary" onClick={() => save(true)} disabled={!canSave || !!busy}>
                      Branch as new strategy
                    </Button>
                  )}
                  {base && !dirty && (
                    <>
                      <Button size="sm" variant="secondary" onClick={runBacktest} disabled={!!busy}>
                        <PlayCircle className="size-3.5" aria-hidden /> Run backtest
                      </Button>
                      <Button size="sm" variant="secondary" onClick={startPaper} disabled={!!busy}>
                        <LineChart className="size-3.5" aria-hidden /> Start demo paper session
                      </Button>
                    </>
                  )}
                </div>
                {!validation?.valid && <p className="text-[11.5px] text-fg-subtle">Fix validation errors to save.</p>}
                {validation?.valid && !dirty && base && <p className="text-[11.5px] text-fg-subtle">This draft matches saved v{base.version} — tests run that exact immutable revision.</p>}
              </div>

              <div>
                <button type="button" onClick={() => setShowJson((s) => !s)} aria-expanded={showJson} className="inline-flex items-center gap-1.5 text-[12px] text-fg-muted hover:text-fg">
                  <Braces className="size-3.5" aria-hidden /> {showJson ? "Hide" : "Show"} canonical JSON (read-only)
                </button>
                {showJson && (
                  <pre className="mt-2 max-h-96 overflow-auto rounded-lg border border-line bg-bg p-3 font-mono text-[11px] leading-relaxed text-fg-muted" aria-label="Canonical strategy JSON">
                    {JSON.stringify(validation?.canonical ?? draft, null, 2)}
                  </pre>
                )}
              </div>
            </div>
          )}
        </section>
      </div>

      <CompareDialog open={compareOpen} onClose={() => setCompareOpen(false)} detail={detail} />
      <Dialog open={!!confirmReplace} onClose={() => setConfirmReplace(null)} title="Discard unsaved changes?">
        <p className="text-[13px] text-fg-muted">You have unsaved edits. If you {confirmReplace?.label}, they will be lost. Saved versions are never affected.</p>
        <div className="mt-5 flex justify-end gap-2">
          <Button variant="ghost" size="sm" onClick={() => setConfirmReplace(null)}>
            Keep editing
          </Button>
          <Button
            variant="danger"
            size="sm"
            onClick={() => {
              confirmReplace?.run();
              setConfirmReplace(null);
            }}
          >
            Discard changes
          </Button>
        </div>
      </Dialog>
    </div>
  );
}

export function CompareDialog({ open, onClose, detail }: { open: boolean; onClose: () => void; detail: StrategyDetail | null }) {
  const n = detail?.versions.length ?? 0;
  const [from, setFrom] = useState(1);
  const [to, setTo] = useState(2);
  useEffect(() => {
    if (open && n > 1) {
      setFrom(n - 1);
      setTo(n);
    }
  }, [open, n]);
  const path = open && detail && from !== to ? `/strategies/${detail.id}/diff?from=${from}&to=${to}` : null;
  const diff = useApi<{ diff: DiffItem[] }>(path);
  return (
    <Dialog open={open} onClose={onClose} title={`Compare versions${detail ? ` · ${detail.name}` : ""}`} className="w-[min(94vw,640px)]">
      {detail && (
        <div className="space-y-3">
          <div className="flex items-center gap-2 text-[13px]">
            <label className="sr-only" htmlFor="cmp-from">
              From version
            </label>
            <select id="cmp-from" value={from} onChange={(e) => setFrom(Number(e.target.value))} className={cn(inputClass, "w-auto")}>
              {detail.versions.map((v) => (
                <option key={v.version} value={v.version}>
                  v{v.version}
                </option>
              ))}
            </select>
            <span className="text-fg-subtle">→</span>
            <label className="sr-only" htmlFor="cmp-to">
              To version
            </label>
            <select id="cmp-to" value={to} onChange={(e) => setTo(Number(e.target.value))} className={cn(inputClass, "w-auto")}>
              {detail.versions.map((v) => (
                <option key={v.version} value={v.version}>
                  v{v.version}
                </option>
              ))}
            </select>
          </div>
          {from === to ? <p className="text-[12.5px] text-fg-subtle">Pick two different versions.</p> : diff.error ? <ErrorState error={diff.error} /> : diff.data ? <DiffList items={diff.data.diff} /> : <p className="text-[12.5px] text-fg-subtle">Loading diff…</p>}
          <div className="flex justify-end">
            <Button variant="ghost" size="sm" onClick={onClose}>
              Close
            </Button>
          </div>
        </div>
      )}
    </Dialog>
  );
}
