// TypeScript mirrors of the Rust domain types (serde camelCase JSON).

export interface AppInfo {
  name: string;
  version: string;
  os: string;
  arch: string;
}

export type PackageCategory =
  | 'language'
  | 'runtime'
  | 'framework'
  | 'database'
  | 'compiler'
  | 'buildTool'
  | 'developerTool'
  | 'utility';

export const PACKAGE_CATEGORIES: { value: PackageCategory; label: string }[] = [
  { value: 'language', label: 'Language' },
  { value: 'runtime', label: 'Runtime' },
  { value: 'framework', label: 'Framework' },
  { value: 'database', label: 'Database' },
  { value: 'compiler', label: 'Compiler' },
  { value: 'buildTool', label: 'Build Tool' },
  { value: 'developerTool', label: 'Developer Tool' },
  { value: 'utility', label: 'Utility' },
];

export type OsFamily = 'windows' | 'macos' | 'linux';
export type Architecture = 'x64' | 'x86' | 'arm64';

export type InstallationMethod =
  | 'winget'
  | 'archive'
  | 'officialInstaller'
  | 'projectRecipe'
  | 'auto';

export type EnvScope = 'user' | 'system';
export type PathStrategy = 'append' | 'prepend';
export type DependencyKind = 'required' | 'optional';
export type Theme = 'light' | 'dark' | 'system';

export interface VersionAsset {
  os: OsFamily;
  arch: Architecture;
  url: string;
  checksum?: string | null;
  sizeBytes?: number | null;
}

export interface RegistryVersion {
  version: string;
  isDefault: boolean;
  releaseDate?: string | null;
  downloadUrl?: string | null;
  checksum?: string | null;
  sizeBytes?: number | null;
  assets: VersionAsset[];
}

export interface DependencyDefinition {
  packageId: string;
  kind: DependencyKind;
  versionConstraint?: string | null;
  reason?: string | null;
}

export interface EnvVariable {
  name: string;
  value: string;
  scope: EnvScope;
}

export interface DetectionSpec {
  commands: string[];
  paths: string[];
  registryKeys: string[];
  services: string[];
}

export interface EnvironmentSpec {
  pathEntries: string[];
  unixPathEntries?: string[] | null;
  variables: EnvVariable[];
}

export interface VerificationCommand {
  command: string;
  args: string[];
  expectedOutput?: string | null;
  timeoutMs: number;
}

export interface VerificationSpec {
  commands: VerificationCommand[];
  files: string[];
  registryKeys: string[];
  services: string[];
}

export interface PackageDefinition {
  id: string;
  name: string;
  description: string;
  category: PackageCategory;
  icon?: string | null;
  homepage?: string | null;
  license?: string | null;
  versions: RegistryVersion[];
  dependencies: DependencyDefinition[];
  detection: DetectionSpec;
  environment?: EnvironmentSpec | null;
  verification: VerificationSpec;
  installationMethod: InstallationMethod;
  tags: string[];
  platforms: OsFamily[];
  architectures: Architecture[];
  requiresAdmin: boolean;
  requiresRestart: boolean;
  wingetId?: string | null;
  installerArgs: string[];
  aliases: string[];
  bundled: boolean;
}

// ---- Discovery -----------------------------------------------------------

export type MatchTier = 'exact' | 'alias' | 'fuzzy' | 'partial';
export type SourceType = 'catalogue' | 'winget' | 'vendorFeed' | 'official';

export interface SourceRef {
  sourceType: SourceType;
  url?: string | null;
  lastUpdated?: string | null;
}

export interface VersionInfo {
  version: string;
  isDefault: boolean;
  source: SourceType;
  downloadUrl?: string | null;
  sizeBytes?: number | null;
  releaseDate?: string | null;
}

export interface DiscoveryResult {
  package: PackageDefinition;
  score: number;
  matchTier: MatchTier;
  sources: SourceRef[];
  versions: VersionInfo[];
}

export interface SearchResponse {
  query: string;
  results: DiscoveryResult[];
  total: number;
  tookMs: number;
  cached: boolean;
}

export interface RefreshResult {
  packagesLoaded: number;
  profilesLoaded: number;
  durationMs: number;
}

// ---- Profiles ------------------------------------------------------------

export interface ProfilePackage {
  packageId: string;
  optional: boolean;
}

export interface ProfileDefinition {
  id: string;
  name: string;
  description: string;
  icon?: string | null;
  packages: ProfilePackage[];
  builtin: boolean;
  tags: string[];
}

// ---- Installation planning & execution ------------------------------------

export interface InstallRequest {
  packageId: string;
  version?: string | null;
}

export type PlanAction = 'install' | 'update' | 'reinstall' | 'skip';

export interface PlanStep {
  order: number;
  packageId: string;
  name: string;
  version?: string | null;
  action: PlanAction;
  method: InstallationMethod;
  isDependency: boolean;
  dependencyKind?: DependencyKind | null;
  reason?: string | null;
  requiresAdmin: boolean;
  requiresRestart: boolean;
  estimatedSizeBytes?: number | null;
  environmentChanges: string[];
  verificationChecks: string[];
  warnings: string[];
  alreadyInstalledVersion?: string | null;
}

export interface InstallationPlan {
  id: string;
  createdAt: string;
  requests: InstallRequest[];
  steps: PlanStep[];
  warnings: string[];
  errors: string[];
  diskFreeBytes?: number | null;
  totalEstimatedSizeBytes: number;
  requiresAdmin: boolean;
  requiresRestart: boolean;
}

export interface InstallDispatch {
  plan: InstallationPlan;
  items: QueueItemInfo[];
}

export type InstallState =
  | { state: 'queued' }
  | { state: 'preparing' }
  | { state: 'downloading'; progress: number }
  | { state: 'installing' }
  | { state: 'configuring' }
  | { state: 'verifying' }
  | { state: 'completed' }
  | { state: 'failed' }
  | { state: 'cancelled' };

export interface InstallProgressEvent {
  itemId: string;
  packageId: string;
  version?: string | null;
  state: InstallState;
  progress?: number | null;
  message?: string | null;
  downloadedBytes?: number | null;
  totalBytes?: number | null;
  timestamp: string;
}

export interface VerificationRun {
  id: string;
  packageId: string;
  runAt: string;
  outcome: VerificationOutcome;
  checks: VerificationCheck[];
}

// ---- Queue ---------------------------------------------------------------

export type QueueItemState = 'pending' | 'running' | 'completed' | 'failed' | 'cancelled';
export type ReorderDirection = 'up' | 'down';

export interface QueueItemInfo {
  id: string;
  packageId: string;
  version?: string | null;
  state: QueueItemState;
  position: number;
  planId?: string | null;
  isDependency: boolean;
  error?: string | null;
  attempts: number;
  createdAt: string;
  updatedAt: string;
}

export interface QueueSnapshot {
  items: QueueItemInfo[];
  paused: boolean;
  runningItemId?: string | null;
}

export type QueueEvent =
  | ({ kind: 'progress' } & InstallProgressEvent)
  | { kind: 'snapshot'; snapshot: QueueSnapshot };

// ---- Detection & verification --------------------------------------------

export type DetectionSource =
  | 'database'
  | 'registry'
  | 'winget'
  | 'commandOutput'
  | 'filePresence'
  | 'service'
  | 'notInstalled';

export type Confidence = 'none' | 'low' | 'medium' | 'high' | 'certain';

export interface DetectionResult {
  packageId: string;
  installed: boolean;
  version?: string | null;
  installDir?: string | null;
  source: DetectionSource;
  evidence: string[];
  confidence: Confidence;
  detectedAt: string;
}

export type VerificationOutcome = 'verified' | 'partial' | 'failed' | 'unknown';
export type CheckType = 'command' | 'file' | 'registry' | 'service' | 'winget';

export interface VerificationCheck {
  checkType: CheckType;
  name: string;
  passed: boolean;
  evidence?: string | null;
  error?: string | null;
  durationMs: number;
}

// ---- Installations & activity --------------------------------------------

export interface Installation {
  id: string;
  packageId: string;
  version: string;
  method: string;
  source: string;
  installDir?: string | null;
  detectedVersion?: string | null;
  availableVersion?: string | null;
  verificationStatus: string;
  envStatus: string;
  isActive: boolean;
  installedAt: string;
  updatedAt: string;
}

export interface InstalledPackageView {
  installation: Installation;
  name: string;
  description: string;
  category: string;
  latestVersion?: string | null;
  updateAvailable: boolean;
  detection?: DetectionResult | null;
}

export interface Activity {
  id: string;
  type: string;
  level: string;
  title: string;
  message?: string | null;
  packageId?: string | null;
  createdAt: string;
}

export interface ActivityFilter {
  type?: string | null;
  level?: string | null;
  packageId?: string | null;
  search?: string | null;
  limit?: number | null;
  offset?: number | null;
}

export interface UpdateInfo {
  packageId: string;
  name: string;
  installedVersion: string;
  latestVersion: string;
}

export interface SystemHealth {
  os: string;
  osVersion: string;
  arch: string;
  isAdmin: boolean;
  dataDir: string;
  installDir: string;
  dbPath: string;
  cataloguePackages: number;
  catalogueProfiles: number;
}

export interface DashboardSummary {
  installedCount: number;
  verifiedCount: number;
  updatesAvailable: number;
  queuePending: number;
  queueRunning: number;
  queueFailed: number;
  recentActivities: Activity[];
  recentInstalls: InstalledPackageView[];
  updates: UpdateInfo[];
  system: SystemHealth;
}

// ---- Environment ---------------------------------------------------------

export type EnvMutation =
  | { type: 'setVariable'; scope: EnvScope; name: string; value: string }
  | { type: 'removeVariable'; scope: EnvScope; name: string }
  | { type: 'addPath'; scope: EnvScope; entries: string[]; strategy?: PathStrategy | null }
  | { type: 'removePath'; scope: EnvScope; entries: string[] }
  | { type: 'dedupePath'; scope: EnvScope };

export type ChangeType = 'added' | 'modified' | 'removed' | 'unchanged';
export type PreviewOutcome = 'applied' | 'alreadySatisfied' | 'noChanges';

export interface EnvChange {
  changeType: ChangeType;
  scope: EnvScope;
  name: string;
  oldValue?: string | null;
  newValue?: string | null;
}

export interface EnvPreview {
  changes: EnvChange[];
  outcome: PreviewOutcome;
}

export interface EnvBackupInfo {
  id: string;
  scope: EnvScope;
  createdAt: string;
  description?: string | null;
}

// ---- Settings ------------------------------------------------------------

export interface AppConfig {
  theme: Theme;
  startupPage: string;
  installDir: string;
  installScope: EnvScope;
  defaultMethod: InstallationMethod;
  downloadDir: string;
  concurrentDownloads: number;
  autoVerify: boolean;
  confirmInstall: boolean;
  envScope: EnvScope;
  pathStrategy: PathStrategy;
  backupBeforeChange: boolean;
  notifyOnComplete: boolean;
  notifyOnFailure: boolean;
  notifyOnUpdates: boolean;
  checkUpstreamUpdates: boolean;
  proxyUrl: string;
}

export type AppConfigPatch = Partial<AppConfig>;

// ---- Projects ------------------------------------------------------------

export type ScriptPlatform = 'windows' | 'unix';

export interface ProjectConfig {
  id: string;
  name: string;
  path: string;
  pinnedVersions: Record<string, string>;
  createdAt: string;
  updatedAt: string;
}

export interface ActivationScript {
  platform: ScriptPlatform;
  content: string;
  path: string;
}

export interface ProjectActivation {
  projectId: string;
  scripts: ActivationScript[];
  warnings: string[];
  generatedAt: string;
}

export interface ProjectSuggestion {
  packageId: string;
  packageName: string;
  requestedVersion: string;
  resolvedVersion: string | null;
  latestVersion: string | null;
  source: string;
  reason: string;
}

export interface ProjectScanResult {
  path: string;
  name: string;
  suggestions: ProjectSuggestion[];
  detectedFiles: string[];
  notes: string[];
}

export interface CommandError {
  kind: string;
  message: string;
}
