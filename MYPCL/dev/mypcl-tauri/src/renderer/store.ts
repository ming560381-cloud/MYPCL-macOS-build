import { reactive } from 'vue';
import type {
  DeviceCodePrompt,
  GameLogEntry,
  InstallTaskProgress,
  JavaInstallation,
  LauncherAccount,
  LauncherConfig,
  LocalInstanceInfo,
  MultiplayerStatus,
  PortablePaths,
} from '@shared/types';
import { recordGameLaunch } from './achievements';

export type NavTab =
  | 'launch'
  | 'download'
  | 'multiplayer'
  | 'realms'
  | 'settings'
  | 'instance'
  | 'versions';

export type SettingsTab =
  | 'runtime'
  | 'memory'
  | 'appearance'
  | 'skin'
  | 'network'
  | 'update';

export interface ToastItem {
  id: number;
  type: 'info' | 'success' | 'warning' | 'error';
  text: string;
}

export type SeasonalEffect = 'none' | 'christmas' | 'spring';

function loadInitialSeasonalEffect(): SeasonalEffect {
  const saved = localStorage.getItem('mypcl_seasonal_effect');
  if (saved === 'none' || saved === 'christmas' || saved === 'spring') return saved;
  return localStorage.getItem('mypcl_snow_enabled') === 'false' ? 'none' : 'christmas';
}

const initialSeasonalEffect = loadInitialSeasonalEffect();

export const store = reactive({
  activeTab: 'launch' as NavTab,
  activeSettingsTab: 'runtime' as SettingsTab,
  editingInstanceId: '',
  ready: false,
  paths: null as PortablePaths | null,
  config: null as LauncherConfig | null,
  accounts: [] as LauncherAccount[],
  instances: [] as LocalInstanceInfo[],
  javas: [] as JavaInstallation[],
  platform: 'win32' as 'win32' | 'darwin' | 'linux',
  arch: 'x64',
  appVersion: '1.0.0',
  totalMemoryMb: 16384,
  gameRunning: false,
  launching: false,
  installProgress: null as InstallTaskProgress | null,
  mpStatus: {
    running: false,
    mode: 'idle',
    binaryInstalled: false,
    peers: [],
    logs: [],
  } as MultiplayerStatus,
  mpDownloadProgress: null as InstallTaskProgress | null,
  deviceCode: null as DeviceCodePrompt | null,
  gameLogs: [] as GameLogEntry[],
  showLogDrawer: false,
  seasonalEffect: initialSeasonalEffect as SeasonalEffect,
  snowEnabled: initialSeasonalEffect === 'christmas',
  offlineSkinDataUrl: '',
  offlineSkinRawDataUrl: '',
  offlineSkinModel: 'default' as 'default' | 'slim',
  toasts: [] as ToastItem[],
});

export function setSeasonalEffect(effect: SeasonalEffect): void {
  store.seasonalEffect = effect;
  store.snowEnabled = effect === 'christmas';
  localStorage.setItem('mypcl_seasonal_effect', effect);
  localStorage.setItem('mypcl_snow_enabled', effect === 'christmas' ? 'true' : 'false');
}

export function setSnowEnabled(enabled: boolean): void {
  setSeasonalEffect(enabled ? 'christmas' : 'none');
}

function renderSkinHeadDataUrl(skinDataUrl: string): Promise<string> {
  return new Promise((resolve) => {
    const img = new Image();
    img.onload = () => {
      try {
        const canvas = document.createElement('canvas');
        canvas.width = 64;
        canvas.height = 64;
        const ctx = canvas.getContext('2d');
        if (!ctx) {
          resolve('');
          return;
        }
        ctx.imageSmoothingEnabled = false;
        // Base face (8,8 -> 8x8)
        ctx.drawImage(img, 8, 8, 8, 8, 0, 0, 64, 64);
        // Hat/hair overlay layer (40,8 -> 8x8)
        if (img.width >= 64 && img.height >= 32) {
          ctx.drawImage(img, 40, 8, 8, 8, 0, 0, 64, 64);
        }
        resolve(canvas.toDataURL('image/png'));
      } catch {
        resolve('');
      }
    };
    img.onerror = () => resolve('');
    img.src = skinDataUrl;
  });
}

export async function refreshOfflineSkin(username?: string): Promise<void> {
  const target =
    username ||
    store.accounts.find((a) => a.id === store.config?.selectedAccountId && a.type === 'offline')
      ?.username ||
    store.accounts.find((a) => a.type === 'offline')?.username ||
    '';
  if (!target) {
    store.offlineSkinDataUrl = '';
    store.offlineSkinRawDataUrl = '';
    store.offlineSkinModel = 'default';
    return;
  }
  try {
    const info = await window.mypcl.skin.getOffline(target);
    store.offlineSkinModel = info.model === 'slim' ? 'slim' : 'default';
    if (info.exists && info.dataUrl) {
      store.offlineSkinRawDataUrl = info.dataUrl;
      store.offlineSkinDataUrl = await renderSkinHeadDataUrl(info.dataUrl);
    } else {
      store.offlineSkinRawDataUrl = '';
      store.offlineSkinDataUrl = '';
    }
  } catch {
    store.offlineSkinRawDataUrl = '';
    store.offlineSkinDataUrl = '';
  }
}

let toastSeed = 1;
export function notify(text: string, type: ToastItem['type'] = 'info'): void {
  const id = toastSeed++;
  store.toasts.push({ id, type, text });
  setTimeout(() => {
    const idx = store.toasts.findIndex((t) => t.id === id);
    if (idx >= 0) store.toasts.splice(idx, 1);
  }, 3600);
}

export function applyTheme(): void {
  const cfg = store.config;
  if (!cfg) return;
  const html = document.documentElement;
  const prefersDark = window.matchMedia?.('(prefers-color-scheme: dark)').matches;
  const isDark = cfg.themeMode === 'dark' || (cfg.themeMode === 'system' && prefersDark);
  html.classList.toggle('dark', isDark);
  html.setAttribute('data-accent', cfg.accentPreset || 'ice-blue');
  html.style.setProperty('--glass-opacity', String(cfg.glassOpacity ?? 0.88));
}

export async function updateConfig(patch: Partial<LauncherConfig>): Promise<void> {
  const updated = await window.mypcl.app.updateConfig(patch);
  store.config = updated;
  applyTheme();
}

export async function refreshInstances(): Promise<void> {
  store.instances = await window.mypcl.minecraft.listInstances();
  if (
    store.config &&
    (!store.config.selectedInstanceId ||
      !store.instances.some((i) => i.id === store.config!.selectedInstanceId))
  ) {
    const first = store.instances.find((i) => i.isValid)?.id ?? '';
    if (first !== store.config.selectedInstanceId) {
      await updateConfig({ selectedInstanceId: first });
    }
  }
}

export async function refreshAccounts(): Promise<void> {
  store.accounts = await window.mypcl.auth.listAccounts();
}

export async function bootstrapApp(): Promise<void> {
  const boot = await window.mypcl.app.getBootstrap();
  store.paths = boot.paths;
  store.config = boot.config;
  store.accounts = boot.accounts;
  store.platform = boot.platform;
  store.arch = boot.arch;
  store.appVersion = boot.appVersion;
  store.totalMemoryMb = boot.totalMemoryMb;
  applyTheme();

  await Promise.all([
    refreshInstances(),
    window.mypcl.minecraft.detectJava().then((j) => (store.javas = j)),
    window.mypcl.minecraft.isRunning().then((r) => (store.gameRunning = r)),
    window.mypcl.multiplayer.getStatus().then((s) => (store.mpStatus = s)),
  ]);

  window.mypcl.minecraft.onInstallProgress((p) => {
    store.installProgress = p;
    if (p.done) {
      if (p.error) notify(p.error, 'error');
      else {
        notify(p.stage, 'success');
        void refreshInstances();
      }
      setTimeout(() => {
        if (store.installProgress?.id === p.id) store.installProgress = null;
      }, 2800);
    }
  });
  window.mypcl.minecraft.onGameLog((entry) => {
    store.gameLogs.push(entry);
    if (store.gameLogs.length > 500) store.gameLogs.splice(0, store.gameLogs.length - 500);
  });
  window.mypcl.minecraft.onGameExit((code) => {
    store.gameRunning = false;
    notify(
      code === 0
        ? `游戏已退出（退出码 0）`
        : `游戏已退出（退出码 ${code ?? '未知'}），点击右上角 >_ 可查看日志`,
      code === 0 ? 'info' : 'warning'
    );
  });
  window.mypcl.multiplayer.onStatus((s) => (store.mpStatus = s));
  window.mypcl.multiplayer.onDownloadProgress((p) => {
    store.mpDownloadProgress = p;
    if (p.done) {
      if (p.error) notify(p.error, 'error');
      else notify(p.stage, 'success');
      setTimeout(() => {
        if (store.mpDownloadProgress?.id === p.id) store.mpDownloadProgress = null;
      }, 2400);
    }
  });
  window.mypcl.auth.onDeviceCode((dc) => (store.deviceCode = dc));
  await refreshOfflineSkin();

  store.ready = true;
}

export async function launchGame(opts: {
  instanceId?: string;
  realmId?: string;
  serverAddress?: string;
}, isRetryAfterJavaDownload = false): Promise<void> {
  const targetId = opts.instanceId || store.config?.selectedInstanceId;
  if (!targetId) {
    notify('请先在「下载」页安装或选择一个游戏版本。', 'warning');
    return;
  }
  store.launching = true;
  try {
    const res = await window.mypcl.minecraft.launch({
      instanceId: targetId,
      realmId: opts.realmId,
      serverAddress: opts.serverAddress,
    });
    if (!res.ok) {
      if (res.missingJavaMajor && !isRetryAfterJavaDownload) {
        notify(`检测到缺失 Java ${res.missingJavaMajor}，正在自动下载便携版并重试启动...`, 'info');
        try {
          await window.mypcl.minecraft.downloadJava(res.missingJavaMajor);
          store.javas = await window.mypcl.minecraft.detectJava();
          store.launching = false;
          await launchGame(opts, true);
          return;
        } catch (dlErr: any) {
          notify(
            typeof dlErr === 'string'
              ? dlErr
              : dlErr?.message || `自动下载 Java ${res.missingJavaMajor} 失败`,
            'error'
          );
          return;
        }
      }
      notify(res.error || '启动失败', 'error');
    } else {
      store.gameRunning = true;
      recordGameLaunch(
        store.snowEnabled,
        document.documentElement.classList.contains('dark')
      );
      notify(`正在启动 ${targetId}...`, 'success');
    }
  } finally {
    store.launching = false;
  }
}

export function getActiveAccount() {
  if (!store.accounts.length) return null;
  const sel = store.config?.selectedAccountId;
  return store.accounts.find((a) => a.id === sel) ?? store.accounts[0];
}

export function getSelectedInstance() {
  if (!store.instances.length) return null;
  const sel = store.config?.selectedInstanceId;
  return store.instances.find((i) => i.id === sel) ?? store.instances[0];
}
