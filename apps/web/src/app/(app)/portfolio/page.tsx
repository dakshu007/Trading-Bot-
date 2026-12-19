"use client";
import { useState } from "react";
import Link from "next/link";
import { Lock, PlugZap, Radio, Wallet } from "lucide-react";
import { useApi } from "@/lib/hooks";
import { PageHeader, PageBody, SyntheticNotice, Panel, Stat } from "@/components/app/Page";
import { ErrorState, EmptyState, Skeleton } from "@/components/app/States";
import { Badge, ButtonLink } from "@/components/ui";
import { SessionStatusBadge, Tabs } from "@/components/ops/common";
import { PositionsTable } from "@/components/paper/parts";
import { LiveNotice, WalletWatch, useProviders } from "@/components/live/LiveBits";
import { sol, toBig, utc } from "@/lib/format";
import type { PortfolioResponse, PortfolioSession } from "@/lib/types-ops";

type Tab = "demo" | "paper" | "wallet" | "live";

function Accounts({ list, live }: { list: PortfolioSession[]; live: boolean }) {
  const totals = list.reduce(
    (a, s) => ({ cash: a.cash + toBig(s.cashAtomic), reserved: a.reserved + toBig(s.reservedAtomic), pos: a.pos + toBig(s.positionsValueAtomic), eq: a.eq + toBig(s.equityAtomic), exp: a.exp + toBig(s.exposureAtomic) }),
    { cash: 0n, reserved: 0n, pos: 0n, eq: 0n, exp: 0n },
  );
  return (
    <>
      <div className="grid grid-cols-2 gap-3 lg:grid-cols-5">
        <Stat label="Virtual equity" value={sol(totals.eq, 3)} sub={`${list.length} session(s)`} />
        <Stat label="Cash" value={sol(totals.cash, 3)} />
        <Stat label="Reserved" value={sol(totals.reserved, 3)} sub="pending simulated orders" />
        <Stat label="Positions (marked)" value={sol(totals.pos, 3)} sub="at pool spot, not liquidation" />
        <Stat label="Gross exposure" value={sol(totals.exp, 3)} sub="cost basis + reservations" />
      </div>
      <div className="space-y-4">
        {list.map((s) => (
          <Panel
            key={s.id}
            title={
              <Link href={`/paper/${s.id}`} className="hover:text-accent">
                {s.name}
              </Link>
            }
            description={
              <span className="tabular">
                {live ? "engine clock" : "replay clock"} {utc(s.replayClockMs)} UTC · data: {live ? "real Solana trades (GeckoTerminal), simulated fills" : "recorded synthetic fixture"}
              </span>
            }
            actions={
              <>
                <SessionStatusBadge status={s.status} />
                <Badge variant={live ? "accent" : "demo"}>{s.modeLabel}</Badge>
              </>
            }
            bodyClassName="p-0"
          >
            <dl className="grid grid-cols-2 gap-x-6 gap-y-1 border-b border-line px-4 py-3 text-[12.5px] sm:grid-cols-5">
              {[
                ["Equity", sol(s.equityAtomic, 3)],
                ["Cash", sol(s.cashAtomic, 3)],
                ["Reserved", sol(s.reservedAtomic, 3)],
                ["Positions", sol(s.positionsValueAtomic, 3)],
                ["Exposure", sol(s.exposureAtomic, 3)],
              ].map(([k, v]) => (
                <div key={k}>
                  <dt className="text-fg-subtle">{k}</dt>
                  <dd className="tabular font-medium">{v}</dd>
                </div>
              ))}
            </dl>
            <PositionsTable positions={s.positions} nowMs={s.replayClockMs} />
          </Panel>
        ))}
      </div>
    </>
  );
}

export default function PortfolioPage() {
  const [tab, setTab] = useState<Tab>("demo");
  const { data, error, loading, reload } = useApi<PortfolioResponse>("/portfolio", { pollMs: 2000 });
  const providers = useProviders();
  const demo = data?.demo ?? [];
  const paper = data?.paper ?? [];
  const paperOn = !!data?.paperAvailable;

  return (
    <>
      <PageHeader eyebrow="Portfolio" title="Accounts & positions" description="Demo replay, live-data paper, watched wallets and live accounts are kept in separate namespaces and never mixed in totals." />
      <PageBody>
        <Tabs
          label="Account mode"
          value={tab}
          onChange={setTab}
          tabs={[
            { value: "demo", label: <span className="inline-flex items-center gap-1.5">Demo replay <Badge variant="demo">{demo.length}</Badge></span> },
            { value: "paper", label: <span className="inline-flex items-center gap-1.5">Paper (live data) {paperOn && <Badge variant="accent">{paper.length}</Badge>}</span> },
            { value: "wallet", label: <span className="inline-flex items-center gap-1.5">Wallet watch <Wallet className="size-3" aria-hidden /></span> },
            { value: "live", label: <span className="inline-flex items-center gap-1.5">Live <Lock className="size-3" aria-hidden /></span> },
          ]}
        />
        <div role="tabpanel" id={`panel-${tab}`} aria-labelledby={`tab-${tab}`} className="space-y-6">
          {tab === "demo" && (
            <>
              <SyntheticNotice>{data?.note ?? "Virtual balances only."} Each session has its own isolated virtual account; the totals below simply add those virtual accounts together.</SyntheticNotice>
              <ErrorState error={error} retry={reload} />
              {loading && !data ? (
                <Skeleton className="h-28 w-full" />
              ) : demo.length === 0 ? (
                <EmptyState icon={<Radio className="size-5" aria-hidden />} title="No demo accounts" body="Start a demo replay session to create a virtual account." action={<ButtonLink href="/paper" size="sm">Start a session</ButtonLink>} />
              ) : (
                <Accounts list={demo} live={false} />
              )}
            </>
          )}
          {tab === "paper" &&
            (!paperOn ? (
              <EmptyState
                icon={<PlugZap className="size-5" aria-hidden />}
                title="Live-data paper trading is off"
                body="Restart with `pnpm dev:live` to stream real Solana trades from the free GeckoTerminal API into paper sessions (simulated fills, virtual funds)."
                action={
                  <ButtonLink href="/paper" size="sm" variant="secondary">
                    Open demo replay
                  </ButtonLink>
                }
              />
            ) : (
              <>
                <LiveNotice>Virtual accounts driven by real market data. Balances are virtual and every fill is simulated.</LiveNotice>
                {paper.length === 0 ? (
                  <EmptyState icon={<Radio className="size-5" aria-hidden />} title="No live paper accounts" body="Start a live paper session on real Solana pools." action={<ButtonLink href="/paper" size="sm">Start live paper</ButtonLink>} />
                ) : (
                  <Accounts list={paper} live />
                )}
              </>
            ))}
          {tab === "wallet" && (
            <Panel title="Watch a Solana wallet (read-only)" description="Public on-chain balances via the configured RPC endpoint. Watching never grants signing or trading authority.">
              {providers.data ? <WalletWatch rpcConfigured={providers.data.solanaRpc.configured} /> : <Skeleton className="h-20 w-full" />}
            </Panel>
          )}
          {tab === "live" && (
            <EmptyState
              icon={<Lock className="size-5" aria-hidden />}
              title="Live trading is disabled"
              body={data?.live.reason ?? "Live trading is disabled in this build."}
              action={
                <ButtonLink href="/deployments" size="sm" variant="secondary">
                  Rehearse a deployment
                </ButtonLink>
              }
            />
          )}
        </div>
      </PageBody>
    </>
  );
}
