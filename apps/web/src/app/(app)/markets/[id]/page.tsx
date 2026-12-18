"use client";
import { use } from "react";
import Link from "next/link";
import { AlertTriangle, ArrowLeft, ShieldQuestion, Sparkles, Star } from "lucide-react";
import { useApi } from "@/lib/hooks";
import { PageHeader, PageBody, SyntheticNotice, Panel, Stat, KV, Table, th, td } from "@/components/app/Page";
import { CandleChart } from "@/components/app/Charts";
import { ErrorState, LoadingBlock, EmptyState } from "@/components/app/States";
import { Badge, Button, ButtonLink } from "@/components/ui";
import { Change, CopyButton, Mono, SafetyUnknown, useLocalStorage } from "@/components/ops/common";
import { FreshnessChip, VenueLabel } from "@/components/ops/market-bits";
import { duration, int, price, shortId, sol, utc, utcTime } from "@/lib/format";
import { cn } from "@/lib/cn";
import type { MarketDetail, MarketEvent } from "@/lib/types-ops";

function baseAmount(a: string | undefined, decimals: number): string {
  if (!a) return "—";
  const n = Number(a) / 10 ** decimals;
  return n.toLocaleString("en-US", { maximumFractionDigits: n >= 100 ? 0 : 2 });
}

function EventRow({ e, decimals, symbol }: { e: MarketEvent; decimals: number; symbol: string }) {
  const p = e.payload;
  const kind = p.kind;
  return (
    <tr>
      <td className={cn(td, "text-fg-muted")}>{utcTime(e.receiptTimeMs)}</td>
      <td className={td}>
        {kind === "swap" ? (
          <Badge variant={p.side === "buy" ? "positive" : p.side === "sell" ? "negative" : "neutral"}>{p.side ?? "swap"}</Badge>
        ) : (
          <Badge variant={kind === "feed_health" ? "warning" : "neutral"}>{kind.replace(/_/g, " ")}</Badge>
        )}
      </td>
      <td className={cn(td, "text-right")}>{kind === "swap" ? `${baseAmount(p.baseAmount, decimals)} ${symbol}` : "—"}</td>
      <td className={cn(td, "text-right")}>{p.quoteAmount ? sol(p.quoteAmount, 4) : "—"}</td>
      <td className={td}>
        <Mono>{p.trader !== undefined ? shortId(String(p.trader), 4) : "—"}</Mono>
      </td>
      <td className={cn(td, "text-right text-fg-muted")}>{e.slot ?? "—"}</td>
      <td className={td}>
        {e.signature ? (
          <span className="inline-flex items-center gap-1">
            <Mono title={e.signature}>{shortId(e.signature, 6)}</Mono>
            <CopyButton value={e.signature} label="Copy synthetic signature" />
          </span>
        ) : (
          "—"
        )}
      </td>
    </tr>
  );
}

export default function MarketDetailPage({ params }: { params: Promise<{ id: string }> }) {
  const { id } = use(params);
  const { data, error, loading, reload } = useApi<MarketDetail>(`/markets/${encodeURIComponent(id)}`);
  const [watch, setWatch] = useLocalStorage<string[]>("studio.watchlist", []);
  const watched = watch.includes(id);

  if (loading && !data) return <LoadingBlock label="Loading market…" />;
  if (error)
    return (
      <PageBody>
        <ErrorState error={error} retry={reload} />
        <ButtonLink href="/markets" variant="secondary" size="sm">
          <ArrowLeft className="size-4" aria-hidden /> Back to markets
        </ButtonLink>
      </PageBody>
    );
  if (!data) return null;
  const { instrument: inst, venue, row, candles, coverage } = data;
  const first = candles[0],
    last = candles[candles.length - 1];
  const chartSummary =
    first && last
      ? `1-minute candles for ${inst.symbol}, synthetic data, from ${utc(first.t)} to ${utc(last.t)} UTC. Opened at ${price(first.o)} SOL and closed at ${price(last.c)} SOL.`
      : "No candles";

  return (
    <>
      <PageHeader
        eyebrow={
          <Link href="/markets" className="inline-flex items-center gap-1 hover:text-fg">
            <ArrowLeft className="size-3" aria-hidden /> Markets
          </Link>
        }
        title={`${inst.symbol} · ${inst.name}`}
        description={
          <span className="inline-flex flex-wrap items-center gap-2">
            <VenueLabel venue={venue.id} />
            <span className="text-fg-subtle">·</span>
            <span className="inline-flex items-center gap-1">
              Mint <Mono>{shortId(inst.id, 6)}</Mono> <CopyButton value={inst.id} label="Copy mint" />
            </span>
            <span className="text-fg-subtle">·</span>
            <SafetyUnknown />
            {row && <FreshnessChip row={row} />}
          </span>
        }
        actions={
          <>
            <Button variant="secondary" size="sm" aria-pressed={watched} onClick={() => setWatch(watched ? watch.filter((x) => x !== id) : [...watch, id])}>
              <Star className={cn("size-4", watched && "fill-warning text-warning")} aria-hidden />
              {watched ? "Watching" : "Watch"}
            </Button>
            <ButtonLink href={`/studio?instrument=${encodeURIComponent(inst.id)}`} size="sm">
              <Sparkles className="size-4" aria-hidden /> Use in strategy
            </ButtonLink>
          </>
        }
      />
      <PageBody>
        <SyntheticNotice />

        <div className="grid grid-cols-2 gap-3 lg:grid-cols-6">
          <Stat label="Price" value={`${price(row?.price)} SOL`} sub="pool spot, last swap" />
          <Stat label="Liquidity" value={sol(row?.liquidityQuoteAtomic, 1)} sub="quote reserve" />
          <Stat label="Volume 1h" value={sol(row?.volume1hAtomic, 1)} sub={`${int(row?.swaps1h)} swaps`} />
          <Stat label="Return 5m" value={<Change v={row?.return5mBps} />} />
          <Stat label="Return 1h" value={<Change v={row?.return1hBps} />} />
          <Stat label="Market age" value={duration(row?.ageMs)} sub={`created ${utc(inst.createdMs, { seconds: false })} UTC`} />
        </div>

        <div className="grid gap-4 xl:grid-cols-[minmax(0,1fr)_340px]">
          <Panel title="Price · 1-minute candles (SOL)" description="Candles close on interval boundaries; a candle is not available to strategies before it closes." actions={<Badge variant="demo">Synthetic</Badge>}>
            <CandleChart candles={candles} summary={chartSummary} format={(v) => price(v)} height={280} />
          </Panel>

          <div className="space-y-4">
            <Panel title="Token safety">
              <div className="flex gap-3">
                <ShieldQuestion className="mt-0.5 size-5 shrink-0 text-fg-subtle" aria-hidden />
                <div className="space-y-1.5 text-[13px] text-fg-muted">
                  <p>
                    <strong className="text-fg">Unknown.</strong> {data.safetyNote}
                  </p>
                  <p className="text-[12px] text-fg-subtle">Names, symbols and descriptions are untrusted metadata and are rendered as plain text only.</p>
                </div>
              </div>
            </Panel>

            <Panel title="Pool metadata">
              <KV
                items={[
                  ["Pool", <span key="p" className="inline-flex items-center gap-1"><Mono>{shortId(inst.poolId, 5)}</Mono><CopyButton value={inst.poolId} label="Copy pool id" /></span>],
                  ["Quote asset", inst.quoteAsset],
                  ["Base decimals", inst.baseDecimals],
                  ["Venue model", venue.name],
                  ["Venue kind", venue.kind],
                  ["Fee", `${venue.feeBps} bps`],
                ]}
              />
            </Panel>

            <Panel title="Venue capabilities">
              <div className="flex flex-wrap gap-1.5">
                {venue.capabilities.map((c) => (
                  <Badge key={c}>{c}</Badge>
                ))}
              </div>
              <p className="mt-3 text-[12.5px] text-fg-muted">{venue.models}</p>
              {!venue.supported && (
                <p className="mt-2 flex items-start gap-2 rounded-lg border border-warning/25 bg-warning-soft p-2.5 text-[12px] text-warning">
                  <AlertTriangle className="mt-0.5 size-3.5 shrink-0" aria-hidden /> Demo venue model, not genuine venue support. No real quotes, transactions or fees are modelled exactly.
                </p>
              )}
            </Panel>
          </div>
        </div>

        <div className="grid gap-4 xl:grid-cols-[minmax(0,1fr)_340px]">
          <Panel title="Recent events" description={`Last ${data.recentEvents.length} events for this pool (newest first). Signatures and traders are synthetic.`} bodyClassName="p-0">
            {data.recentEvents.length ? (
              <Table>
                <thead>
                  <tr>
                    <th className={th}>Time (UTC)</th>
                    <th className={th}>Event</th>
                    <th className={cn(th, "text-right")}>Base</th>
                    <th className={cn(th, "text-right")}>Quote</th>
                    <th className={th}>Trader</th>
                    <th className={cn(th, "text-right")}>Slot</th>
                    <th className={th}>Signature</th>
                  </tr>
                </thead>
                <tbody>
                  {data.recentEvents.map((e) => (
                    <EventRow key={`${e.seq}`} e={e} decimals={inst.baseDecimals} symbol={inst.symbol} />
                  ))}
                </tbody>
              </Table>
            ) : (
              <div className="p-4">
                <EmptyState title="No events" body="This pool produced no events in the dataset." />
              </div>
            )}
          </Panel>

          <Panel title="Data coverage">
            <KV
              items={[
                ["From", `${utc(coverage.fromMs)} UTC`],
                ["To", `${utc(coverage.toMs)} UTC`],
                ["Events", int(coverage.events)],
                ["Missing intervals", coverage.missingIntervals.length],
              ]}
            />
            {coverage.missingIntervals.length > 0 ? (
              <ul className="mt-3 space-y-2">
                {coverage.missingIntervals.map((g) => (
                  <li key={g.startMs} className="rounded-lg border border-negative/25 bg-negative-soft p-2.5 text-[12px]">
                    <div className="font-medium text-negative">Feed gap · {duration(g.endMs - g.startMs)}</div>
                    <div className="tabular text-fg-muted">
                      {utcTime(g.startMs)} → {utcTime(g.endMs)} UTC
                    </div>
                    <div className="mt-1 text-fg-muted">{g.reason}. Features covering this window are Unknown; new entries are blocked during it.</div>
                  </li>
                ))}
              </ul>
            ) : (
              <p className="mt-3 text-[12px] text-fg-subtle">No recorded gaps for this venue. Unavailable data and zero activity are reported separately.</p>
            )}
          </Panel>
        </div>
      </PageBody>
    </>
  );
}
