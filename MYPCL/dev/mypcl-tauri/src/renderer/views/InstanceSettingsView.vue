<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue';
import {
  Box,
  Copy,
  Download,
  FolderOpen,
  Package,
  Puzzle,
  RefreshCw,
  Search,
  Star,
  Trash2,
  Wrench,
  X,
} from 'lucide-vue-next';
import type {
  InstanceMeta,
  LocalModInfo,
  ModrinthProjectHit,
  SystemMemoryInfo,
} from '@shared/types';
import {
  getSelectedInstance,
  notify,
  refreshInstances,
  store,
} from '../store';

type Section = 'overview' | 'settings' | 'mods' | 'export';

const section = ref<Section>('overview');
const meta = ref<InstanceMeta>({
  icon: 'auto',
  category: 'auto',
  description: '',
  favorite: false,
  isolation: 'follow',
  windowTitle: '',
  customInfo: '',
  javaPath: '',
  memoryMode: 'global',
  customMemoryMb: 4096,
  memoryOptimize: 'follow',
});
const showScopeBanner = ref(true);
const memInfo = ref<SystemMemoryInfo>({
  totalMb: store.totalMemoryMb || 16384,
  usedMb: Math.round((store.totalMemoryMb || 16384) * 0.45),
  availableMb: Math.round((store.totalMemoryMb || 16384) * 0.55),
});

// Mod manager state
const modSubTab = ref<'local' | 'search'>('local');
const localMods = ref<LocalModInfo[]>([]);
const loadingMods = ref(false);
const modQuery = ref('');
const modHits = ref<ModrinthProjectHit[]>([]);
const searchingMods = ref(false);
const installingModId = ref('');

// Dialogs
const showRenameModal = ref(false);
const renameInput = ref('');
const showDescModal = ref(false);
const descInput = ref('');
const showDeleteModal = ref(false);
const busy = ref(false);

const instance = computed(
  () =>
    store.instances.find((i) => i.id === store.editingInstanceId) ??
    getSelectedInstance()
);

const loaderLabel = computed(() => {
  const t = instance.value?.loaderType || 'vanilla';
  const map: Record<string, string> = {
    vanilla: '原版',
    fabric: 'Fabric',
    neoforge: 'NeoForge',
    forge: 'Forge',
    quilt: 'Quilt',
    optifine: 'OptiFine',
    unknown: '未知',
  };
  return map[t] || t;
});

const effectiveIcon = computed(() => {
  if (meta.value.icon && meta.value.icon !== 'auto') return meta.value.icon;
  const t = instance.value?.loaderType;
  if (t === 'fabric') return 'book';
  if (t === 'forge' || t === 'neoforge') return 'anvil';
  return 'grass';
});

async function loadInstanceData() {
  if (!instance.value) return;
  try {
    const loaded = await window.mypcl.minecraft.getInstanceMeta(instance.value.id);
    meta.value = {
      icon: loaded.icon || 'auto',
      category: loaded.category || 'auto',
      description: loaded.description || '',
      favorite: Boolean(loaded.favorite),
      isolation: loaded.isolation || 'follow',
      windowTitle: loaded.windowTitle || '',
      customInfo: loaded.customInfo || '',
      javaPath: loaded.javaPath || '',
      memoryMode: loaded.memoryMode || 'global',
      customMemoryMb: loaded.customMemoryMb || store.config?.maxMemoryMb || 4096,
      memoryOptimize: loaded.memoryOptimize || 'follow',
    };
  } catch {
    meta.value = {
      icon: 'auto',
      category: 'auto',
      description: '',
      favorite: false,
      isolation: 'follow',
      windowTitle: '',
      customInfo: '',
      javaPath: '',
      memoryMode: 'global',
      customMemoryMb: store.config?.maxMemoryMb || 4096,
      memoryOptimize: 'follow',
    };
  }
  try {
    memInfo.value = await window.mypcl.minecraft.getMemoryInfo();
  } catch {
    // keep fallback estimate
  }
  await loadLocalMods();
}

const maxSliderMemoryMb = computed(() => Math.max(2048, memInfo.value.totalMb - 1024));

const autoMemoryMb = computed(() => {
  const rec = Math.floor((memInfo.value.availableMb * 0.65) / 256) * 256;
  return Math.max(1024, Math.min(8192, rec));
});

const effectiveMemoryMb = computed(() => {
  if (meta.value.memoryMode === 'custom') return meta.value.customMemoryMb || 4096;
  if (meta.value.memoryMode === 'auto') return autoMemoryMb.value;
  return store.config?.maxMemoryMb || 4096;
});

const usedPct = computed(() => {
  const total = Math.max(1, memInfo.value.totalMb);
  return Math.min(100, Math.round((memInfo.value.usedMb / total) * 100));
});

const allocPct = computed(() => {
  const total = Math.max(1, memInfo.value.totalMb);
  return Math.min(100 - usedPct.value, Math.round((effectiveMemoryMb.value / total) * 100));
});

function formatGb(mb: number): string {
  return `${(mb / 1024).toFixed(1)} GB`;
}

async function saveMeta() {
  if (!instance.value) return;
  try {
    meta.value = await window.mypcl.minecraft.saveInstanceMeta(instance.value.id, {
      ...meta.value,
    });
  } catch (e: any) {
    notify(e?.message || '保存版本信息失败', 'error');
  }
}

async function toggleFavorite() {
  meta.value.favorite = !meta.value.favorite;
  await saveMeta();
  notify(meta.value.favorite ? '已加入收藏夹' : '已取消收藏', 'success');
}

function openRename() {
  if (!instance.value) return;
  renameInput.value = instance.value.name;
  showRenameModal.value = true;
}

async function confirmRename() {
  if (!instance.value) return;
  const next = renameInput.value.trim();
  if (!next) return;
  busy.value = true;
  try {
    const updated = await window.mypcl.minecraft.renameInstance(instance.value.id, next);
    await refreshInstances();
    store.editingInstanceId = updated.id;
    showRenameModal.value = false;
    notify(`已重命名为 ${updated.name}`, 'success');
  } catch (e: any) {
    notify(e?.message || '重命名失败', 'error');
  } finally {
    busy.value = false;
  }
}

function openDesc() {
  descInput.value = meta.value.description || '';
  showDescModal.value = true;
}

async function confirmDesc() {
  meta.value.description = descInput.value.trim();
  await saveMeta();
  showDescModal.value = false;
  notify('已更新版本描述', 'success');
}

async function openSubdir(subdir: string) {
  if (!instance.value) return;
  try {
    const path = await window.mypcl.minecraft.ensureInstanceSubdir(instance.value.id, subdir);
    await window.mypcl.window.openPath(path);
  } catch (e: any) {
    const msg = typeof e === 'string' ? e : e?.message || '打开目录失败';
    notify(msg, 'error');
  }
}

async function repairFiles() {
  if (!instance.value) return;
  const inst = instance.value;
  if (inst.loaderType !== 'vanilla' && inst.loaderType !== 'fabric') {
    notify('当前暂仅支持原版与 Fabric 实例自动补全文件', 'warning');
    return;
  }
  busy.value = true;
  try {
    await window.mypcl.minecraft.installVersion({
      mcVersion: inst.minecraftVersion,
      loaderType: inst.loaderType === 'fabric' ? 'fabric' : 'vanilla',
      loaderVersion: inst.loaderVersion,
      customName: inst.id,
    });
    notify(`已完成 ${inst.name} 文件校验与补全`, 'success');
  } catch (e: any) {
    notify(e?.message || '补全文件失败', 'error');
  } finally {
    busy.value = false;
  }
}

async function exportLaunchScript() {
  if (!instance.value) return;
  const summary = `MYPCL 实例：${instance.value.name}\nMC 版本：${instance.value.minecraftVersion}\n加载器：${loaderLabel.value}${instance.value.loaderVersion ? ` ${instance.value.loaderVersion}` : ''}\n目录：${instance.value.versionDir}`;
  await window.mypcl.window.copyText(summary);
  notify('已复制该版本配置信息到剪贴板', 'success');
}

async function confirmDelete() {
  if (!instance.value) return;
  const name = instance.value.name;
  busy.value = true;
  try {
    await window.mypcl.minecraft.deleteInstance(instance.value.id);
    await refreshInstances();
    showDeleteModal.value = false;
    store.editingInstanceId = '';
    store.activeTab = 'launch';
    notify(`已删除版本 ${name}`, 'info');
  } catch (e: any) {
    notify(e?.message || '删除失败', 'error');
  } finally {
    busy.value = false;
  }
}

// Mods
async function loadLocalMods() {
  if (!instance.value) return;
  loadingMods.value = true;
  try {
    localMods.value = await window.mypcl.mods.listLocalMods(instance.value.id);
  } finally {
    loadingMods.value = false;
  }
}

async function toggleMod(fileName: string) {
  if (!instance.value) return;
  localMods.value = await window.mypcl.mods.toggleLocalMod(instance.value.id, fileName);
}

async function deleteMod(fileName: string) {
  if (!instance.value) return;
  localMods.value = await window.mypcl.mods.deleteLocalMod(instance.value.id, fileName);
  notify(`已删除 ${fileName}`, 'info');
}

async function searchMods() {
  if (!instance.value) return;
  searchingMods.value = true;
  try {
    const loader =
      instance.value.loaderType !== 'vanilla' && instance.value.loaderType !== 'unknown'
        ? instance.value.loaderType
        : undefined;
    const res = await window.mypcl.mods.searchModrinth({
      query: modQuery.value.trim(),
      mcVersion: instance.value.minecraftVersion,
      loader,
      limit: 20,
    });
    modHits.value = res.hits;
  } catch (e: any) {
    notify(e?.message || 'Modrinth 搜索失败', 'error');
  } finally {
    searchingMods.value = false;
  }
}

const isVanilla = computed(
  () => !instance.value || instance.value.loaderType === 'vanilla' || instance.value.loaderType === 'unknown'
);

async function installMod(hit: ModrinthProjectHit) {
  if (!instance.value) return;
  if (isVanilla.value) {
    notify('纯净原版不支持加载 Mod，请先在「下载」页安装 Fabric 等加载器版本。', 'warning');
    return;
  }
  installingModId.value = hit.projectId;
  try {
    const loader =
      instance.value.loaderType !== 'vanilla' && instance.value.loaderType !== 'unknown'
        ? instance.value.loaderType
        : undefined;
    const res = await window.mypcl.mods.installModrinthMod({
      projectId: hit.projectId,
      instanceId: instance.value.id,
      mcVersion: instance.value.minecraftVersion,
      loader,
    });
    await loadLocalMods();
    notify(`已安装 ${hit.title}（${res.fileName}）`, 'success');
  } catch (e: any) {
    notify(e?.message || '安装模组失败', 'error');
  } finally {
    installingModId.value = '';
  }
}

async function copyModList() {
  const txt = localMods.value
    .map((m) => `${m.enabled ? '[启用]' : '[禁用]'} ${m.fileName}`)
    .join('\n');
  await window.mypcl.window.copyText(txt || '（无已安装模组）');
  notify('已复制 Mod 列表到剪贴板', 'success');
}

function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / 1024 / 1024).toFixed(2)} MB`;
}

watch(
  () => modSubTab.value,
  (t) => {
    if (t === 'search' && modHits.value.length === 0) {
      void searchMods();
    }
  }
);

watch(
  () => instance.value?.id,
  () => {
    void loadInstanceData();
  }
);

onMounted(() => {
  void loadInstanceData();
});
</script>

<template>
  <div class="grid h-full grid-cols-[176px_1fr]">
    <!-- Left Vertical Sidebar -->
    <aside
      class="flex flex-col border-r border-slate-500/12 bg-white/82 py-4 dark:bg-slate-900/55"
    >
      <button
        v-for="item in [
          { id: 'overview', label: '概览', icon: Box },
          { id: 'settings', label: '设置', icon: Wrench },
          { id: 'mods', label: 'Mod 管理', icon: Puzzle },
          { id: 'export', label: '导出', icon: Package },
        ]"
        :key="item.id"
        type="button"
        class="relative flex items-center gap-3 px-5 py-3 text-[13.5px] font-medium transition"
        :class="
          section === item.id
            ? 'text-accent bg-accent/8'
            : 'text-slate-600 hover:bg-black/5 hover:text-slate-900 dark:text-slate-300 dark:hover:bg-white/5 dark:hover:text-white'
        "
        @click="section = item.id as Section"
      >
        <span
          v-if="section === item.id"
          class="absolute left-0 top-2 bottom-2 w-[3px] rounded-r bg-accent"
        />
        <component :is="item.icon" class="h-4.5 w-4.5" />
        <span>{{ item.label }}</span>
      </button>
    </aside>

    <!-- Right Content -->
    <div v-if="instance" class="h-full overflow-y-auto px-7 py-5">
      <!-- OVERVIEW -->
      <div v-if="section === 'overview'" class="mx-auto max-w-[780px] space-y-4">
        <!-- Version Header Card -->
        <div
          class="flex items-center justify-between rounded-xl border border-white/85 bg-white/88 px-5 py-4 shadow-sm dark:border-white/10 dark:bg-slate-900/70"
        >
          <div class="flex items-center gap-4 min-w-0">
            <!-- Pixel Block Icon -->
            <div class="flex h-11 w-11 shrink-0 items-center justify-center">
              <svg
                v-if="effectiveIcon === 'grass'"
                viewBox="0 0 16 16"
                class="h-10 w-10 drop-shadow-sm"
                shape-rendering="crispEdges"
              >
                <polygon points="8,1 15,4.5 8,8 1,4.5" fill="#70b237" />
                <polygon points="8,1 15,4.5 12,6 5,2.5" fill="#82c941" />
                <polygon points="1,4.5 8,8 8,15 1,11.5" fill="#7a5230" />
                <polygon points="1,4.5 8,8 8,10 1,6.5" fill="#5d992c" />
                <polygon points="8,8 15,4.5 15,11.5 8,15" fill="#5f3f24" />
                <polygon points="8,8 15,4.5 15,6.5 8,10" fill="#4b7c22" />
              </svg>
              <svg
                v-else-if="effectiveIcon === 'diamond'"
                viewBox="0 0 16 16"
                class="h-10 w-10 drop-shadow-sm"
                shape-rendering="crispEdges"
              >
                <polygon points="8,1 15,4.5 8,8 1,4.5" fill="#67e8f9" />
                <polygon points="1,4.5 8,8 8,15 1,11.5" fill="#06b6d4" />
                <polygon points="8,8 15,4.5 15,11.5 8,15" fill="#0e7490" />
              </svg>
              <svg
                v-else-if="effectiveIcon === 'anvil'"
                viewBox="0 0 16 16"
                class="h-10 w-10 drop-shadow-sm"
                shape-rendering="crispEdges"
              >
                <polygon points="8,1 15,4.5 8,8 1,4.5" fill="#94a3b8" />
                <polygon points="1,4.5 8,8 8,15 1,11.5" fill="#64748b" />
                <polygon points="8,8 15,4.5 15,11.5 8,15" fill="#334155" />
              </svg>
              <svg
                v-else
                viewBox="0 0 16 16"
                class="h-10 w-10 drop-shadow-sm"
                shape-rendering="crispEdges"
              >
                <polygon points="8,1 15,4.5 8,8 1,4.5" fill="#60a5fa" />
                <polygon points="1,4.5 8,8 8,15 1,11.5" fill="#2563eb" />
                <polygon points="8,8 15,4.5 15,11.5 8,15" fill="#1e40af" />
              </svg>
            </div>
            <div class="min-w-0">
              <div class="flex items-center gap-2">
                <span class="truncate text-[16px] font-semibold">{{ instance.name }}</span>
                <Star
                  v-if="meta.favorite"
                  class="h-4 w-4 shrink-0 fill-amber-400 text-amber-400"
                />
              </div>
              <div class="mt-0.5 text-xs opacity-60">
                {{ loaderLabel }} {{ instance.minecraftVersion }}
                <span v-if="meta.description"> · {{ meta.description }}</span>
              </div>
            </div>
          </div>
        </div>

        <!-- 个性化 Card -->
        <div
          class="rounded-xl border border-white/85 bg-white/88 px-6 py-5 shadow-sm dark:border-white/10 dark:bg-slate-900/70"
        >
          <h3 class="mb-4 text-[14.5px] font-semibold">个性化</h3>
          <div class="space-y-3">
            <div class="grid grid-cols-[64px_1fr] items-center gap-2">
              <span class="text-[13px] opacity-75">图标</span>
              <select
                v-model="meta.icon"
                class="input-field h-9 py-1 text-[13px]"
                @change="saveMeta"
              >
                <option value="auto">自动</option>
                <option value="grass">草方块</option>
                <option value="diamond">钻石块</option>
                <option value="anvil">铁砧（Forge/NeoForge）</option>
                <option value="book">书本（Fabric）</option>
              </select>
            </div>
            <div class="grid grid-cols-[64px_1fr] items-center gap-2">
              <span class="text-[13px] opacity-75">分类</span>
              <select
                v-model="meta.category"
                class="input-field h-9 py-1 text-[13px]"
                @change="saveMeta"
              >
                <option value="auto">自动</option>
                <option value="favorite">常用</option>
                <option value="modpack">整合包</option>
                <option value="test">测试</option>
              </select>
            </div>
            <div class="flex flex-wrap gap-3 pt-2">
              <button
                type="button"
                class="btn-secondary min-w-[140px] h-9 px-4 text-[13px]"
                @click="openRename"
              >
                修改版本名
              </button>
              <button
                type="button"
                class="btn-secondary min-w-[140px] h-9 px-4 text-[13px]"
                @click="openDesc"
              >
                修改版本描述
              </button>
              <button
                type="button"
                class="btn-secondary min-w-[140px] h-9 px-4 text-[13px]"
                :class="meta.favorite ? '!border-amber-400/60 text-amber-600 dark:text-amber-400' : ''"
                @click="toggleFavorite"
              >
                {{ meta.favorite ? '已收藏' : '加入收藏夹' }}
              </button>
            </div>
          </div>
        </div>

        <!-- 快捷方式 Card -->
        <div
          class="rounded-xl border border-white/85 bg-white/88 px-6 py-5 shadow-sm dark:border-white/10 dark:bg-slate-900/70"
        >
          <h3 class="mb-4 text-[14.5px] font-semibold">快捷方式</h3>
          <div class="flex flex-wrap gap-3">
            <button
              type="button"
              class="btn-secondary min-w-[140px] h-9 px-4 text-[13px]"
              @click="openSubdir('root')"
            >
              版本文件夹
            </button>
            <button
              type="button"
              class="btn-secondary min-w-[140px] h-9 px-4 text-[13px]"
              @click="openSubdir('saves')"
            >
              存档文件夹
            </button>
            <button
              type="button"
              class="btn-secondary min-w-[140px] h-9 px-4 text-[13px]"
              @click="openSubdir('mods')"
            >
              Mod 文件夹
            </button>
          </div>
        </div>

        <!-- 高级管理 Card -->
        <div
          class="rounded-xl border border-white/85 bg-white/88 px-6 py-5 shadow-sm dark:border-white/10 dark:bg-slate-900/70"
        >
          <h3 class="mb-4 text-[14.5px] font-semibold">高级管理</h3>
          <div class="flex flex-wrap gap-3">
            <button
              type="button"
              class="btn-secondary min-w-[140px] h-9 px-4 text-[13px]"
              @click="exportLaunchScript"
            >
              复制版本信息
            </button>
            <button
              type="button"
              class="btn-secondary min-w-[140px] h-9 px-4 text-[13px]"
              :disabled="busy"
              @click="repairFiles"
            >
              {{ busy ? '正在补全...' : '补全文件' }}
            </button>
            <button
              type="button"
              class="min-w-[140px] h-9 rounded-xl border border-rose-500/70 bg-transparent px-4 text-[13px] font-medium text-rose-500 transition hover:bg-rose-500 hover:text-white active:scale-[0.98]"
              @click="showDeleteModal = true"
            >
              删除版本
            </button>
          </div>
        </div>
      </div>

      <!-- INSTANCE LAUNCH SETTINGS -->
      <div v-else-if="section === 'settings'" class="mx-auto max-w-[780px] space-y-4">
        <!-- Scope Info Banner -->
        <div
          v-if="showScopeBanner"
          class="flex items-center justify-between rounded-md border-l-4 border-[#0284c7] bg-[#bae6fd]/85 px-4 py-2.5 text-[13.5px] text-[#0369a1] shadow-sm dark:border-sky-400 dark:bg-sky-500/20 dark:text-sky-200"
        >
          <span>这些设置只对该游戏版本生效，不影响其他版本。</span>
          <button
            type="button"
            class="rounded p-0.5 opacity-75 transition hover:bg-black/5 hover:opacity-100"
            @click="showScopeBanner = false"
          >
            <X class="h-4 w-4" />
          </button>
        </div>

        <!-- 启动选项 Card -->
        <div
          class="rounded-xl border border-white/85 bg-white/88 px-6 py-5 shadow-sm dark:border-white/10 dark:bg-slate-900/70 space-y-3.5"
        >
          <h3 class="text-[14.5px] font-semibold text-accent">启动选项</h3>

          <div class="grid grid-cols-[108px_1fr] items-center gap-3">
            <span class="text-[13.5px]">版本隔离</span>
            <select
              v-model="meta.isolation"
              class="input-field h-10 rounded-[6px] border-accent/40 text-[13.5px]"
              @change="saveMeta"
            >
              <option value="follow">跟随全局设置</option>
              <option value="on">开启</option>
              <option value="off">关闭</option>
            </select>
          </div>

          <div class="grid grid-cols-[108px_1fr] items-center gap-3">
            <span class="text-[13.5px]">游戏窗口标题</span>
            <input
              v-model="meta.windowTitle"
              type="text"
              class="input-field h-10 rounded-[6px] border-accent/40 text-[13.5px]"
              placeholder="跟随全局设置"
              @blur="saveMeta"
              @keyup.enter="saveMeta"
            />
          </div>

          <div class="grid grid-cols-[108px_1fr] items-center gap-3">
            <span class="text-[13.5px]">自定义信息</span>
            <input
              v-model="meta.customInfo"
              type="text"
              class="input-field h-10 rounded-[6px] border-accent/40 text-[13.5px]"
              placeholder="跟随全局设置"
              @blur="saveMeta"
              @keyup.enter="saveMeta"
            />
          </div>

          <div class="grid grid-cols-[108px_1fr] items-center gap-3">
            <span class="text-[13.5px]">游戏 Java</span>
            <select
              v-model="meta.javaPath"
              class="input-field h-10 rounded-[6px] border-accent/40 text-[13.5px]"
              @change="saveMeta"
            >
              <option value="">跟随全局设置</option>
              <option v-for="j in store.javas" :key="j.path" :value="j.path">
                Java {{ j.major }} ({{ j.version }}) — {{ j.path }}
              </option>
            </select>
          </div>
        </div>

        <!-- 游戏内存 Card -->
        <div
          class="rounded-xl border border-white/85 bg-white/88 px-6 py-5 shadow-sm dark:border-white/10 dark:bg-slate-900/70 space-y-4"
        >
          <h3 class="text-[14.5px] font-semibold">游戏内存</h3>

          <div class="space-y-3 text-[13.5px]">
            <label class="flex cursor-pointer items-center gap-2.5">
              <input
                v-model="meta.memoryMode"
                type="radio"
                value="global"
                class="h-4 w-4 accent-accent"
                @change="saveMeta"
              />
              <span>跟随全局设置</span>
              <span class="ml-1 text-xs opacity-55">
                （当前 {{ formatGb(store.config?.maxMemoryMb || 4096) }}）
              </span>
            </label>

            <label class="flex cursor-pointer items-center gap-2.5">
              <input
                v-model="meta.memoryMode"
                type="radio"
                value="auto"
                class="h-4 w-4 accent-accent"
                @change="saveMeta"
              />
              <span>自动配置</span>
              <span class="ml-1 text-xs opacity-55">
                （预计 {{ formatGb(autoMemoryMb) }}）
              </span>
            </label>

            <div class="flex items-center gap-3">
              <label class="flex shrink-0 cursor-pointer items-center gap-2.5">
                <input
                  v-model="meta.memoryMode"
                  type="radio"
                  value="custom"
                  class="h-4 w-4 accent-accent"
                  @change="saveMeta"
                />
                <span>自定义</span>
              </label>
              <input
                v-model.number="meta.customMemoryMb"
                type="range"
                min="512"
                :max="maxSliderMemoryMb"
                step="256"
                :disabled="meta.memoryMode !== 'custom'"
                class="flex-1 accent-accent disabled:opacity-40"
                @change="saveMeta"
              />
              <span class="w-16 text-right font-mono text-xs opacity-70">
                {{ formatGb(meta.customMemoryMb || 4096) }}
              </span>
            </div>
          </div>

          <div class="grid grid-cols-[170px_1fr] items-center gap-3 pt-1">
            <span class="text-[13.5px]">启动游戏前进行内存优化</span>
            <select
              v-model="meta.memoryOptimize"
              class="input-field h-10 rounded-[6px] border-accent/40 text-[13.5px]"
              @change="saveMeta"
            >
              <option value="follow">跟随全局设置</option>
              <option value="on">开启</option>
              <option value="off">关闭</option>
            </select>
          </div>

          <!-- Real-time Memory Distribution Bar -->
          <div class="space-y-1.5 pt-2">
            <div class="flex justify-between text-[12px] opacity-65">
              <span>已使用内存 {{ formatGb(memInfo.usedMb) }}</span>
              <span>游戏分配 {{ formatGb(effectiveMemoryMb) }}</span>
              <span>总计 {{ formatGb(memInfo.totalMb) }}</span>
            </div>
            <div class="flex h-3 w-full overflow-hidden rounded-full bg-slate-500/12">
              <div
                class="h-full bg-slate-400/70 transition-all duration-300 dark:bg-slate-500"
                :style="{ width: `${usedPct}%` }"
              />
              <div
                class="h-full bg-accent transition-all duration-300"
                :style="{ width: `${allocPct}%` }"
              />
            </div>
          </div>
        </div>
      </div>

      <!-- MOD MANAGER -->
      <div v-else-if="section === 'mods'" class="mx-auto max-w-[780px] flex h-full flex-col gap-3">
        <div
          class="flex items-center justify-between rounded-xl border border-white/85 bg-white/88 px-4 py-3 shadow-sm dark:border-white/10 dark:bg-slate-900/70"
        >
          <div class="flex items-center gap-1 rounded-lg bg-slate-500/10 p-1 text-xs font-medium">
            <button
              type="button"
              class="rounded-md px-3 py-1.5 transition"
              :class="modSubTab === 'local' ? 'bg-white text-accent shadow-sm dark:bg-slate-800' : 'opacity-70'"
              @click="modSubTab = 'local'"
            >
              已安装 ({{ localMods.length }})
            </button>
            <button
              type="button"
              class="rounded-md px-3 py-1.5 transition"
              :class="modSubTab === 'search' ? 'bg-white text-accent shadow-sm dark:bg-slate-800' : 'opacity-70'"
              @click="modSubTab = 'search'"
            >
              添加 Mod（Modrinth）
            </button>
          </div>
          <div class="flex items-center gap-2">
            <button
              type="button"
              class="btn-secondary h-8 px-3 text-xs"
              @click="openSubdir('mods')"
            >
              <FolderOpen class="h-3.5 w-3.5" />打开文件夹
            </button>
            <button
              type="button"
              class="btn-secondary h-8 px-2.5 text-xs"
              title="刷新"
              @click="modSubTab === 'local' ? loadLocalMods() : searchMods()"
            >
              <RefreshCw class="h-3.5 w-3.5" />
            </button>
          </div>
        </div>

        <div
          v-if="isVanilla"
          class="flex items-center justify-between gap-3 rounded-lg border border-amber-500/30 bg-amber-500/10 px-4 py-2.5 text-xs text-amber-700 dark:text-amber-300"
        >
          <span>当前为纯净原版实例，游戏本身不会加载 mods 目录中的模组。请先安装 Fabric 等加载器版本。</span>
          <button
            type="button"
            class="shrink-0 rounded-lg bg-amber-500/20 px-3 py-1 font-medium hover:bg-amber-500/30 transition"
            @click="store.activeTab = 'download'"
          >
            去下载 Fabric
          </button>
        </div>

        <!-- Local Installed Mods -->
        <div
          v-if="modSubTab === 'local'"
          class="flex-1 overflow-y-auto rounded-xl border border-white/85 bg-white/88 p-4 shadow-sm dark:border-white/10 dark:bg-slate-900/70"
        >
          <div v-if="loadingMods" class="py-12 text-center text-sm opacity-60">正在读取模组...</div>
          <div v-else-if="localMods.length === 0" class="flex flex-col items-center justify-center gap-3 py-14 text-sm opacity-60">
            <Puzzle class="h-9 w-9 opacity-40" />
            <span>此版本暂无已安装的 Mod</span>
            <button
              type="button"
              class="btn-primary px-4 py-2 text-xs"
              @click="modSubTab = 'search'"
            >
              前往添加 Mod
            </button>
          </div>
          <div v-else class="space-y-2">
            <div
              v-for="mod in localMods"
              :key="mod.fileName"
              class="flex items-center justify-between rounded-xl border border-slate-500/10 bg-white/60 px-4 py-2.5 dark:bg-white/[0.04]"
            >
              <div class="min-w-0 pr-3">
                <div
                  class="truncate text-[13px] font-medium"
                  :class="mod.enabled ? '' : 'opacity-50 line-through'"
                >
                  {{ mod.fileName }}
                </div>
                <div class="text-[11px] opacity-55">{{ formatSize(mod.sizeBytes) }}</div>
              </div>
              <div class="flex shrink-0 items-center gap-2">
                <span
                  v-if="isVanilla"
                  class="rounded-full bg-slate-500/15 px-3 py-1 text-[11.5px] font-medium opacity-70"
                  title="纯净原版不会加载 mods 文件夹"
                >
                  未生效（原版）
                </span>
                <button
                  v-else
                  type="button"
                  class="rounded-full px-3 py-1 text-[11.5px] font-medium transition"
                  :class="
                    mod.enabled
                      ? 'bg-emerald-500/15 text-emerald-600 dark:text-emerald-400'
                      : 'bg-slate-500/15 opacity-70'
                  "
                  @click="toggleMod(mod.fileName)"
                >
                  {{ mod.enabled ? '已启用' : '已禁用' }}
                </button>
                <button
                  type="button"
                  class="rounded-lg p-1.5 opacity-55 transition hover:bg-rose-500/15 hover:text-rose-500 hover:opacity-100"
                  title="删除"
                  @click="deleteMod(mod.fileName)"
                >
                  <Trash2 class="h-3.5 w-3.5" />
                </button>
              </div>
            </div>
          </div>
        </div>

        <!-- Modrinth Search & Install -->
        <div
          v-else
          class="flex flex-1 min-h-0 flex-col rounded-xl border border-white/85 bg-white/88 p-4 shadow-sm dark:border-white/10 dark:bg-slate-900/70"
        >
          <div class="mb-3 flex gap-2">
            <div class="relative flex-1">
              <Search class="pointer-events-none absolute left-3 top-2.5 h-4 w-4 opacity-45" />
              <input
                v-model="modQuery"
                class="input-field pl-9"
                :placeholder="`搜索适配 ${instance.minecraftVersion} (${loaderLabel}) 的模组...`"
                @keyup.enter="searchMods"
              />
            </div>
            <button
              type="button"
              class="btn-primary px-4 text-xs"
              :disabled="searchingMods"
              @click="searchMods"
            >
              搜索
            </button>
          </div>

          <div class="flex-1 overflow-y-auto space-y-2 pr-1">
            <div v-if="searchingMods" class="py-12 text-center text-sm opacity-60">正在搜索 Modrinth...</div>
            <div v-else-if="modHits.length === 0" class="py-12 text-center text-sm opacity-60">
              未找到匹配的模组，试试其他关键词
            </div>
            <div
              v-for="hit in modHits"
              :key="hit.projectId"
              class="flex items-center gap-3 rounded-xl border border-slate-500/10 bg-white/60 p-3 dark:bg-white/[0.04]"
            >
              <img
                v-if="hit.iconUrl"
                :src="hit.iconUrl"
                :alt="hit.title"
                class="h-10 w-10 shrink-0 rounded-lg object-cover bg-slate-500/10"
              />
              <div v-else class="flex h-10 w-10 shrink-0 items-center justify-center rounded-lg bg-accent/10 text-accent">
                <Puzzle class="h-5 w-5" />
              </div>
              <div class="min-w-0 flex-1">
                <div class="flex items-center gap-2">
                  <span class="truncate text-[13.5px] font-semibold">{{ hit.title }}</span>
                  <span class="text-[11px] opacity-55">by {{ hit.author }}</span>
                </div>
                <p class="mt-0.5 line-clamp-1 text-xs opacity-65">{{ hit.description }}</p>
              </div>
              <button
                type="button"
                class="btn-primary shrink-0 h-8 px-3 text-xs"
                :disabled="isVanilla || installingModId === hit.projectId"
                :title="isVanilla ? '纯净原版不支持加载 Mod' : ''"
                @click="installMod(hit)"
              >
                <Download class="h-3.5 w-3.5" />
                {{ isVanilla ? '需加载器' : installingModId === hit.projectId ? '安装中...' : '安装' }}
              </button>
            </div>
          </div>
        </div>
      </div>

      <!-- EXPORT -->
      <div v-else-if="section === 'export'" class="mx-auto max-w-[780px] space-y-4">
        <div
          class="rounded-xl border border-white/85 bg-white/88 px-6 py-5 shadow-sm dark:border-white/10 dark:bg-slate-900/70 space-y-3"
        >
          <h3 class="text-[14.5px] font-semibold">导出与清单</h3>
          <p class="text-xs opacity-65">快速导出当前版本的模组清单或打开目录进行打包备份。</p>
          <div class="flex flex-wrap gap-3 pt-2">
            <button
              type="button"
              class="btn-secondary h-9 px-4 text-[13px]"
              @click="copyModList"
            >
              <Copy class="h-3.5 w-3.5" />复制 Mod 列表 ({{ localMods.length }})
            </button>
            <button
              type="button"
              class="btn-secondary h-9 px-4 text-[13px]"
              @click="exportLaunchScript"
            >
              <Copy class="h-3.5 w-3.5" />复制版本信息
            </button>
            <button
              type="button"
              class="btn-secondary h-9 px-4 text-[13px]"
              @click="openSubdir('root')"
            >
              <FolderOpen class="h-3.5 w-3.5" />打开版本目录
            </button>
          </div>
        </div>
      </div>
    </div>

    <!-- Rename Modal -->
    <div
      v-if="showRenameModal"
      class="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/35 backdrop-blur-sm"
      @click.self="showRenameModal = false"
    >
      <div class="glass-card w-[380px] p-5 space-y-3">
        <h3 class="text-base font-bold">修改版本名</h3>
        <input v-model="renameInput" class="input-field" placeholder="输入新的版本名称" @keyup.enter="confirmRename" />
        <div class="flex justify-end gap-2">
          <button type="button" class="btn-secondary px-4 py-1.5 text-xs" @click="showRenameModal = false">取消</button>
          <button type="button" class="btn-primary px-4 py-1.5 text-xs" :disabled="busy" @click="confirmRename">确定</button>
        </div>
      </div>
    </div>

    <!-- Description Modal -->
    <div
      v-if="showDescModal"
      class="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/35 backdrop-blur-sm"
      @click.self="showDescModal = false"
    >
      <div class="glass-card w-[400px] p-5 space-y-3">
        <h3 class="text-base font-bold">修改版本描述</h3>
        <textarea v-model="descInput" rows="3" class="input-field" placeholder="输入简短备注（可选）" />
        <div class="flex justify-end gap-2">
          <button type="button" class="btn-secondary px-4 py-1.5 text-xs" @click="showDescModal = false">取消</button>
          <button type="button" class="btn-primary px-4 py-1.5 text-xs" @click="confirmDesc">保存</button>
        </div>
      </div>
    </div>

    <!-- Delete Confirm Modal -->
    <div
      v-if="showDeleteModal"
      class="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/35 backdrop-blur-sm"
      @click.self="showDeleteModal = false"
    >
      <div class="glass-card w-[380px] p-5 space-y-3">
        <h3 class="text-base font-bold text-rose-500">确认删除版本</h3>
        <p class="text-xs leading-relaxed opacity-75">
          将永久删除「<strong>{{ instance?.name }}</strong>」文件夹及其内的隔离存档与 Mod，此操作无法撤销。
        </p>
        <div class="flex justify-end gap-2">
          <button type="button" class="btn-secondary px-4 py-1.5 text-xs" @click="showDeleteModal = false">取消</button>
          <button
            type="button"
            class="rounded-xl bg-rose-500 px-4 py-1.5 text-xs font-medium text-white hover:bg-rose-600 transition"
            :disabled="busy"
            @click="confirmDelete"
          >
            确认删除
          </button>
        </div>
      </div>
    </div>
  </div>
</template>
