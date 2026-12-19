"use client";
/**
 * Settings → Integrations: turn live market data, the read-only Solana RPC and the devnet
 * sandbox signer on or off, and enter an optional market-data API key or RPC URL.
 *
 * Keys are sent once to the local API, checked against the real service, and stored only on
 * this machine (DATA_DIR/integrations.json). The API never sends them back; this page only
 * learns whether a key is set. Nothing here can enable real-money trading, and the app never
 * accepts a private key or seed phrase.
 */
import { useEffect, useMemo, useState } from "react";
import { Activity, CheckCircle2, CircleSlash, KeyRound, RotateCcw, ShieldCheck, Wallet, XCircle } from "lucide-react";
import { api, ApiError } from "@/lib/api";
import { useApi } from "@/lib/hooks";
import { Button } from "@/components/ui";
import { Segmented, inputClass } from "@/components/app/Page";
import { ErrorState, Skeleton } from "@/components/app/States";
import { Mono } from "@/components/ops/common";
import { ago } from "@/lib/format";
import { cn } from "@/lib/cn";
import { INTEGRATIONS_CHANGED, useProviders } from "./LiveBits";
import type { IntegrationsView, MarketPlan } from "@/lib/types-live";

function Switch({ checked, onChange, label, testId }: { checked: boolean; onChange: (v: boolean) => void; label: string; testId?: string }) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      data-testid={testId}
      onClick={() => onChange(!checked)}
      className={cn(
        "relative inline-flex h-5 w-9 shrink-0 items-center rounded-full border transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent",
        checked ? "border-accent/60 bg-accent/80" : "border-line-strong bg-white/[0.06]",
      )}
    >
      <span className={cn("inline-block size-3.5 rounded-full bg-white shadow transition-transform", checked ? "translate-x-[18px]" : "translate-x-[2px]")} />
    </button>
  );
}

function Card({ icon, title, on, children, aside }: { icon: React.ReactNode; title: string; on: boolean; children: React.ReactNode; aside: React.ReactNode }) {
  return (
    <section className="rounded-xl border border-line bg-white/[0.015] p-4">
      <div className="flex items-start gap-3">
        <span className={cn("mt-0.5 grid size-8 shrink-0 place-items-center rounded-lg", on ? "bg-accent-soft text-accent" : "bg-white/[0.04] text-fg-subtle")}>{icon}</span>
        <div className="min-w-0 flex-1">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <h3 className="text-[13.5px] font-medium text-fg">{title}</h3>
            {aside}
          </div>
          <div className="mt-2 space-y-3 text-[12.5px] leading-relaxed text-fg-muted">{children}</div>
        </div>
      </div>
    </section>
  );
}

/** Integration status (no secrets); refreshes whenever any view changes integrations. */
export function useIntegrations() {
  const r = useApi<IntegrationsView>("/integrations");
  const { reload } = r;
  useEffect(() => {
    const f = () => reload();
    window.addEventListener(INTEGRATIONS_CHANGED, f);
    return () => window.removeEventListener(INTEGRATIONS_CHANGED, f);
  }, [reload]);
  return r;
}

type Draft = { market: boolean; plan: MarketPlan; key: string; clearKey: boolean; rpc: boolean; rpcUrl: string; publicRpc: boolean; signer: boolean };

export function IntegrationsEditor() {
  const { data, error, reload } = useIntegrations();
  const providers = useProviders();
  const [draft, setDraft] = useState<Draft | null>(null);
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<IntegrationsView | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  const [confirmReset, setConfirmReset] = useState(false);

  useEffect(() => {
    if (data && !draft)
      setDraft({ market: data.marketData.enabled, plan: data.marketData.plan, key: "", clearKey: false, rpc: data.solanaRpc.enabled, rpcUrl: "", publicRpc: false, signer: data.devnetSigner.enabled });
  }, [data, draft]);

  const plan = useMemo(() => data?.plans.find((p) => p.id === draft?.plan), [data, draft]);
  if (error) return <ErrorState error={error} retry={reload} />;
  if (!data || !draft) return <Skeleton className="h-72 w-full" />;

  const set = (p: Partial<Draft>) => setDraft({ ...draft, ...p });
  const keyNeeded = !!plan?.needsKey;
  const keyAvailable = draft.key.trim() !== "" || (data.marketData.keySet && !draft.clearKey && data.marketData.plan !== "public");
  const keyMissing = draft.market && keyNeeded && !keyAvailable;
  const dirty =
    draft.market !== data.marketData.enabled ||
    draft.plan !== data.marketData.plan ||
    draft.key.trim() !== "" ||
    draft.clearKey ||
    draft.rpc !== data.solanaRpc.enabled ||
    draft.rpcUrl.trim() !== "" ||
    draft.publicRpc ||
    draft.signer !== data.devnetSigner.enabled;

  const save = async () => {
    setBusy(true);
    setFailure(null);
    setResult(null);
    const body = {
      marketData: { enabled: draft.market, plan: draft.plan, ...(draft.key.trim() ? { apiKey: draft.key.trim() } : draft.clearKey ? { apiKey: "" } : {}) },
      solanaRpc: { enabled: draft.rpc, ...(draft.rpcUrl.trim() ? { url: draft.rpcUrl.trim() } : draft.publicRpc ? { url: "" } : {}) },
      devnetSigner: { enabled: draft.signer },
    };
    try {
      const r = await api<IntegrationsView>("/integrations", { method: "PUT", body });
      setResult(r);
      if (r.applied) {
        // Forget the typed secrets immediately; the server keeps them, the page never does.
        setDraft({ market: r.marketData.enabled, plan: r.marketData.plan, key: "", clearKey: false, rpc: r.solanaRpc.enabled, rpcUrl: "", publicRpc: false, signer: r.devnetSigner.enabled });
        window.dispatchEvent(new Event(INTEGRATIONS_CHANGED));
      }
    } catch (e) {
      setFailure(e instanceof ApiError ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const reset = async () => {
    setBusy(true);
    setFailure(null);
    setResult(null);
    try {
      const r = await api<IntegrationsView>("/integrations", { method: "DELETE" });
      setDraft({ market: r.marketData.enabled, plan: r.marketData.plan, key: "", clearKey: false, rpc: r.solanaRpc.enabled, rpcUrl: "", publicRpc: false, signer: r.devnetSigner.enabled });
      setConfirmReset(false);
      window.dispatchEvent(new Event(INTEGRATIONS_CHANGED));
    } catch (e) {
      setFailure(e instanceof ApiError ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const live = providers.data?.marketData;

  return (
    <div className="space-y-4" data-testid="integrations-editor">
      <p className="text-[12.5px] leading-relaxed text-fg-muted">
        Turn integrations on here and press <span className="text-fg">Save &amp; test</span>. Each change is checked against the real service first; if a check fails, nothing changes.
        Keys are stored only on this computer ({data.persisted ? <Mono>{data.file}</Mono> : "in memory until the API stops"}) and are never shown again, logged, or sent to an AI model.
        {data.origin === "settings" ? " Saved settings apply on every start, with pnpm dev or pnpm dev:live." : " Currently following the startup flags (pnpm dev / pnpm dev:live)."}
      </p>

      <div className="grid gap-3 lg:grid-cols-3">
        <Card
          icon={<Activity className="size-4" aria-hidden />}
          title="Live market data"
          on={data.marketData.enabled}
          aside={<Switch checked={draft.market} onChange={(v) => set({ market: v })} label="Live market data" testId="switch-market" />}
        >
          <p>Real Solana pools and trades for <span className="text-fg">Live markets</span> and <span className="text-fg">Live paper</span>. Fills stay simulated.</p>
          <div>
            <div className="mb-1.5 text-[11.5px] font-medium uppercase tracking-[0.08em] text-fg-subtle">Source</div>
            <Segmented
              label="Market data source"
              value={draft.plan}
              onChange={(v) => set({ plan: v as MarketPlan })}
              options={data.plans.map((p) => ({ value: p.id, label: p.id === "public" ? "Free" : p.id === "coingecko-demo" ? "Demo key" : "Paid key" }))}
            />
            <div className="mt-1.5 text-[11.5px] text-fg-subtle">{plan ? `${plan.label} · our budget ${plan.rateLimitPerMin} requests/min` : null}</div>
          </div>
          {keyNeeded && (
            <div>
              <label htmlFor="mk-key" className="mb-1 block text-[12px] text-fg">API key</label>
              <input
                id="mk-key"
                type="password"
                autoComplete="off"
                spellCheck={false}
                className={inputClass}
                value={draft.key}
                onChange={(e) => set({ key: e.target.value, clearKey: false })}
                placeholder={data.marketData.keySet && data.marketData.plan !== "public" && !draft.clearKey ? "•••••••• saved — type to replace" : "Paste your CoinGecko API key"}
                maxLength={200}
                data-testid="market-key"
              />
              <div className="mt-1 flex flex-wrap items-center gap-x-3 gap-y-1 text-[11.5px] text-fg-subtle">
                <span>
                  Get one at{" "}
                  <a className="text-accent hover:underline" href="https://www.coingecko.com/en/api" target="_blank" rel="noreferrer">
                    coingecko.com/en/api
                  </a>
                  .
                </span>
                {data.marketData.keySet && !draft.clearKey && (
                  <button type="button" className="text-fg-muted underline-offset-2 hover:text-fg hover:underline" onClick={() => set({ clearKey: true, key: "" })}>
                    Remove saved key
                  </button>
                )}
              </div>
            </div>
          )}
          <p className="text-[11.5px] text-fg-subtle">
            A key raises the request budget, which means fewer rate-limit pauses and faster polling. It does not remove the provider&apos;s own indexing delay of about 30–80 s.
          </p>
          {data.marketData.enabled && live && (
            <p className="text-[11.5px] text-fg-subtle">
              Now: {data.marketData.planLabel}
              {data.marketData.keySet ? " · key saved" : ""} · polling every {((data.marketData.pollEveryMs ?? 0) / 1000).toFixed(1)} s · {live.usedLastMin ?? 0}/{live.rateLimitPerMin} requests in the last minute
              {live.status?.lastOkMs ? ` · last success ${ago(live.status.lastOkMs)}` : ""}
              {live.status?.lastError ? <span className="text-warning"> · last error: {live.status.lastError}</span> : null}
            </p>
          )}
        </Card>

        <Card
          icon={<Wallet className="size-4" aria-hidden />}
          title="Solana RPC (read-only)"
          on={data.solanaRpc.enabled}
          aside={<Switch checked={draft.rpc} onChange={(v) => set({ rpc: v })} label="Solana RPC" testId="switch-rpc" />}
        >
          <p>Network status and <span className="text-fg">Wallet watch</span>. It can only read public balances; it cannot sign or move funds.</p>
          <div>
            <label htmlFor="rpc-url" className="mb-1 block text-[12px] text-fg">RPC URL (optional)</label>
            <input
              id="rpc-url"
              type="password"
              autoComplete="off"
              spellCheck={false}
              className={inputClass}
              value={draft.rpcUrl}
              onChange={(e) => set({ rpcUrl: e.target.value, publicRpc: false })}
              placeholder={data.solanaRpc.custom && !draft.publicRpc ? "•••••••• custom endpoint saved — type to replace" : "Empty = free public endpoint"}
              maxLength={300}
              data-testid="rpc-url"
            />
            <div className="mt-1 flex flex-wrap items-center gap-x-3 gap-y-1 text-[11.5px] text-fg-subtle">
              <span>Hidden like a password because provider URLs usually contain a key. Must start with https://.</span>
              {data.solanaRpc.custom && !draft.publicRpc && (
                <button type="button" className="text-fg-muted underline-offset-2 hover:text-fg hover:underline" onClick={() => set({ publicRpc: true, rpcUrl: "" })}>
                  Use the public endpoint
                </button>
              )}
            </div>
          </div>
          {data.solanaRpc.enabled && (
            <p className="text-[11.5px] text-fg-subtle">
              Now: <Mono>{data.solanaRpc.endpoint}</Mono> {data.solanaRpc.custom ? "(custom)" : "(public, rate-limited)"}
            </p>
          )}
        </Card>

        <Card
          icon={<KeyRound className="size-4" aria-hidden />}
          title="Devnet test signer"
          on={data.devnetSigner.enabled}
          aside={<Switch checked={draft.signer} onChange={(v) => set({ signer: v })} label="Devnet test signer" testId="switch-signer" />}
        >
          <p>
            A throwaway key that signs harmless memo transactions on Solana <span className="text-fg">devnet</span> (test network, worthless SOL) to rehearse sign → send → confirm in Deployments.
          </p>
          <p className="text-[11.5px] text-fg-subtle">
            The key is created on this computer; you never enter one. It refuses any network but devnet (checked by genesis hash before every signature).
          </p>
          {data.devnetSigner.enabled && data.devnetSigner.publicKey && (
            <p className="text-[11.5px] text-fg-subtle">
              Address: <Mono className="break-all">{data.devnetSigner.publicKey}</Mono>. Fund it with free test SOL at{" "}
              <a className="text-accent hover:underline" href="https://faucet.solana.com" target="_blank" rel="noreferrer">
                faucet.solana.com
              </a>
              .
            </p>
          )}
        </Card>
      </div>

      <div className="flex flex-wrap items-center gap-3">
        <Button onClick={save} disabled={busy || !dirty || keyMissing} data-testid="integrations-save">
          {busy ? "Testing…" : "Save & test"}
        </Button>
        {keyMissing && <span className="text-[12px] text-warning">Paste an API key for this source, or choose “Free”.</span>}
        {!dirty && !result && <span className="text-[12px] text-fg-subtle">No changes.</span>}
        <span className="ml-auto" />
        {data.origin === "settings" &&
          (confirmReset ? (
            <span className="inline-flex flex-wrap items-center gap-2 text-[12px] text-fg-muted">
              Delete saved settings and keys, and go back to the startup flags?
              <Button size="sm" variant="danger" onClick={reset} disabled={busy} data-testid="integrations-reset-confirm">
                Delete and reset
              </Button>
              <Button size="sm" variant="ghost" onClick={() => setConfirmReset(false)}>
                Cancel
              </Button>
            </span>
          ) : (
            <Button size="sm" variant="ghost" onClick={() => setConfirmReset(true)}>
              <RotateCcw className="size-3.5" aria-hidden /> Reset to startup flags
            </Button>
          ))}
      </div>

      <div aria-live="polite">
        {failure && (
          <div className="rounded-lg border border-negative/40 bg-negative/10 px-3 py-2 text-[12.5px] text-fg">
            <XCircle className="mr-1.5 inline size-4 align-[-3px] text-negative" aria-hidden />
            {failure}
          </div>
        )}
        {result && (
          <div className={cn("rounded-lg border px-3 py-2.5 text-[12.5px]", result.applied ? "border-positive/40 bg-positive/10" : "border-negative/40 bg-negative/10")} data-testid="integrations-result">
            <div className="font-medium text-fg">{result.applied ? "Saved and applied." : "Nothing was changed: a check failed."}</div>
            {result.checks && result.checks.length > 0 ? (
              <ul className="mt-1.5 space-y-1">
                {result.checks.map((c) => (
                  <li key={c.item} className="flex items-start gap-1.5 text-fg-muted">
                    {c.ok ? <CheckCircle2 className="mt-0.5 size-3.5 shrink-0 text-positive" aria-hidden /> : <XCircle className="mt-0.5 size-3.5 shrink-0 text-negative" aria-hidden />}
                    <span>
                      <span className="text-fg">{c.item === "marketData" ? "Market data" : c.item === "solanaRpc" ? "Solana RPC" : "Devnet signer"}:</span> {c.message}
                    </span>
                  </li>
                ))}
              </ul>
            ) : (
              <div className="mt-1 text-fg-muted">Only switched off; no connection check was needed.</div>
            )}
          </div>
        )}
      </div>

      <ul className="space-y-2 border-t border-line pt-3 text-[12.5px] text-fg-muted">
        <li className="flex items-start gap-2">
          <CircleSlash className="mt-0.5 size-3.5 shrink-0 text-fg-subtle" aria-hidden />
          <span>
            <span className="text-fg">Claude model key:</span> {data.modelProvider.note}
          </span>
        </li>
        <li className="flex items-start gap-2">
          <ShieldCheck className="mt-0.5 size-3.5 shrink-0 text-fg-subtle" aria-hidden />
          <span>
            <span className="text-fg">Real-money execution: disabled.</span> {data.realMoney.note}
          </span>
        </li>
      </ul>
    </div>
  );
}
