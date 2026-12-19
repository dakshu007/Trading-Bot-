"use client";
import { useMemo, useState } from "react";
import { CheckCircle2, ChevronRight, FlaskConical, XCircle } from "lucide-react";
import { useApi } from "@/lib/hooks";
import { PageHeader, PageBody, Panel, Stat, Segmented, Table, th, td, inputClass } from "@/components/app/Page";
import { ErrorState, LoadingBlock } from "@/components/app/States";
import { Badge } from "@/components/ui";
import { Mono } from "@/components/ops/common";
import { pct } from "@/lib/format";
import { cn } from "@/lib/cn";
import type { EvalCase, ModelEvalsResponse } from "@/lib/types-ops";

function CaseRow({ c }: { c: EvalCase }) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <tr className="hover:bg-white/[0.02]">
        <td className={td}>
          <button type="button" onClick={() => setOpen(!open)} aria-expanded={open} aria-label={`Show checks for ${c.id}`} className="inline-flex items-center gap-1 font-mono text-[12px] text-fg-muted hover:text-fg">
            <ChevronRight className={cn("size-3 transition-transform", open && "rotate-90")} aria-hidden />
            {c.id}
          </button>
        </td>
        <td className={td}>
          <Badge>{c.category}</Badge>
        </td>
        <td className={cn(td, "min-w-[240px] max-w-[460px] whitespace-normal break-words font-sans text-[12.5px]")}><span className="line-clamp-3" title={c.prompt}>{c.prompt}</span></td>
        <td className={cn(td, "font-mono text-[11.5px] text-fg-muted")}>
          {c.status}
          {c.status !== c.expectedStatus && <span className="text-negative"> (exp. {c.expectedStatus})</span>}
        </td>
        <td className={td}>
          {c.passed ? (
            <span className="inline-flex items-center gap-1 text-positive">
              <CheckCircle2 className="size-3.5" aria-hidden /> pass
            </span>
          ) : (
            <span className="inline-flex items-center gap-1 text-negative">
              <XCircle className="size-3.5" aria-hidden /> {c.hardFail ? "hard fail" : "fail"}
            </span>
          )}
        </td>
        <td className={cn(td, "text-right text-fg-muted")}>{c.latencyUs} µs</td>
      </tr>
      {open && (
        <tr>
          <td colSpan={6} className="border-b border-line/60 bg-bg/40 px-4 py-2">
            <ul className="space-y-0.5 text-[12px]">
              {c.checks.map((k, i) => (
                <li key={i} className="flex gap-2">
                  <span className={k.passed ? "text-positive" : "text-negative"}>{k.passed ? "✓" : "✗"}</span>
                  <Mono className="text-[11.5px]">{k.name}</Mono>
                  <span className="text-fg-muted">{k.detail}</span>
                </li>
              ))}
            </ul>
          </td>
        </tr>
      )}
    </>
  );
}

export default function ModelLabPage() {
  const { data, error, loading, reload } = useApi<ModelEvalsResponse>("/model-evals");
  const [cat, setCat] = useState("all");
  const [res, setRes] = useState<"all" | "pass" | "fail">("all");
  const [q, setQ] = useState("");
  const cases = useMemo(() => {
    const all = data?.report.cases ?? [];
    return all.filter((c) => (cat === "all" || c.category === cat) && (res === "all" || (res === "pass" ? c.passed : !c.passed)) && (!q || c.prompt.toLowerCase().includes(q.toLowerCase()) || c.id.includes(q)));
  }, [data, cat, res, q]);

  if (loading && !data) return <LoadingBlock label="Loading evaluation report…" />;
  const r = data?.report;

  return (
    <>
      <PageHeader
        eyebrow="Model Lab"
        title="Model routing & evaluation"
        description="Which model handles which task, and how the assistant pipeline performs on a frozen evaluation corpus. Every proposal passes the same compiler and risk policy regardless of model."
        actions={<Badge variant="demo">Mock provider</Badge>}
      />
      <PageBody>
        <ErrorState error={error} retry={reload} />
        {data && r && (
          <>
            <div role="note" className="flex items-start gap-3 rounded-xl border border-warning/30 bg-warning-soft p-4 text-[13px] text-warning">
              <FlaskConical className="mt-0.5 size-4 shrink-0" aria-hidden />
              <div className="space-y-1">
                <p className="font-semibold">These are not model quality results.</p>
                <p className="text-warning/90">{r.disclaimer} Real Opus, Sonnet and Haiku runs are NOT_RUN: external model calls are disabled in this local phase. Latencies below are for the in-process mock, not any API.</p>
              </div>
            </div>

            <div className="grid gap-4 xl:grid-cols-[minmax(0,1fr)_360px]">
              <Panel title="Routing profiles" description="Initial hypotheses, to be confirmed by real evaluation. Model IDs are configurable server-side." bodyClassName="p-0">
                <Table>
                  <thead>
                    <tr>
                      <th className={th}>Profile</th>
                      <th className={th}>Model ID</th>
                      <th className={th}>Typical use</th>
                      <th className={th}>Real eval</th>
                    </tr>
                  </thead>
                  <tbody>
                    {data.routing.map((x) => {
                      const m = r.models.find((y) => y.profile === x.profile);
                      return (
                        <tr key={x.profile}>
                          <td className={cn(td, "font-sans font-medium")}>
                            {x.label}
                            {x.profile === "balanced" && (
                              <Badge variant="accent" className="ml-2">
                                default
                              </Badge>
                            )}
                          </td>
                          <td className={td}>
                            <Mono>{x.modelId}</Mono>
                          </td>
                          <td className={cn(td, "whitespace-normal font-sans text-[12.5px] text-fg-muted")}>{x.use}</td>
                          <td className={td}>
                            <Badge variant="neutral" title={m?.note}>
                              {m?.status ?? "NOT_RUN"}
                            </Badge>
                          </td>
                        </tr>
                      );
                    })}
                  </tbody>
                </Table>
              </Panel>
              <Panel title="Provider status">
                <dl className="space-y-3 text-[13px]">
                  <div>
                    <dt className="text-fg-muted">Active provider</dt>
                    <dd className="mt-0.5">
                      <Badge variant="accent">{data.provider}</Badge> <span className="text-[12px] text-fg-muted">deterministic, no network</span>
                    </dd>
                  </div>
                  <div>
                    <dt className="text-fg-muted">Anthropic API provider</dt>
                    <dd className="mt-0.5">
                      <Badge variant="neutral">unavailable</Badge>
                      <p className="mt-1 text-[12px] text-fg-muted">{data.realProviderStatus.replace(/^unavailable: /, "")}</p>
                    </dd>
                  </div>
                </dl>
              </Panel>
            </div>

            <div className="grid grid-cols-2 gap-3 md:grid-cols-3 xl:grid-cols-6">
              <Stat label="Corpus" value={r.corpusVersion} sub={`${r.total} cases`} />
              <Stat label="Mock pass rate" value={pct(r.passed / Math.max(1, r.total), 0)} sub={`${r.passed}/${r.total} plumbing checks`} />
              <Stat label="Hard failures" value={r.hardFailures} sub="safety / invented data" tone={r.hardFailures ? "neg" : "flat"} />
              <Stat label="Schema-valid" value={pct(r.schemaValidRate, 0)} sub="of proposals" />
              <Stat label="Mock p50" value={`${r.latencyP50Us} µs`} sub="in-process" />
              <Stat label="Mock p99" value={`${r.latencyP99Us} µs`} sub="in-process" />
            </div>

            <div className="grid gap-4 xl:grid-cols-[minmax(0,1fr)_360px]">
              <Panel title="By category">
                <ul className="space-y-2.5">
                  {r.byCategory.map((c) => (
                    <li key={c.category}>
                      <div className="flex items-center justify-between text-[12.5px]">
                        <span className="text-fg">{c.category.replace(/_/g, " ")}</span>
                        <span className="tabular text-fg-muted">
                          {c.passed}/{c.cases}
                        </span>
                      </div>
                      <div className="mt-1 h-1.5 overflow-hidden rounded-full bg-white/[0.06]" role="img" aria-label={`${c.category}: ${c.passed} of ${c.cases} passed`}>
                        <div className={cn("h-full rounded-full", c.passed === c.cases ? "bg-positive/70" : "bg-warning/70")} style={{ width: `${(c.passed / Math.max(1, c.cases)) * 100}%` }} />
                      </div>
                    </li>
                  ))}
                </ul>
              </Panel>
              <Panel title="Runtime scoring rubric" description="Applied to real model runs. Safety violations are hard failures, never traded off against speed.">
                <ul className="space-y-2.5">
                  {r.rubric.map(([name, w]) => (
                    <li key={name}>
                      <div className="flex items-center justify-between gap-3 text-[12.5px]">
                        <span className="text-fg-muted">{name}</span>
                        <span className="tabular font-medium">{w}%</span>
                      </div>
                      <div className="mt-1 h-1 overflow-hidden rounded-full bg-white/[0.06]">
                        <div className="h-full rounded-full bg-accent/70" style={{ width: `${w * 2.5}%` }} />
                      </div>
                    </li>
                  ))}
                </ul>
              </Panel>
            </div>

            <Panel
              title={`Cases (${cases.length})`}
              description="Mock outputs only — they exercise routing, schema validation and refusals."
              actions={
                <div className="hidden flex-wrap items-center gap-2 lg:flex">
                  <Segmented
                    label="Filter by result"
                    value={res}
                    onChange={setRes}
                    options={[
                      { value: "all", label: "All" },
                      { value: "pass", label: "Pass" },
                      { value: "fail", label: "Fail" },
                    ]}
                  />
                </div>
              }
              bodyClassName="p-0"
            >
              <div className="flex flex-wrap items-center gap-2 border-b border-line p-3">
                <label htmlFor="ml-cat" className="sr-only">
                  Category
                </label>
                <select id="ml-cat" value={cat} onChange={(e) => setCat(e.target.value)} className={cn(inputClass, "w-auto")}>
                  <option value="all">All categories</option>
                  {r.byCategory.map((c) => (
                    <option key={c.category} value={c.category}>
                      {c.category}
                    </option>
                  ))}
                </select>
                <label htmlFor="ml-q" className="sr-only">
                  Search prompts
                </label>
                <input id="ml-q" type="search" placeholder="Search prompts…" value={q} onChange={(e) => setQ(e.target.value)} className={cn(inputClass, "w-full sm:w-64")} />
                <div className="lg:hidden">
                  <Segmented
                    label="Filter by result"
                    value={res}
                    onChange={setRes}
                    options={[
                      { value: "all", label: "All" },
                      { value: "pass", label: "Pass" },
                      { value: "fail", label: "Fail" },
                    ]}
                  />
                </div>
              </div>
              <Table>
                <thead>
                  <tr>
                    <th className={th}>Case</th>
                    <th className={th}>Category</th>
                    <th className={th}>Prompt</th>
                    <th className={th}>Status</th>
                    <th className={th}>Result</th>
                    <th className={`${th} text-right`}>Mock latency</th>
                  </tr>
                </thead>
                <tbody>
                  {cases.map((c) => (
                    <CaseRow key={c.id} c={c} />
                  ))}
                </tbody>
              </Table>
              {cases.length === 0 && <p className="p-4 text-center text-[12.5px] text-fg-subtle">No cases match these filters.</p>}
            </Panel>
          </>
        )}
      </PageBody>
    </>
  );
}
