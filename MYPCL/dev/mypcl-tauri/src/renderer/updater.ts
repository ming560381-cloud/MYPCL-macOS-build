import { reactive } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { check, type Update } from '@tauri-apps/plugin-updater';
import { relaunch } from '@tauri-apps/plugin-process';
import { notify } from './store';

interface PortableUpdateCheckResult {
  isPortable: boolean;
  available: boolean;
  version: string;
  date: string;
  body: string;
  url: string;
  signature: string;
}

export const updateState = reactive({
  checking: false,
  available: false,
  version: '',
  date: '',
  body: '',
  downloading: false,
  progress: 0,
  statusText: '',
  error: '',
  showModal: false,
});

let pendingUpdate: Update | null = null;
let pendingPortable: PortableUpdateCheckResult | null = null;

export async function checkForUpdates(silent = false): Promise<void> {
  if (updateState.checking || updateState.downloading) return;
  updateState.checking = true;
  updateState.error = '';
  if (!silent) {
    updateState.statusText = '正在检查更新...';
  }

  try {
    // Windows portable single-file MYPCL.exe checks latest-windows.json & updates in-place
    // so accounts/skins/.minecraft next to the exe are never orphaned.
    let portableCheck: PortableUpdateCheckResult | null = null;
    try {
      portableCheck = await invoke<PortableUpdateCheckResult>('app_check_portable_update');
    } catch (e: any) {
      const msg = typeof e === 'string' ? e : e?.message || '检查更新失败';
      // If command explicitly ran on Windows portable mode and errored, don't fall back to NSIS.
      if (navigator.userAgent.toLowerCase().includes('windows')) {
        throw new Error(msg);
      }
    }

    if (portableCheck?.isPortable) {
      pendingUpdate = null;
      if (portableCheck.available) {
        pendingPortable = portableCheck;
        updateState.available = true;
        updateState.version = portableCheck.version;
        updateState.date = portableCheck.date || '';
        updateState.body = portableCheck.body || '';
        updateState.statusText = `发现新版本 v${portableCheck.version}（原地更新，保留全部本地数据）`;
        updateState.showModal = true;
      } else {
        pendingPortable = null;
        updateState.available = false;
        updateState.version = '';
        updateState.statusText = '当前已是最新版本';
        if (!silent) {
          notify('当前已是最新版本！', 'success');
        }
      }
      return;
    }

    // macOS / NSIS-installed Windows uses standard Tauri signed updater
    pendingPortable = null;
    const update = await check();
    if (update) {
      pendingUpdate = update;
      updateState.available = true;
      updateState.version = update.version;
      updateState.date = update.date || '';
      updateState.body = update.body || '';
      updateState.statusText = `发现新版本 v${update.version}`;
      updateState.showModal = true;
    } else {
      pendingUpdate = null;
      updateState.available = false;
      updateState.version = '';
      updateState.statusText = '当前已是最新版本';
      if (!silent) {
        notify('当前已是最新版本！', 'success');
      }
    }
  } catch (e: any) {
    const msg = typeof e === 'string' ? e : e?.message || '检查更新失败';
    updateState.error = msg;
    updateState.statusText = '检查更新失败（可能尚未发布 Release 或网络不可达）';
    if (!silent) {
      notify(`检查更新失败：${msg}`, 'warning');
    }
  } finally {
    updateState.checking = false;
  }
}

export async function installPendingUpdate(): Promise<void> {
  if ((!pendingUpdate && !pendingPortable) || updateState.downloading) return;
  updateState.downloading = true;
  updateState.error = '';
  updateState.progress = 0;
  updateState.statusText = '正在下载更新包...';

  if (pendingPortable) {
    let unlisten: UnlistenFn | null = null;
    try {
      unlisten = await listen<{ progress: number; stage: string }>('app:updateProgress', (ev) => {
        updateState.progress = ev.payload.progress;
        updateState.statusText = ev.payload.stage;
      });
      await invoke('app_install_portable_update', {
        url: pendingPortable.url,
        signature: pendingPortable.signature,
      });
    } catch (e: any) {
      const msg = typeof e === 'string' ? e : e?.message || '便携版更新失败';
      updateState.error = msg;
      updateState.statusText = msg;
      notify(`更新失败：${msg}`, 'error');
    } finally {
      if (unlisten) unlisten();
      updateState.downloading = false;
    }
    return;
  }

  let contentLength = 0;
  let downloaded = 0;

  try {
    await pendingUpdate!.downloadAndInstall((event) => {
      if (event.event === 'Started') {
        contentLength = event.data.contentLength || 0;
        updateState.statusText = '正在下载更新包...';
      } else if (event.event === 'Progress') {
        downloaded += event.data.chunkLength || 0;
        if (contentLength > 0) {
          updateState.progress = Math.min(99, Math.round((downloaded / contentLength) * 100));
        }
      } else if (event.event === 'Finished') {
        updateState.progress = 100;
        updateState.statusText = '下载完成，正在重启并应用更新...';
      }
    });
    await relaunch();
  } catch (e: any) {
    const msg = typeof e === 'string' ? e : e?.message || '下载安装更新失败';
    updateState.error = msg;
    updateState.statusText = msg;
    notify(`更新失败：${msg}`, 'error');
  } finally {
    updateState.downloading = false;
  }
}
