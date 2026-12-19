"use client";
import { useMemo, useState } from "react";
import Link from "next/link";
import { ArrowLeft, ExternalLink, Play, Search } from "lucide-react";
import { useApi } from "@/lib/hooks";
import { PageHeader, PageBody, Panel, inputClass, th, td } from "@/components/app/Page";
import { ErrorState, Skeleton, EmptyState } from "@/components/app/States";
import { Badge, Button, ButtonLink } from "@/components/ui";
import { Change, CopyButton, Mono, SafetyUnknown } from "@/components/ops/common";
import { LiveNotice, NotConfigured, tokenPrice, usd, useProviders } from "@/components/live/LiveBits";
import { ago, duration, int } from "@/lib/format";
import { cn } from "@/lib/cn";
import type { LiveMarketRow, LiveMarkets } from "@/lib/types-live";

type SortKey = "liquidity" | "swaps5m" | "swaps1h" | "r5m" | "r1h" | "age";
const sorters: Record<SortKey, (r: LiveMarketRow) => number> = {
  liquidity: (r) => r.liquidityUsd ?? -1,
  swaps5m: (r) => r.swaps5m,
  swaps1h: (r) => r.swaps1h,
  r5m: (r) => r.return5mBps ?? -Infinity,
  r1h: (r) => r.return1hBps ?? -Infinity,
  age: (r) => (r.createdMs ? r.ageMs : Infinity),
};

export default function LiveMarketsPage() {
  const providers = useProviders();
  const on = !!providers.data?.marketData.configured;
  const [q, setQ] = useState("");
  const [query, setQuery] = useState("");
  const [sort, setSort] = useState<{ key: SortKey; dir: 1 | -1 }>({ key: "swaps5m", dir: -1 });
  const [selected, setSelected] = useState<string | null>(null);
  const path = on ? (query ? `/live/markets?q=${encodeURIComponent(query)}` : "/live/markets") : null;
  const { data, error, loading, reload } = useApi<LiveMarkets>(path, { pollMs: 60_000 });
  const rows = useMemo(() => {
    const r = [...(data?.markets ?? [])];
    r.sort((a, b) => (sorters[sort.key](a) - sorters[sort.key](b)) * sort.dir);
    return r;
  }, [data, sort]);
  const sel = rows.find((r) => r.poolAddress === selected) ?? null;

  const header = (key: SortKey, label: string) => (
    <th className={cn(th, "text-right")} aria-sort={sort.key === key ? (sort.dir === 1 ? "ascending" : "descending") : "none"}>
      <button type="button" className="uppercase tracking-[0.08em] hover:text-fg" onClick={() => setSort((s) => ({ key, dir: s.key === key ? ((-s.dir) as 1 | -1) : -1 }))}>
        {label}
        {sort.key === key ? (sort.dir === 1 ? " ↑" : " ↓") : ""}
      </button>
    </th>
  );

  return (
    <>
      <PageHeader
        eyebrow={
          <Link href="/markets" className="inline-flex items-center gap-1 hover:text-fg">
            <ArrowLeft className="size-3" aria-hidden /> Markets
          </Link>
        }
        title="Live Solana markets"
        description="Real Solana pools and trading activity from the GeckoTerminal public API. Use them in live paper sessions: real trades, simulated fills, virtual funds."
        actions={<Badge variant="accent">Live data</Badge>}
      />
      <PageBody>
        {providers.data && !on ? (
          <NotConfigured what="Live market data" env="MARKET_DATA_PROVIDER=geckoterminal" />
        ) : (
          <>
            <LiveNotice>
              Prices, liquidity and activity are real and refresh about once a minute. Liquidity in SOL is an <strong>estimate</strong> (half of the USD liquidity); token safety is <strong>not verified</strong>; pools quoted in anything other than SOL are listed but cannot be paper-traded in this build.
            </LiveNotice>
            <form
              className="flex max-w-lg gap-2"
              onSubmit={(e) => {
                e.preventDefault();
                setQuery(q.trim());
              }}
            >
              <label htmlFor="live-q" className="sr-only">
                Search live pools
              </label>
              <input id="live-q" className={inputClass} value={q} onChange={(e) => setQ(e.target.value)} placeholder="Search token name, symbol or address (empty = trending)" maxLength={64} />
              <Button type="submit" variant="secondary">
                <Search className="size-4" aria-hidden /> Search
              </Button>
            </form>
            <ErrorState error={error} retry={reload} />
            <div className="grid gap-6 xl:grid-cols-[minmax(0,1fr)_320px]">
              <Panel
                title={query ? `Results for “${query}”` : "Trending pools"}
                actions={data && <span className="text-[11.5px] text-fg-subtle">{data.source.attribution} · fetched {ago(data.source.fetchedMs)}</span>}
                bodyClassName="p-0"
              >
                {loading && !data ? (
                  <div className="p-4">
                    <Skeleton className="h-64 w-full" />
                  </div>
                ) : rows.length === 0 ? (
                  <EmptyState title="No pools" body="Try another search." />
                ) : (
                  <div className="overflow-x-auto">
                    <table className="w-full text-[12.5px]" data-testid="live-markets">
                      <thead>
                        <tr>
                          <th className={cn(th, "text-left")}>Pool · DEX</th>
                          <th className={cn(th, "text-right")}>Price (SOL)</th>
                          {header("liquidity", "Liquidity")}
                          {header("swaps5m", "Swaps 5m")}
                          {header("swaps1h", "Swaps 1h")}
                          {header("r5m", "5m")}
                          {header("r1h", "1h")}
                          {header("age", "Age")}
                        </tr>
                      </thead>
                      <tbody>
                        {rows.map((r) => (
                          <tr
                            key={r.poolAddress}
                            onClick={() => setSelected(r.poolAddress)}
                            className={cn("cursor-pointer transition-colors hover:bg-white/[0.03]", selected === r.poolAddress && "bg-accent-soft")}
                          >
                            <td className={td}>
                              <button type="button" className="text-left focus-visible:outline-2 focus-visible:outline-accent" onClick={() => setSelected(r.poolAddress)}>
                                <span className="font-medium">{r.symbol}</span>
                                {!r.supported && <Badge className="ml-2">view only</Badge>}
                                <span className="block text-[11.5px] text-fg-subtle">{r.dex}</span>
                              </button>
                            </td>
                            <td className={cn(td, "text-right")}>{tokenPrice(r.price)}</td>
                            <td className={cn(td, "text-right")}>{usd(r.liquidityUsd)}</td>
                            <td className={cn(td, "text-right")}>{int(r.swaps5m)}</td>
                            <td className={cn(td, "text-right")}>{int(r.swaps1h)}</td>
                            <td className={cn(td, "text-right")}>
                              <Change v={r.return5mBps} />
                            </td>
                            <td className={cn(td, "text-right")}>
                              <Change v={r.return1hBps} />
                            </td>
                            <td className={cn(td, "text-right text-fg-muted")}>{r.createdMs ? duration(r.ageMs) : "—"}</td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                )}
              </Panel>
              <Panel title={sel ? `${sel.symbol} · ${sel.dex}` : "Pool detail"}>
                {!sel ? (
                  <p className="text-[12.5px] text-fg-muted">Select a pool to see its details and start a live paper session on it.</p>
                ) : (
                  <div className="space-y-3 text-[12.5px]">
                    <div className="text-fg-muted">{sel.name}</div>
                    <dl className="grid grid-cols-[110px_minmax(0,1fr)] gap-x-3 gap-y-1.5">
                      <dt className="text-fg-subtle">Pool</dt>
                      <dd className="flex items-center gap-1">
                        <Mono className="truncate text-[11px]">{sel.poolAddress}</Mono> <CopyButton value={sel.poolAddress} />
                      </dd>
                      <dt className="text-fg-subtle">Token mint</dt>
                      <dd className="flex items-center gap-1">
                        <Mono className="truncate text-[11px]">{sel.baseMint}</Mono> <CopyButton value={sel.baseMint} />
                      </dd>
                      <dt className="text-fg-subtle">Venue family</dt>
                      <dd>{sel.venue}</dd>
                      <dt className="text-fg-subtle">Price</dt>
                      <dd className="tabular">
                        {tokenPrice(sel.price)} SOL · {sel.priceUsd != null ? `$${tokenPrice(sel.priceUsd)}` : "—"}
                      </dd>
                      <dt className="text-fg-subtle">Liquidity</dt>
                      <dd className="tabular">{usd(sel.liquidityUsd)} (estimated SOL side shown in sessions)</dd>
                      <dt className="text-fg-subtle">Safety</dt>
                      <dd>
                        <SafetyUnknown />
                      </dd>
                    </dl>
                    {sel.supported ? (
                      <ButtonLink href={`/paper?pool=${sel.poolAddress}`} size="sm" data-testid="live-paper-from-market">
                        <Play className="size-4" aria-hidden /> Paper-trade this pool
                      </ButtonLink>
                    ) : (
                      <p className="rounded-lg border border-warning/25 bg-warning-soft px-3 py-2 text-warning">{sel.unsupportedReason}</p>
                    )}
                    <a href={`https://www.geckoterminal.com/solana/pools/${sel.poolAddress}`} target="_blank" rel="noreferrer noopener" className="inline-flex items-center gap-1 text-accent hover:underline">
                      Open on GeckoTerminal <ExternalLink className="size-3" aria-hidden />
                    </a>
                    <p className="text-[11px] text-fg-subtle">Names and symbols are third-party metadata, shown as untrusted text. A listing here is not an endorsement or a safety assertion.</p>
                  </div>
                )}
              </Panel>
            </div>
          </>
        )}
      </PageBody>
    </>
  );
}
