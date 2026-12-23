<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue';
import { FolderOpen, RefreshCw, Trash2, Upload, Sparkles, Gamepad2, Gauge, Palette, Shirt, Network, ArrowUpCircle, Plus, Check, Lock, Crown } from 'lucide-vue-next';
import { open as openDialog } from '@tauri-apps/plugin-dialog';
import type { AccentPreset, SystemMemoryInfo, ThemeMode } from '@shared/types';
import SkinMiniPreview from '../components/SkinMiniPreview.vue';
import {
  getSelectedInstance,
  notify,
  refreshInstances,
  refreshOfflineSkin,
  setSeasonalEffect,
  store,
  updateConfig,
  type SeasonalEffect,
  type SettingsTab,
} from '../store';
import { checkForUpdates, installPendingUpdate, updateState } from '../updater';
import {
  GENESIS_THEME,
  PRESTIGE_THEMES,
  achState,
  getPrestigeProgress,
  isThemeUnlocked,
  loadAchievements,
  recordSkinSwitch,
} from '../achievements';

const activeSettingsTab = computed<SettingsTab>({
  get: () => store.activeSettingsTab,
  set: (v) => {
    store.activeSettingsTab = v;
  },
});
const settingsNav: Array<{ id: SettingsTab; label: string; icon: any }> = [
  { id: 'runtime', label: '运行环境', icon: Gamepad2 },
  { id: 'memory', label: '游戏内存', icon: Gauge },
  { id: 'appearance', label: '外观主题', icon: Palette },
  { id: 'skin', label: '离线皮肤', icon: Shirt },
  { id: 'network', label: '联机与下载', icon: Network },
  { id: 'update', label: '版本更新', icon: ArrowUpCircle },
];

const presets: Array<{ id: AccentPreset; name: string; swatch: string }> = [
  { id: 'ice-blue', name: '冰川蓝', swatch: '#2585F5' },
  { id: 'cyan', name: '晴空青', swatch: '#0EA5CC' },
  { id: 'emerald', name: '翠微绿', swatch: '#10B981' },
  { id: 'indigo', name: '星夜靛', swatch: '#5668F2' },
  { id: 'coral', name: '珊瑚红', swatch: '#EE625C' },
  { id: 'amber', name: '琥珀金', swatch: '#EA9418' },
];

const prestigeUnlockedCount = computed(
  () => PRESTIGE_THEMES.filter((t) => achState.unlocked.includes(t.id)).length
);
const genesisProgress = computed(() => getPrestigeProgress('genesis'));
const glassOpacityVal = computed(() => store.config?.glassOpacity ?? 0.88);
const glassOpacityFillPct = computed(() =>
  Math.max(0, Math.min(100, ((glassOpacityVal.value - 0.65) / 0.35) * 100))
);

function selectThemePreset(id: AccentPreset) {
  if (!isThemeUnlocked(id)) {
    const p = getPrestigeProgress(id);
    notify(`尚未解锁：${p.label}`, 'info');
    return;
  }
  void updateConfig({ accentPreset: id });
}

const cardTilt = ref<Record<string, { rx: number; ry: number; gx: number; gy: number }>>({});

function onHoloMove(id: string, e: MouseEvent) {
  if (!isThemeUnlocked(id as AccentPreset)) return;
  const el = e.currentTarget as HTMLElement;
  const rect = el.getBoundingClientRect();
  const px = (e.clientX - rect.left) / Math.max(1, rect.width);
  const py = (e.clientY - rect.top) / Math.max(1, rect.height);
  cardTilt.value[id] = {
    rx: (0.5 - py) * 14,
    ry: (px - 0.5) * 16,
    gx: px * 100,
    gy: py * 100,
  };
}

function onHoloLeave(id: string) {
  delete cardTilt.value[id];
}

function getHoloCardStyle(id: string, main: string, glow: string, active: boolean, isGenesis = false) {
  const t = cardTilt.value[id];
  const baseShadow = active
    ? isGenesis
      ? `0 0 0 2px #fde047, 0 12px 28px -8px ${glow}`
      : `0 0 0 2px ${main}, 0 10px 22px -8px ${glow}`
    : t
      ? `0 16px 30px -10px ${glow}`
      : undefined;
  return {
    transform: t
      ? `perspective(600px) rotateX(${t.rx.toFixed(2)}deg) rotateY(${t.ry.toFixed(2)}deg) scale(1.02)`
      : undefined,
    boxShadow: baseShadow,
    willChange: 'transform',
  };
}

const relayText = ref((store.config?.easytierRelays ?? []).join('\n'));
const memInfo = ref<SystemMemoryInfo>({
  totalMb: store.totalMemoryMb || 16384,
  usedMb: Math.round((store.totalMemoryMb || 16384) * 0.45),
  availableMb: Math.round((store.totalMemoryMb || 16384) * 0.55),
});
let memTimer: number | null = null;

async function refreshMemInfo() {
  try {
    memInfo.value = await window.mypcl.minecraft.getMemoryInfo();
  } catch {
    // keep previous reading
  }
}

const memoryMode = computed<'auto' | 'custom'>({
  get: () => (store.config?.memoryMode === 'custom' ? 'custom' : 'auto'),
  set: (v) => void updateConfig({ memoryMode: v }),
});

const memoryOptimize = computed<boolean>({
  get: () => Boolean(store.config?.memoryOptimize),
  set: (v) => void updateConfig({ memoryOptimize: v }),
});

const maxRamGb = computed({
  get: () => Number(((store.config?.maxMemoryMb ?? 4096) / 1024).toFixed(1)),
  set: (v: number) => void updateConfig({ maxMemoryMb: Math.round(v * 1024) }),
});
const maxAllowedGb = computed(() => Math.max(4, Math.floor(memInfo.value.totalMb / 1024) - 1));

const autoMemoryMb = computed(() => {
  const rec = Math.floor((memInfo.value.availableMb * 0.65) / 256) * 256;
  return Math.max(1024, Math.min(8192, rec));
});

const effectiveMemoryMb = computed(() =>
  memoryMode.value === 'custom' ? store.config?.maxMemoryMb ?? 4096 : autoMemoryMb.value
);

const usedPct = computed(() => {
  const total = Math.max(1, memInfo.value.totalMb);
  return Math.min(100, (memInfo.value.usedMb / total) * 100);
});

const allocPct = computed(() => {
  const total = Math.max(1, memInfo.value.totalMb);
  return Math.min(100 - usedPct.value, (effectiveMemoryMb.value / total) * 100);
});

function formatGb(mb: number): string {
  return `${(mb / 1024).toFixed(1)} GB`;
}

const offlineAccount = computed(
  () =>
    store.accounts.find(
      (a) => a.id === store.config?.selectedAccountId && a.type === 'offline'
    ) ?? store.accounts.find((a) => a.type === 'offline') ?? null
);
const skinModel = ref<'default' | 'slim'>('default');
const skinExists = ref(false);
const skinBusy = ref(false);
const skinLibrary = ref<Array<{
  id: string;
  name: string;
  filePath: string;
  dataUrl: string;
  sizeBytes: number;
  active: boolean;
}>>([]);

async function loadSkinLibrary() {
  const user = offlineAccount.value?.username || '';
  try {
    skinLibrary.value = await window.mypcl.skin.listLibrary(user);
  } catch {
    skinLibrary.value = [];
  }
}

async function loadOfflineSkinMeta() {
  if (!offlineAccount.value) {
    skinExists.value = false;
    await refreshOfflineSkin('');
    await loadSkinLibrary();
    return;
  }
  try {
    const info = await window.mypcl.skin.getOffline(offlineAccount.value.username);
    skinExists.value = info.exists;
    skinModel.value = info.model === 'slim' ? 'slim' : 'default';
    await refreshOfflineSkin(offlineAccount.value.username);
    await loadSkinLibrary();
  } catch {
    skinExists.value = false;
  }
}

async function pickAndUploadSkin() {
  const user = offlineAccount.value?.username;
  if (!user) {
    notify('请先在「启动」页创建一个离线账号', 'warning');
    return;
  }
  const png = await window.mypcl.window.pickFile([
    { name: 'Minecraft 皮肤文件', extensions: ['png'] },
  ]);
  if (!png) return;
  skinBusy.value = true;
  try {
    const info = await window.mypcl.skin.setOffline(user, png, skinModel.value);
    skinExists.value = info.exists;
    await refreshOfflineSkin(user);
    await loadSkinLibrary();
    recordSkinSwitch();
    notify(`已为离线账号「${user}」保存并应用皮肤`, 'success');
  } catch (e: any) {
    notify(typeof e === 'string' ? e : e?.message || '上传皮肤失败', 'error');
  } finally {
    skinBusy.value = false;
  }
}

async function importSkinsToLibrary() {
  const user = offlineAccount.value?.username || '';
  const picked = await openDialog({
    directory: false,
    multiple: true,
    filters: [{ name: 'Minecraft 皮肤文件', extensions: ['png'] }],
  });
  const paths = Array.isArray(picked) ? picked : picked ? [picked] : [];
  if (!paths.length) return;
  skinBusy.value = true;
  try {
    skinLibrary.value = await window.mypcl.skin.importToLibrary(user, paths);
    void loadAchievements();
    notify(`已导入 ${paths.length} 个皮肤到皮肤库`, 'success');
  } catch (e: any) {
    notify(typeof e === 'string' ? e : e?.message || '导入皮肤失败', 'error');
  } finally {
    skinBusy.value = false;
  }
}

async function applyLibrarySkin(item: { name: string; filePath: string }) {
  const user = offlineAccount.value?.username;
  if (!user) {
    notify('请先在「启动」页创建一个离线账号', 'warning');
    return;
  }
  skinBusy.value = true;
  try {
    const info = await window.mypcl.skin.setOffline(user, item.filePath, skinModel.value);
    skinExists.value = info.exists;
    await refreshOfflineSkin(user);
    await loadSkinLibrary();
    recordSkinSwitch();
    notify(`已切换为皮肤「${item.name}」`, 'success');
  } catch (e: any) {
    notify(typeof e === 'string' ? e : e?.message || '切换皮肤失败', 'error');
  } finally {
    skinBusy.value = false;
  }
}

async function deleteLibrarySkin(item: { name: string; filePath: string }) {
  const user = offlineAccount.value?.username || '';
  try {
    skinLibrary.value = await window.mypcl.skin.deleteFromLibrary(user, item.filePath);
    void loadAchievements();
    notify(`已从皮肤库移除「${item.name}」`, 'info');
  } catch (e: any) {
    notify(typeof e === 'string' ? e : e?.message || '删除皮肤失败', 'error');
  }
}

async function openSkinLibraryFolder() {
  try {
    const dir = await window.mypcl.skin.getLibraryDir();
    await window.mypcl.window.openPath(dir);
  } catch (e: any) {
    notify(typeof e === 'string' ? e : e?.message || '打开皮肤目录失败', 'error');
  }
}

async function changeSkinModel(model: 'default' | 'slim') {
  skinModel.value = model;
  store.offlineSkinModel = model;
  if (!offlineAccount.value || !skinExists.value) return;
  try {
    await window.mypcl.skin.setModel(offlineAccount.value.username, model);
    notify(`已切换为${model === 'slim' ? '纤细（Alex）' : '经典粗臂（Steve）'}模型`, 'success');
  } catch (e: any) {
    notify(typeof e === 'string' ? e : e?.message || '更新皮肤模型失败', 'error');
  }
}

async function clearOfflineSkin() {
  if (!offlineAccount.value) return;
  await window.mypcl.skin.clearOffline(offlineAccount.value.username);
  skinExists.value = false;
  await refreshOfflineSkin('');
  await loadSkinLibrary();
  notify('已清除当前装备的离线皮肤', 'info');
}

async function setupCslForCurrentInstance() {
  const inst = getSelectedInstance();
  const user = offlineAccount.value?.username;
  if (!user) {
    notify('请先创建一个离线账号', 'warning');
    return;
  }
  if (!inst) {
    notify('请先在「下载」页安装一个 Fabric / Forge / NeoForge 实例', 'warning');
    return;
  }
  if (inst.loaderType === 'vanilla' || inst.loaderType === 'unknown') {
    notify('CustomSkinLoader 需要 Fabric / Forge / NeoForge 实例，纯净原版无法加载模组。', 'warning');
    return;
  }
  skinBusy.value = true;
  try {
    const res = await window.mypcl.skin.setupCustomSkinLoader({
      instanceId: inst.id,
      mcVersion: inst.minecraftVersion,
      loader: inst.loaderType,
      username: user,
    });
    notify(res.message, 'success');
  } catch (e: any) {
    notify(typeof e === 'string' ? e : e?.message || '配置 CustomSkinLoader 失败', 'error');
  } finally {
    skinBusy.value = false;
  }
}

onMounted(() => {
  void refreshMemInfo();
  void loadOfflineSkinMeta();
  void loadAchievements();
  memTimer = window.setInterval(() => void refreshMemInfo(), 2500);
});

onBeforeUnmount(() => {
  if (memTimer !== null) window.clearInterval(memTimer);
});

async function pickGameDir() {
  const dir = await window.mypcl.window.pickDirectory(store.config?.gameDir);
  if (!dir) return;
  await updateConfig({ gameDir: dir });
  await refreshInstances();
  notify('已更新游戏目录', 'success');
}

async function pickJava() {
  const file = await window.mypcl.window.pickFile(
    store.platform === 'win32' ? [{ name: 'Java', extensions: ['exe'] }] : undefined
  );
  if (!file) return;
  await updateConfig({ javaPath: file });
  notify('已更新 Java 路径', 'success');
}

function openLink(url: string) {
  void window.mypcl.window.openExternal(url);
}

async function rescanJava() {
  store.javas = await window.mypcl.minecraft.detectJava();
  notify(`共检测到 ${store.javas.length} 个 Java 环境`, 'info');
}

const downloadingJavaMajor = ref<number | null>(null);
const managedJavaMajors = [
  { major: 8, hint: '1.16.5 及以前' },
  { major: 17, hint: '1.17 ~ 1.20.4' },
  { major: 21, hint: '1.20.5 ~ 1.21.x' },
  { major: 25, hint: '26.x 及以后' },
];

function findInstalledJava(major: number) {
  return store.javas.find((j) => j.major === major) ?? null;
}

async function handleDownloadJava(major: number) {
  downloadingJavaMajor.value = major;
  try {
    const installed = await window.mypcl.minecraft.downloadJava(major);
    store.javas = await window.mypcl.minecraft.detectJava();
    notify(`Java ${major}（${installed.version}）已就绪`, 'success');
  } catch (e: any) {
    notify(typeof e === 'string' ? e : e?.message || `下载 Java ${major} 失败`, 'error');
  } finally {
    downloadingJavaMajor.value = null;
  }
}

async function saveRelays() {
  const list = relayText.value
    .split(/\r?\n/)
    .map((s) => s.trim())
    .filter(Boolean);
  await updateConfig({ easytierRelays: list });
  notify('已保存 EasyTier 节点列表', 'success');
}
</script>

<template>
  <div class="flex h-full min-h-0 gap-4 overflow-hidden">
    <!-- Left Sidebar Navigation -->
    <aside
      class="glass-card flex w-[164px] shrink-0 flex-col gap-1 self-stretch p-2.5"
    >
      <button
        v-for="item in settingsNav"
        :key="item.id"
        type="button"
        class="relative flex items-center gap-2.5 rounded-xl px-3.5 py-2.5 text-left text-[13.5px] transition"
        :class="
          activeSettingsTab === item.id
            ? 'bg-accent/15 font-semibold text-accent'
            : 'opacity-75 hover:bg-slate-500/8 hover:opacity-100'
        "
        @click="activeSettingsTab = item.id"
      >
        <span
          v-if="activeSettingsTab === item.id"
          class="foil-flow absolute left-1 top-1/2 h-4 w-1 -translate-y-1/2 rounded-full"
          :style="{ background: 'var(--accent-grad, rgb(var(--accent-rgb)))' }"
        />
        <component :is="item.icon" class="h-4 w-4 shrink-0" />
        <span>{{ item.label }}</span>
      </button>
    </aside>

    <!-- Right Content Pane -->
    <section class="flex-1 min-w-0 overflow-y-auto pr-1 space-y-4 pb-2">
      <!-- ==================== 运行环境 ==================== -->
      <template v-if="activeSettingsTab === 'runtime'">
        <!-- Game & Java -->
        <div class="glass-card p-5 space-y-4">
          <h3 class="text-sm font-bold text-accent">游戏与运行环境</h3>

          <div class="grid grid-cols-[96px_1fr_auto] items-center gap-3">
            <span class="text-xs opacity-75">游戏目录</span>
            <input :value="store.config?.gameDir" readonly class="input-field font-mono text-xs" />
            <button type="button" class="btn-secondary px-3 py-2 text-xs" @click="pickGameDir">
              <FolderOpen class="h-3.5 w-3.5" />选择
            </button>
          </div>

          <div class="grid grid-cols-[96px_1fr_auto_auto] items-center gap-2.5">
            <span class="text-xs opacity-75">游戏 Java</span>
            <select
              :value="store.config?.javaPath || ''"
              class="input-field font-mono text-xs"
              @change="(e) => updateConfig({ javaPath: (e.target as HTMLSelectElement).value })"
            >
              <option value="">自动选择合适的 Java</option>
              <option v-for="j in store.javas" :key="j.path" :value="j.path">
                Java {{ j.major }} ({{ j.version }}) - {{ j.path }}
              </option>
            </select>
            <button type="button" class="btn-secondary px-3 py-2 text-xs" @click="pickJava">浏览</button>
            <button type="button" class="btn-secondary p-2" title="重新搜索 Java" @click="rescanJava">
              <RefreshCw class="h-3.5 w-3.5" />
            </button>
          </div>

          <!-- Java 8 / 17 / 21 / 25 一键管理 -->
          <div class="grid grid-cols-4 gap-2.5 pt-1">
            <div
              v-for="item in managedJavaMajors"
              :key="item.major"
              class="flex flex-col justify-between rounded-xl border border-slate-500/15 bg-white/50 p-3 dark:bg-white/[0.03]"
            >
              <div>
                <div class="flex items-center justify-between gap-1">
                  <span class="text-xs font-bold">Java {{ item.major }}</span>
                  <span
                    v-if="findInstalledJava(item.major)"
                    class="rounded-full bg-emerald-500/15 px-1.5 py-0.5 text-[10px] font-medium text-emerald-600 dark:text-emerald-400"
                  >
                    已安装
                  </span>
                  <span
                    v-else
                    class="rounded-full bg-slate-500/15 px-1.5 py-0.5 text-[10px] opacity-65"
                  >
                    未安装
                  </span>
                </div>
                <div class="mt-0.5 text-[10.5px] opacity-55">{{ item.hint }}</div>
              </div>
              <div class="mt-2.5">
                <div
                  v-if="findInstalledJava(item.major)"
                  class="truncate font-mono text-[10.5px] opacity-65"
                  :title="findInstalledJava(item.major)?.path"
                >
                  {{ findInstalledJava(item.major)?.version }}
                </div>
                <button
                  v-else
                  type="button"
                  class="btn-secondary h-7 w-full rounded-lg text-[11px]"
                  :disabled="downloadingJavaMajor !== null"
                  @click="handleDownloadJava(item.major)"
                >
                  {{ downloadingJavaMajor === item.major ? '下载中...' : '一键下载' }}
                </button>
              </div>
            </div>
          </div>
        </div>
      </template>

      <!-- ==================== 游戏内存 ==================== -->
      <template v-else-if="activeSettingsTab === 'memory'">
        <!-- 游戏内存（实时自适应调控） -->
        <div class="glass-card p-5 space-y-4">
          <h3 class="text-sm font-bold text-accent">游戏内存</h3>

          <div class="space-y-3 text-[13.5px]">
            <label class="flex cursor-pointer items-center gap-2.5">
              <input
                v-model="memoryMode"
                type="radio"
                value="auto"
                class="h-4 w-4 accent-accent"
              />
              <span>自动配置</span>
              <span class="text-xs opacity-55">
                （根据当前可用内存动态分配，当前预计 {{ formatGb(autoMemoryMb) }}）
              </span>
            </label>

            <div class="flex items-center gap-4">
              <label class="flex shrink-0 cursor-pointer items-center gap-2.5">
                <input
                  v-model="memoryMode"
                  type="radio"
                  value="custom"
                  class="h-4 w-4 accent-accent"
                />
                <span>自定义</span>
              </label>
              <input
                v-model.number="maxRamGb"
                type="range"
                min="0.5"
                :max="maxAllowedGb"
                step="0.5"
                :disabled="memoryMode !== 'custom'"
                class="flex-1 accent-accent disabled:opacity-40"
              />
              <span class="w-16 text-right font-mono text-xs font-semibold opacity-75">
                {{ maxRamGb.toFixed(1) }} GB
              </span>
            </div>

            <label class="flex cursor-pointer items-center gap-2.5 pt-0.5">
              <input
                v-model="memoryOptimize"
                type="checkbox"
                class="h-4 w-4 rounded accent-accent"
              />
              <span>启动游戏前进行内存优化</span>
            </label>
          </div>

          <!-- Segmented Live Memory Bar -->
          <div class="pt-1 space-y-1.5">
            <div class="flex items-end justify-between text-[12px]">
              <div>
                <div class="opacity-60">已使用内存</div>
                <div class="mt-0.5 text-[15px] font-semibold tracking-tight">
                  {{ formatGb(memInfo.usedMb) }} / {{ formatGb(memInfo.totalMb) }}
                </div>
              </div>
              <div class="text-right">
                <div class="opacity-60">游戏分配</div>
                <div class="mt-0.5 text-[15px] font-semibold text-accent">
                  {{ formatGb(effectiveMemoryMb) }}
                </div>
              </div>
            </div>
            <div class="flex h-2 w-full overflow-hidden rounded-full bg-slate-500/15">
              <div
                class="h-full bg-accent transition-all duration-500"
                :style="{ width: `${usedPct}%` }"
              />
              <div
                class="h-full transition-all duration-500"
                :style="{
                  width: `${allocPct}%`,
                  background: 'rgb(var(--accent-soft-rgb) / 0.55)',
                }"
              />
            </div>
          </div>
        </div>
      </template>

      <!-- ==================== 外观主题 ==================== -->
      <template v-else-if="activeSettingsTab === 'appearance'">
        <!-- Appearance -->
        <div class="glass-card p-5 space-y-4">
          <h3 class="prestige-heading inline-block text-sm font-bold">外观与主题</h3>
          <div class="flex items-center justify-between">
            <span class="text-xs opacity-75">配色模式</span>
            <div class="inline-flex rounded-xl bg-slate-500/10 p-1 text-xs font-medium">
              <button
                v-for="m in ([
                  { id: 'light', label: '浅色' },
                  { id: 'dark', label: '深色' },
                  { id: 'system', label: '跟随系统' },
                ] as Array<{ id: ThemeMode; label: string }>)"
                :key="m.id"
                type="button"
                class="rounded-lg px-3 py-1 transition"
                :class="store.config?.themeMode === m.id ? 'bg-white dark:bg-slate-800 shadow-sm text-accent' : 'opacity-70'"
                @click="updateConfig({ themeMode: m.id })"
              >
                {{ m.label }}
              </button>
            </div>
          </div>

          <!-- Row 1: Classic Solid Colors -->
          <div class="space-y-2">
            <div class="flex items-center justify-between">
              <span class="text-xs font-medium opacity-75">经典纯色</span>
              <span class="text-[11px] opacity-45">6 种常驻强调色</span>
            </div>
            <div class="flex flex-wrap items-center gap-1.5">
              <button
                v-for="p in presets"
                :key="p.id"
                type="button"
                class="flex items-center gap-1.5 rounded-full border px-3 py-1.5 text-xs transition"
                :class="
                  store.config?.accentPreset === p.id
                    ? 'border-accent bg-accent/15 font-semibold shadow-sm'
                    : 'border-slate-500/15 bg-slate-500/5 opacity-80 hover:opacity-100 hover:border-accent/40'
                "
                @click="selectThemePreset(p.id)"
              >
                <span class="h-3 w-3 rounded-full shadow-inner" :style="{ background: p.swatch }" />
                {{ p.name }}
              </button>
            </div>
          </div>

          <!-- Row 2: Prestige Holographic Cards (3x2) -->
          <div class="space-y-2.5 pt-2 border-t border-slate-500/10">
            <div class="flex items-center justify-between">
              <div class="flex items-center gap-1.5">
                <Sparkles class="h-3.5 w-3.5 text-accent" />
                <span class="text-xs font-semibold opacity-85">典藏流光</span>
              </div>
              <span class="rounded-full bg-accent/10 px-2 py-0.5 text-[10.5px] font-semibold text-accent">
                已解锁 {{ prestigeUnlockedCount }} / 6
              </span>
            </div>

            <div class="grid grid-cols-3 gap-2.5">
              <button
                v-for="card in PRESTIGE_THEMES"
                :key="card.id"
                type="button"
                class="group relative flex h-[96px] flex-col justify-between overflow-hidden rounded-xl border p-2.5 text-left transition-all duration-200"
                :class="[
                  isThemeUnlocked(card.id)
                    ? store.config?.accentPreset === card.id
                      ? 'scale-[1.01] border-white/80 shadow-lg'
                      : 'border-white/30 hover:-translate-y-0.5 hover:border-white/65 hover:shadow-md'
                    : 'border-slate-500/20 bg-slate-900/[0.04] hover:border-accent/35 dark:border-white/10 dark:bg-white/[0.03]',
                ]"
                :style="
                  isThemeUnlocked(card.id)
                    ? getHoloCardStyle(card.id, card.main, card.glow, store.config?.accentPreset === card.id)
                    : undefined
                "
                :title="isThemeUnlocked(card.id) ? `${card.name} · ${card.desc}` : `解锁条件：${card.clue}`"
                @mousemove="(e) => onHoloMove(card.id, e)"
                @mouseleave="onHoloLeave(card.id)"
                @click="selectThemePreset(card.id)"
              >
                <!-- Unlocked Art Thumbnail Backdrop -->
                <template v-if="isThemeUnlocked(card.id)">
                  <img
                    :src="card.bgImage"
                    :alt="card.name"
                    class="pointer-events-none absolute inset-0 h-full w-full object-cover object-center transition-transform duration-300 group-hover:scale-105"
                    draggable="false"
                  />
                  <div
                    v-if="cardTilt[card.id]"
                    class="pointer-events-none absolute inset-0"
                    style="mix-blend-mode: screen"
                    :style="{
                      background: `radial-gradient(circle 110px at ${cardTilt[card.id].gx}% ${cardTilt[card.id].gy}%, rgba(255,255,255,0.28), transparent 68%)`,
                    }"
                  />
                <div
                  class="pointer-events-none absolute inset-0 bg-gradient-to-t from-slate-950/80 via-slate-950/30 to-slate-950/15"
                />
                  <div
                    class="pointer-events-none absolute inset-0 rounded-xl ring-1 ring-inset ring-white/25"
                  />
                </template>
                <!-- Locked Etched Silhouette -->
                <template v-else>
                  <img
                    :src="card.bgImage"
                    :alt="card.name"
                    class="pointer-events-none absolute inset-0 h-full w-full object-cover opacity-20 grayscale"
                    draggable="false"
                  />
                </template>

                <!-- Top Row: Rarity Badge & Status -->
                <div class="relative z-10 flex items-center justify-between gap-1">
                  <span
                    class="rounded px-1.5 py-0.5 text-[9.5px] font-bold tracking-wider"
                    :class="
                      isThemeUnlocked(card.id)
                        ? 'bg-black/35 text-white backdrop-blur-sm'
                        : 'bg-slate-500/15 opacity-70'
                    "
                  >
                    {{ card.rarity }}
                  </span>
                  <span
                    v-if="isThemeUnlocked(card.id) && store.config?.accentPreset === card.id"
                    class="inline-flex items-center gap-0.5 rounded-full bg-white/90 px-1.5 py-0.5 text-[9.5px] font-bold text-slate-900 shadow-sm"
                  >
                    <Check class="h-2.5 w-2.5" />使用中
                  </span>
                  <Lock v-else-if="!isThemeUnlocked(card.id)" class="h-3.5 w-3.5 opacity-45" />
                </div>

                <!-- Bottom Info -->
                <div class="relative z-10 space-y-1">
                  <div class="flex items-baseline justify-between gap-1">
                    <span
                      class="text-[12.5px] font-bold leading-none"
                      :class="isThemeUnlocked(card.id) ? 'text-white drop-shadow-sm' : 'opacity-75'"
                    >
                      {{ card.name }}
                    </span>
                    <span
                      v-if="!isThemeUnlocked(card.id)"
                      class="text-[9.5px] font-mono opacity-55"
                    >
                      {{ getPrestigeProgress(card.id).pct }}%
                    </span>
                  </div>

                  <template v-if="isThemeUnlocked(card.id)">
                    <div class="truncate text-[10px] text-white/85 drop-shadow-sm">
                      {{ card.desc }}
                    </div>
                  </template>
                  <template v-else>
                    <div class="truncate text-[9.5px] opacity-55">
                      {{ getPrestigeProgress(card.id).label }}
                    </div>
                    <div class="h-1 w-full overflow-hidden rounded-full bg-slate-500/20">
                      <div
                        class="h-full rounded-full transition-all duration-300"
                        :style="{
                          width: `${getPrestigeProgress(card.id).pct}%`,
                          background: card.grad,
                        }"
                      />
                    </div>
                  </template>
                </div>
              </button>
            </div>
          </div>

          <!-- Row 3: Ultimate Secret Theme (Genesis) -->
          <div class="space-y-2 pt-1">
            <div class="flex items-center justify-between">
              <div class="flex items-center gap-1.5">
                <Crown class="h-3.5 w-3.5 text-amber-500" />
                <span class="text-xs font-semibold opacity-85">终极隐藏</span>
              </div>
              <span class="text-[10.5px] opacity-50">集齐 6 张典藏闪卡自动唤醒</span>
            </div>

            <button
              type="button"
              class="group relative flex h-[78px] w-full items-center justify-between gap-4 overflow-hidden rounded-xl border px-4 py-3 text-left transition-all duration-200"
              :class="[
                isThemeUnlocked('genesis')
                  ? store.config?.accentPreset === 'genesis'
                    ? 'border-amber-200 shadow-lg'
                    : 'border-amber-300/60 hover:-translate-y-0.5 hover:shadow-lg'
                  : 'border-dashed border-amber-500/30 bg-slate-950/[0.04] hover:border-amber-500/50 dark:bg-black/25',
              ]"
              :style="
                isThemeUnlocked('genesis')
                  ? getHoloCardStyle('genesis', '#d4af63', GENESIS_THEME.glow, store.config?.accentPreset === 'genesis', true)
                  : undefined
              "
              :title="isThemeUnlocked('genesis') ? GENESIS_THEME.desc : GENESIS_THEME.clue"
              @mousemove="(e) => onHoloMove('genesis', e)"
              @mouseleave="onHoloLeave('genesis')"
              @click="selectThemePreset('genesis')"
            >
              <!-- Unlocked Secret Rare Art Banner Backdrop -->
              <template v-if="isThemeUnlocked('genesis')">
                <img
                  :src="GENESIS_THEME.bgImage"
                  :alt="GENESIS_THEME.name"
                  class="pointer-events-none absolute inset-0 h-full w-full object-cover object-center transition-transform duration-300 group-hover:scale-[1.03]"
                  draggable="false"
                />
                <div
                  v-if="cardTilt['genesis']"
                  class="pointer-events-none absolute inset-0"
                  style="mix-blend-mode: screen"
                  :style="{
                    background: `radial-gradient(circle 160px at ${cardTilt['genesis'].gx}% ${cardTilt['genesis'].gy}%, rgba(255,255,255,0.26), transparent 68%)`,
                  }"
                />
                <div
                  class="pointer-events-none absolute inset-0 bg-gradient-to-r from-slate-950/80 via-slate-950/40 to-slate-950/60"
                />
                <div
                  class="pointer-events-none absolute inset-0 rounded-xl ring-1 ring-inset ring-amber-200/55"
                />
              </template>

              <div class="relative z-10 flex items-center gap-3 min-w-0">
                <div
                  class="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl border"
                  :class="
                    isThemeUnlocked('genesis')
                      ? 'border-amber-200/80 bg-white/25 text-amber-100 backdrop-blur-sm'
                      : 'border-amber-500/25 bg-amber-500/10 text-amber-500/75'
                  "
                >
                  <Crown v-if="isThemeUnlocked('genesis')" class="h-5 w-5" />
                  <Lock v-else class="h-4 w-4" />
                </div>
                <div class="min-w-0 space-y-0.5">
                  <div class="flex items-center gap-2">
                    <span
                      class="text-sm font-bold tracking-wide"
                      :class="isThemeUnlocked('genesis') ? 'text-white drop-shadow-sm' : 'opacity-80'"
                    >
                      {{ GENESIS_THEME.name }}
                    </span>
                    <span
                      class="rounded px-1.5 py-0.5 text-[9.5px] font-bold tracking-wider"
                      :class="
                        isThemeUnlocked('genesis')
                          ? 'bg-amber-300/90 text-amber-950'
                          : 'bg-amber-500/15 text-amber-600 dark:text-amber-300'
                      "
                    >
                      {{ GENESIS_THEME.rarity }}
                    </span>
                  </div>
                  <div
                    class="truncate text-[11px]"
                    :class="isThemeUnlocked('genesis') ? 'text-white/90' : 'opacity-55'"
                  >
                    {{ isThemeUnlocked('genesis') ? GENESIS_THEME.desc : GENESIS_THEME.clue }}
                  </div>
                </div>
              </div>

              <!-- Right Status / 6-Segment Progress -->
              <div class="relative z-10 shrink-0 text-right">
                <template v-if="isThemeUnlocked('genesis')">
                  <span
                    v-if="store.config?.accentPreset === 'genesis'"
                    class="inline-flex items-center gap-1 rounded-full bg-white/95 px-2.5 py-1 text-[11px] font-bold text-amber-950 shadow-sm"
                  >
                    <Check class="h-3 w-3" />使用中
                  </span>
                  <span
                    v-else
                    class="inline-flex items-center gap-1 rounded-full bg-black/35 px-2.5 py-1 text-[11px] font-semibold text-amber-100 backdrop-blur-sm"
                  >
                    点击装备
                  </span>
                </template>
                <template v-else>
                  <div class="mb-1.5 font-mono text-[11px] font-semibold opacity-70">
                    {{ genesisProgress.label }}
                  </div>
                  <div class="flex items-center gap-1">
                    <span
                      v-for="card in PRESTIGE_THEMES"
                      :key="card.id"
                      class="h-1.5 w-4 rounded-full transition-all duration-300"
                      :class="achState.unlocked.includes(card.id) ? '' : 'bg-slate-500/25'"
                      :style="
                        achState.unlocked.includes(card.id)
                          ? { background: card.grad, boxShadow: `0 0 6px ${card.glow}` }
                          : undefined
                      "
                    />
                  </div>
                </template>
              </div>
            </button>
          </div>

          <!-- Beautified Gradient Glass Opacity Slider -->
          <div class="flex items-center justify-between gap-5 pt-2 border-t border-slate-500/10">
            <span class="text-xs opacity-75 whitespace-nowrap">卡片不透明度</span>
            <div class="relative flex flex-1 items-center h-6">
              <div class="pointer-events-none absolute inset-x-0 h-[6px] overflow-hidden rounded-full bg-slate-400/20 dark:bg-white/15">
                <div
                  class="foil-flow h-full rounded-full transition-all duration-75"
                  :style="{
                    width: `${glassOpacityFillPct}%`,
                    background: 'var(--accent-grad, linear-gradient(90deg, rgb(var(--accent-soft-rgb)), rgb(var(--accent-rgb))))',
                  }"
                />
              </div>
              <input
                type="range"
                min="0.65"
                max="1"
                step="0.01"
                class="mypcl-range relative z-10 w-full bg-transparent"
                :value="glassOpacityVal"
                @input="(e) => updateConfig({ glassOpacity: Number((e.target as HTMLInputElement).value) })"
              />
            </div>
            <span class="w-10 text-right font-mono text-xs font-semibold opacity-80">
              {{ Math.round(glassOpacityVal * 100) }}%
            </span>
          </div>

          <!-- Mutually Exclusive Seasonal Effect Selector -->
          <div class="space-y-2.5 pt-2 border-t border-slate-500/10">
            <div class="flex items-center justify-between gap-4">
              <div>
                <div class="text-xs font-medium opacity-80">节日限定特效</div>
                <div class="text-[11px] opacity-50">
                  圣诞与春节严格互斥，同一时间仅启用一种；运行游戏时自动暂停粒子渲染
                </div>
              </div>
              <div class="inline-flex shrink-0 rounded-xl bg-slate-500/10 p-1 text-xs font-medium">
                <button
                  v-for="fx in ([
                    { id: 'none', label: '关闭' },
                    { id: 'christmas', label: '圣诞飘雪' },
                    { id: 'spring', label: '春节限定' },
                  ] as Array<{ id: SeasonalEffect; label: string }>)"
                  :key="fx.id"
                  type="button"
                  class="rounded-lg px-3 py-1 transition"
                  :class="
                    store.seasonalEffect === fx.id
                      ? fx.id === 'spring'
                        ? 'bg-red-600 text-white shadow-sm'
                        : 'bg-white dark:bg-slate-800 shadow-sm text-accent'
                      : 'opacity-70 hover:opacity-100'
                  "
                  @click="setSeasonalEffect(fx.id)"
                >
                  {{ fx.label }}
                </button>
              </div>
            </div>
            <div
              v-if="store.seasonalEffect === 'spring'"
              class="rounded-lg border border-amber-500/25 bg-red-500/10 px-3 py-2 text-[11px] leading-relaxed text-amber-800 dark:text-amber-200"
            >
              春节限定彩蛋：底边小绵羊<strong>左键</strong>飘爱心/红包，<strong>连点 3 下</strong>变 <code>jeb_</code> 彩虹羊，<strong>右键</strong>剪羊毛；点击角落鞭炮堆或年兽可将其吓跑！
            </div>
          </div>
        </div>
      </template>

      <!-- ==================== 离线皮肤 ==================== -->
      <template v-else-if="activeSettingsTab === 'skin'">
        <!-- 离线皮肤（CustomSkinLoader） -->
        <div class="glass-card p-5 space-y-4">
          <div class="flex items-center justify-between">
            <div>
              <h3 class="text-sm font-bold text-accent">离线皮肤（CustomSkinLoader）</h3>
              <p class="mt-0.5 text-[11px] opacity-55">
                上传 PNG 皮肤并自动同步到已配置 CustomSkinLoader 的加载器实例，启动页头像同步更新。
              </p>
            </div>
            <span
              v-if="offlineAccount"
              class="rounded-full bg-accent/15 px-2.5 py-0.5 text-[11px] font-medium text-accent"
            >
              {{ offlineAccount.username }}
            </span>
          </div>

          <div class="flex items-center gap-5">
            <!-- Crisp Pixelated Head Preview -->
            <div
              class="flex h-16 w-16 shrink-0 items-center justify-center overflow-hidden rounded-lg border border-slate-500/15 bg-white/50 shadow-sm dark:bg-black/25"
            >
              <img
                v-if="store.offlineSkinDataUrl"
                :src="store.offlineSkinDataUrl"
                alt="离线皮肤预览"
                class="h-full w-full object-cover"
                style="image-rendering: pixelated"
              />
              <svg v-else viewBox="0 0 8 8" class="h-full w-full opacity-85" shape-rendering="crispEdges">
                <rect width="8" height="8" fill="#f3d4be" />
                <rect x="0" y="0" width="8" height="2" fill="#e58742" />
                <rect x="0" y="2" width="3" height="1" fill="#e58742" />
                <rect x="1" y="4" width="1" height="1" fill="#f8fafc" />
                <rect x="2" y="4" width="1" height="1" fill="#3a7d3a" />
                <rect x="5" y="4" width="1" height="1" fill="#3a7d3a" />
                <rect x="6" y="4" width="1" height="1" fill="#f8fafc" />
                <rect x="3" y="6" width="2" height="1" fill="#e6b09a" />
              </svg>
            </div>

            <div class="flex-1 space-y-2.5">
              <div class="flex flex-wrap items-center gap-2">
                <button
                  type="button"
                  class="btn-primary h-8 px-3.5 text-xs"
                  :disabled="skinBusy || !offlineAccount"
                  @click="pickAndUploadSkin"
                >
                  <Upload class="h-3.5 w-3.5" />
                  {{ skinExists ? '更换皮肤 PNG' : '选择 / 上传皮肤 (.png)' }}
                </button>
                <button
                  type="button"
                  class="btn-secondary h-8 px-3.5 text-xs"
                  :disabled="skinBusy || !offlineAccount"
                  @click="setupCslForCurrentInstance"
                >
                  <Sparkles class="h-3.5 w-3.5" />
                  一键配置 CustomSkinLoader
                </button>
                <button
                  type="button"
                  class="btn-secondary h-8 px-3 text-xs"
                  @click="openSkinLibraryFolder"
                >
                  <FolderOpen class="h-3.5 w-3.5" />
                  皮肤目录
                </button>
                <button
                  v-if="skinExists"
                  type="button"
                  class="btn-secondary h-8 px-2.5 text-xs text-rose-500 hover:border-rose-500/40"
                  title="清除当前皮肤"
                  @click="clearOfflineSkin"
                >
                  <Trash2 class="h-3.5 w-3.5" />
                </button>
              </div>

              <div class="flex items-center gap-3 text-xs">
                <span class="opacity-65">手臂模型：</span>
                <label class="flex cursor-pointer items-center gap-1.5">
                  <input
                    type="radio"
                    name="csl-model"
                    :checked="skinModel === 'default'"
                    class="accent-accent"
                    @change="changeSkinModel('default')"
                  />
                  <span>经典粗臂（Steve）</span>
                </label>
                <label class="flex cursor-pointer items-center gap-1.5">
                  <input
                    type="radio"
                    name="csl-model"
                    :checked="skinModel === 'slim'"
                    class="accent-accent"
                    @change="changeSkinModel('slim')"
                  />
                  <span>纤细（Alex）</span>
                </label>
              </div>
            </div>
          </div>

          <!-- Official-Launcher Style Skin Library Grid -->
          <div class="space-y-2.5 pt-2 border-t border-slate-500/15">
            <div class="flex items-center justify-between">
              <div class="text-xs font-semibold opacity-80">
                皮肤库（{{ skinLibrary.length }}）
              </div>
              <button
                type="button"
                class="inline-flex items-center gap-1 rounded-lg px-2 py-1 text-[11px] opacity-65 transition hover:bg-slate-500/10 hover:opacity-100"
                @click="loadSkinLibrary"
              >
                <RefreshCw class="h-3 w-3" />刷新列表
              </button>
            </div>

            <div class="grid grid-cols-4 gap-3">
              <!-- Add New Skin Tile -->
              <button
                type="button"
                class="flex h-[152px] flex-col items-center justify-center gap-2 rounded-xl border border-dashed border-slate-400/45 bg-white/40 text-xs opacity-75 transition hover:border-accent hover:bg-accent/5 hover:text-accent hover:opacity-100 dark:border-white/20 dark:bg-white/[0.02]"
                :disabled="skinBusy"
                @click="importSkinsToLibrary"
              >
                <div class="flex h-9 w-9 items-center justify-center rounded-full bg-slate-500/10">
                  <Plus class="h-5 w-5" />
                </div>
                <span class="font-medium">添加新皮肤</span>
              </button>

              <!-- Skin Cards -->
              <div
                v-for="item in skinLibrary"
                :key="item.filePath"
                class="group relative flex h-[152px] cursor-pointer flex-col items-center justify-between rounded-xl border p-2.5 transition"
                :class="
                  item.active
                    ? 'border-accent bg-accent/10 shadow-[0_0_0_1px_rgb(var(--accent-rgb)/0.35)]'
                    : 'border-slate-500/15 bg-white/55 hover:border-accent/50 hover:bg-accent/5 dark:bg-white/[0.03]'
                "
                @click="applyLibrarySkin(item)"
              >
                <!-- Active Badge -->
                <span
                  v-if="item.active"
                  class="absolute left-2 top-2 inline-flex items-center gap-0.5 rounded-full bg-accent px-1.5 py-0.5 text-[10px] font-semibold text-white"
                >
                  <Check class="h-2.5 w-2.5" />使用中
                </span>

                <!-- Delete Button on Hover -->
                <button
                  type="button"
                  class="absolute right-1.5 top-1.5 rounded-md p-1 opacity-0 transition hover:bg-rose-500/15 hover:text-rose-500 group-hover:opacity-80"
                  title="从皮肤库删除"
                  @click.stop="deleteLibrarySkin(item)"
                >
                  <Trash2 class="h-3.5 w-3.5" />
                </button>

                <div class="flex flex-1 items-center justify-center pt-2">
                  <SkinMiniPreview :src="item.dataUrl" :slim="skinModel === 'slim'" />
                </div>
                <div class="w-full truncate text-center text-[11.5px] font-medium opacity-85" :title="item.name">
                  {{ item.name }}
                </div>
              </div>
            </div>
          </div>

          <div class="space-y-1.5 text-[11px] leading-relaxed opacity-65">
            <div>
              哪里找现成皮肤：去
              <button
                type="button"
                class="text-accent hover:underline font-medium"
                @click="openLink('https://namemc.com/minecraft-skins')"
              >
                NameMC
              </button>、
              <button
                type="button"
                class="text-accent hover:underline font-medium"
                @click="openLink('https://littleskin.cn/')"
              >
                LittleSkin
              </button>
              或
              <button
                type="button"
                class="text-accent hover:underline font-medium"
                @click="openLink('https://www.minecraftskins.com/')"
              >
                MinecraftSkins
              </button>
              搜喜欢的角色，点下载得到 <code>.png</code> 后直接上传到 MYPCL 即可！
            </div>
            <div class="opacity-80">
              皮肤保存在便携目录 <code>MYPCL\skins\</code>；点击「一键配置 CustomSkinLoader」会自动为当前选中的 Fabric / Forge / NeoForge 实例下载安装模组并写入本地皮肤配置（联机时双方均装有 CustomSkinLoader 可互相看见，纯净原版不支持加载该模组）。
            </div>
          </div>
        </div>
      </template>

      <!-- ==================== 联机与下载 ==================== -->
      <template v-else-if="activeSettingsTab === 'network'">
        <!-- 下载镜像源 -->
        <div class="glass-card p-5">
          <div class="flex items-center justify-between gap-4">
            <div>
              <h3 class="text-sm font-bold text-accent">下载镜像源</h3>
              <p class="mt-0.5 text-[11px] opacity-55">
                国内网络推荐使用 BMCLAPI，若某资源异常会自动回退至 Mojang 官方源。
              </p>
            </div>
            <div class="inline-flex shrink-0 rounded-xl bg-slate-500/10 p-1 text-xs font-medium">
              <button
                type="button"
                class="rounded-lg px-3 py-1 transition"
                :class="store.config?.downloadMirror === 'bmclapi' ? 'bg-white dark:bg-slate-800 shadow-sm text-accent' : 'opacity-70'"
                @click="updateConfig({ downloadMirror: 'bmclapi' })"
              >
                BMCLAPI（国内高速）
              </button>
              <button
                type="button"
                class="rounded-lg px-3 py-1 transition"
                :class="store.config?.downloadMirror === 'official' ? 'bg-white dark:bg-slate-800 shadow-sm text-accent' : 'opacity-70'"
                @click="updateConfig({ downloadMirror: 'official' })"
              >
                Mojang 官方源
              </button>
            </div>
          </div>
        </div>

        <!-- EasyTier Relays -->
        <div class="glass-card p-5 space-y-3">
          <div class="flex items-center justify-between">
            <h3 class="text-sm font-bold text-accent">EasyTier 联机中继节点</h3>
            <button type="button" class="btn-secondary px-3 py-1.5 text-xs" @click="saveRelays">保存节点</button>
          </div>
          <textarea
            v-model="relayText"
            rows="3"
            class="input-field font-mono text-xs resize-none"
            placeholder="每行一个节点地址，如 tcp://public.easytier.top:11010"
          />
          <div class="text-[11px] opacity-55">
            支持填写自建 EasyTier 节点（与 macOS 好友保持一致即可极速直连）。
          </div>
        </div>
      </template>

      <!-- ==================== 版本更新 ==================== -->
      <template v-else>
        <!-- 版本与自动更新 -->
        <div class="glass-card p-5">
          <div class="flex items-center justify-between gap-4">
            <div>
              <h3 class="text-sm font-bold text-accent">版本与自动更新</h3>
              <div class="mt-0.5 text-xs opacity-65">
                当前版本 <code>v{{ store.appVersion }}</code>
                <span v-if="updateState.statusText"> · {{ updateState.statusText }}</span>
              </div>
            </div>
            <div class="flex items-center gap-2">
              <button
                v-if="updateState.available"
                type="button"
                class="btn-primary px-3.5 py-2 text-xs"
                :disabled="updateState.downloading"
                @click="installPendingUpdate"
              >
                {{ updateState.downloading ? `下载中 ${updateState.progress}%` : `更新至 v${updateState.version}` }}
              </button>
              <button
                type="button"
                class="btn-secondary px-3.5 py-2 text-xs"
                :disabled="updateState.checking || updateState.downloading"
                @click="checkForUpdates(false)"
              >
                <RefreshCw class="h-3.5 w-3.5" :class="updateState.checking ? 'animate-spin' : ''" />
                检查更新
              </button>
            </div>
          </div>
        </div>
      </template>
    </section>
  </div>
</template>
