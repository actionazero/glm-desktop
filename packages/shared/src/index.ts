/**
 * Types partagés entre l'UI (TypeScript) et le cœur Rust (IPC Tauri).
 * Les noms de champs sont en anglais (règle §17.2).
 */

export type ThemeName = "dark" | "light" | "oled";
export type Locale = "fr" | "en";
export type DotState = "idle" | "thinking" | "speaking" | "happy" | "error";
export type ChatRole = "user" | "assistant";

/** Réponse de la commande `app_info`. */
export interface AppInfo {
  name: string;
  version: string;
  tauriVersion: string;
  dataDir: string;
  platform: string;
  arch: string;
  debug: boolean;
}

export interface Session {
  id: string;
  title: string;
  model: string | null;
  botId: string;
  createdAt: number;
  updatedAt: number;
  pinnedAt?: number | null;
  archivedAt?: number | null;
}

/** Instructions de projet (`AGENTS.md` / `.glm/AGENTS.md`) lues depuis le dossier de travail. */
export interface ProjectInstructionsView {
  directory: string;
  relativePath: string;
  exists: boolean;
  content: string;
  bytes: number;
  updatedAt: number | null;
  truncated: boolean;
}

export interface MessageSkill {
  id: string;
  name: string;
  description: string;
  content: string;
  score: number;
}

export interface ChatMessage {
  id: string;
  sessionId: string;
  role: ChatRole | "system";
  content: string;
  reasoning: string | null;
  model: string | null;
  tokensIn: number | null;
  tokensOut: number | null;
  providerId?: string | null;
  costUsd?: number | null;
  createdAt: number;
  seq: number;
  skills?: MessageSkill[];
}

/** Bot compagnon (Dot) : persona, avatar déterministe et permissions. */
export interface Bot {
  id: string;
  name: string;
  persona: string;
  avatarSeed: string;
  avatarPalette: string | null;
  model: string | null;
  providerId: string | null;
  tools: string[];
  skills: string[];
  memoryScope: string;
  memoryEnabled: boolean;
  temperature: number | null;
  maxTokens: number | null;
  topP: number | null;
  voiceId: string | null;
  status: string;
  isPreset: boolean;
  createdAt: number;
  updatedAt: number;
}

export interface BotInput {
  id?: string | null;
  name: string;
  persona: string;
  avatarSeed?: string | null;
  model?: string | null;
  providerId?: string | null;
  tools?: string[];
  skills?: string[];
  memoryEnabled?: boolean;
  temperature?: number | null;
  maxTokens?: number | null;
  topP?: number | null;
  voiceId?: string | null;
}

export interface BotStats {
  botId: string;
  messages: number;
  tokensIn: number;
  tokensOut: number;
  costUsd: number;
  lastUsedAt: number | null;
  providers: string[];
}

export interface BotExport {
  format: string;
  version: number;
  id: string;
  name: string;
  persona: string;
  avatarSeed: string;
  providerId: string | null;
  model: string | null;
  tools: string[];
  skills: string[];
  memoryEnabled: boolean;
  temperature: number | null;
  maxTokens: number | null;
  topP: number | null;
  voiceId: string | null;
}

export interface BotImportPreview {
  bot: BotExport;
  conflictId: string | null;
  conflictName: string | null;
}

/** Fait mémorisé avec consentement explicite. */
export interface MemoryItem {
  id: string;
  content: string;
  scope: string;
  botId: string | null;
  sessionId: string | null;
  pinned: boolean;
  createdAt: number;
  updatedAt: number;
}

/** Mémoire persistante de l'utilisateur (conversations), distincte des Dots. */
export type UserMemoryCategory = "preference" | "fact" | "project" | "correction";

export interface UserMemory {
  id: string;
  content: string;
  category: UserMemoryCategory;
  importance: number;
  pinned: boolean;
  source: "auto" | "manual";
  createdAt: number;
  updatedAt: number;
  lastUsedAt: number | null;
}

export interface GpuInfo {
  name: string;
  totalMib: number;
  freeMib: number;
}

export interface HardwareInfo {
  gpu: GpuInfo | null;
  ramTotalMib: number;
  ramAvailableMib: number;
}

/** Serveur MCP configuré (stdio). */
export interface McpServer {
  id: string;
  name: string;
  command: string;
  args: string[];
  env: Record<string, string>;
  transport: string;
  enabled: boolean;
  createdAt: number;
}

export interface McpTool {
  name: string;
  description: string;
  inputSchema: unknown;
}

export interface McpServerView {
  server: McpServer;
  connected: boolean;
  serverName: string | null;
  tools: McpTool[];
  error: string | null;
  logs?: string[];
}

export interface ToolCallResult {
  text: string;
  isError: boolean;
}

/** Compétence locale (SKILL.md). */
export type SkillCategory =
  "development" | "writing" | "analysis" | "productivity" | "learning" | "system" | "other";

export type SkillRequirement = "web" | "vision" | "tools" | "artifacts";

export interface Skill {
  id: string;
  name: string;
  description: string;
  content: string;
  path: string;
  keywords: string[];
  category: SkillCategory;
  version: string;
  requires: SkillRequirement[];
  builtin: boolean;
}

export interface SearchResult {
  title: string;
  url: string;
  snippet: string;
  source: string;
  date?: string;
  score?: number;
  summary?: string;
  siteName?: string;
  authority?: number;
}

export interface FetchedPage {
  url: string;
  title: string;
  text: string;
  truncated: boolean;
  source?: string;
}

/** Pièce jointe ingérée dans une conversation. */
export interface Attachment {
  id: string;
  sessionId: string;
  name: string;
  path: string;
  kind: string;
  size: number;
  chars: number;
  createdAt: number;
}

export type DocumentStatus = "pending" | "indexing" | "ready" | "failed";

/** Document indexé dans la bibliothèque RAG. */
export interface DocumentRecord {
  id: string;
  name: string;
  path: string;
  kind: string;
  size: number;
  chars: number;
  pages: number | null;
  title: string | null;
  status: DocumentStatus;
  error: string | null;
  chunkCount: number;
  embedModel: string | null;
  createdAt: number;
  updatedAt: number;
  indexedAt: number | null;
  sourceUrl?: string | null;
  tags?: string[];
}

/** Dossier local surveillé pour l'indexation automatique des documents. */
export interface WatchedFolder {
  id: string;
  path: string;
  enabled: boolean;
  createdAt: number;
  lastScanAt: number | null;
  lastAdded: number;
  lastUpdated: number;
  lastRemoved: number;
  lastFailed: number;
  lastError: string | null;
}

export interface WatchScanResult {
  folderId: string;
  path: string;
  added: number;
  updated: number;
  removed: number;
  failed: number;
  skipped: number;
  truncated: boolean;
  error: string | null;
}

/** Passage trouvé par la recherche hybride, avec sa source. */
export interface DocumentHit {
  chunkId: string;
  documentId: string;
  name: string;
  path: string;
  seq: number;
  content: string;
  section: string | null;
  page: number | null;
  score: number;
  cosine: number | null;
  origin: "hybride" | "plein-texte" | "vecteur";
}

export interface DocumentStats {
  documents: number;
  chunks: number;
  embeddedChunks: number;
  corpusBytes: number;
  quotaBytes: number;
  databaseBytes: number;
}

export interface DocumentProgress {
  documentId: string;
  name: string;
  status: "indexing" | "ready" | "failed";
  chunks: number;
  done: number;
  total: number;
  error: string | null;
  warning: string | null;
}

export interface DocumentIngestReport {
  documents: DocumentRecord[];
  failed: string[];
}

/** Image générée et enregistrée dans la galerie locale. */
export interface GalleryImage {
  id: string;
  path: string;
  prompt: string;
  provider: string;
  model: string;
  width: number;
  height: number;
  bytes: number;
  favorite: boolean;
  createdAt: number;
  presetId: string | null;
  platform: string | null;
  promptUsed: string | null;
  sourceImageId: string | null;
  groupId: string | null;
}

/** Job de déclinaison multi-réseaux traité en arrière-plan. */
export interface ImageJob {
  id: string;
  kind: string;
  status: "queued" | "running" | "done" | "failed" | "canceled" | "interrupted";
  sourceImageId: string | null;
  prompt: string;
  groupId: string;
  total: number;
  completed: number;
  error: string | null;
  chatProviderId: string | null;
  chatModel: string | null;
  createdAt: number;
  updatedAt: number;
  finishedAt: number | null;
}

/** Élément d'un job de déclinaison (un preset cible). */
export interface ImageJobItem {
  id: string;
  jobId: string;
  presetId: string;
  platform: string;
  strategy: "derive" | "regenerate";
  width: number;
  height: number;
  anchor: string;
  promptUsed: string | null;
  status: "queued" | "running" | "done" | "failed" | "canceled" | "interrupted";
  imageId: string | null;
  error: string | null;
  position: number;
  createdAt: number;
  updatedAt: number;
  finishedAt: number | null;
}

export interface ImageJobPayload {
  job: ImageJob;
  items: ImageJobItem[];
}

/** Protocole d'API accepté par un agent. */
export type AgentEndpointProtocol = "openai" | "anthropic" | "gemini";

/** Capacité d'endpoint : absente (`null`) si l'agent n'accepte que son compte. */
export interface AgentEndpointCapability {
  protocol: AgentEndpointProtocol;
  protocols?: AgentEndpointProtocol[];
}

export interface AgentProbeStatus {
  agentId: string;
  status: "validated" | "failed" | string;
  validated: boolean;
  outputShape: string;
  checkedAt: number;
  durationMs: number;
  error: string | null;
}

/** Adaptateur de CLI d'agent de code. */
export interface AgentInfo {
  id: string;
  name: string;
  binary: string;
  installed: boolean;
  version: string | null;
  kind: "builtin" | "custom";
  outputFormat: "plain" | "ndjson" | "json";
  installHint: string;
  docUrl: string;
  avatar: string;
  error: string | null;
  validated: boolean;
  /** Agent activé dans la flotte (interrupteur par agent). */
  enabled: boolean;
  /** `null` si l'agent n'accepte pas de fournisseur arbitraire. */
  endpoint: AgentEndpointCapability | null;
  /** Fournisseur associé à l'agent, s'il y en a un. */
  endpointProvider: string | null;
  endpointModel: string | null;
  /** Dernier statut persistant de la sonde réelle (`glm doctor agents --deep`). */
  probe?: AgentProbeStatus | null;
}

export interface CustomAgent {
  id: string;
  name: string;
  avatarSeed: string;
  detectionCommand: string;
  commandTemplate: string;
  outputFormat: "plain" | "ndjson" | "json";
  env: string;
  docUrl: string;
  createdAt: number;
  updatedAt: number;
}

export interface CustomAgentInput {
  id: string | null;
  name: string;
  avatarSeed: string;
  detectionCommand: string;
  commandTemplate: string;
  outputFormat: "plain" | "ndjson" | "json";
  env: string;
  docUrl: string;
  endpointProvider?: string | null;
  endpointModel?: string | null;
}

export interface AgentTestResult {
  success: boolean;
  output: string;
  exitCode: number | null;
  durationMs: number;
  fileCreated: boolean;
  directory: string;
}

/** Exécution d'un agent sur un worktree isolé. */
export interface AgentRun {
  id: string;
  repo: string;
  agent: string;
  task: string;
  worktree: string;
  branch: string;
  mode: "worktree" | "direct";
  status: string;
  exitCode: number | null;
  output: string;
  diff: string;
  filesChanged: number;
  insertions: number;
  deletions: number;
  providerId: string | null;
  providerName: string | null;
  model: string | null;
  costUsd?: number;
  createdAt: number;
  updatedAt: number;
}

export interface FleetReplanTask {
  taskId: string;
  agentId: string;
  prompt: string;
  dependsOn: string[];
}

export interface FleetReplan {
  id: string;
  runId: string;
  failedTaskId: string;
  error: string;
  tasks: FleetReplanTask[];
  createdAt: number;
}

/** Tâche planifiée d'une mission de flotte (graphe DAG). */
export interface FleetTask {
  runId: string;
  taskId: string;
  agentId: string;
  status: "pending" | "running" | "done" | "failed" | string;
  dependsOn: string[];
  prompt: string;
  resultSummary: string;
  diff: string;
  filesScope: string[];
  acceptance: string;
  agentRunId: string | null;
  position: number;
  repo: string;
  mode: "worktree" | "direct" | string;
  createdAt: number;
  updatedAt: number;
}

export type ConnectionCategory = "messaging" | "email-calendar" | "productivity";

export type ConnectionAuth = "oauth2" | "token" | "password" | "gateway" | "none";
export type ConnectionStatus = "connected" | "needs-auth" | "error" | "disabled";

export interface ConnectorConfigView {
  baseUrl: string;
  clientId: string;
  username: string;
  extra: Record<string, string>;
}

export interface ConnectionLogView {
  level: string;
  message: string;
  items: number;
  kind: string;
  createdAt: number;
}

export interface ConnectionConversation {
  connectionId: string;
  externalId: string;
  title: string;
  lastSender: string | null;
  lastMessage: string;
  lastMessageAt: number;
  updatedAt: number;
}

export interface ConnectionView {
  id: string;
  label: string;
  icon: string;
  category: ConnectionCategory;
  auth: ConnectionAuth;
  capabilities: string[];
  defaultBaseUrl: string | null;
  oauthSupported: boolean;
  enabled: boolean;
  sendAllowed: boolean;
  status: ConnectionStatus;
  message: string | null;
  errorCode: string | null;
  retryCount: number;
  nextRetryAt: number | null;
  identity: string | null;
  config: ConnectorConfigView;
  hasSecret: boolean;
  lastSync: number | null;
  lastSyncItems: number;
  lastTest: number | null;
  logs: ConnectionLogView[];
  syncLogs: ConnectionLogView[];
  conversations: ConnectionConversation[];
}

export interface ConnectionEventItem {
  id: string;
  connectionId: string;
  kind: string;
  title: string;
  body: string;
  createdAt: number;
}

export interface UpdateAsset {
  name: string;
  url: string;
  size: number;
}

export interface UpdateInfo {
  currentVersion: string;
  latestVersion: string;
  available: boolean;
  tagName: string;
  htmlUrl: string;
  notes: string;
  publishedAt: string;
  package: UpdateAsset | null;
  sums: UpdateAsset | null;
  signature: UpdateAsset | null;
  checkedAt: number;
  fromCache: boolean;
}

export interface VoiceStatus {
  stt: string | null;
  tts: string | null;
  recorder: string | null;
  sttReady: boolean;
  ttsReady: boolean;
}

/** État visible du mode conversation (M11). */
export type VoiceModeState = "idle" | "listening" | "thinking" | "speaking";

/** Statut renvoyé par les commandes voix. */
export interface VoiceSessionStatus {
  active: boolean;
  state: VoiceModeState;
  level: number;
  speaking: boolean;
  pending: number;
  transcript: string | null;
  error: string | null;
}

/** Événement `voice://state`. */
export interface VoiceStatePayload {
  state: VoiceModeState;
  active: boolean;
  bargeIn: boolean;
  error: string | null;
}

/** Événement `voice://transcript` (fin de segment transcrite). */
export interface VoiceTranscriptPayload {
  text: string;
  final: boolean;
  at: number;
}

/** Événement `voice://level` (niveau micro normalisé 0–1). */
export interface VoiceLevelPayload {
  level: number;
}

/** Réglages Voix affichés dans Réglages → Voix. */
export interface VoiceSettings {
  vadSensitivity: number;
  silenceMs: number;
  lengthScale: number;
  volume: number;
  bargeIn: boolean;
  autoRead: boolean;
}

export interface OllamaModel {
  name: string;
  size: number;
  parameterSize: string;
  quantization: string;
  family: string;
  contextLength?: number | null;
  vision?: boolean;
  tools?: boolean;
  priceIn?: number | null;
  priceOut?: number | null;
}

export interface ManagerModel {
  name: string;
  size: number;
  parameterSize: string;
  quantization: string;
  family: string;
  contextLength: number | null;
  vision: boolean;
  tools: boolean;
  modifiedAt: string | null;
}

export interface OllamaManagerStatus {
  baseUrl: string;
  reachable: boolean;
  models: ManagerModel[];
  totalBytes: number;
  error: string | null;
}

export interface OllamaPullProgress {
  model: string;
  status: string;
  completed: number | null;
  total: number | null;
  digest: string | null;
  done: boolean;
  error: string | null;
}

export interface OllamaModelTestResult {
  ok: boolean;
  latencyMs: number;
  response: string;
  error: string | null;
}

export interface Provider {
  id: string;
  name: string;
  protocol: string;
  baseUrl: string;
  enabled: boolean;
  isBuiltin: boolean;
  createdAt: number;
  updatedAt: number;
}

export interface ProviderView {
  provider: Provider;
  hasKey: boolean;
  keyHint: string | null;
  local: boolean;
}

export interface ProviderCatalogEntry {
  id: string | null;
  name: string;
  protocol: string;
  baseUrl: string;
  keyHint: string;
  local: boolean;
}

export interface ProviderTestResult {
  ok: boolean;
  latencyMs: number;
  models: number;
  error: string | null;
}

export interface ProviderModels {
  providerId: string;
  providerName: string;
  protocol: string;
  local: boolean;
  models: OllamaModel[];
  error: string | null;
}

export interface OllamaStatus {
  reachable: boolean;
  baseUrl: string;
  models: OllamaModel[];
  error: string | null;
}

export interface RagSource {
  documentId: string;
  name: string;
  path: string;
  chunkId: string;
  seq: number;
  page: number | null;
  section: string | null;
  score: number;
}

export interface MessageRagSource extends RagSource {
  messageId: string;
}

export interface SendResult {
  session: Session;
  userMessage: ChatMessage;
  assistantMessage: ChatMessage;
  injectedMemories: UserMemory[];
  ragSources?: RagSource[];
}

export interface GenerationOutcome {
  session: Session;
  messages: ChatMessage[];
  injectedMemories: UserMemory[];
  ragSources?: RagSource[];
}

export interface Usage {
  promptTokens: number;
  evalTokens: number;
}

export interface TokenPayload {
  sessionId: string;
  messageId: string;
  delta: string;
}

export interface DonePayload {
  sessionId: string;
  messageId: string;
  content: string;
  reasoning: string;
  usage: Usage;
  stopped: boolean;
  providerId: string;
  costUsd: number | null;
}

export interface MergeConflict {
  runId: string;
  files: string[];
  message: string;
}

export interface TestReport {
  command: string;
  success: boolean;
  exitCode: number | null;
  output: string;
  durationMs: number;
}

export interface MissionCost {
  totalUsd: number;
  workerUsd: number;
  plannerUsd: number;
  verifierUsd: number;
  replanUsd: number;
  otherUsd: number;
  promptTokens: number;
  evalTokens: number;
  subagentRuns: number;
  orchestrationCalls: number;
}

export interface MissionLesson {
  id: number;
  repo: string;
  signature: string;
  lesson: string;
  sourceMission: string | null;
  createdAt: number;
}

export interface MissionSummary {
  id: string;
  goal: string;
  status: string;
  createdAt: number;
  updatedAt: number;
  finishedAt: number | null;
  tasksDone: number;
  tasksTotal: number;
  tasksFailed: number;
  tasksReplaced: number;
  verificationPassed: boolean | null;
  cost: MissionCost;
  error: string | null;
}

export interface MissionTaskView {
  id: string;
  agentId: string;
  prompt: string;
  dependsOn: string[];
  filesScope: string[];
  acceptance: string;
  status: string;
  worktree: string | null;
  branch: string | null;
  subagentId: string | null;
  startedAt: number | null;
  finishedAt: number | null;
  report: string | null;
  commit: string | null;
  error: string | null;
  resumes: number;
}

export interface MissionVerificationFinding {
  severity: string;
  file: string | null;
  line: number | null;
  justification: string;
}

export interface MissionVerification {
  passed: boolean;
  summary: string;
  findings: MissionVerificationFinding[];
  missing: string[];
}

export interface PluginUiViewInfo {
  plugin: string;
  id: string;
  title: string;
  titleEn: string | null;
  icon: string | null;
  settings: boolean;
}

export interface PluginUiBundle {
  js: string;
  css: string | null;
  permissions: string[];
}

export interface MissionEvent {
  at: number;
  kind: string;
  message: string;
}

export interface MissionDetail {
  id: string;
  parentSession: string;
  repo: string;
  providerId: string | null;
  model: string | null;
  goal: string;
  acceptance: string;
  budgetUsd?: number | null;
  verifyCommand: string | null;
  status: string;
  createdAt: number;
  updatedAt: number;
  finishedAt: number | null;
  durationMs: number;
  baseCommit: string;
  integrationWorktree: string;
  integrationBranch: string;
  integrationCommit: string | null;
  integrationDiff: string | null;
  tasks: MissionTaskView[];
  testReport: TestReport | null;
  verification: MissionVerification | null;
  report: string | null;
  error: string | null;
  replans: number;
  cost: MissionCost;
  events?: MissionEvent[];
  planCritique?: PlanCritique | null;
  review?: MergeReview | null;
}

export interface MissionPlanTaskPreview {
  id: string;
  agentId: string;
  prompt: string;
  dependsOn: string[];
  filesScope: string[];
  acceptance: string;
}

export interface MissionPlanPreview {
  goal: string;
  repo: string;
  acceptance: string;
  integrationStrategy: string;
  tasks: MissionPlanTaskPreview[];
  critique: PlanCritique | null;
  requiresVerification: boolean;
}

export interface MissionTemplatePlan {
  tasks: MissionPlanTaskPreview[];
  integrationStrategy: string;
}

export interface MissionTemplate {
  id: string;
  name: string;
  goal: string;
  acceptance: string;
  requiresVerification: boolean;
  plan: MissionTemplatePlan;
  critique: PlanCritique | null;
  tags: string[];
  createdAt: number;
  updatedAt: number;
  usageCount: number;
  lastUsedAt: number | null;
}

export interface MissionRequest {
  id: string;
  repo: string;
  goal: string;
  acceptance: string;
  verifyCommand: string | null;
  budgetUsd: number | null;
  status: string;
  missionId: string | null;
  error: string | null;
  createdAt: number;
  processedAt: number | null;
}

/** Mission planifiée (exécution différée d'un plan validé). */
export interface ScheduledMission {
  id: string;
  goal: string;
  repo: string;
  acceptance: string;
  verifyCommand: string | null;
  budgetUsd: number | null;
  plan: MissionTemplatePlan;
  critique: PlanCritique | null;
  runAt: number;
  status: "pending" | "launched" | "failed" | "canceled" | string;
  missionId: string | null;
  error: string | null;
  createdAt: number;
  updatedAt: number;
}

/** Statut du verrouillage de l'application. */
export interface LockStatus {
  enabled: boolean;
  configured: boolean;
  idleMinutes: number;
}

/** Cible de comparaison de modèles. */
export interface CompareTarget {
  providerId: string;
  model: string;
}

export interface CompareDelta {
  comparisonId: string;
  side: "a" | "b";
  delta: string;
  thinking: boolean;
}

export interface CompareDone {
  comparisonId: string;
  side: "a" | "b";
  providerId: string;
  model: string;
  content: string;
  reasoning: string;
  usage: Usage;
  latencyMs: number;
  firstTokenMs: number | null;
  stopped: boolean;
  costUsd: number;
  error: string | null;
}

export interface PlanCritique {
  verdict: string;
  summary: string;
  issues: string[];
}

export interface MergeReviewFinding {
  severity: "blocking" | "non_blocking" | string;
  file: string;
  line: number | null;
  justification: string;
}

export interface MergeReview {
  findings: MergeReviewFinding[];
  summary: string | null;
  model: string | null;
  error: string | null;
}

export interface MergeProposal {
  base: string;
  branch: string;
  worktree: string;
  files: string[];
  conflicts: MergeConflict[];
  diff: string;
  tests: TestReport | null;
  review?: MergeReview | null;
}

export interface MergeResult {
  branch: string;
  commit: string;
  worktree: string;
  files: string[];
  tests: TestReport | null;
  report: string;
}

export interface ToolCallRecord {
  id: string;
  messageId: string;
  name: string;
  arguments: string;
  result: string;
  status: string;
  durationMs: number | null;
  autoApproved: boolean;
  security: string | null;
  errorClass?: string | null;
  injectionSeverity?: number | null;
  injectionExcerpt?: string | null;
  createdAt: number;
}

export interface AuditEventItem {
  id: string;
  category: string;
  action: string;
  detail: string;
  createdAt: number;
  prevHash?: string;
  hash?: string;
}

export interface AuditChainReport {
  ok: boolean;
  events: number;
  brokenAt: string | null;
  message: string;
}

export interface ToolPerformanceMetric {
  name: string;
  calls: number;
  failures: number;
  avgMs: number;
  maxMs: number;
}

export interface ObservabilityMetrics {
  databaseBytes: number;
  schemaVersion: number;
  counts: DataCounts;
  codeFiles: number;
  codeSymbols: number;
  codeImports: number;
  codeCalls: number;
  auditEvents: number;
  auditChainOk: boolean;
  toolCalls: number;
  toolFailures: number;
  toolLatencyAvgMs: number | null;
  toolLatencyP95Ms: number | null;
  toolLatencyMaxMs: number | null;
  toolPerformance: ToolPerformanceMetric[];
  cost30dUsd: number;
  tokens30d: number;
}

export interface AuditToolCallItem {
  id: string;
  sessionId: string;
  sessionTitle: string;
  name: string;
  arguments: string;
  result: string;
  status: string;
  durationMs: number | null;
  autoApproved: boolean;
  security: string | null;
  errorClass: string | null;
  injectionSeverity: number | null;
  createdAt: number;
}

export interface ToolApprovalCall {
  callId: string;
  name: string;
  arguments: unknown;
  security: string | null;
  securityReason: string | null;
}

export interface ToolApproval {
  sessionId: string;
  messageId: string;
  callId: string;
  name: string;
  arguments: unknown;
  requiresApproval: boolean;
  autoApprovable: boolean;
  alwaysAllowEnabled: boolean;
  security: string | null;
  securityReason: string | null;
  calls?: ToolApprovalCall[];
  workspaceApprovable?: boolean;
  workspaceRoot?: string | null;
}

export interface PerfLastTurn {
  at?: number;
  sessionId?: string;
  providerId?: string;
  protocol?: string;
  model?: string;
  cacheRate?: number;
  totalMs: number;
  prepMs?: number;
  keyringMs?: number;
  approvalMs?: number;
  firstTokenMs: number | null;
  llmMs: number;
  toolsMs: number;
  llmCalls: number;
  contextTokens: number;
  promptTokens?: number;
  evalTokens?: number;
  cachedTokens?: number;
  cacheCreationTokens?: number;
  iterations: number;
}

export interface CacheStatsView {
  providerHits: number;
  providerMisses: number;
  promptHits: number;
  promptMisses: number;
  toolRegistryHits: number;
  toolRegistryMisses: number;
  toolResultHits: number;
  toolResultMisses: number;
  summaryHits: number;
  summaryMisses: number;
  queryCacheHits: number;
  queryCacheMisses: number;
  totalHits: number;
  totalMisses: number;
  hitRate: number;
}

export interface PerfComparison {
  aAt?: number | null;
  bAt?: number | null;
  aModel?: string | null;
  bModel?: string | null;
  aCacheRate?: number | null;
  bCacheRate?: number | null;
  totalDeltaMs?: number | null;
  totalDeltaPercent?: number | null;
  firstTokenDeltaMs?: number | null;
  llmDeltaMs?: number | null;
  toolsDeltaMs?: number | null;
  cachedDeltaTokens?: number | null;
  regression?: boolean;
}

export interface PerfReport {
  generatedAt: number;
  version: string;
  lastTurn: PerfLastTurn | null;
  history: PerfLastTurn[];
  cacheStats: CacheStatsView;
  comparison?: PerfComparison | null;
}

export interface BackgroundTaskView {
  id: string;
  name: string;
  command: string;
  status: string;
  output: string;
  exitCode: number | null;
  startedAt: number;
  endedAt: number | null;
}

export interface BrowserPreviewPayload {
  url: string;
}

export interface SubagentLog {
  name: string;
  status: string;
  security: string | null;
  result: string;
}

export interface SubagentView {
  id: string;
  parentSession: string;
  task: string;
  worktree: string;
  branch: string;
  profileId: string | null;
  profileName: string | null;
  templateId: string | null;
  templateName: string | null;
  templateIcon: string | null;
  status: string;
  reasoning: string;
  output: string;
  logs: SubagentLog[];
  report: string;
  diff: string;
  filesChanged: number;
  insertions: number;
  deletions: number;
  budgetUsed: number;
  budgetTotal: number;
  budgetExhausted: boolean;
  tokensIn: number;
  tokensOut: number;
  costUsd: number;
  providerId?: string | null;
  model?: string | null;
  activeTool: string | null;
  error: string | null;
  createdAt: number;
  updatedAt: number;
}

export interface AgentCheckpoint {
  id: string;
  sessionId: string;
  messageId: string;
  repo: string;
  commit: string;
  short: string;
  createdAt: number;
  rolledBack: boolean;
}

export interface AgentBudget {
  sessionId: string;
  messageId: string;
  used: number;
  total: number;
  mode: "chat" | "research" | "code";
  exhausted: boolean;
  checkpoint: string | null;
}

export interface ApprovalEntry {
  toolName: string;
  scope: "session" | "persistent";
  createdAt: number;
  timesUsed: number;
  lastUsedAt: number | null;
}

export interface ToolSecurityEntry {
  name: string;
  requiresApproval: boolean;
  blacklisted: boolean;
  defaultBlacklisted: boolean;
  reason: string;
}

export interface ApprovalsView {
  approvals: ApprovalEntry[];
  tools: ToolSecurityEntry[];
  alwaysAllow: boolean;
  trustMode: boolean;
}

export interface ChatErrorPayload {
  sessionId: string;
  messageId: string;
  message: string;
}

/* ------------------------------------------------------------------ */
/* Studio Git & fichiers (M12)                                        */
/* ------------------------------------------------------------------ */

/** Entrée d'un dossier du dossier de travail (les secrets sont exclus). */
export interface StudioEntry {
  path: string;
  name: string;
  isDir: boolean;
  size: number;
  hidden: boolean;
}

export interface StudioList {
  root: string;
  path: string;
  entries: StudioEntry[];
  truncated: boolean;
}

/** Résultat d'une recherche de fichier par nom. */
export interface StudioSearchHit {
  path: string;
  name: string;
  isDir: boolean;
  size: number;
}

export interface StudioSearch {
  query: string;
  hits: StudioSearchHit[];
  truncated: boolean;
}

export interface StudioContentMatch {
  path: string;
  line: number;
  column: number;
  preview: string;
  matched: string;
}

export interface StudioContentSearch {
  query: string;
  matches: StudioContentMatch[];
  filesScanned: number;
  filesMatched: number;
  truncated: boolean;
}

export interface StudioReplaceResult {
  files: string[];
  replacements: number;
}

export type StudioFileKind = "text" | "image" | "binary";

/** Fichier ouvert par l'explorateur ou l'éditeur. */
export interface StudioFile {
  path: string;
  name: string;
  size: number;
  kind: StudioFileKind;
  text: string | null;
  dataUrl: string | null;
  truncated: boolean;
  language: string;
  mtime: number;
  isSecret: boolean;
}

export interface StudioSaveResult {
  path: string;
  size: number;
  mtime: number;
}

export interface GitFileStatus {
  path: string;
  index: string;
  worktree: string;
  staged: boolean;
  untracked: boolean;
  conflicted: boolean;
}

export interface GitStatusView {
  isRepo: boolean;
  branch: string;
  ahead: number;
  behind: number;
  files: GitFileStatus[];
  clean: boolean;
}

export interface GitCommit {
  hash: string;
  short: string;
  parents: string[];
  author: string;
  email: string;
  date: string;
  refs: string;
  subject: string;
}

export interface GitLogView {
  isRepo: boolean;
  graph: string;
  commits: GitCommit[];
}

/** Résultat d'un commit supervisé (jamais poussé automatiquement). */
export interface GitCommitResult {
  hash: string;
  short: string;
  subject: string;
  branch: string;
  amended: boolean;
  files: string[];
}

export interface GitBranch {
  name: string;
  current: boolean;
  upstream: string | null;
  ahead: number;
  behind: number;
  remote: boolean;
  head: string;
  subject: string;
}

export interface GitBranchesView {
  isRepo: boolean;
  current: string;
  branches: GitBranch[];
}

export interface GitBlameLine {
  line: number;
  sha: string;
  short: string;
  author: string;
  date: string;
  text: string;
}

export interface GitBlameView {
  isRepo: boolean;
  path: string;
  lines: GitBlameLine[];
}

export interface GitStash {
  index: number;
  name: string;
  branch: string;
  date: string;
  subject: string;
}

export interface GitStashView {
  isRepo: boolean;
  stashes: GitStash[];
}

export interface GitDiffView {
  isRepo: boolean;
  staged: boolean;
  path: string | null;
  text: string;
  files: string[];
}

/** Ligne d'un hunk, telle que renvoyée au backend pour application. */
export interface HunkApplyRequest {
  path: string;
  oldStart: number;
  oldLines: string[];
  newLines: string[];
  direction: "apply" | "revert";
  approved: boolean;
}

export interface HunkApplyResult {
  path: string;
  applied: boolean;
  mode: "apply" | "revert";
  linesBefore: number;
  linesAfter: number;
}

/** Profil de sous-agent : modèle, prompt système et outils autorisés (M13). */
export interface SubagentProfile {
  id: string;
  name: string;
  description: string;
  avatarSeed: string;
  providerId: string | null;
  model: string | null;
  systemPrompt: string;
  tools: string[];
  maxIterations: number;
  temperature: number | null;
  active: boolean;
  sortOrder: number;
  createdAt: number;
  updatedAt: number;
}

export interface SubagentProfileInput {
  id: string | null;
  name: string;
  description: string;
  avatarSeed: string;
  providerId: string | null;
  model: string | null;
  systemPrompt: string;
  tools: string[];
  maxIterations: number;
  temperature: number | null;
  active: boolean;
  sortOrder: number;
}

/** Rôle / template de sous-agent spécialisé (v2.6.0). */
export interface SubagentTemplate {
  id: string;
  name: string;
  description: string;
  systemPrompt: string;
  tools: string[];
  maxIterations: number;
  defaultModel: string | null;
  icon: string;
  isPreset: boolean;
  sortOrder: number;
  createdAt: number;
  updatedAt: number;
}

export interface SubagentTemplateInput {
  id: string | null;
  name: string;
  description: string;
  systemPrompt: string;
  tools: string[];
  maxIterations: number;
  defaultModel: string | null;
  icon: string;
  sortOrder: number;
}

/** Outil du registre exposé au formulaire de profil. */
export interface ToolCatalogEntry {
  name: string;
  description: string;
  requiresApproval: boolean;
}

/** Prompt réutilisable de la bibliothèque (M13). */
export interface PromptItem {
  id: string;
  title: string;
  content: string;
  tags: string[];
  category: string;
  favorite: boolean;
  createdAt: number;
  updatedAt: number;
}

export interface PromptInput {
  id: string | null;
  title: string;
  content: string;
  tags: string[];
  category: string;
  favorite: boolean;
}

/** Configuration d'un déclencheur d'automatisation (M13). */
export interface WebhookCondition {
  path: string;
  op: "equals" | "contains" | "startsWith" | "exists" | string;
  value?: string;
}

export interface AutomationTriggerConfig {
  expression?: string;
  minutes?: number;
  connectionId?: string;
  eventKind?: string;
  path?: string;
  events?: string[];
  status?: "done" | "failed" | "canceled" | "any";
  conditions?: WebhookCondition[];
}

export type AutomationTriggerKind =
  "cron" | "interval" | "connector" | "file" | "mission" | "webhook";

export interface AutomationActionConfig {
  repo?: string;
  goal?: string;
  acceptance?: string;
  verifyCommand?: string;
  budgetUsd?: number;
  url?: string;
  timeoutSec?: number;
}

export type AutomationActionKind = "prompt" | "mission" | "webhook";

export interface WebhookInfo {
  url: string;
  configured: boolean;
  port: number;
  running?: boolean;
  activePort?: number | null;
  error?: string | null;
  token?: string | null;
}

export interface WebhookStatus {
  configuredPort: number;
  activePort: number | null;
  running: boolean;
  error: string | null;
}

export interface WebhookTestResult {
  statusCode: number;
  ok: boolean;
  durationMs: number;
  body: string;
}

export interface WebhookReplaySummary {
  attempted: number;
  succeeded: number;
  failed: number;
}

export interface WebhookDelivery {
  id: number;
  automationId: string;
  statusCode: number;
  ok: boolean;
  runId: string | null;
  error: string | null;
  durationMs: number;
  payloadBytes: number;
  payload?: string | null;
  skippedReason?: string | null;
  createdAt: number;
}

/** Automatisation planifiée. */
export interface AutomationRecord {
  id: string;
  name: string;
  description: string;
  prompt: string;
  profileId: string | null;
  triggerKind: AutomationTriggerKind;
  triggerConfig: AutomationTriggerConfig;
  enabled: boolean;
  cursor: string | null;
  nextRunAt: number | null;
  lastRunAt: number | null;
  createdAt: number;
  updatedAt: number;
  actionKind?: AutomationActionKind;
  actionConfig?: AutomationActionConfig;
}

export interface AutomationInput {
  id: string | null;
  name: string;
  description: string;
  prompt: string;
  profileId: string | null;
  triggerKind: AutomationTriggerKind;
  triggerConfig: AutomationTriggerConfig;
  enabled: boolean;
  actionKind?: AutomationActionKind;
  actionConfig?: AutomationActionConfig;
}

export type AutomationRunStatus = "queued" | "running" | "done" | "failed" | "stopped";

/** Exécution d'une automatisation. */
export interface AutomationRun {
  id: string;
  automationId: string;
  automationName: string;
  trigger: string;
  status: AutomationRunStatus;
  summary: string;
  error: string | null;
  startedAt: number | null;
  endedAt: number | null;
  durationMs: number | null;
  createdAt: number;
}

/** Compétence téléchargée et validée, avant confirmation (M13). */
export interface SkillDraft {
  sourceUrl: string;
  id: string;
  name: string;
  description: string;
  content: string;
  keywords: string[];
  category: SkillCategory;
  version: string;
  requires: SkillRequirement[];
  manifest: boolean;
}

/* ------------------------------------------------------------------ */
/* Serveur local et import de conversations (M14)                     */
/* ------------------------------------------------------------------ */

/** Format d'import de conversations. */
export type ImportFormat = "auto" | "chatgpt" | "claude" | "glm";

/** Aperçu d'une conversation avant import. */
export interface ImportPreview {
  title: string;
  source: string;
  sourceId: string;
  messageCount: number;
  createdAt: number;
  updatedAt: number;
  duplicate: boolean;
  excerpt: string;
}

/** Réponse de `conversations_preview`. */
export interface ImportPreviewResponse {
  file: string;
  format: string;
  items: ImportPreview[];
  total: number;
  duplicates: number;
  newCount: number;
}

/** Résultat de `conversations_import`. */
export interface ImportReport {
  imported: number;
  skipped: number;
  messages: number;
  source: string;
  sessions: string[];
  items: ImportPreview[];
}

/** État du serveur local compatible OpenAI. */
export interface ServerStatus {
  running: boolean;
  port: number;
  url: string;
  authRequired: boolean;
  tokenHint: string | null;
  version: string;
}

/** Outil du registre exposé au réglage de l'allowlist du serveur. */
export interface ServerToolEntry {
  name: string;
  description: string;
  requiresApproval: boolean;
  allowed: boolean;
}

export interface CostDayPoint {
  date: string;
  chatUsd: number;
  fleetUsd: number;
  subagentsUsd: number;
  orchestrationUsd: number;
  totalUsd: number;
}

export interface CostBreakdownRow {
  providerId: string;
  providerName: string;
  model: string;
  chatUsd: number;
  fleetUsd: number;
  subagentsUsd: number;
  orchestrationUsd: number;
  totalUsd: number;
  tokensIn: number;
  tokensOut: number;
}

export interface CostTotals {
  chatUsd: number;
  fleetUsd: number;
  subagentsUsd: number;
  orchestrationUsd: number;
  totalUsd: number;
}

export interface ProviderBudgetStatus {
  providerId: string;
  providerName: string;
  spentUsd: number;
  budgetUsd: number | null;
  ratio: number;
  level: "ok" | "warning" | "exceeded" | string;
}

export interface DailyBudgetStatus {
  enabled: boolean;
  budgetUsd: number | null;
  spentTodayUsd: number;
  ratio: number;
  level: "disabled" | "ok" | "warning" | "exceeded" | string;
}

export interface AgentReliability {
  agentId: string;
  runs: number;
  successRate: number;
  avgDurationMs: number;
  costUsd: number;
}

export interface CostReport {
  generatedAt: number;
  windowDays: number;
  windowStartMs: number;
  total30dUsd: number;
  totals: CostTotals;
  byDay: CostDayPoint[];
  byProvider: CostBreakdownRow[];
  monthTotalUsd: number;
  monthByProvider: ProviderBudgetStatus[];
}

/** Événements streamés du backend vers l'UI. */
export const IPC_EVENTS = {
  chatToken: "chat://token",
  chatThinking: "chat://thinking",
  chatDone: "chat://done",
  chatError: "chat://error",
  chatTool: "chat://tool",
  chatApproval: "chat://approval",
  chatBudget: "chat://budget",
  checkpointCreated: "checkpoint://created",
  subagentUpdate: "subagent://update",
  automationRun: "automation://run",
  automationUpdate: "automation://update",
  backgroundUpdate: "background://update",
  browserPreview: "browser://preview",
  closeRequested: "app://close-requested",
  agentStatus: "agent://status",
  costUpdate: "cost://update",
  documentsProgress: "documents://progress",
  missionScheduled: "mission://scheduled",
  compareDelta: "compare://delta",
  compareDone: "compare://done",
  imagesGenerated: "images://generated",
  imagesJob: "images://job",
  voiceState: "voice://state",
  voiceTranscript: "voice://transcript",
  voiceLevel: "voice://level",
} as const;

export type IpcEvent = (typeof IPC_EVENTS)[keyof typeof IPC_EVENTS];

// ---- Sauvegarde / restauration des données (2.9.0) ------------------------

export interface StorageEntry {
  id: string;
  label: string;
  bytes: number;
  items: number;
  purgeable: boolean;
}

export interface StorageReport {
  generatedAt: number;
  dataDir: string;
  totalBytes: number;
  freeBytes: number | null;
  entries: StorageEntry[];
}

export interface StoragePurgeResult {
  kind: string;
  removedFiles: number;
  removedRows: number;
  freedBytes: number;
}

export interface SupportCheck {
  id: string;
  label: string;
  status: "ok" | "warning" | "error";
  detail: string;
}

export interface SupportReport {
  generatedAt: number;
  version: string;
  checks: SupportCheck[];
  markdown: string;
  json: string;
}

export interface DataCounts {
  sessions: number;
  messages: number;
  bots: number;
  subagentTemplates: number;
  customAgents: number;
  documents: number;
  documentChunks: number;
  automations: number;
  prompts: number;
  settings: number;
  connections: number;
  providers: number;
  images: number;
  memories: number;
  userMemories: number;
  agentRuns: number;
}

export interface ConflictCounts {
  sessions: number;
  bots: number;
  subagentTemplates: number;
  customAgents: number;
  documents: number;
  automations: number;
  prompts: number;
  settings: number;
}

export interface SnapshotInspection {
  schemaVersion: number;
  currentSchemaVersion: number;
  integrityOk: boolean;
  olderSchema: boolean;
  newerSchema: boolean;
  counts: DataCounts;
  conflicts: ConflictCounts;
}

export interface BackupManifest {
  format: string;
  formatVersion: number;
  appVersion: string;
  schemaVersion: number;
  createdAt: number;
  includesSecrets: boolean;
  encrypted: boolean;
  counts: DataCounts;
  databaseSha256: string;
  secretsAccounts: string[];
}

export type RestoreMode = "overwrite" | "merge" | "duplicate";

export interface BackupExportResult {
  path: string;
  bytes: number;
  counts: DataCounts;
  includesSecrets: boolean;
  secretsExported: number;
  encrypted: boolean;
}

export interface BackupInspectResult {
  path: string;
  bytes: number;
  manifest: BackupManifest;
  inspection: SnapshotInspection;
  currentCounts: DataCounts;
  warnings: string[];
  encrypted: boolean;
}

export interface BackupRestoreResult {
  path: string;
  mode: RestoreMode;
  schemaVersion: number;
  counts: DataCounts;
  countsMatch: boolean | null;
  preRestoreBackup: string | null;
  secretsRestored: number;
  warnings: string[];
}

export interface BackupFileInfo {
  name: string;
  path: string;
  bytes: number;
  createdAt: number;
  kind: string;
}

export type SyncState = "disabled" | "up_to_date" | "local_ahead" | "remote_ahead" | "diverged";

export interface SyncMachine {
  machineId: string;
  machineName: string;
  file: string;
  path: string;
  sha256: string;
  bytes: number;
  createdAt: number;
  appVersion: string;
  schemaVersion: number;
  fingerprint: string;
  counts: DataCounts;
  isSelf: boolean;
  available: boolean;
  applied: boolean;
}

export interface SyncStatus {
  configured: boolean;
  directory: string;
  machineId: string;
  machineName: string;
  state: SyncState;
  localFingerprint: string;
  lastPublishedAt: number | null;
  lastAppliedAt: number | null;
  lastAppliedMachine: string | null;
  machines: SyncMachine[];
}

export interface VaultStatus {
  path: string;
  exists: boolean;
  bytes: number;
  modifiedAt: number | null;
  encrypted: boolean;
  mode: "passphrase" | "recipient" | "none" | "unknown";
  lastExportAt: number | null;
  lastImportAt: number | null;
  lastPath: string | null;
}

export interface VaultExportResult {
  path: string;
  bytes: number;
  accounts: number;
  encrypted: boolean;
  mode: string;
  sha256: string;
}

export interface VaultInspectResult {
  path: string;
  bytes: number;
  encrypted: boolean;
  mode: string;
  format: string;
  version: number;
  appVersion: string;
  createdAt: number;
  accounts: string[];
  sha256: string;
}

export interface VaultImportResult {
  path: string;
  imported: number;
  skipped: string[];
  accounts: string[];
}

export interface DataDoctorReport {
  databaseBytes: number;
  integrityOk: boolean;
  schemaVersion: number;
  counts: DataCounts;
  dataDir: string;
  backupsDir: string;
  backups: BackupFileInfo[];
  lastBackup: BackupFileInfo | null;
  lastExportAt: number | null;
  lastExportPath: string | null;
  lastBundleIntegrity: boolean | null;
  lastBundleEncrypted: boolean | null;
  lastRestoreAt: number | null;
}

// ---- Palette globale Ctrl+K (2.9.0) ---------------------------------------

export type PaletteGroupKind =
  | "actions"
  | "sessions"
  | "messages"
  | "documents"
  | "bots"
  | "skills"
  | "connections"
  | "automations"
  | "prompts"
  | "symbols"
  | "git"
  | "settings";

export interface PaletteItem {
  id: string;
  title: string;
  subtitle: string;
  group: PaletteGroupKind;
  sessionId: string | null;
  messageId: string | null;
  target: string | null;
  filePath?: string | null;
  line?: number | null;
}

export interface PaletteGroup {
  kind: PaletteGroupKind;
  items: PaletteItem[];
}

export interface PaletteResponse {
  query: string;
  groups: PaletteGroup[];
  total: number;
  tookMs: number;
}

// ---- Archive complète de conversation (2.43.0) ---------------------------

export interface ArchivePreview {
  file: string;
  format: string;
  title: string;
  sourceId: string;
  messageCount: number;
  attachmentCount: number;
  toolCallCount: number;
  duplicate: boolean;
  createdAt: number;
  updatedAt: number;
  excerpt: string;
}

export interface ArchiveImportResult {
  imported: boolean;
  skipped: boolean;
  sessionId: string | null;
  messages: number;
  attachments: number;
  toolCalls: number;
}

// ---- Profil portable étendu (2.43.0) --------------------------------------

export type ProfileImportMode = "merge" | "replace";

export interface ProfilePreview {
  file: string;
  version: number;
  appVersion: string;
  exportedAt: number;
  settings: number;
  bots: number;
  prompts: number;
  subagentTemplates: number;
  skills: number;
  missionTemplates: number;
  automations: number;
}

export interface ProfileImportResult {
  settings: number;
  bots: number;
  prompts: number;
  subagentTemplates: number;
  skills: number;
  missionTemplates: number;
  automations: number;
}
