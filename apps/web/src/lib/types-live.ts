/** Types for the opt-in integrations (live market data, Solana RPC, devnet signer). */

export interface Providers {
  marketData: {
    provider: "fixture" | "geckoterminal";
    configured: boolean;
    endpoint?: string;
    attribution?: string;
    rateLimitPerMin?: number;
    usedLastMin?: number;
    status?: { polls: number; errors: number; lastOkMs: number | null; lastError: string | null; lastErrorMs: number | null };
    note?: string;
  };
  solanaRpc: { configured: boolean; endpoint?: string; access?: string; note?: string };
  signer: { provider: "mock" | "devnet-sandbox"; configured: boolean; cluster?: string; publicKey?: string; endpoint?: string; policy?: string; note?: string };
  execution: { provider: string; liveTradingEnabled: boolean };
}

export interface LiveMarketRow {
  id: string;
  poolId: string;
  poolAddress: string;
  baseMint: string;
  symbol: string;
  name: string;
  venue: string;
  dex: string;
  createdMs: number;
  ageMs: number;
  price: number | null;
  priceUsd: number | null;
  liquidityUsd: number | null;
  liquidityQuoteAtomic: string;
  volume5mAtomic: string;
  volume1hAtomic: string;
  swaps5m: number;
  swaps1h: number;
  return5mBps: number | null;
  return1hBps: number | null;
  dataAgeMs: number;
  freshness: string;
  safety: string;
  supported: boolean;
  unsupportedReason: string | null;
  source: string;
  reservesEstimated: boolean;
}

export interface LiveMarkets {
  source: { kind: "live"; provider: string; attribution: string; fetchedMs: number; query: string; note: string };
  markets: LiveMarketRow[];
}

export interface FeedCounters {
  polls: number;
  tradesSeen: number;
  swapsEmitted: number;
  duplicatesSkipped: number;
  anomalousSkipped: number;
  unparseableSkipped: number;
  possibleGaps: number;
}

export interface LiveSource {
  kind: "live_paper";
  label: string;
  attribution: string;
  provider: string;
  datasetId: string;
  lastPollMs: number;
  dataAgeMs: number;
  stale: boolean;
  lagP50Ms: number | null;
  lagMaxMs: number | null;
  pollErrors: number;
  lastError: string | null;
  reservesEstimated: boolean;
  commitment: string;
  pools: { pool: string; symbol: string; venue: string; counters: FeedCounters }[];
  lastEventMs: number;
  replayClockMs: number;
}

export interface TokenHolding {
  mint: string;
  program: string;
  amountAtomic: string;
  decimals: number;
  uiAmount: string;
}

export interface WalletView {
  address: string;
  cluster: string;
  slot: number;
  commitment: string;
  lamports: string;
  tokens: TokenHolding[];
  observedMs: number;
  access: string;
}

export interface NetworkView {
  cluster: string;
  slot: number;
  healthy: boolean;
  healthDetail: string | null;
  version: string;
  rttMs: number;
  endpoint: string;
  observedMs: number;
}

export interface SignerView {
  publicKey: string;
  cluster: string | null;
  clusterOk: boolean;
  lamports: string | null;
  feeLamports: number;
  explorerUrl: string;
  faucetUrl: string;
  policy: string[];
}

export interface RehearsalStep {
  state: string;
  tMs: number;
  detail: string;
}

export interface DevnetRehearsal {
  id: string;
  deploymentId: string;
  createdMs: number;
  record: {
    cluster: string;
    clusterVerified: boolean;
    signerPubkey: string;
    memo: string;
    state: string;
    refusal: string | null;
    signature: string | null;
    messageDigest: string | null;
    explorerUrl: string | null;
    feeLamports: number;
    balanceBeforeLamports: number | null;
    slot: number | null;
    steps: RehearsalStep[];
  };
}

export type MarketPlan = "public" | "coingecko-demo" | "coingecko-pro";

/** GET/PUT /v1/integrations. Secrets are never included: only whether they are set. */
export interface IntegrationsView {
  origin: "settings" | "startup";
  persisted: boolean;
  file: string | null;
  updatedMs: number | null;
  marketData: { enabled: boolean; plan: MarketPlan; planLabel: string; keySet: boolean; endpoint: string | null; rateLimitPerMin: number | null; pollEveryMs: number | null };
  solanaRpc: { enabled: boolean; custom: boolean; endpoint: string | null };
  devnetSigner: { enabled: boolean; publicKey: string | null; cluster: string };
  plans: { id: MarketPlan; label: string; needsKey: boolean; rateLimitPerMin: number }[];
  modelProvider: { available: boolean; note: string };
  realMoney: { available: boolean; note: string };
  applied?: boolean;
  checks?: { item: "marketData" | "solanaRpc" | "devnetSigner"; ok: boolean; message: string }[];
}
