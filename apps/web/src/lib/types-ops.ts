/**
 * Response shapes for markets, paper sessions, optimization, deployments,
 * portfolio, operations and model evaluation. Source of truth: the Rust API
 * (crates/api/src/routes.rs, paper.rs, crates/engine/src/types.rs). Quote
 * amounts are 9-decimal atomic integers serialized as strings.
 */

export type Atomic = string;

export interface MarketRow {
  id: string;
  poolId: string;
  symbol: string;
  name: string;
  venue: string;
  createdMs: number;
  ageMs: number;
  lastEventMs: number | null;
  dataAgeMs: number | null;
  freshness: "fresh" | "stale" | "gap" | string;
  price: number | null;
  liquidityQuoteAtomic: Atomic;
  volume1hAtomic: Atomic;
  volume5mAtomic: Atomic;
  swaps1h: number;
  swaps5m: number;
  return5mBps: number | null;
  return1hBps: number | null;
  safety: string;
}

export interface MarketsResponse {
  asOfMs: number;
  dataLabel: string;
  synthetic: boolean;
  rows: MarketRow[];
}

export interface VenueInfo {
  id: string;
  name: string;
  kind: string;
  models: string;
  feeBps: number;
  capabilities: string[];
  supported: boolean;
}

export interface InstrumentMeta {
  id: string;
  poolId: string;
  symbol: string;
  name: string;
  venue: number;
  baseDecimals: number;
  quoteAsset: string;
  createdMs: number;
  safety: string;
}

export interface MarketCandle {
  t: number;
  o: number;
  h: number;
  l: number;
  c: number;
  swaps: number;
  volumeAtomic: Atomic;
}

export interface MissingInterval {
  venue: string;
  startMs: number;
  endMs: number;
  reason: string;
}

export interface MarketEventPayload {
  kind: "instrument_discovered" | "swap" | "liquidity_change" | "feed_health" | string;
  side?: "buy" | "sell" | "unknown";
  trader?: number | string;
  baseAmount?: Atomic;
  quoteAmount?: Atomic;
  baseReserveAfter?: Atomic;
  quoteReserveAfter?: Atomic;
  status?: string;
  detail?: string;
  [k: string]: unknown;
}

export interface MarketEvent {
  seq: number;
  schemaVersion: number;
  sourceId: number;
  venue: number;
  inst: number;
  sourceTimeMs: number | null;
  receiptTimeMs: number;
  slot: number | null;
  signature: string | null;
  ixIndex: number;
  commitment: string;
  ordering: string;
  payload: MarketEventPayload;
}

export interface MarketDetail {
  instrument: InstrumentMeta;
  venue: VenueInfo;
  row: MarketRow | null;
  candles: MarketCandle[];
  recentEvents: MarketEvent[];
  coverage: { fromMs: number; toMs: number; events: number; missingIntervals: MissingInterval[] };
  dataLabel: string;
  synthetic: boolean;
  safetyNote: string;
}

// ---------------------------------------------------------------- strategies (read-only use)

export interface StrategySummary {
  id: string;
  name: string;
  createdMs: number;
  versions: number;
  latestVersion: number | null;
  latestHash: string | null;
  updatedMs: number | null;
}

export interface RuleInfo {
  id: string;
  group: string;
  description: string;
}

export interface StrategyVersion {
  version: number;
  hash: string;
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  doc: any;
  createdMs: number;
  parent: number | null;
  note: string;
  source: string;
  rules: RuleInfo[];
  policyLines: string[];
}

export interface StrategyDetail {
  id: string;
  name: string;
  createdMs: number;
  versions: StrategyVersion[];
}

// ---------------------------------------------------------------- engine types

export type OrderStateName =
  | "intent_created"
  | "risk_reserved"
  | "quote_ready"
  | "authorized"
  | "submitted"
  | "observed"
  | "finalized"
  | "blocked"
  | "rejected"
  | "expired"
  | "failed";

export interface StateChange {
  state: OrderStateName;
  tMs: number;
  note?: string;
}

export interface Order {
  id: string;
  idempotencyKey: string;
  inst: number;
  symbol: string;
  side: string;
  purpose: string;
  createdMs: number;
  arrivalMs: number;
  states: StateChange[];
  quote?: { amountIn: Atomic; dir: string; expectedOut: Atomic; minOut: Atomic; feeBps: number; impactBps: number; quotedAtMs: number } | null;
  outcome?: { outcome: string; amountIn?: Atomic; amountOut?: Atomic; networkFee?: Atomic; venueFee?: Atomic; reason?: string } | null;
  simulated: boolean;
  traceId: string;
}

export interface RuleTrace {
  ruleId: string;
  description: string;
  left: unknown;
  right: unknown;
  result: "true" | "false" | "unknown";
}

export interface FeatureSnapshot {
  feature: string;
  value: unknown;
}

export interface RiskOutcome {
  allowed: boolean;
  code: string | null;
  message: string;
  evidence: [string, string][];
}

export interface DecisionTrace {
  id: string;
  tMs: number;
  eventSeq: number;
  inst: number;
  symbol: string;
  kind: string;
  decision: string;
  summary: string;
  strategyHash: string;
  rules: RuleTrace[];
  features: FeatureSnapshot[];
  risk: RiskOutcome | null;
  orderId: string | null;
  evalNs: number | null;
}

export interface Position {
  inst: number;
  symbol: string;
  qtyBase: Atomic;
  costAtomic: Atomic;
  entryMs: number;
  entryPrice: number;
  peakPrice: number;
  markPrice: number | null;
  markValueAtomic: Atomic;
  unrealizedAtomic: Atomic;
  exitAttempts: number;
  nextExitMs: number;
  exitBlocked: boolean;
  entryOrder: string;
  staleMark: boolean;
}

export interface ClosedTrade {
  inst: number;
  symbol: string;
  entryMs: number;
  exitMs: number;
  entryPrice: number;
  exitPrice: number;
  costAtomic: Atomic;
  proceedsAtomic: Atomic;
  feesAtomic: Atomic;
  pnlAtomic: Atomic;
  returnBps: number;
  exitReason: string;
  entryOrder: string;
  exitOrder: string;
}

export interface EquityPoint {
  tMs: number;
  equityAtomic: Atomic;
  cashAtomic: Atomic;
  positionsAtomic: Atomic;
  drawdownBps: number;
}

export interface LatencySummary {
  stage: string;
  samples: number;
  p50Ns: number;
  p95Ns: number;
  p99Ns: number;
  p999Ns: number | null;
  maxNs: number;
}

export interface LedgerBalance {
  account: string;
  asset: string;
  amount: Atomic;
}

export interface Counters {
  events: number;
  swaps: number;
  evaluations: number;
  skipFalse: number;
  skipUnknown: number;
  skipWarmup: number;
  skipUniverse: number;
  entrySignals: number;
  exitSignals: number;
  riskBlocks: number;
  intents: number;
  fills: number;
  failed: number;
  expired: number;
  feedGaps: number;
  tracesSampledOut?: number;
}

export interface Metrics {
  startEquityAtomic: Atomic;
  endEquityAtomic: Atomic;
  netPnlAtomic: Atomic;
  netReturnBps: number;
  grossPnlAtomic: Atomic;
  realizedPnlAtomic: Atomic;
  unrealizedPnlAtomic: Atomic;
  venueFeesAtomic: Atomic;
  networkFeesAtomic: Atomic;
  turnoverAtomic: Atomic;
  maxDrawdownBps: number;
  closedTrades: number;
  wins: number;
  losses: number;
  unresolved: number;
  winRate: number | null;
  profitFactor: number | null;
  avgTradeBps: number | null;
  bestTradeBps: number | null;
  worstTradeBps: number | null;
  avgHoldMs: number | null;
  sharpePerSample: number | null;
  sortinoPerSample: number | null;
  orders: number;
  fills: number;
  failed: number;
  expired: number;
  fillRate: number | null;
  avgFillDelayMs: number | null;
  timeInMarketBps: number;
  benchmarkLabel: string;
  benchmarkReturnBps: number;
  definitions: string[];
}

// ---------------------------------------------------------------- paper sessions

export type SessionStatus = "running" | "paused" | "stopped" | "completed";

export interface PaperSession {
  id: string;
  name: string;
  strategyId: string;
  strategyName: string;
  version: number;
  hash: string;
  createdMs: number;
  status: SessionStatus;
  speed: number;
  modeLabel: string;
  source: { kind: string; label: string; datasetId: string; replayClockMs: number; lastEventMs: number };
  progress: number;
  warmupEndMs: number;
  account: { initialAtomic: Atomic; cashAtomic: Atomic; reservedAtomic: Atomic; positionsValueAtomic: Atomic; equityAtomic: Atomic; virtual: boolean };
  positions: Position[];
  stop: { entriesPaused: boolean; strategyStopped: boolean; emergency: boolean };
  feedGaps: string[];
  counters: Counters;
  metrics: Metrics;
  // detail-only
  orders?: Order[];
  traces?: DecisionTrace[];
  equity?: EquityPoint[];
  trades?: ClosedTrade[];
  log?: { tMs: number; replayMs: number; kind: string; message: string }[];
  ledger?: { balances: LedgerBalance[]; headHash: string };
  latency?: LatencySummary[];
}

// ---------------------------------------------------------------- experiments

export interface ParamRange {
  path: string;
  values: (number | string)[];
}

export interface WindowScore {
  netPnlAtomic: Atomic;
  returnBps: number;
  maxDrawdownBps: number;
  trades: number;
  winRate: number | null;
  score: number;
}

export interface Candidate {
  id: string;
  isBaseline: boolean;
  assignments: [string, number | string][];
  strategyHash: string;
  train: WindowScore;
  validation: WindowScore;
  holdout: WindowScore | null;
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  doc: any;
}

export interface ExperimentResult {
  objective: string;
  windows: [string, number, number][];
  candidates: Candidate[];
  selectedId: string;
  holdoutEvaluations: number;
  warnings: string[];
  synthetic: boolean;
}

export interface JobView<R, S = Record<string, unknown>> {
  id: string;
  kind: string;
  status: "running" | "completed" | "cancelled" | "failed" | string;
  createdMs: number;
  progress: number;
  summary: S;
  error: string | null;
  result: R | null;
}

export interface ExperimentSummary {
  strategyId: string;
  strategyName: string;
  version: number;
  hash: string;
  objective: string;
  createdMs: number;
  params: ParamRange[];
  status: string;
  candidates?: number;
  selectedId?: string;
}

// ---------------------------------------------------------------- deployments

export interface Check {
  name: string;
  status: "pass" | "warn" | "fail" | "simulated" | "unavailable" | "not_started" | string;
  detail: string;
}

export interface Rehearsal {
  strategyName: string;
  account: string;
  budgetAtomic: Atomic;
  riskPolicy: Record<string, number | string>;
  allowedVenues: string[];
  limits: { maxOpenPositions: number; maxOrderQuoteAtomic: Atomic; maxSlippageBps: number; maxDataAgeMs: number; cooldownMs: number };
  sizing: { kind: string; amountAtomic?: Atomic; bps?: number; maxAtomic?: Atomic };
  exits: { stopLossBps?: number; takeProfitBps?: number; trailingStopBps?: number; maxHoldMs?: number };
  costProfile: string;
  expiresInHours: number;
  rules: RuleInfo[];
  policyLines: string[];
  checks: Check[];
  simulatorLimitations: string[];
  stopOptions: string[];
  outcome: string;
}

export interface Deployment {
  id: string;
  workspace: string;
  strategyId: string;
  version: number;
  hash: string;
  createdMs: number;
  status: string;
  rehearsal: Rehearsal;
}

// ---------------------------------------------------------------- portfolio / operations / meta

export interface PortfolioSession {
  id: string;
  name: string;
  status: SessionStatus;
  modeLabel: string;
  cashAtomic: Atomic;
  reservedAtomic: Atomic;
  positionsValueAtomic: Atomic;
  equityAtomic: Atomic;
  positions: Position[];
  exposureAtomic: Atomic;
  replayClockMs: number;
}

export interface PortfolioResponse {
  demo: PortfolioSession[];
  paper: PortfolioSession[];
  paperAvailable?: boolean;
  live: { available: boolean; reason: string };
  note: string;
}

export interface HealthItem {
  component: string;
  status: "ok" | "warn" | "error" | string;
  detail: string;
}

export interface OperationsResponse {
  uptimeMs: number;
  engineVersion: string;
  dataset: { id: string; hash: string; events: number; missingIntervals: MissingInterval[] };
  health: HealthItem[];
  paperSessions: { id: string; status: string; events: number; replayClockMs: number; lagEvents: number }[];
  eventsProcessed: number;
  riskBlocks: number;
  jobs: { running: number; completed: number };
  apiRequests: number;
  assistantRequests: number;
  sessionLatency: LatencySummary[] | null;
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  bench: any;
  alerts: { level: string; message: string }[];
  emergencyStop: boolean;
}

export interface AuditEvent {
  id: number;
  tMs: number;
  workspace: string;
  action: string;
  target: string;
  detail: string;
}

export interface CostProfile {
  id: string;
  label: string;
  delayMs: number;
  delayJitterMs: number;
  failurePpm: number;
  quoteTtlMs: number;
  networkFeeAtomic: Atomic;
  priorityFeeAtomic: Atomic;
  assumptions: string[];
}

export interface MetaResponse {
  workspace: string;
  mode: string;
  liveTradingEnabled: boolean;
  emergencyStop: boolean;
  venues: VenueInfo[];
  costProfiles: CostProfile[];
  dataset: {
    id: string;
    hash: string;
    label: string;
    eventCount: number;
    instrumentCount: number;
    intervalStartMs: number;
    intervalEndMs: number;
    generatorVersion: string;
    license: string;
    notes: string[];
    missingIntervals: MissingInterval[];
  };
  instruments: number;
  models: { provider: string; opus: string; sonnet: string; haiku: string };
  engineVersion: string;
}

export interface EvalCase {
  id: string;
  category: string;
  prompt: string;
  expectedStatus: string;
  status: string;
  passed: boolean;
  hardFail: boolean;
  schemaValid: boolean;
  latencyUs: number;
  checks: { name: string; passed: boolean; detail: string }[];
}

export interface ModelEvalsResponse {
  provider: string;
  realProviderStatus: string;
  routing: { profile: string; label: string; modelId: string; use: string }[];
  report: {
    corpusVersion: string;
    provider: string;
    mock: boolean;
    disclaimer: string;
    total: number;
    passed: number;
    hardFailures: number;
    schemaValidRate: number;
    latencyP50Us: number;
    latencyP99Us: number;
    byCategory: { category: string; cases: number; passed: number }[];
    cases: EvalCase[];
    models: { profile: string; modelId: string; status: string; note: string }[];
    rubric: [string, number][];
  };
}
