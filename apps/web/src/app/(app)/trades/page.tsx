"use client";
import Link from "next/link";
import { useMemo, useState } from "react";
import { useApi } from "@/lib/hooks";
import type { Order } from "@/lib/types-studio";
import { int, sol } from "@/lib/format";
import { ButtonLink } from "@/components/ui";
import { inputClass, PageBody, PageHeader, Panel, Segmented, Stat, SyntheticNotice, Table } from "@/components/app/Page";
import { EmptyState, ErrorState, LoadingBlock } from "@/components/app/States";
import { OrderHead, OrderRow } from "@/components/backtest/OrderRow";
import { TraceDrawer } from "@/components/backtest/TraceDetail";
import { cn } from "@/lib/cn";

type Source = "all" | "backtest" | "paper";
type Outcome = "all" | "filled" | "failed" | "expired" | "pending";

export default function TradesPage() {
  const [source, setSource] = useState<Source>("all");
  const [outcome, setOutcome] = useState<Outcome>("all");
  const [q, setQ] = useState("");
  const [trace, setTrace] = useState<string | null>(null);
  const path = source === "all" ? "/orders" : `/orders?source=${source}`;
  const { data, error, loading, reload } = useApi<{ orders: Order[] }>(path, { pollMs: 5000 });

  const orders = useMemo(() => {
    const list = data?.orders ?? [];
    const needle = q.trim().toLowerCase();
    return list
      .filter((o) => (outcome === "all" ? true : outcome === "pending" ? !o.outcome : o.outcome?.outcome === outcome))
      .filter((o) => !needle || o.symbol.toLowerCase().includes(needle) || o.id.includes(needle) || (o.runName ?? "").toLowerCase().includes(needle))
      .sort((a, b) => b.createdMs - a.createdMs || b.id.localeCompare(a.id));
  }, [data, outcome, q]);

  const all = data?.orders ?? [];
  const filled = all.filter((o) => o.outcome?.outcome === "filled").length;
  const failed = all.filter((o) => o.outcome?.outcome === "failed").length;
  const expired = all.filter((o) => o.outcome?.outcome === "expired").length;
  const netFees = all.reduce((acc, o) => acc + BigInt(o.outcome && "networkFee" in o.outcome ? o.outcome.networkFee : "0"), 0n);

  return (
    <>
      <PageHeader
        eyebrow="History"
        title="Trades & orders"
        description="Every simulated order intent with its risk reservation, quote, state transitions, costs and the rule evidence that produced it. Rejected and failed orders are as explainable as fills."
      />
      <PageBody>
        <SyntheticNotice>All orders here are simulated against a synthetic fixture: demo replay sessions and backtests. No real transaction was built, signed or submitted.</SyntheticNotice>
        <div className="grid grid-cols-2 gap-3 md:grid-cols-4">
          <Stat label="Orders shown" value={int(all.length)} sub={source === "backtest" || source === "all" ? "latest backtest + demo sessions" : "demo sessions"} />
          <Stat label="Filled" value={int(filled)} tone={filled ? "pos" : "flat"} />
          <Stat label="Failed / expired" value={`${failed} / ${expired}`} tone={failed + expired ? "warn" : "flat"} />
          <Stat label="Network fees" value={sol(netFees.toString(), 4)} sub="incl. failed attempts" />
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <Segmented
            label="Source"
            value={source}
            onChange={setSource}
            options={[
              { value: "all", label: "All" },
              { value: "backtest", label: "Backtest" },
              { value: "paper", label: "Demo replay" },
            ]}
          />
          <Segmented
            label="Outcome"
            value={outcome}
            onChange={setOutcome}
            options={[
              { value: "all", label: "Any outcome" },
              { value: "filled", label: "Filled" },
              { value: "failed", label: "Failed" },
              { value: "expired", label: "Expired" },
              { value: "pending", label: "Pending" },
            ]}
          />
          <label className="sr-only" htmlFor="trades-q">
            Search token, order or run
          </label>
          <input id="trades-q" value={q} onChange={(e) => setQ(e.target.value)} placeholder="Search token, order or run…" className={cn(inputClass, "w-full sm:ml-auto sm:w-64")} />
        </div>
        {error && <ErrorState error={error} retry={reload} />}
        {loading && !data ? (
          <LoadingBlock label="Loading orders…" />
        ) : all.length === 0 ? (
          <EmptyState
            title="No orders yet"
            body="Run a backtest or start a demo paper session; their simulated orders appear here. When no source filter is set, backtest orders come from the most recent completed run."
            action={<ButtonLink href="/backtests" variant="secondary" size="sm">Go to Backtests</ButtonLink>}
          />
        ) : (
          <Panel title={`${orders.length} order${orders.length === 1 ? "" : "s"}`} description="Click a row for state transitions, quote, costs and reason codes; click the trace id for rule-by-rule evidence." bodyClassName="p-0">
            {orders.length === 0 ? (
              <p className="p-6 text-center text-[12.5px] text-fg-subtle">No orders match these filters.</p>
            ) : (
              <Table>
                <OrderHead showRun />
                <tbody>
                  {orders.slice(0, 500).map((o) => (
                    <OrderRow key={`${o.runId}-${o.id}`} o={o} showRun onTrace={(x) => setTrace(`${x.runId}:${x.traceId}`)} />
                  ))}
                </tbody>
              </Table>
            )}
          </Panel>
        )}
        <p className="text-[12px] text-fg-subtle">
          Looking for a specific run? Open it from <Link href="/backtests" className="text-accent hover:underline">Backtests</Link> or <Link href="/paper" className="text-accent hover:underline">Paper Trading</Link>.
        </p>
      </PageBody>
      <TraceDrawer decisionId={trace} onClose={() => setTrace(null)} orders={data?.orders.filter((o) => trace?.startsWith(`${o.runId}:`))} />
    </>
  );
}
