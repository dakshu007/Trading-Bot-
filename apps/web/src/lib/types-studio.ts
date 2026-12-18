/**
 * Hand-written TypeScript mirrors of the Rust API types used by the Studio,
 * Strategies, Backtests and Trades pages. Source of truth: crates/strategy,
 * crates/engine/src/{types,metrics}.rs, crates/ai/src/lib.rs, crates/api/src/routes.rs.
 * Quote amounts are atomic decimal strings (9 decimals).
 */

// ---------------------------------------------------------------- strategy document

export interface OperandDoc {
  feature?: string;
  windowMs?: number;
  intervalMs?: number;
  period?: number;
  fast?: number;
  slow?: number;
  signal?: number;
  stdDevX100?: number;
  type?: LiteralType;
  value?: number | string;
}

export type LiteralType = "quote_atomic" | "count" | "bps" | "duration_ms" | "price" | "index";

export interface ExprDoc {
  op: string;
  children?: ExprDoc[];
  child?: ExprDoc;
  left?: OperandDoc;
  right?: OperandDoc;
}

export type Sizing = { kind: "fixed_quote"; amountAtomic: string } | { kind: "budget_bps"; bps: number; maxAtomic: string };

export interface Exits {
  stopLossBps?: number;
  takeProfitBps?: number;
  trailingStopBps?: number;
  maxHoldMs?: number;
  exitWhen?: ExprDoc;
}

export interface Limits {
  maxOpenPositions: number;
  maxOrderQuoteAtomic: string;
  maxSlippageBps: number;
  maxDataAgeMs: number;
  cooldownMs: number;
}

export interface StrategyDoc {
  schemaVersion: number;
  name: string;
  description?: string;
  universe: { venues: string[]; quoteAssets: string[]; minInstrumentAgeMs?: number; maxInstrumentAgeMs?: number; instruments?: string[] };
  trigger?: { kind: string; eventKinds: string[] };
  entry: ExprDoc;
  sizing: Sizing;
  exits: Exits;
  limits: Limits;
  costProfileId: string;
}

export interface Issue {
  code: string;
  path: string;
  message: string;
}

export interface RuleInfo {
  id: string;
  group: string;
  description: string;
}

export interface ValidationReport {
  valid: boolean;
  errors: Issue[];
  warnings: Issue[];
  hash: string | null;
  rules: RuleInfo[];
  policyLines: string[];
  canonical: StrategyDoc | null;
  resources: { depth: number; nodes: number; features: number; maxWindowMs: number; crossoverStateSlots: number; estStateBytesPerInstrument: number } | null;
}

export interface DiffItem {
  change: "added" | "removed" | "changed" | string;
  area: string;
  before: string | null;
  after: string | null;
}

export interface Template {
  id: string;
  level: string;
  summary: string;
  doc: StrategyDoc;
  validation: ValidationReport;
}

export type Source = "assistant" | "template" | "manual";

export interface StrategySummary {
  id: string;
  name: string;
  createdMs: number;
  versions: number;
  latestVersion: number | null;
  latestHash: string | null;
  updatedMs: number | null;
}

export interface VersionDetail {
  version: number;
  hash: string;
  doc: StrategyDoc;
  createdMs: number;
  parent: number | null;
  note: string;
  source: Source | string;
  provenance: Provenance | null;
  rules: RuleInfo[];
  policyLines: string[];
}

export interface StrategyDetail {
  id: string;
  name: string;
  createdMs: number;
  versions: VersionDetail[];
}

// ---------------------------------------------------------------- assistant

export type Profile = "deep" | "balanced" | "fast";

export interface Provenance {
  provider: string;
  mock: boolean;
  profile: Profile;
  profileLabel: string;
  routedModelId: string;
  routingReason: string;
  promptVersion: string;
  schemaVersion: number;
  task: string;
  latencyUs: number;
}

export interface AssistantResponse {
  status: "proposal" | "needs_clarification" | "unsupported" | "error";
  summary: string;
  assumptions: string[];
  questions: string[];
  proposedStrategy: StrategyDoc | null;
  warnings: string[];
  evidenceRefs: string[];
  provenance: Provenance;
}

export interface AssistantResult {
  response: AssistantResponse;
  validation: ValidationReport | null;
  diff: DiffItem[] | null;
}

// ---------------------------------------------------------------- engine results

export type Tri = "true" | "false" | "unknown";
export type TraceValue = number | string | null;

export interface RuleTrace {
  ruleId: string;
  description: string;
  left: TraceValue;
  right: TraceValue;
  result: Tri;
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
  features: { feature: string; value: TraceValue }[];
  risk: RiskOutcome | null;
  orderId: string | null;
  evalNs: number | null;
}

export interface StateChange {
  state: string;
  tMs: number;
  note?: string;
}

export type FillOutcome =
  | { outcome: "filled"; amountIn: string; amountOut: string; venueFee: string; networkFee: string }
  | { outcome: "failed"; reason: string; networkFee: string }
  | { outcome: "expired"; reason: string };

export interface Quote {
  dir: "buy" | "sell";
  amountIn: string;
  expectedOut: string;
  minOut: string;
  impactBps: number;
  quotedAtMs: number;
  feeBps: number;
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
  quote: Quote;
  states: StateChange[];
  outcome: FillOutcome | null;
  traceId: string;
  simulated: boolean;
  // added by /v1/orders
  source?: "paper" | "backtest";
  runId?: string;
  runName?: string;
}

export interface ClosedTrade {
  inst: number;
  symbol: string;
  entryMs: number;
  exitMs: number;
  entryPrice: number;
  exitPrice: number;
  costAtomic: string;
  proceedsAtomic: string;
  feesAtomic: string;
  pnlAtomic: string;
  returnBps: number;
  exitReason: string;
  entryOrder: string;
  exitOrder: string;
}

export interface OpenPosition {
  inst: number;
  symbol: string;
  qtyBase: string;
  costAtomic: string;
  entryMs: number;
  entryPrice: number;
  markPrice: number | null;
  markValueAtomic: string;
  unrealizedAtomic: string;
  staleMark?: boolean;
  exitBlocked?: boolean;
  entryOrder?: string;
}

export interface EquityPoint {
  tMs: number;
  equityAtomic: string;
  cashAtomic: string;
  positionsAtomic: string;
  drawdownBps: number;
}

export interface HistBucket {
  fromBps: number;
  toBps: number;
  count: number;
}

export interface Metrics {
  startEquityAtomic: string;
  endEquityAtomic: string;
  netPnlAtomic: string;
  netReturnBps: number;
  realizedPnlAtomic: string;
  unrealizedPnlAtomic: string;
  grossPnlAtomic: string;
  networkFeesAtomic: string;
  venueFeesAtomic: string;
  maxDrawdownBps: number;
  closedTrades: number;
  wins: number;
  losses: number;
  winRate: number | null;
  profitFactor: number | null;
  avgTradeBps: number | null;
  bestTradeBps: number | null;
  worstTradeBps: number | null;
  avgHoldMs: number | null;
  timeInMarketBps: number;
  turnoverAtomic: string;
  sharpePerSample: number | null;
  sortinoPerSample: number | null;
  sampleIntervalMs: number;
  samples: number;
  orders: number;
  fills: number;
  failed: number;
  expired: number;
  unresolved: number;
  fillRate: number | null;
  avgFillDelayMs: number | null;
  benchmarkLabel: string;
  benchmarkReturnBps: number;
  returnHistogram: HistBucket[];
  definitions: string[];
}

export interface PartitionMetrics {
  name: string;
  fromMs: number;
  toMs: number;
  closedTrades: number;
  netPnlAtomic: string;
  returnBps: number;
  maxDrawdownBps: number;
  winRate: number | null;
}

export interface LatencySummary {
  stage: string;
  samples: number;
  p50Ns: number;
  p95Ns: number;
  p99Ns: number;
  p999Ns: number;
  maxNs: number;
}

export interface RunConfig {
  mode: string;
  seed: number;
  initialCapitalAtomic: string;
  costProfileId: string;
  warmupMs: number;
  inSampleBps: number;
  latencyOverrideMs: number | null;
  failureOverridePpm: number | null;
  skipTraceEvery: number;
  maxTraces: number;
  equitySampleMs: number;
}

export interface RunResult {
  mode: string;
  modeLabel: string;
  dataLabel: string;
  synthetic: boolean;
  engineVersion: string;
  completed: boolean;
  cancelled: boolean;
  config: RunConfig;
  intervalStartMs: number;
  intervalEndMs: number;
  warmupEndMs: number;
  processedUntilMs: number;
  counters: Record<string, number>;
  metrics: Metrics;
  inSample: PartitionMetrics | null;
  outOfSample: PartitionMetrics | null;
  equity: EquityPoint[];
  trades: ClosedTrade[];
  orders: Order[];
  traces: DecisionTrace[];
  openPositions: OpenPosition[];
  riskBlocks: [string, number][];
  latency: LatencySummary[];
  ledgerBalances: { account: string; asset: string; amount: string }[];
  ledgerEntries: number;
  hashes: { config: string; dataset: string; decisions: string; ledger: string; strategy: string };
  limitations: string[];
  stopState: { emergency: boolean; entriesPaused: boolean; strategyStopped: boolean };
  wallMs: number;
  eventsPerSec: number;
}

export interface JobSummary {
  strategyId: string;
  strategyName: string;
  version: number;
  hash: string;
  createdMs: number;
  costProfileId?: string;
  capitalAtomic?: string;
  seed?: number;
  status: string;
  netPnlAtomic?: string;
  netReturnBps?: number;
  trades?: number;
  maxDrawdownBps?: number;
  winRate?: number | null;
  decisionsHash?: string;
  ledgerHash?: string;
  wallMs?: number;
}

export interface BacktestJob {
  id: string;
  kind: "backtest";
  status: "running" | "completed" | "cancelled" | "failed" | string;
  createdMs: number;
  progress: number;
  summary: JobSummary;
  error: string | null;
  result: RunResult | null;
}

export interface CostProfile {
  id: string;
  label: string;
  delayMs: number;
  delayJitterMs: number;
  failurePpm: number;
  quoteTtlMs: number;
  networkFeeAtomic: string;
  priorityFeeAtomic: string;
  assumptions: string[];
}

export interface DatasetManifest {
  id: string;
  version: string;
  hash: string;
  label: string;
  source: string;
  intervalStartMs: number;
  intervalEndMs: number;
  eventCount: number;
  instrumentCount: number;
  orderingQuality: string;
  missingIntervals: { venue: string; startMs: number; endMs: number; reason: string }[];
  notes: string[];
  synthetic: boolean;
  seed: number;
  generatorVersion: string;
  license: string;
  universeRule: string;
}

export interface Meta {
  workspace: string;
  costProfiles: CostProfile[];
  dataset: DatasetManifest;
  emergencyStop: boolean;
}
