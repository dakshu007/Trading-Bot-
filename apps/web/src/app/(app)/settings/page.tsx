"use client";
import { useState } from "react";
import { KeyRound, Lock, Moon, Sun } from "lucide-react";
import { useApi } from "@/lib/hooks";
import { PageHeader, PageBody, Panel, Field, inputClass } from "@/components/app/Page";
import { IntegrationsEditor, useIntegrations } from "@/components/live/IntegrationsEditor";
import { ErrorState, LoadingBlock } from "@/components/app/States";
import { Badge, Kbd } from "@/components/ui";
import { KVWide, Mono, useLocalStorage } from "@/components/ops/common";
import { duration, int, shortHash, sol, utc } from "@/lib/format";
import { cn } from "@/lib/cn";
import type { MetaResponse } from "@/lib/types-ops";

function SecretRow({ name, configured, why, label }: { name: string; configured: boolean; why: string; label?: string }) {
  return (
    <li className="flex items-start justify-between gap-4 py-2.5">
      <div className="min-w-0">
        <Mono className="text-fg">{name}</Mono>
        <p className="mt-0.5 text-[12px] text-fg-muted">{why}</p>
      </div>
      <Badge variant={configured ? "positive" : "neutral"}>{label ?? (configured ? "configured" : "not configured")}</Badge>
    </li>
  );
}

export default function SettingsPage() {
  const { data, error, loading, reload } = useApi<MetaResponse>("/meta");
  const [profile, setProfile] = useLocalStorage<string>("studio.modelProfile", "balanced");
  const [tz, setTz] = useLocalStorage<string>("studio.timeDisplay", "utc");
  const [savedNote, setSavedNote] = useState<string | null>(null);
  const integ = useIntegrations().data;

  if (loading && !data) return <LoadingBlock label="Loading settings…" />;
  const m = data;

  return (
    <>
      <PageHeader eyebrow="Settings" title="Workspace settings" description="Appearance, data and model configuration, environment mode and credential status. Credentials are configured server-side only and are never shown here." />
      <PageBody>
        <ErrorState error={error} retry={reload} />
        <div className="grid gap-4 xl:grid-cols-2">
          <Panel title="Appearance">
            <div className="space-y-4">
              <div>
                <div className="mb-1.5 text-[12px] font-medium text-fg-muted">Theme</div>
                <div className="flex gap-2">
                  <button type="button" aria-pressed="true" className="inline-flex h-9 items-center gap-2 rounded-lg border border-accent/40 bg-accent-soft px-3 text-[13px] text-fg">
                    <Moon className="size-4" aria-hidden /> Graphite dark
                  </button>
                  <button type="button" disabled aria-disabled="true" className="inline-flex h-9 cursor-not-allowed items-center gap-2 rounded-lg border border-line px-3 text-[13px] text-fg-subtle" title="Not available yet">
                    <Sun className="size-4" aria-hidden /> Light
                  </button>
                </div>
                <p className="mt-1.5 text-[12px] text-fg-subtle">Only the dark theme ships in this build; the light theme needs its own contrast-checked token set and is not offered until then.</p>
              </div>
              <Field label="Timestamp display" htmlFor="set-tz" hint="Timestamps across the app are shown in UTC. Local-time display is stored as a preference for a later release.">
                <select
                  id="set-tz"
                  className={inputClass}
                  value={tz}
                  onChange={(e) => {
                    setTz(e.target.value);
                    setSavedNote("Preference saved in this browser.");
                  }}
                >
                  <option value="utc">UTC</option>
                  <option value="local">UTC + local (preference)</option>
                </select>
              </Field>
            </div>
          </Panel>

          <Panel title="Environment & mode">
            {m && (
              <>
                <KVWide
                  items={[
                    ["Workspace", <Mono key="w">{m.workspace}</Mono>],
                    ["Mode", <Badge key="m" variant="demo">{m.mode}</Badge>],
                    [
                      "Live trading",
                      <span key="l" className="inline-flex items-center gap-1.5 text-negative">
                        <Lock className="size-3.5" aria-hidden /> {m.liveTradingEnabled ? "enabled" : "disabled"}
                      </span>,
                    ],
                    ["Emergency stop", m.emergencyStop ? <Badge key="e" variant="negative">engaged</Badge> : "off"],
                    ["Engine", <Mono key="v">{m.engineVersion}</Mono>],
                    ["Execution adapter", "mock (simulated fills only)"],
                    [
                      "Signer",
                      integ?.devnetSigner.enabled
                        ? "mock for paper & backtests · devnet test signer (test network only)"
                        : "mock (refuses live mode)",
                    ],
                  ]}
                />
                <p className="mt-3 text-[12px] text-fg-subtle">Mode is enforced by the server and the signer boundary; this page cannot change it. A single configuration flag never enables live trading.</p>
              </>
            )}
          </Panel>

          <Panel title="Integrations" description="Live data, Solana connection and devnet signer. Apply keys here; no restart needed." className="xl:col-span-2">
            <IntegrationsEditor />
          </Panel>

          <Panel title="Market data">
            {m && (
              <>
                <KVWide
                  items={[
                    ["Loaded dataset", <Badge key="p" variant="demo">fixture (synthetic)</Badge>],
                    ["Dataset", <Mono key="d">{m.dataset.id}</Mono>],
                    ["Hash", <Mono key="h" title={m.dataset.hash}>{shortHash(m.dataset.hash)}</Mono>],
                    ["Generator", <Mono key="g">{m.dataset.generatorVersion}</Mono>],
                    ["Interval", `${utc(m.dataset.intervalStartMs, { seconds: false })} → ${utc(m.dataset.intervalEndMs, { seconds: false })} UTC (${duration(m.dataset.intervalEndMs - m.dataset.intervalStartMs)})`],
                    ["Events · instruments", `${int(m.dataset.eventCount)} · ${m.dataset.instrumentCount}`],
                    ["License", m.dataset.license],
                  ]}
                />
                <ul className="mt-3 list-disc space-y-1 pl-4 text-[12px] text-fg-muted">
                  {m.dataset.notes.map((n) => (
                    <li key={n}>{n}</li>
                  ))}
                </ul>
                <div className="mt-3 flex flex-wrap gap-1.5">
                  {m.venues.map((v) => (
                    <Badge key={v.id} title={v.models}>
                      {v.id} · {v.supported ? "supported" : "demo model"}
                    </Badge>
                  ))}
                </div>
              </>
            )}
          </Panel>

          <Panel title="Model routing">
            {m && (
              <div className="space-y-4">
                <KVWide
                  items={[
                    ["Provider", <Badge key="p" variant="accent">{m.models.provider}</Badge>],
                    ["Deep research", <Mono key="o">{m.models.opus}</Mono>],
                    ["Balanced", <Mono key="s">{m.models.sonnet}</Mono>],
                    ["Fast", <Mono key="h">{m.models.haiku}</Mono>],
                  ]}
                />
                <Field label="Default profile for this browser" htmlFor="set-profile" hint="Stored locally. With the mock provider every profile returns the same deterministic proposals; the profile is recorded in provenance.">
                  <select
                    id="set-profile"
                    className={inputClass}
                    value={profile}
                    onChange={(e) => {
                      setProfile(e.target.value);
                      setSavedNote("Default model profile saved in this browser.");
                    }}
                  >
                    <option value="balanced">Balanced (default)</option>
                    <option value="deep">Deep research</option>
                    <option value="fast">Fast</option>
                  </select>
                </Field>
                {savedNote && (
                  <p className="text-[12px] text-positive" role="status">
                    {savedNote}
                  </p>
                )}
              </div>
            )}
          </Panel>

          <Panel title="Cost profiles">
            {m && (
              <ul className="space-y-3">
                {m.costProfiles.map((c) => (
                  <li key={c.id} className="rounded-lg border border-line p-3">
                    <div className="flex items-center justify-between">
                      <span className="text-[13px] font-medium">{c.label}</span>
                      <Mono className="text-[11px]">{c.id}</Mono>
                    </div>
                    <div className="tabular mt-1 text-[12px] text-fg-muted">
                      delay {c.delayMs} ms + up to {c.delayJitterMs} ms · failure {(c.failurePpm / 10000).toFixed(1)}% · quote TTL {c.quoteTtlMs} ms · fees {sol(c.networkFeeAtomic, 6)} + priority {sol(c.priorityFeeAtomic, 6)}
                    </div>
                  </li>
                ))}
              </ul>
            )}
          </Panel>

          <Panel
            title={
              <span className="inline-flex items-center gap-2">
                <KeyRound className="size-4 text-fg-subtle" aria-hidden /> Credentials
              </span>
            }
            description="Status only. Values are never sent to the browser, logged, or passed to a model."
          >
            {m && (
              <ul className={cn("divide-y divide-line")}>
                <SecretRow
                  name="Claude API key"
                  configured={m.models.provider !== "mock"}
                  label={m.models.provider === "mock" ? "not built yet" : undefined}
                  why={m.models.provider === "mock" ? "The assistant uses the local mock. The real Claude adapter is the next integration; its key field will appear under Integrations." : "Configured on the server."}
                />
                <SecretRow
                  name="Market data API key"
                  configured={!!integ?.marketData.keySet}
                  label={integ?.marketData.keySet ? "saved" : integ?.marketData.enabled ? "not needed" : "not configured"}
                  why={
                    integ?.marketData.keySet
                      ? `${integ.marketData.planLabel}. Stored on this computer only.`
                      : integ?.marketData.enabled
                        ? "Using the free GeckoTerminal API, which takes no key. Add a CoinGecko key in Integrations for a higher request budget."
                        : "Live market data is off; the app uses the synthetic demo dataset."
                  }
                />
                <SecretRow
                  name="Solana RPC endpoint"
                  configured={!!integ?.solanaRpc.enabled}
                  label={!integ?.solanaRpc.enabled ? "off" : integ.solanaRpc.custom ? "custom URL saved" : "public endpoint"}
                  why={
                    integ?.solanaRpc.enabled
                      ? `${integ.solanaRpc.endpoint ?? ""} · read-only: balances and network status; nothing is ever broadcast on mainnet.`
                      : "Off: wallet watch and network status are unavailable."
                  }
                />
                <SecretRow
                  name="Wallet signer"
                  configured={!!integ?.devnetSigner.enabled}
                  label={integ?.devnetSigner.enabled ? "devnet test key" : "mock only"}
                  why={
                    integ?.devnetSigner.enabled
                      ? "A throwaway key created on this computer, devnet only. No mainnet signer exists; this app never asks for a seed phrase or private key."
                      : "Mock signer only. This app never asks for a seed phrase or private key."
                  }
                />
              </ul>
            )}
            <p className="mt-3 text-[12px] text-fg-subtle">
              The browser uses a local development API token (<Kbd>NEXT_PUBLIC_STUDIO_TOKEN</Kbd>, default <Mono>dev-local-token</Mono>) that only scopes requests to the demo workspace. It is not a secret and grants no trading authority. Keys entered under Integrations are stored only on this computer and are never sent back to the browser.
            </p>
          </Panel>
        </div>
      </PageBody>
    </>
  );
}
