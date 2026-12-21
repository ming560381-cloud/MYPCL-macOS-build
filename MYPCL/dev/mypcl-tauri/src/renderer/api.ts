import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { writeText } from '@tauri-apps/plugin-clipboard-manager';
import { open } from '@tauri-apps/plugin-dialog';
import { openUrl } from '@tauri-apps/plugin-opener';
import type {
  AppBootstrapState,
  DeviceCodePrompt,
  GameLogEntry,
  ImportModpackResult,
  InstallTaskProgress,
  InstanceMeta,
  JavaInstallation,
  LauncherAccount,
  LauncherConfig,
  LocalInstanceInfo,
  LocalModInfo,
  ModrinthProjectHit,
  ModrinthProjectVersion,
  MultiplayerStatus,
  MyPclApi,
  OfflineSkinInfo,
  RealmsQueryResult,
  RemoteVersionItem,
  SkinSetupResult,
  SystemMemoryInfo,
} from '@shared/types';

function subscribe<T>(event: string, cb: (payload: T) => void): () => void {
  let unlisten: UnlistenFn | null = null;
  let disposed = false;
  void listen<T>(event, (e) => cb(e.payload)).then((fn) => {
    if (disposed) {
      fn();
    } else {
      unlisten = fn;
    }
  });
  return () => {
    disposed = true;
    unlisten?.();
  };
}

export function createTauriApi(): MyPclApi {
  const win = getCurrentWindow();

  return {
    window: {
      minimize: () => win.minimize(),
      toggleMaximize: () => win.toggleMaximize(),
      close: () => win.close(),
      isMaximized: () => win.isMaximized(),
      openExternal: (url: string) => openUrl(url),
      openPath: (targetPath: string) => invoke<void>('app_open_path', { targetPath }),
      pickDirectory: async (defaultPath?: string) => {
        const res = await open({
          directory: true,
          multiple: false,
          defaultPath,
        });
        return typeof res === 'string' ? res : null;
      },
      pickFile: async (filters?: { name: string; extensions: string[] }[]) => {
        const res = await open({
          directory: false,
          multiple: false,
          filters,
        });
        return typeof res === 'string' ? res : null;
      },
      copyText: (text: string) => writeText(text),
    },
    app: {
      getBootstrap: () => invoke<AppBootstrapState>('app_get_bootstrap'),
      updateConfig: (patch: Partial<LauncherConfig>) =>
        invoke<LauncherConfig>('app_update_config', { patch }),
    },
    auth: {
      listAccounts: () => invoke<LauncherAccount[]>('auth_list_accounts'),
      addOffline: (username: string) =>
        invoke<LauncherAccount>('auth_add_offline', { username }),
      removeAccount: (accountId: string) =>
        invoke<LauncherAccount[]>('auth_remove_account', { accountId }),
      selectAccount: (accountId: string) =>
        invoke<LauncherConfig>('auth_select_account', { accountId }),
      importAccessToken: (rawToken: string) =>
        invoke<LauncherAccount>('auth_import_access_token', { rawToken }),
      importFromRunningGame: () =>
        invoke<LauncherAccount>('auth_import_from_running_game'),
      startMicrosoftDeviceLogin: () =>
        invoke<LauncherAccount>('auth_start_microsoft_device_login'),
      cancelMicrosoftLogin: () => invoke<void>('auth_cancel_microsoft_login'),
      onDeviceCode: (cb: (prompt: DeviceCodePrompt) => void) =>
        subscribe<DeviceCodePrompt>('auth:deviceCode', cb),
    },
    minecraft: {
      listInstances: () => invoke<LocalInstanceInfo[]>('mc_list_instances'),
      detectJava: () => invoke<JavaInstallation[]>('mc_detect_java'),
      downloadJava: (major: number) =>
        invoke<JavaInstallation>('mc_download_java', { major }),
      listRemoteVersions: (includeSnapshots?: boolean) =>
        invoke<RemoteVersionItem[]>('mc_list_remote_versions', {
          includeSnapshots: Boolean(includeSnapshots),
        }),
      listFabricLoaders: (mcVersion: string) =>
        invoke<string[]>('mc_list_fabric_loaders', { mcVersion }),
      listNeoForgeLoaders: (mcVersion: string) =>
        invoke<string[]>('mc_list_neoforge_loaders', { mcVersion }),
      listForgeLoaders: (mcVersion: string) =>
        invoke<string[]>('mc_list_forge_loaders', { mcVersion }),
      installVersion: (opts) =>
        invoke<LocalInstanceInfo>('mc_install_version', { opts }),
      importModpack: (archivePath: string, customName?: string) =>
        invoke<ImportModpackResult>('mc_import_modpack', { archivePath, customName }),
      launch: (req) =>
        invoke<{ ok: boolean; pid?: number; error?: string; missingJavaMajor?: number }>('mc_launch', { req }),
      isRunning: () => invoke<boolean>('mc_is_running'),
      getInstanceMeta: (instanceId: string) =>
        invoke<InstanceMeta>('mc_get_instance_meta', { instanceId }),
      saveInstanceMeta: (instanceId: string, meta: InstanceMeta) =>
        invoke<InstanceMeta>('mc_save_instance_meta', { instanceId, meta }),
      renameInstance: (instanceId: string, newName: string) =>
        invoke<LocalInstanceInfo>('mc_rename_instance', { instanceId, newName }),
      deleteInstance: (instanceId: string) =>
        invoke<void>('mc_delete_instance', { instanceId }),
      getOfficialGameDir: () => invoke<string | null>('mc_get_official_game_dir'),
      getMemoryInfo: () => invoke<SystemMemoryInfo>('mc_get_memory_info'),
      ensureInstanceSubdir: (instanceId: string, subdir: string) =>
        invoke<string>('mc_ensure_instance_subdir', { instanceId, subdir }),
      onInstallProgress: (cb: (p: InstallTaskProgress) => void) =>
        subscribe<InstallTaskProgress>('mc:installProgress', cb),
      onGameLog: (cb: (entry: GameLogEntry) => void) =>
        subscribe<GameLogEntry>('mc:gameLog', cb),
      onGameExit: (cb: (code: number | null) => void) =>
        subscribe<number | null>('mc:gameExit', cb),
    },
    mods: {
      searchModrinth: (opts) =>
        invoke<{ hits: ModrinthProjectHit[]; totalHits: number }>(
          'mods_search_modrinth',
          { opts }
        ),
      listProjectVersions: (opts) =>
        invoke<ModrinthProjectVersion[]>('mods_list_project_versions', { opts }),
      downloadResourceFile: (opts) =>
        invoke<{ savedPath: string; fileName: string }>(
          'mods_download_resource_file',
          { opts }
        ),
      installModrinthMod: (opts) =>
        invoke<{ fileName: string }>('mods_install_modrinth_mod', { opts }),
      listLocalMods: (instanceId: string) =>
        invoke<LocalModInfo[]>('mods_list_local', { instanceId }),
      toggleLocalMod: (instanceId: string, fileName: string) =>
        invoke<LocalModInfo[]>('mods_toggle_local', { instanceId, fileName }),
      deleteLocalMod: (instanceId: string, fileName: string) =>
        invoke<LocalModInfo[]>('mods_delete_local', { instanceId, fileName }),
    },
    skin: {
      getOffline: (username: string) =>
        invoke<OfflineSkinInfo>('skin_get_offline', { username }),
      setOffline: (username: string, sourcePath: string, model: 'default' | 'slim') =>
        invoke<OfflineSkinInfo>('skin_set_offline', { username, sourcePath, model }),
      setModel: (username: string, model: 'default' | 'slim') =>
        invoke<OfflineSkinInfo>('skin_set_model', { username, model }),
      clearOffline: (username: string) =>
        invoke<OfflineSkinInfo>('skin_clear_offline', { username }),
      getLibraryDir: () => invoke<string>('skin_get_library_dir'),
      listLibrary: (username: string) =>
        invoke<Array<{
          id: string;
          name: string;
          filePath: string;
          dataUrl: string;
          sizeBytes: number;
          active: boolean;
        }>>('skin_list_library', { username }),
      importToLibrary: (username: string, sourcePaths: string[]) =>
        invoke<Array<{
          id: string;
          name: string;
          filePath: string;
          dataUrl: string;
          sizeBytes: number;
          active: boolean;
        }>>('skin_import_to_library', { username, sourcePaths }),
      deleteFromLibrary: (username: string, filePath: string) =>
        invoke<Array<{
          id: string;
          name: string;
          filePath: string;
          dataUrl: string;
          sizeBytes: number;
          active: boolean;
        }>>('skin_delete_from_library', { username, filePath }),
      setupCustomSkinLoader: (opts) =>
        invoke<SkinSetupResult>('skin_setup_csl', {
          instanceId: opts.instanceId,
          mcVersion: opts.mcVersion,
          loader: opts.loader,
          username: opts.username,
        }),
    },
    realms: {
      listWorlds: () => invoke<RealmsQueryResult>('realms_list_worlds'),
      resolveTargetVersion: (realmActiveVersion?: string) =>
        invoke<string>('realms_resolve_target_version', { realmActiveVersion }),
    },
    multiplayer: {
      getStatus: () => invoke<MultiplayerStatus>('mp_get_status'),
      detectLanPort: () =>
        invoke<{ port: number; motd?: string | null; source: string } | null>('mp_detect_lan_port'),
      downloadEasyTier: () => invoke<MultiplayerStatus>('mp_download_easytier'),
      hostRoom: (opts) => invoke<MultiplayerStatus>('mp_host_room', { opts }),
      joinRoom: (opts) => invoke<MultiplayerStatus>('mp_join_room', { opts }),
      stop: () => invoke<MultiplayerStatus>('mp_stop'),
      onStatus: (cb: (status: MultiplayerStatus) => void) =>
        subscribe<MultiplayerStatus>('mp:status', cb),
      onDownloadProgress: (cb: (p: InstallTaskProgress) => void) =>
        subscribe<InstallTaskProgress>('mp:downloadProgress', cb),
    },
  };
}

export function installTauriApi(): void {
  if (!window.mypcl) {
    window.mypcl = createTauriApi();
  }
}
