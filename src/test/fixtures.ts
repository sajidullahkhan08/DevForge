import type {
  AppConfig,
  DashboardSummary,
  DiscoveryResult,
  EnvBackupInfo,
  EnvPreview,
  Installation,
  InstallationPlan,
  InstallProgressEvent,
  InstalledPackageView,
  PackageDefinition,
  PlanStep,
  ProjectActivation,
  ProjectConfig,
  ProjectScanResult,
  QueueItemInfo,
  QueueSnapshot,
  SearchResponse,
  SystemHealth,
  VerificationRun,
} from '@/lib/types';

export const NOW = '2026-01-15T10:00:00.000Z';

export function makePackage(overrides: Partial<PackageDefinition> = {}): PackageDefinition {
  return {
    id: 'ripgrep',
    name: 'ripgrep',
    description: 'Fast recursive regex search tool',
    category: 'developerTool',
    icon: null,
    homepage: 'https://github.com/BurntSushi/ripgrep',
    license: 'MIT',
    versions: [
      {
        version: '16.0.0',
        isDefault: true,
        releaseDate: '2026-01-01',
        sizeBytes: 1_500_000,
        assets: [{ os: 'windows', arch: 'x64', url: 'https://example.com/ripgrep.zip' }],
      },
    ],
    dependencies: [],
    detection: { commands: ['rg --version'], paths: [], registryKeys: [], services: [] },
    environment: null,
    verification: {
      commands: [{ command: 'rg', args: ['--version'], timeoutMs: 5000 }],
      files: [],
      registryKeys: [],
      services: [],
    },
    installationMethod: 'archive',
    tags: ['search', 'cli'],
    platforms: ['windows', 'macos', 'linux'],
    architectures: ['x64', 'arm64'],
    requiresAdmin: false,
    requiresRestart: false,
    wingetId: null,
    installerArgs: [],
    aliases: ['rg'],
    bundled: true,
    ...overrides,
  };
}

export function makeResult(pkg: PackageDefinition = makePackage()): DiscoveryResult {
  return {
    package: pkg,
    score: 1,
    matchTier: 'exact',
    sources: [{ sourceType: 'catalogue', url: null, lastUpdated: null }],
    versions: pkg.versions.map((version) => ({
      version: version.version,
      isDefault: version.isDefault,
      source: 'catalogue',
      downloadUrl: version.downloadUrl ?? null,
      sizeBytes: version.sizeBytes ?? null,
      releaseDate: version.releaseDate ?? null,
    })),
  };
}

export function makeSearchResponse(packages: PackageDefinition[] = [makePackage()]): SearchResponse {
  return {
    query: '',
    results: packages.map(makeResult),
    total: packages.length,
    tookMs: 4,
    cached: false,
  };
}

export function makeStep(overrides: Partial<PlanStep> = {}): PlanStep {
  return {
    order: 1,
    packageId: 'ripgrep',
    name: 'ripgrep',
    version: '16.0.0',
    action: 'install',
    method: 'archive',
    isDependency: false,
    dependencyKind: null,
    reason: null,
    requiresAdmin: false,
    requiresRestart: false,
    estimatedSizeBytes: 1_500_000,
    environmentChanges: ['Add C:\\tools\\ripgrep\\16.0.0 to PATH'],
    verificationChecks: ['rg --version'],
    warnings: [],
    alreadyInstalledVersion: null,
    ...overrides,
  };
}

export function makePlan(overrides: Partial<InstallationPlan> = {}): InstallationPlan {
  return {
    id: 'plan-1',
    createdAt: NOW,
    requests: [{ packageId: 'ripgrep', version: null }],
    steps: [makeStep()],
    warnings: [],
    errors: [],
    diskFreeBytes: 100_000_000_000,
    totalEstimatedSizeBytes: 1_500_000,
    requiresAdmin: false,
    requiresRestart: false,
    ...overrides,
  };
}

export function makeInstallation(overrides: Partial<Installation> = {}): Installation {
  return {
    id: 'inst-1',
    packageId: 'ripgrep',
    version: '16.0.0',
    method: 'archive',
    source: 'catalogue',
    installDir: 'C:\\DevForge\\tools\\ripgrep\\16.0.0',
    detectedVersion: '16.0.0',
    availableVersion: null,
    verificationStatus: 'verified',
    envStatus: 'applied',
    isActive: true,
    installedAt: NOW,
    updatedAt: NOW,
    ...overrides,
  };
}

export function makeInstalledView(overrides: Partial<InstalledPackageView> = {}): InstalledPackageView {
  return {
    installation: makeInstallation(),
    name: 'ripgrep',
    description: 'Fast recursive regex search tool',
    category: 'Developer Tool',
    latestVersion: '16.0.0',
    updateAvailable: false,
    detection: null,
    ...overrides,
  };
}

export function makeQueueItem(overrides: Partial<QueueItemInfo> = {}): QueueItemInfo {
  return {
    id: 'item-1',
    packageId: 'ripgrep',
    version: '16.0.0',
    state: 'pending',
    position: 0,
    planId: 'plan-1',
    isDependency: false,
    error: null,
    attempts: 0,
    createdAt: NOW,
    updatedAt: NOW,
    ...overrides,
  };
}

export function makeSnapshot(overrides: Partial<QueueSnapshot> = {}): QueueSnapshot {
  return {
    items: [],
    paused: false,
    runningItemId: null,
    ...overrides,
  };
}

export function makeProgressEvent(
  overrides: Partial<InstallProgressEvent> = {},
): InstallProgressEvent {
  return {
    itemId: 'item-1',
    packageId: 'ripgrep',
    version: '16.0.0',
    state: { state: 'downloading', progress: 40 },
    progress: 40,
    message: 'Downloading archive',
    downloadedBytes: 600_000,
    totalBytes: 1_500_000,
    timestamp: NOW,
    ...overrides,
  };
}

export function makeConfig(overrides: Partial<AppConfig> = {}): AppConfig {
  return {
    theme: 'dark',
    startupPage: 'dashboard',
    installDir: 'C:\\DevForge\\tools',
    installScope: 'user',
    defaultMethod: 'auto',
    downloadDir: 'C:\\DevForge\\downloads',
    concurrentDownloads: 3,
    autoVerify: true,
    confirmInstall: true,
    envScope: 'user',
    pathStrategy: 'append',
    backupBeforeChange: true,
    notifyOnComplete: true,
    notifyOnFailure: true,
    notifyOnUpdates: true,
    checkUpstreamUpdates: true,
    proxyUrl: '',
    ...overrides,
  };
}

export function makeHealth(overrides: Partial<SystemHealth> = {}): SystemHealth {
  return {
    os: 'Windows',
    osVersion: '11 Pro',
    arch: 'x64',
    isAdmin: true,
    dataDir: 'C:\\Users\\me\\AppData\\Roaming\\DevForge',
    installDir: 'C:\\DevForge\\tools',
    dbPath: 'C:\\Users\\me\\AppData\\Roaming\\DevForge\\devforge.db',
    cataloguePackages: 19,
    catalogueProfiles: 9,
    ...overrides,
  };
}

export function makeDashboard(overrides: Partial<DashboardSummary> = {}): DashboardSummary {
  return {
    installedCount: 0,
    verifiedCount: 0,
    updatesAvailable: 0,
    queuePending: 0,
    queueRunning: 0,
    queueFailed: 0,
    recentActivities: [],
    recentInstalls: [],
    updates: [],
    system: makeHealth(),
    ...overrides,
  };
}

export function makeEnvPreview(overrides: Partial<EnvPreview> = {}): EnvPreview {
  return { changes: [], outcome: 'noChanges', ...overrides };
}

export function makeEnvBackup(overrides: Partial<EnvBackupInfo> = {}): EnvBackupInfo {
  return {
    id: 'abcdef1234567890',
    scope: 'user',
    createdAt: NOW,
    description: 'Before adding PATH entry',
    ...overrides,
  };
}

export function makeProject(overrides: Partial<ProjectConfig> = {}): ProjectConfig {
  return {
    id: 'proj-1',
    name: 'demo-app',
    path: 'C:\\dev\\demo-app',
    pinnedVersions: { ripgrep: '16.0.0' },
    createdAt: NOW,
    updatedAt: NOW,
    ...overrides,
  };
}

export function makeProjectScan(overrides: Partial<ProjectScanResult> = {}): ProjectScanResult {
  return {
    path: 'C:\\dev\\new-app',
    name: 'new-app',
    detectedFiles: ['.nvmrc', 'Cargo.toml'],
    suggestions: [
      {
        packageId: 'nodejs',
        packageName: 'Node.js',
        requestedVersion: '26',
        resolvedVersion: '26.15.1',
        latestVersion: '26.15.1',
        source: '.nvmrc',
        reason: 'Node.js version requested in .nvmrc',
      },
      {
        packageId: 'rust',
        packageName: 'Rust (rustup)',
        requestedVersion: '',
        resolvedVersion: '1.29.3',
        latestVersion: '1.29.3',
        source: 'Cargo.toml',
        reason: 'Rust (rustup) detected via Cargo.toml',
      },
    ],
    notes: [],
    ...overrides,
  };
}

export function makeProjectActivation(
  overrides: Partial<ProjectActivation> = {},
): ProjectActivation {
  return {
    projectId: 'proj-1',
    generatedAt: NOW,
    warnings: [],
    scripts: [
      {
        platform: 'windows',
        path: 'C:\\dev\\demo-app\\.devforge\\activate.ps1',
        content:
          "# DevForge Activation Script\n$DevForgeEntries = @(\n    'C:\\DevForge\\tools\\ripgrep\\16.0.0'\n)\n$env:PATH = \"$DevForgeEntry;$env:PATH\"\n",
      },
      {
        platform: 'unix',
        path: 'C:\\dev\\demo-app\\.devforge\\activate.sh',
        content:
          "#!/usr/bin/env bash\n# DevForge Activation Script\nexport PATH='/c/DevForge/tools/ripgrep/16.0.0':$PATH\n",
      },
    ],
    ...overrides,
  };
}

export function makeVerificationRun(overrides: Partial<VerificationRun> = {}): VerificationRun {
  return {
    id: 'verify-1',
    packageId: 'ripgrep',
    runAt: NOW,
    outcome: 'verified',
    checks: [
      {
        checkType: 'command',
        name: 'rg --version',
        passed: true,
        evidence: 'ripgrep 16.0.0',
        error: null,
        durationMs: 12,
      },
    ],
    ...overrides,
  };
}
