export type ThemeMode = 'light' | 'dark' | 'system';

export type AccentPreset =
  | 'ice-blue'
  | 'cyan'
  | 'emerald'
  | 'indigo'
  | 'coral'
  | 'amber'
  | 'holo'
  | 'gold'
  | 'enchant'
  | 'diamond'
  | 'corona'
  | 'abyss'
  | 'genesis';

export type DownloadMirror = 'bmclapi' | 'official';

export type AccountType = 'microsoft' | 'offline';

export interface LauncherAccount {
  id: string;
  type: AccountType;
  username: string;
  uuid: string;
  expiresAt?: string;
  hasRefreshToken?: boolean;
  hasToken?: boolean;
}

export interface SavedGameDir {
  name: string;
  path: string;
}

export interface LauncherConfig {
  gameDir: string;
  savedGameDirs?: SavedGameDir[];
  javaPath: string;
  minMemoryMb: number;
  maxMemoryMb: number;
  memoryMode?: 'auto' | 'custom';
  memoryOptimize?: boolean;
  windowWidth: number;
  windowHeight: number;
  fullscreen: boolean;
  downloadMirror: DownloadMirror;
  themeMode: ThemeMode;
  accentPreset: AccentPreset;
  glassOpacity: number; // 0.65 - 1.0
  selectedInstanceId: string;
  selectedAccountId: string;
  msClientId: string;
  preferredRealmsInstanceId: string;
  easytierRelays: string[];
  jvmArgs: string;
  closeBehavior: 'hide' | 'exit';
}

export interface PortablePaths {
  baseDir: string;
  minecraftDir: string;
  dataDir: string;
  configFile: string;
  accountsFile: string;
  logsDir: string;
  easytierDir: string;
}

export interface LocalInstanceInfo {
  id: string; // folder name under versions/
  name: string;
  minecraftVersion: string;
  loaderType: 'vanilla' | 'fabric' | 'neoforge' | 'forge' | 'optifine' | 'quilt' | 'unknown';
  loaderVersion?: string;
  versionDir: string;
  gameDir: string;
  lastPlayed?: string;
  releaseTime?: string;
  isValid: boolean;
}

export interface JavaInstallation {
  path: string;
  version: string;
  major: number;
  arch?: string;
}

export interface RemoteVersionItem {
  id: string;
  type: 'release' | 'snapshot' | 'old_beta' | 'old_alpha';
  releaseTime: string;
}

export interface InstallTaskProgress {
  id: string;
  stage: string;
  progress: number; // 0..100
  detail?: string;
  done?: boolean;
  error?: string;
}

export interface ModrinthProjectHit {
  projectId: string;
  slug: string;
  title: string;
  description: string;
  author: string;
  iconUrl?: string;
  downloads: number;
  categories: string[];
  versions: string[];
  dateModified?: string;
  projectType?: string;
}

export interface ModrinthProjectVersion {
  id: string;
  name: string;
  versionNumber: string;
  versionType: string;
  gameVersions: string[];
  loaders: string[];
  datePublished: string;
  downloads: number;
  fileName: string;
  fileUrl: string;
  fileSize: number;
}

export interface LocalModInfo {
  fileName: string;
  filePath: string;
  enabled: boolean;
  sizeBytes: number;
  modifiedAt: string;
}

export type RealmState = 'OPEN' | 'CLOSED' | 'UNINITIALIZED' | 'UNKNOWN';

export interface RealmServerInfo {
  id: number;
  name: string;
  cleanName: string;
  motd: string;
  cleanMotd: string;
  owner: string;
  ownerUuid: string;
  state: RealmState;
  expired: boolean;
  daysLeft: number;
  onlinePlayers: string[];
  maxPlayers: number;
  worldType: string;
  minigameName?: string;
  activeVersion?: string;
  canJoin: boolean;
}

export type RealmsQueryStatus =
  | 'success'
  | 'token_expired'
  | 'forbidden'
  | 'service_unavailable'
  | 'network_error';

export interface RealmsQueryResult {
  status: RealmsQueryStatus;
  servers: RealmServerInfo[];
  errorMessage?: string;
  realmsErrorCode?: number;
}

export interface RoomTicketPayload {
  v: 1;
  n: string; // network name
  s: string; // network secret
  p: number; // host MC LAN port
  r?: string; // optional primary relay url
}

export interface MultiplayerPeer {
  ipv4: string;
  hostname: string;
  cost: string;
  latencyMs: number | null;
  tunnelProto: string;
  isSelf: boolean;
}

export interface MultiplayerStatus {
  running: boolean;
  mode: 'idle' | 'host' | 'guest';
  binaryInstalled: boolean;
  binaryVersion?: string;
  roomCode?: string;
  lanPort?: number;
  localForwardPort?: number;
  localJoinAddress?: string;
  peers: MultiplayerPeer[];
  lastError?: string;
  logs: string[];
}

export interface DeviceCodePrompt {
  userCode: string;
  verificationUri: string;
  message: string;
  expiresIn: number;
}

export interface GameLogEntry {
  time: string;
  stream: 'stdout' | 'stderr' | 'system';
  text: string;
}

export interface AppBootstrapState {
  paths: PortablePaths;
  config: LauncherConfig;
  accounts: LauncherAccount[];
  platform: 'win32' | 'darwin' | 'linux';
  arch: string;
  appVersion: string;
  totalMemoryMb: number;
}

export interface LaunchRequest {
  instanceId: string;
  realmId?: string;
  serverAddress?: string;
}

export interface InstanceMeta {
  icon?: string;
  category?: string;
  description?: string;
  favorite?: boolean;
  isolation?: 'follow' | 'on' | 'off';
  windowTitle?: string;
  customInfo?: string;
  javaPath?: string;
  memoryMode?: 'global' | 'auto' | 'custom';
  customMemoryMb?: number;
  memoryOptimize?: 'follow' | 'on' | 'off';
}

export interface SystemMemoryInfo {
  totalMb: number;
  usedMb: number;
  availableMb: number;
}

export interface ImportModpackResult {
  instanceName: string;
  format: 'mrpack' | 'curseforge' | 'direct';
  downloadedFiles: number;
  note?: string;
  instance?: LocalInstanceInfo;
}

export interface OfflineSkinInfo {
  exists: boolean;
  username: string;
  model: 'default' | 'slim';
  dataUrl?: string;
  filePath?: string;
}

export interface SkinSetupResult {
  instanceId: string;
  cslFileName?: string;
  syncedSkinPath?: string;
  message: string;
}

export interface MyPclApi {
  window: {
    minimize: () => Promise<void>;
    toggleMaximize: () => Promise<void>;
    close: () => Promise<void>;
    isMaximized: () => Promise<boolean>;
    openExternal: (url: string) => Promise<void>;
    openPath: (targetPath: string) => Promise<void>;
    pickDirectory: (defaultPath?: string) => Promise<string | null>;
    pickFile: (filters?: { name: string; extensions: string[] }[]) => Promise<string | null>;
    copyText: (text: string) => Promise<void>;
  };
  app: {
    getBootstrap: () => Promise<AppBootstrapState>;
    updateConfig: (patch: Partial<LauncherConfig>) => Promise<LauncherConfig>;
  };
  auth: {
    listAccounts: () => Promise<LauncherAccount[]>;
    addOffline: (username: string) => Promise<LauncherAccount>;
    removeAccount: (accountId: string) => Promise<LauncherAccount[]>;
    selectAccount: (accountId: string) => Promise<LauncherConfig>;
    importAccessToken: (rawToken: string) => Promise<LauncherAccount>;
    importFromRunningGame: () => Promise<LauncherAccount>;
    startMicrosoftDeviceLogin: () => Promise<LauncherAccount>;
    cancelMicrosoftLogin: () => Promise<void>;
    onDeviceCode: (cb: (prompt: DeviceCodePrompt) => void) => () => void;
  };
  minecraft: {
    listInstances: () => Promise<LocalInstanceInfo[]>;
    detectJava: () => Promise<JavaInstallation[]>;
    downloadJava: (major: number) => Promise<JavaInstallation>;
    listRemoteVersions: (includeSnapshots?: boolean) => Promise<RemoteVersionItem[]>;
    listFabricLoaders: (mcVersion: string) => Promise<string[]>;
    listNeoForgeLoaders: (mcVersion: string) => Promise<string[]>;
    listForgeLoaders: (mcVersion: string) => Promise<string[]>;
    installVersion: (opts: {
      mcVersion: string;
      loaderType: 'vanilla' | 'fabric' | 'neoforge' | 'forge';
      loaderVersion?: string;
      customName?: string;
    }) => Promise<LocalInstanceInfo>;
    importModpack: (archivePath: string, customName?: string) => Promise<ImportModpackResult>;
    launch: (req: LaunchRequest) => Promise<{ ok: boolean; pid?: number; error?: string; missingJavaMajor?: number }>;
    isRunning: () => Promise<boolean>;
    getInstanceMeta: (instanceId: string) => Promise<InstanceMeta>;
    saveInstanceMeta: (instanceId: string, meta: InstanceMeta) => Promise<InstanceMeta>;
    renameInstance: (instanceId: string, newName: string) => Promise<LocalInstanceInfo>;
    deleteInstance: (instanceId: string) => Promise<void>;
    getOfficialGameDir: () => Promise<string | null>;
    getMemoryInfo: () => Promise<SystemMemoryInfo>;
    ensureInstanceSubdir: (instanceId: string, subdir: string) => Promise<string>;
    onInstallProgress: (cb: (p: InstallTaskProgress) => void) => () => void;
    onGameLog: (cb: (entry: GameLogEntry) => void) => () => void;
    onGameExit: (cb: (code: number | null) => void) => () => void;
  };
  mods: {
    searchModrinth: (opts: {
      query: string;
      mcVersion?: string;
      loader?: string;
      projectType?: 'mod' | 'modpack' | 'datapack' | 'resourcepack' | 'shader';
      category?: string;
      offset?: number;
      limit?: number;
    }) => Promise<{ hits: ModrinthProjectHit[]; totalHits: number }>;
    listProjectVersions: (opts: {
      projectId: string;
      mcVersion?: string;
      loader?: string;
    }) => Promise<ModrinthProjectVersion[]>;
    downloadResourceFile: (opts: {
      projectType: 'mod' | 'modpack' | 'datapack' | 'resourcepack' | 'shader';
      fileUrl: string;
      fileName: string;
      instanceId?: string;
    }) => Promise<{ savedPath: string; fileName: string }>;
    installModrinthMod: (opts: {
      projectId: string;
      instanceId: string;
      mcVersion: string;
      loader?: string;
    }) => Promise<{ fileName: string }>;
    listLocalMods: (instanceId: string) => Promise<LocalModInfo[]>;
    toggleLocalMod: (instanceId: string, fileName: string) => Promise<LocalModInfo[]>;
    deleteLocalMod: (instanceId: string, fileName: string) => Promise<LocalModInfo[]>;
  };
  skin: {
    getOffline: (username: string) => Promise<OfflineSkinInfo>;
    setOffline: (username: string, sourcePath: string, model: 'default' | 'slim') => Promise<OfflineSkinInfo>;
    setModel: (username: string, model: 'default' | 'slim') => Promise<OfflineSkinInfo>;
    clearOffline: (username: string) => Promise<OfflineSkinInfo>;
    getLibraryDir: () => Promise<string>;
    listLibrary: (username: string) => Promise<Array<{
      id: string;
      name: string;
      filePath: string;
      dataUrl: string;
      sizeBytes: number;
      active: boolean;
    }>>;
    importToLibrary: (username: string, sourcePaths: string[]) => Promise<Array<{
      id: string;
      name: string;
      filePath: string;
      dataUrl: string;
      sizeBytes: number;
      active: boolean;
    }>>;
    deleteFromLibrary: (username: string, filePath: string) => Promise<Array<{
      id: string;
      name: string;
      filePath: string;
      dataUrl: string;
      sizeBytes: number;
      active: boolean;
    }>>;
    setupCustomSkinLoader: (opts: {
      instanceId: string;
      mcVersion: string;
      loader: string;
      username: string;
    }) => Promise<SkinSetupResult>;
  };
  realms: {
    listWorlds: () => Promise<RealmsQueryResult>;
    resolveTargetVersion: (realmActiveVersion?: string) => Promise<string>;
  };
  multiplayer: {
    getStatus: () => Promise<MultiplayerStatus>;
    detectLanPort: () => Promise<{ port: number; motd?: string | null; source: string } | null>;
    downloadEasyTier: () => Promise<MultiplayerStatus>;
    hostRoom: (opts: { lanPort: number; relayUrl?: string }) => Promise<MultiplayerStatus>;
    joinRoom: (opts: { roomCode: string; localPort?: number }) => Promise<MultiplayerStatus>;
    stop: () => Promise<MultiplayerStatus>;
    onStatus: (cb: (status: MultiplayerStatus) => void) => () => void;
    onDownloadProgress: (cb: (p: InstallTaskProgress) => void) => () => void;
  };
}
