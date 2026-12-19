"use client";
/**
 * UI for the opt-in integrations: live market data (GeckoTerminal), the
 * read-only Solana RPC wallet watch, and the devnet sandbox signer.
 * Every surface states its source, what is real and what is simulated.
 */
import { useEffect, useMemo, useState } from "react";
import { Activity, CheckCircle2, CircleSlash, ExternalLink, KeyRound, Radio, RefreshCw, Search, ShieldCheck, Wallet, Zap } from "lucide-react";
import { api, ApiError } from "@/lib/api";
import { useApi } from "@/lib/hooks";
import { Badge, Button } from "@/components/ui";
import { Panel, Field, inputClass, Table, th, td } from "@/components/app/Page";
import { ErrorState, Skeleton } from "@/components/app/States";
import { CopyButton, Mono } from "@/components/ops/common";
import { ago, duration, int, num, utcTime } from "@/lib/format";
import { cn } from "@/lib/cn";
import type { DevnetRehearsal, LiveMarkets, LiveSource, NetworkView, Providers, SignerView, WalletView } from "@/lib/types-live";

/** Fired after integrations change so every view (header badge, pages) refreshes at once. */
export const INTEGRATIONS_CHANGED = "studio:integrations-changed";

export function useProviders() {
  const r = useApi<Providers>("/providers", { pollMs: 15_000 });
  const { reload } = r;
  useEffect(() => {
    const f = () => reload();
    window.addEventListener(INTEGRATIONS_CHANGED, f);
    return () => window.removeEventListener(INTEGRATIONS_CHANGED, f);
  }, [reload]);
  return r;
}

/** Accent banner used wherever real market data is shown. */
export function LiveNotice({ children, className }: { children?: React.ReactNode; className?: string }) {
  return (
    <div className={cn("flex items-start gap-2.5 rounded-lg border border-accent/25 bg-accent-soft px-3 py-2 text-[12.5px] leading-relaxed text-fg", className)} data-testid="live-notice">
      <Radio className="mt-0.5 size-3.5 shrink-0 text-accent" aria-hidden />
      <span>
        <strong className="font-semibold text-accent">Live market data · simulated fills.</strong>{" "}
        {children ?? "Real Solana trades from the GeckoTerminal public API. Orders are never sent anywhere: fills are simulated against estimated pool reserves with virtual funds."}
      </span>
    </div>
  );
}

export function NotConfigured({ what, env }: { what: string; env: string }) {
  return (
    <div className="rounded-lg border border-line bg-white/[0.02] px-3 py-2.5 text-[12.5px] text-fg-muted">
      <CircleSlash className="mr-1.5 inline size-3.5 align-[-2px]" aria-hidden />
      {what} is off. Start the app with <Mono className="text-fg">pnpm dev:live</Mono> (or set <Mono className="text-fg">{env}</Mono> in your local <Mono>.env</Mono>).
    </div>
  );
}

export const usd = (v: number | null | undefined) =>
  v == null ? "—" : v >= 1e6 ? `$${num(v / 1e6, 2)}M` : v >= 1e3 ? `$${num(v / 1e3, 1)}k` : `$${num(v, 0)}`;

export const tokenPrice = (v: number | null) => {
  if (v == null) return "—";
  if (v === 0) return "0";
  if (v < 1e-6) return v.toExponential(2);
  return v < 1 ? v.toPrecision(3) : num(v, 4);
};

/** Live pool list with search and multi-select (for live paper sessions). */
export function PoolPicker({ selected, onChange, max = 3 }: { selected: string[]; onChange: (pools: string[]) => void; max?: number }) {
  const [q, setQ] = useState("");
  const [query, setQuery] = useState("");
  const path = query ? `/live/markets?q=${encodeURIComponent(query)}` : "/live/markets";
  const { data, error, loading, reload } = useApi<LiveMarkets>(path);
  const rows = data?.markets ?? [];
  const toggle = (addr: string) =>
    onChange(selected.includes(addr) ? selected.filter((a) => a !== addr) : selected.length >= max ? selected : [...selected, addr]);
  return (
    <div className="space-y-2">
      {/* Not a <form>: the picker lives inside the session form. */}
      <div className="flex gap-2" role="search">
        <label htmlFor="pool-search" className="sr-only">
          Search pools
        </label>
        <input id="pool-search" className={inputClass} value={q} onChange={(e) => setQ(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter") {
              e.preventDefault();
              setQuery(q.trim());
            }
          }}
          placeholder="Search by token name, symbol or address — empty shows trending" maxLength={64} />
        <Button type="button" variant="secondary" size="sm" aria-label="Search pools" onClick={() => setQuery(q.trim())}>
          <Search className="size-4" aria-hidden />
        </Button>
      </div>
      <ErrorState error={error} retry={reload} />
      {loading && !data ? (
        <Skeleton className="h-40 w-full" />
      ) : (
        <div className="max-h-72 overflow-auto rounded-lg border border-line" data-testid="pool-picker">
          <ul role="listbox" aria-multiselectable="true" aria-label="Live pools">
            {rows.length === 0 && <li className="px-3 py-4 text-[12.5px] text-fg-muted">No pools found.</li>}
            {rows.map((r) => {
              const on = selected.includes(r.poolAddress);
              const disabled = !r.supported || (!on && selected.length >= max);
              return (
                <li key={r.poolAddress} role="option" aria-selected={on} aria-disabled={disabled}>
                  <button
                    type="button"
                    onClick={() => !disabled && toggle(r.poolAddress)}
                    disabled={disabled}
                    title={r.unsupportedReason ?? undefined}
                    className={cn(
                      "flex w-full items-center gap-3 border-b border-line/60 px-3 py-2 text-left text-[12.5px] transition-colors last:border-0",
                      on ? "bg-accent-soft" : "hover:bg-white/[0.03]",
                      disabled && !on && "cursor-not-allowed opacity-50",
                    )}
                  >
                    <span className={cn("grid size-4 shrink-0 place-items-center rounded border", on ? "border-accent bg-accent text-black" : "border-line-strong")} aria-hidden>
                      {on && <CheckCircle2 className="size-3" />}
                    </span>
                    <span className="min-w-0 flex-1">
                      <span className="font-medium">{r.symbol}</span> <span className="text-fg-subtle">{r.dex}</span>
                      {!r.supported && <span className="block truncate text-[11px] text-warning">{r.unsupportedReason}</span>}
                    </span>
                    <span className="tabular w-16 text-right text-fg-muted">{usd(r.liquidityUsd)}</span>
                    <span className="tabular w-16 text-right">{int(r.swaps5m)} <span className="text-fg-subtle">/5m</span></span>
                  </button>
                </li>
              );
            })}
          </ul>
        </div>
      )}
      <p className="text-[11px] text-fg-subtle">
        {data?.source.attribution ?? "Market data: GeckoTerminal"} · fetched {data ? ago(data.source.fetchedMs) : "—"} · choose up to {max} SOL-quoted pools ({selected.length} selected). Token safety is not verified.
      </p>
    </div>
  );
}

/** Source bar for a live paper session. */
export function LiveSourceBar({ source, warmupEndMs }: { source: LiveSource; warmupEndMs: number }) {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const t = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(t);
  }, []);
  const warming = now < warmupEndMs;
  return (
    <div className="space-y-3 rounded-xl border border-line bg-surface/60 p-4" data-testid="live-source">
      <div className="flex flex-wrap items-center gap-x-4 gap-y-1.5 text-[12.5px]">
        <span className="text-fg-muted">
          Source: <span className="text-fg">{source.label}</span>
        </span>
        <span className="text-fg-muted" aria-live="polite">
          Last poll: <span className="tabular text-fg">{ago(source.lastPollMs, now)}</span>
        </span>
        <span className="text-fg-muted" title="Time from a trade's block to when this app received it (polling delay included)">
          Feed lag: <span className="tabular text-fg">{source.lagP50Ms != null ? `${duration(source.lagP50Ms)} median · ${duration(source.lagMaxMs)} max` : "measuring…"}</span>
        </span>
        {source.stale ? <Badge variant="negative">feed stale · entries frozen</Badge> : <Badge variant="positive">feed healthy</Badge>}
        {warming && <Badge variant="warning">warm-up until {utcTime(warmupEndMs)} UTC · entries blocked</Badge>}
        {source.pollErrors > 0 && (
          <span className="text-[12px] text-warning" title={source.lastError ?? undefined}>
            {source.pollErrors} poll errors{source.lastError ? ` · last: ${source.lastError}` : ""}
          </span>
        )}
      </div>
      <div className="overflow-x-auto">
        <Table>
          <thead>
            <tr>
              <th className={th}>Pool</th>
              <th className={th}>Venue</th>
              <th className={cn(th, "text-right")}>Polls</th>
              <th className={cn(th, "text-right")}>Swaps fed to engine</th>
              <th className={cn(th, "text-right")}>Duplicates skipped</th>
              <th className={cn(th, "text-right")}>Possible gaps</th>
            </tr>
          </thead>
          <tbody>
            {source.pools.map((p) => (
              <tr key={p.pool}>
                <td className={td}>
                  <span className="font-medium">{p.symbol}</span>{" "}
                  <a href={`https://www.geckoterminal.com/solana/pools/${p.pool}`} target="_blank" rel="noreferrer noopener" className="text-fg-subtle hover:text-accent">
                    <Mono className="text-[11px]">{p.pool.slice(0, 6)}…</Mono> <ExternalLink className="inline size-3" aria-label="Open on GeckoTerminal" />
                  </a>
                </td>
                <td className={td}>{p.venue}</td>
                <td className={cn(td, "tabular text-right")}>{int(p.counters.polls)}</td>
                <td className={cn(td, "tabular text-right")}>{int(p.counters.swapsEmitted)}</td>
                <td className={cn(td, "tabular text-right")}>{int(p.counters.duplicatesSkipped)}</td>
                <td className={cn(td, "tabular text-right", p.counters.possibleGaps > 0 && "text-warning")}>{int(p.counters.possibleGaps)}</td>
              </tr>
            ))}
          </tbody>
        </Table>
      </div>
      <p className="text-[11px] leading-relaxed text-fg-subtle">
        {source.attribution}. Commitment: {source.commitment}. Reserves are estimated from USD liquidity and price, so fills are a price-based approximation. Data age for risk checks is measured from each trade&apos;s block time.
      </p>
    </div>
  );
}

/** Settings: provider status for each integration. */
export function ProviderStatusPanel() {
  const { data, error, reload } = useProviders();
  if (error) return <ErrorState error={error} retry={reload} />;
  if (!data) return <Skeleton className="h-40 w-full" />;
  const m = data.marketData;
  const row = (icon: React.ReactNode, name: string, on: boolean, detail: React.ReactNode, env: string) => (
    <li className="flex items-start gap-3 border-b border-line/60 py-3 last:border-0">
      <span className={cn("mt-0.5 grid size-7 shrink-0 place-items-center rounded-lg", on ? "bg-accent-soft text-accent" : "bg-white/[0.04] text-fg-subtle")}>{icon}</span>
      <div className="min-w-0 flex-1">
        <div className="flex flex-wrap items-center gap-2 text-[13px] font-medium">
          {name} <Badge variant={on ? "positive" : "neutral"}>{on ? "configured" : "not configured"}</Badge>
        </div>
        <div className="mt-0.5 text-[12.5px] leading-relaxed text-fg-muted">{detail}</div>
        {!on && (
          <div className="mt-1 text-[11.5px] text-fg-subtle">
            Enable with <Mono>pnpm dev:live</Mono> or <Mono>{env}</Mono>.
          </div>
        )}
      </div>
    </li>
  );
  return (
    <ul data-testid="provider-status">
      {row(
        <Activity className="size-4" aria-hidden />,
        "Market data",
        m.configured,
        m.configured ? (
          <>
            GeckoTerminal public API (no key) · <Mono>{m.endpoint}</Mono> · {m.usedLastMin}/{m.rateLimitPerMin} requests in the last minute
            {m.status?.lastOkMs ? ` · last success ${ago(m.status.lastOkMs)}` : ""}
            {m.status?.lastError ? <span className="text-warning"> · last error: {m.status.lastError}</span> : null}
          </>
        ) : (
          "Synthetic fixture only."
        ),
        "MARKET_DATA_PROVIDER=geckoterminal",
      )}
      {row(
        <Wallet className="size-4" aria-hidden />,
        "Solana RPC (read-only)",
        data.solanaRpc.configured,
        data.solanaRpc.configured ? (
          <>
            <Mono>{data.solanaRpc.endpoint}</Mono> · public balances and network status only; cannot sign or move funds.
          </>
        ) : (
          "Wallet watch and network status are unavailable."
        ),
        "SOLANA_RPC_URL=https://api.mainnet-beta.solana.com",
      )}
      {row(
        <KeyRound className="size-4" aria-hidden />,
        "Signer",
        data.signer.configured,
        data.signer.configured ? (
          <>
            Devnet sandbox · <Mono>{data.signer.publicKey}</Mono> · {data.signer.policy}
          </>
        ) : (
          "Mock signer: nothing is ever signed."
        ),
        "SIGNER_PROVIDER=devnet-sandbox",
      )}
      <li className="flex items-start gap-3 pt-3">
        <span className="mt-0.5 grid size-7 shrink-0 place-items-center rounded-lg bg-white/[0.04] text-fg-subtle">
          <ShieldCheck className="size-4" aria-hidden />
        </span>
        <div className="text-[12.5px] leading-relaxed text-fg-muted">
          <span className="font-medium text-fg">Real-money execution: disabled.</span> No live execution adapter exists in this build; no configuration flag enables it.
        </div>
      </li>
    </ul>
  );
}

type PhantomProvider = { isPhantom?: boolean; connect: (o?: { onlyIfTrusted?: boolean }) => Promise<{ publicKey: { toString(): string } }>; disconnect: () => Promise<void> };
function phantom(): PhantomProvider | null {
  if (typeof window === "undefined") return null;
  const w = window as unknown as { phantom?: { solana?: PhantomProvider }; solana?: PhantomProvider };
  const p = w.phantom?.solana ?? w.solana;
  return p?.isPhantom ? p : null;
}

const solFromLamports = (l: string) => {
  const n = BigInt(l);
  const whole = n / 1_000_000_000n;
  const frac = (n % 1_000_000_000n).toString().padStart(9, "0").slice(0, 4);
  return `${whole.toLocaleString()}.${frac}`;
};

/** Read-only wallet watch: any public address, or a Phantom address (connect only). */
export function WalletWatch({ rpcConfigured }: { rpcConfigured: boolean }) {
  const [addr, setAddr] = useState("");
  const [watched, setWatched] = useState<string | null>(null);
  const [connected, setConnected] = useState<string | null>(null);
  const [phantomErr, setPhantomErr] = useState<string | null>(null);
  const { data, error, loading, reload } = useApi<WalletView>(rpcConfigured && watched ? `/wallet/${watched}` : null, { pollMs: 30_000 });
  const net = useApi<NetworkView>(rpcConfigured ? "/solana/network" : null, { pollMs: 30_000 });
  const hasPhantom = useMemo(() => !!phantom(), []);

  async function connect() {
    setPhantomErr(null);
    const p = phantom();
    if (!p) {
      setPhantomErr("Phantom was not detected in this browser.");
      return;
    }
    try {
      const r = await p.connect();
      const a = r.publicKey.toString();
      setConnected(a);
      setAddr(a);
      setWatched(a);
    } catch {
      setPhantomErr("Connection was cancelled.");
    }
  }
  async function disconnect() {
    await phantom()?.disconnect().catch(() => {});
    setConnected(null);
  }

  if (!rpcConfigured) return <NotConfigured what="Wallet watch (read-only Solana RPC)" env="SOLANA_RPC_URL" />;
  return (
    <div className="space-y-4" data-testid="wallet-watch">
      {net.data && (
        <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-[12.5px] text-fg-muted">
          <span>
            Network: <span className="text-fg">{net.data.cluster}</span>
          </span>
          <span>
            Slot: <span className="tabular text-fg">{net.data.slot.toLocaleString()}</span>
          </span>
          <span>
            RPC round-trip: <span className="tabular text-fg">{net.data.rttMs} ms</span>
          </span>
          <Badge variant={net.data.healthy ? "positive" : "warning"}>{net.data.healthy ? "node healthy" : `node: ${net.data.healthDetail}`}</Badge>
        </div>
      )}
      <ErrorState error={net.error} />
      <form
        className="flex flex-col gap-2 sm:flex-row"
        onSubmit={(e) => {
          e.preventDefault();
          if (addr.trim()) setWatched(addr.trim());
        }}
      >
        <label htmlFor="watch-addr" className="sr-only">
          Public Solana address
        </label>
        <input id="watch-addr" className={cn(inputClass, "font-mono")} value={addr} onChange={(e) => setAddr(e.target.value)} placeholder="Any public Solana address" maxLength={44} spellCheck={false} />
        <Button type="submit" variant="secondary" disabled={!addr.trim()}>
          <Search className="size-4" aria-hidden /> Watch
        </Button>
        {connected ? (
          <Button type="button" variant="ghost" onClick={disconnect}>
            Disconnect Phantom
          </Button>
        ) : (
          <Button type="button" variant="ghost" onClick={connect} disabled={!hasPhantom} title={hasPhantom ? undefined : "Phantom not detected"}>
            <Wallet className="size-4" aria-hidden /> Use Phantom address
          </Button>
        )}
      </form>
      <p className="text-[11.5px] leading-relaxed text-fg-subtle">
        Read-only. Connecting Phantom only shares your public address; this app never asks the wallet to sign anything, and a connection grants no trading authority. Never paste a seed phrase or private key anywhere.
      </p>
      {phantomErr && <p className="text-[12px] text-warning">{phantomErr}</p>}
      <ErrorState error={error} retry={reload} />
      {loading && !data && watched && <Skeleton className="h-24 w-full" />}
      {data && (
        <div className="space-y-3 rounded-lg border border-line p-3">
          <div className="flex flex-wrap items-baseline justify-between gap-2">
            <div className="flex items-center gap-2">
              <Mono className="text-[12px]">{data.address}</Mono> <CopyButton value={data.address} />
              {connected === data.address && <Badge variant="accent">Phantom</Badge>}
            </div>
            <span className="text-[11.5px] text-fg-subtle">
              {data.cluster} · slot {data.slot.toLocaleString()} · {data.commitment} · observed {ago(data.observedMs)}
            </span>
          </div>
          <div className="text-[22px] font-semibold tabular">
            {solFromLamports(data.lamports)} <span className="text-[13px] font-normal text-fg-muted">SOL</span>
          </div>
          {data.tokens.length > 0 && (
            <div className="overflow-x-auto">
              <Table>
                <thead>
                  <tr>
                    <th className={th}>Token mint</th>
                    <th className={th}>Program</th>
                    <th className={cn(th, "text-right")}>Amount</th>
                  </tr>
                </thead>
                <tbody>
                  {data.tokens.slice(0, 25).map((t) => (
                    <tr key={t.mint + t.program}>
                      <td className={td}>
                        <Mono className="text-[11px]">{t.mint}</Mono>
                      </td>
                      <td className={td}>{t.program}</td>
                      <td className={cn(td, "tabular text-right")}>{t.uiAmount || t.amountAtomic}</td>
                    </tr>
                  ))}
                </tbody>
              </Table>
              {data.tokens.length > 25 && <p className="mt-1 text-[11px] text-fg-subtle">Showing 25 of {data.tokens.length} token accounts.</p>}
            </div>
          )}
          <p className="text-[11px] text-fg-subtle">{data.access} Token names are not shown because on-chain metadata is untrusted.</p>
        </div>
      )}
    </div>
  );
}

const STATE_ORDER = ["intent_created", "authorized", "submitted", "observed", "finalized"];

/** Devnet signing rehearsal for one rehearsed deployment. */
export function DevnetRehearsalPanel({ deploymentId, deploymentStatus }: { deploymentId: string; deploymentStatus: string }) {
  const signer = useApi<SignerView>("/signer", { pollMs: 20_000 });
  const list = useApi<{ rehearsals: DevnetRehearsal[] }>("/devnet-rehearsals");
  const [busy, setBusy] = useState<"" | "run" | "airdrop" | "refresh">("");
  const [err, setErr] = useState<ApiError | null>(null);
  const [msg, setMsg] = useState<string | null>(null);
  const mine = (list.data?.rehearsals ?? []).filter((r) => r.deploymentId === deploymentId);
  const latest = mine[0];

  async function run() {
    setBusy("run");
    setErr(null);
    setMsg(null);
    try {
      await api(`/deployments/${deploymentId}/devnet-rehearsal`, { method: "POST" });
      await list.reload();
      await signer.reload();
    } catch (e) {
      setErr(e as ApiError);
    } finally {
      setBusy("");
    }
  }
  async function airdrop() {
    setBusy("airdrop");
    setErr(null);
    try {
      const r = await api<{ message: string }>("/signer/airdrop", { method: "POST" });
      setMsg(r.message);
      setTimeout(() => signer.reload(), 8000);
    } catch (e) {
      setErr(e as ApiError);
    } finally {
      setBusy("");
    }
  }
  async function refresh(id: string) {
    setBusy("refresh");
    try {
      await api(`/devnet-rehearsals/${id}/refresh`, { method: "POST" });
      await list.reload();
    } catch (e) {
      setErr(e as ApiError);
    } finally {
      setBusy("");
    }
  }

  if (signer.error?.code === "signer_unavailable") return <NotConfigured what="The devnet sandbox signer" env="SIGNER_PROVIDER=devnet-sandbox" />;
  const s = signer.data;
  const lamports = s?.lamports ? BigInt(s.lamports) : null;
  const funded = lamports !== null && lamports >= BigInt((s?.feeLamports ?? 5000) * 2);
  return (
    <div className="space-y-3" data-testid="devnet-rehearsal">
      <p className="text-[12.5px] leading-relaxed text-fg-muted">
        Runs the real <strong className="text-fg">sign → submit → observe → finalize</strong> path once on <strong className="text-fg">Solana devnet</strong> (test network, no real value): a memo-only transaction recording this deployment&apos;s ID and strategy hash. The sandbox signer verifies devnet by genesis hash, allows only the Memo program, and refuses transfers.
      </p>
      {s && (
        <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-[12px] text-fg-muted">
          <span>
            Sandbox key: <Mono className="text-fg">{s.publicKey.slice(0, 6)}…{s.publicKey.slice(-4)}</Mono> <CopyButton value={s.publicKey} label="Copy address" />
          </span>
          <span>
            Devnet balance: <span className="tabular text-fg">{s.lamports !== null ? `${solFromLamports(s.lamports)} SOL` : "unknown"}</span>
          </span>
          <Badge variant={s.clusterOk ? "positive" : "negative"}>{s.clusterOk ? "devnet verified" : "cluster not verified"}</Badge>
          <a href={s.explorerUrl} target="_blank" rel="noreferrer noopener" className="inline-flex items-center gap-1 text-accent hover:underline">
            Explorer <ExternalLink className="size-3" aria-hidden />
          </a>
        </div>
      )}
      <div className="flex flex-wrap gap-2">
        <Button size="sm" onClick={run} disabled={!!busy || deploymentStatus !== "rehearsed"} title={deploymentStatus !== "rehearsed" ? "Only a rehearsed deployment can be used" : undefined} data-testid="devnet-run">
          <Zap className="size-4" aria-hidden /> {busy === "run" ? "Signing and confirming… (up to 30 s)" : "Run devnet signing rehearsal"}
        </Button>
        {!funded && s && (
          <>
            <Button size="sm" variant="secondary" onClick={airdrop} disabled={!!busy}>
              {busy === "airdrop" ? "Requesting…" : "Request devnet airdrop"}
            </Button>
            <a href={s.faucetUrl} target="_blank" rel="noreferrer noopener" className="inline-flex items-center gap-1 self-center text-[12px] text-accent hover:underline">
              faucet.solana.com <ExternalLink className="size-3" aria-hidden />
            </a>
          </>
        )}
      </div>
      {!funded && s && <p className="text-[11.5px] text-fg-subtle">The sandbox key needs a little devnet SOL for the 0.000005 SOL fee. Devnet faucets are rate-limited and may refuse cloud IPs; the web faucet works with the copied address.</p>}
      {msg && <p className="text-[12px] text-positive">{msg}</p>}
      <ErrorState error={err} />
      {latest && <RehearsalTimeline r={latest} onRefresh={() => refresh(latest.id)} busy={busy === "refresh"} />}
    </div>
  );
}

function RehearsalTimeline({ r, onRefresh, busy }: { r: DevnetRehearsal; onRefresh: () => void; busy: boolean }) {
  const rec = r.record;
  const reached = new Set(rec.steps.map((s) => s.state));
  const bad = ["blocked", "failed", "expired", "reconciliation_required"].includes(rec.state);
  return (
    <div className="space-y-3 rounded-lg border border-line p-3" data-testid="rehearsal-record">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-2 text-[13px] font-medium">
          Latest rehearsal <Badge variant={rec.state === "finalized" ? "positive" : bad ? "negative" : "accent"}>{rec.state.replace(/_/g, " ")}</Badge>
          {rec.refusal && <Badge variant="warning">{rec.refusal.replace(/_/g, " ")}</Badge>}
        </div>
        {rec.signature && rec.state !== "finalized" && !bad && (
          <Button size="sm" variant="ghost" onClick={onRefresh} disabled={busy}>
            <RefreshCw className={cn("size-4", busy && "animate-spin")} aria-hidden /> Check finality
          </Button>
        )}
      </div>
      <ol className="flex flex-wrap items-center gap-1.5 text-[11.5px]" aria-label="Order lifecycle">
        {STATE_ORDER.map((st, i) => (
          <li key={st} className="flex items-center gap-1.5">
            <span className={cn("rounded-full px-2 py-0.5 ring-1 ring-inset", reached.has(st) ? "bg-accent-soft text-accent ring-accent/30" : "text-fg-subtle ring-line")}>{st.replace("_", " ")}</span>
            {i < STATE_ORDER.length - 1 && <span className="text-fg-subtle">→</span>}
          </li>
        ))}
      </ol>
      <ul className="space-y-1 text-[12px]">
        {rec.steps.map((s, i) => (
          <li key={i} className="flex gap-2">
            <span className="tabular shrink-0 font-mono text-[11px] text-fg-subtle">{utcTime(s.tMs)}</span>
            <span className="shrink-0 font-medium">{s.state.replace(/_/g, " ")}</span>
            <span className="text-fg-muted">{s.detail}</span>
          </li>
        ))}
      </ul>
      {rec.signature && (
        <div className="flex flex-wrap items-center gap-2 text-[12px]">
          <span className="text-fg-muted">Signature</span> <Mono className="text-[11px]">{rec.signature.slice(0, 16)}…</Mono>
          {rec.explorerUrl && (
            <a href={rec.explorerUrl} target="_blank" rel="noreferrer noopener" className="inline-flex items-center gap-1 text-accent hover:underline">
              View on Solana Explorer (devnet) <ExternalLink className="size-3" aria-hidden />
            </a>
          )}
          {rec.slot ? <span className="text-fg-subtle">slot {rec.slot.toLocaleString()}</span> : null}
        </div>
      )}
      <p className="text-[11px] text-fg-subtle">
        Memo: <Mono>{rec.memo}</Mono> · fee {rec.feeLamports.toLocaleString()} lamports (devnet) · message digest {rec.messageDigest ? <Mono>{rec.messageDigest.slice(0, 19)}…</Mono> : "—"}
      </p>
    </div>
  );
}


