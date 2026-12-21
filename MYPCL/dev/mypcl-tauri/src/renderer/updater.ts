import { reactive } from 'vue';
import { check, type Update } from '@tauri-apps/plugin-updater';
import { relaunch } from '@tauri-apps/plugin-process';
import { notify } from './store';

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

export async function checkForUpdates(silent = false): Promise<void> {
  if (updateState.checking || updateState.downloading) return;
  updateState.checking = true;
  updateState.error = '';
  if (!silent) {
    updateState.statusText = '正在检查更新...';
  }

  try {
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
  if (!pendingUpdate || updateState.downloading) return;
  updateState.downloading = true;
  updateState.error = '';
  updateState.progress = 0;
  updateState.statusText = '正在下载更新包...';

  let contentLength = 0;
  let downloaded = 0;

  try {
    await pendingUpdate.downloadAndInstall((event) => {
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
