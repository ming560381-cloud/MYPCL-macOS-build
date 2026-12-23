<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue';
import {
  ArrowLeft,
  Box,
  Clock,
  Download,
  ExternalLink,
  Globe,
  Image as ImageIcon,
  LayoutGrid,
  Package,
  Puzzle,
  RefreshCw,
  Search,
  Sun,
} from 'lucide-vue-next';
import type {
  ModrinthProjectHit,
  ModrinthProjectVersion,
  RemoteVersionItem,
} from '@shared/types';
import { getSelectedInstance, notify, refreshInstances, store } from '../store';

type ResourceTab = 'minecraft' | 'mod' | 'modpack' | 'datapack' | 'resourcepack' | 'shader';
type CommunityType = 'mod' | 'modpack' | 'datapack' | 'resourcepack' | 'shader';

const activeSection = ref<ResourceTab>('mod');

// ===== Game Core Installer (Minecraft) =====
const includeSnapshots = ref(false);
const remoteVersions = ref<RemoteVersionItem[]>([]);
const versionQuery = ref('');
const loadingVersions = ref(false);
const selectedMc = ref('');
const selectedLoader = ref<'vanilla' | 'fabric' | 'neoforge' | 'forge'>('vanilla');
const loaderVersions = ref<string[]>([]);
const selectedLoaderVer = ref('');
const installingCore = ref(false);

const filteredVersions = computed(() => {
  const q = versionQuery.value.trim().toLowerCase();
  const list = q
    ? remoteVersions.value.filter((v) => v.id.toLowerCase().includes(q))
    : remoteVersions.value;
  return list.slice(0, 80);
});

async function loadRemoteVersions() {
  loadingVersions.value = true;
  try {
    remoteVersions.value = await window.mypcl.minecraft.listRemoteVersions(includeSnapshots.value);
    if (!selectedMc.value && remoteVersions.value[0]) {
      selectedMc.value = remoteVersions.value[0].id;
    }
  } catch (e: any) {
    notify(typeof e === 'string' ? e : e?.message || '获取版本列表失败', 'error');
  } finally {
    loadingVersions.value = false;
  }
}

watch([selectedMc, selectedLoader], async () => {
  loaderVersions.value = [];
  selectedLoaderVer.value = '';
  if (!selectedMc.value || selectedLoader.value === 'vanilla') return;
  try {
    if (selectedLoader.value === 'fabric') {
      loaderVersions.value = await window.mypcl.minecraft.listFabricLoaders(selectedMc.value);
    } else if (selectedLoader.value === 'neoforge') {
      loaderVersions.value = await window.mypcl.minecraft.listNeoForgeLoaders(selectedMc.value);
    } else if (selectedLoader.value === 'forge') {
      loaderVersions.value = await window.mypcl.minecraft.listForgeLoaders(selectedMc.value);
    }
    selectedLoaderVer.value = loaderVersions.value[0] || '';
  } catch {
    loaderVersions.value = [];
  }
});

async function handleInstallCore() {
  if (!selectedMc.value) return;
  installingCore.value = true;
  try {
    await window.mypcl.minecraft.installVersion({
      mcVersion: selectedMc.value,
      loaderType: selectedLoader.value,
      loaderVersion: selectedLoader.value === 'vanilla' ? undefined : selectedLoaderVer.value,
    });
  } catch (e: any) {
    notify(typeof e === 'string' ? e : e?.message || '安装失败', 'error');
  } finally {
    installingCore.value = false;
  }
}

// ===== Community Resources (Modrinth) =====
const searchQuery = ref('');
const filterSource = ref('all');
const filterVersion = ref('');
const filterCategory = ref('all');
const hits = ref<ModrinthProjectHit[]>([]);
const totalHits = ref(0);
const searching = ref(false);
const hasSearched = ref(false);

// Resource detail / version browser
const selectedProject = ref<ModrinthProjectHit | null>(null);
const projectVersions = ref<ModrinthProjectVersion[]>([]);
const loadingProjectVersions = ref(false);
const detailMcFilter = ref('');
const detailLoaderFilter = ref('all');
const downloadingVersionId = ref('');

const popularMcVersions = [
  '1.21.5',
  '1.21.4',
  '1.21.3',
  '1.21.1',
  '1.21',
  '1.20.6',
  '1.20.4',
  '1.20.1',
  '1.19.4',
  '1.19.2',
  '1.18.2',
  '1.16.5',
  '1.12.2',
];

const categoryOptions: Array<{ value: string; label: string }> = [
  { value: 'all', label: '全部' },
  { value: 'optimization', label: '性能优化' },
  { value: 'adventure', label: '冒险' },
  { value: 'magic', label: '魔法' },
  { value: 'technology', label: '科技' },
  { value: 'utility', label: '实用' },
  { value: 'decoration', label: '装饰' },
  { value: 'combat', label: '战斗' },
  { value: 'worldgen', label: '世界生成' },
  { value: 'equipment', label: '装备' },
  { value: 'food', label: '食物' },
  { value: 'mobs', label: '生物' },
  { value: 'multiplayer', label: '多人' },
  { value: 'lightweight', label: '轻量' },
  { value: 'challenging', label: '硬核' },
];

const tagLabelMap: Record<string, string> = {
  optimization: '性能优化',
  adventure: '冒险',
  magic: '魔法',
  technology: '科技',
  utility: '实用',
  decoration: '装饰',
  combat: '战斗',
  worldgen: '世界生成',
  equipment: '装备',
  food: '食物',
  mobs: '生物',
  multiplayer: '多人',
  lightweight: '轻量',
  challenging: '硬核',
  kitchen_sink: '综合',
  'kitchen-sink': '综合',
  quests: '任务',
  realistic: '写实',
  vanilla_like: '原版风格',
  'vanilla-like': '原版风格',
  fantasy: '奇幻',
  atmosphere: '氛围',
  colored_lighting: '彩色光照',
  'colored-lighting': '彩色光照',
  foliage: '植被',
  shadows: '阴影',
  reflections: '反射',
  high: '高配',
  medium: '中配',
  low: '低配',
  potato: '低配友好',
  gui: '界面',
  tweaks: '微调',
  themed: '主题',
  simplistic: '简约',
  storage: '存储',
  library: '前置库',
  management: '管理',
  social: '社交',
  economy: '经济',
  cursed: '整活',
  game_mechanics: '机制',
  'game-mechanics': '机制',
  minigame: '小游戏',
};

const loaderTags = new Set([
  'fabric',
  'forge',
  'neoforge',
  'quilt',
  'liteloader',
  'iris',
  'optifine',
  'canvas',
  'vanilla',
  'minecraft',
  'datapack',
  'bukkit',
  'spigot',
  'paper',
  'purpur',
  'velocity',
  'bungeecord',
  'folia',
  'sponge',
  'modloader',
  'rift',
]);

const sectionMeta: Record<
  CommunityType,
  { title: string; label: string; icon: any; modpackAction?: boolean }
> = {
  mod: { title: '搜索 Mod', label: 'Mod', icon: Puzzle },
  modpack: { title: '搜索整合包', label: '整合包', icon: Package, modpackAction: true },
  datapack: { title: '搜索数据包', label: '数据包', icon: LayoutGrid },
  resourcepack: { title: '搜索资源包', label: '资源包', icon: ImageIcon },
  shader: { title: '搜索光影包', label: '光影包', icon: Sun },
};

const activeCommunity = computed<CommunityType>(() =>
  activeSection.value === 'minecraft' ? 'mod' : activeSection.value
);

function prettyTags(categories: string[]): string[] {
  const out: string[] = [];
  for (const c of categories) {
    const low = c.toLowerCase();
    if (loaderTags.has(low)) continue;
    const label = tagLabelMap[low];
    if (label && !out.includes(label)) {
      out.push(label);
      if (out.length >= 4) break;
    }
  }
  return out;
}

function loaderSummary(hit: ModrinthProjectHit): string {
  const known = ['fabric', 'forge', 'neoforge', 'quilt', 'iris', 'optifine'];
  const found = hit.categories.find((c) => known.includes(c.toLowerCase()));
  const loaderName = found
    ? found.toLowerCase() === 'neoforge'
      ? 'NeoForge'
      : found[0].toUpperCase() + found.slice(1)
    : '';
  const releaseVers = hit.versions.filter((v) => /^\d+\.\d+/.test(v));
  const minVer = releaseVers[0] || '';
  const verText = minVer ? `${minVer.split('.').slice(0, 2).join('.')}+` : '';
  return [loaderName, verText].filter(Boolean).join(' ') || sectionMeta[activeCommunity.value].label;
}

function formatDownloads(n: number): string {
  if (n >= 10000) {
    return `${Math.round(n / 10000)} 万`;
  }
  if (n >= 1000) {
    return `${(n / 1000).toFixed(1)} 千`;
  }
  return String(n);
}

function formatRelativeTime(iso?: string): string {
  if (!iso) return '';
  const ms = Date.now() - Date.parse(iso);
  if (Number.isNaN(ms) || ms < 0) return '';
  const mins = Math.floor(ms / 60000);
  if (mins < 60) return `${Math.max(1, mins)} 分钟前`;
  const hours = Math.floor(mins / 60);
  if (hours < 24) return `${hours} 小时前`;
  const days = Math.floor(hours / 24);
  if (days < 365) return `${days} 天前`;
  return `${Math.floor(days / 365)} 年前`;
}

function formatFileSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / 1024 / 1024).toFixed(2)} MB`;
}

async function runSearch() {
  if (activeSection.value === 'minecraft') return;
  searching.value = true;
  hasSearched.value = true;
  selectedProject.value = null;
  try {
    const res = await window.mypcl.mods.searchModrinth({
      query: searchQuery.value.trim(),
      projectType: activeCommunity.value,
      mcVersion: filterVersion.value.trim() || undefined,
      category: filterCategory.value !== 'all' ? filterCategory.value : undefined,
      limit: 24,
    });
    hits.value = res.hits;
    totalHits.value = res.totalHits;
  } catch (e: any) {
    notify(typeof e === 'string' ? e : e?.message || '搜索资源失败', 'error');
  } finally {
    searching.value = false;
  }
}

function resetFilters() {
  searchQuery.value = '';
  filterSource.value = 'all';
  filterVersion.value = '';
  filterCategory.value = 'all';
  void runSearch();
}

function switchSection(tab: ResourceTab) {
  activeSection.value = tab;
  selectedProject.value = null;
  if (tab === 'minecraft') {
    if (!remoteVersions.value.length) void loadRemoteVersions();
  } else {
    filterCategory.value = 'all';
    void runSearch();
  }
}

async function openProjectDetail(hit: ModrinthProjectHit) {
  selectedProject.value = hit;
  detailMcFilter.value = filterVersion.value.trim();
  detailLoaderFilter.value = 'all';
  await loadProjectVersions();
}

async function loadProjectVersions() {
  if (!selectedProject.value) return;
  loadingProjectVersions.value = true;
  try {
    projectVersions.value = await window.mypcl.mods.listProjectVersions({
      projectId: selectedProject.value.projectId,
      mcVersion: detailMcFilter.value.trim() || undefined,
      loader: detailLoaderFilter.value !== 'all' ? detailLoaderFilter.value : undefined,
    });
  } catch (e: any) {
    notify(typeof e === 'string' ? e : e?.message || '获取版本列表失败', 'error');
  } finally {
    loadingProjectVersions.value = false;
  }
}

async function handleDownloadVersion(ver: ModrinthProjectVersion) {
  const proj = selectedProject.value;
  if (!proj) return;
  const ptype = activeCommunity.value;
  const inst = getSelectedInstance();

  if (ptype === 'mod') {
    if (!inst) {
      notify('请先在「启动」页选择一个已安装加载器的游戏实例。', 'warning');
      return;
    }
    if (inst.loaderType === 'vanilla' || inst.loaderType === 'unknown') {
      notify('当前选中实例为纯净原版，不支持加载 Mod。请先安装并切换到 Fabric 等版本。', 'warning');
      return;
    }
  }

  downloadingVersionId.value = ver.id;
  try {
    const res = await window.mypcl.mods.downloadResourceFile({
      projectType: ptype,
      fileUrl: ver.fileUrl,
      fileName: ver.fileName,
      instanceId: inst?.id,
    });
    if (ptype === 'modpack') {
      notify(`已下载整合包 ${res.fileName}，正在自动导入到版本选择...`, 'info');
      const imp = await window.mypcl.minecraft.importModpack(res.savedPath);
      await refreshInstances();
      if (imp.note) notify(imp.note, 'warning');
      else notify(`已成功导入整合包「${imp.instanceName}」（共 ${imp.downloadedFiles} 个文件）`, 'success');
      store.activeTab = 'versions';
    } else if (ptype === 'mod') {
      notify(`已安装 ${res.fileName} 到「${inst?.name}」`, 'success');
    } else {
      notify(`已下载 ${res.fileName}`, 'success');
    }
  } catch (e: any) {
    notify(typeof e === 'string' ? e : e?.message || '下载失败', 'error');
  } finally {
    downloadingVersionId.value = '';
  }
}

function openExternalProject(hit: ModrinthProjectHit) {
  const kind = activeCommunity.value === 'shader' ? 'shader' : activeCommunity.value;
  void window.mypcl.window.openExternal(`https://modrinth.com/${kind}/${hit.slug}`);
}

async function handleInstallLocalModpack() {
  const archive = await window.mypcl.window.pickFile([
    { name: 'Minecraft 整合包', extensions: ['mrpack', 'zip'] },
  ]);
  if (!archive) return;
  try {
    const res = await window.mypcl.minecraft.importModpack(archive);
    await refreshInstances();
    if (res.note) notify(res.note, 'warning');
    else notify(`已成功导入整合包「${res.instanceName}」（共 ${res.downloadedFiles} 个文件）`, 'success');
    store.activeTab = 'versions';
  } catch (e: any) {
    notify(typeof e === 'string' ? e : e?.message || '导入整合包失败', 'error');
  }
}

onMounted(() => {
  void runSearch();
});
</script>

<template>
  <div class="grid h-full grid-cols-[176px_1fr]">
    <!-- Left Vertical Navigation Rail -->
    <aside
      class="flex flex-col border-r border-slate-500/15 bg-white/85 py-4 dark:bg-slate-900/60"
    >
      <button
        type="button"
        class="relative flex items-center gap-3 px-5 py-3 text-[13.5px] font-medium transition"
        :class="
          activeSection === 'minecraft'
            ? 'bg-accent/8 text-accent'
            : 'text-slate-700 hover:bg-black/5 dark:text-slate-200 dark:hover:bg-white/5'
        "
        @click="switchSection('minecraft')"
      >
        <span
          v-if="activeSection === 'minecraft'"
          class="absolute left-0 top-2 bottom-2 w-[3px] rounded-r bg-accent"
        />
        <Box class="h-4.5 w-4.5" />
        <span>Minecraft</span>
      </button>

      <div class="mx-5 my-3 h-px bg-slate-500/15" />
      <div class="px-5 pb-1.5 text-[11.5px] font-medium opacity-50">社区资源</div>

      <button
        v-for="key in (['mod', 'modpack', 'datapack', 'resourcepack', 'shader'] as CommunityType[])"
        :key="key"
        type="button"
        class="relative flex items-center gap-3 px-5 py-2.5 text-[13.5px] font-medium transition"
        :class="
          activeSection === key
            ? 'bg-accent/8 text-accent'
            : 'text-slate-700 hover:bg-black/5 dark:text-slate-200 dark:hover:bg-white/5'
        "
        @click="switchSection(key)"
      >
        <span
          v-if="activeSection === key"
          class="absolute left-0 top-2 bottom-2 w-[3px] rounded-r bg-accent"
        />
        <component :is="sectionMeta[key].icon" class="h-4.5 w-4.5" />
        <span>{{ sectionMeta[key].label }}</span>
      </button>
    </aside>

    <!-- Right Content -->
    <div class="h-full overflow-y-auto px-7 py-5">
      <!-- MINECRAFT CORE INSTALLER -->
      <div v-if="activeSection === 'minecraft'" class="mx-auto max-w-[820px] h-full flex flex-col gap-3">
        <div
          v-if="store.installProgress"
          class="rounded-xl border border-accent/25 bg-accent/8 px-4 py-2.5 text-xs"
        >
          <div class="mb-1 flex justify-between font-medium">
            <span>{{ store.installProgress.stage }}</span>
            <span class="text-accent">{{ store.installProgress.progress }}%</span>
          </div>
          <div class="h-1.5 w-full overflow-hidden rounded-full bg-white/60 dark:bg-black/30">
            <div
              class="h-full rounded-full bg-accent transition-all duration-300"
              :style="{ width: `${store.installProgress.progress}%` }"
            />
          </div>
        </div>

        <div class="grid flex-1 min-h-0 grid-cols-[1fr_290px] gap-4">
          <div
            class="flex min-h-0 flex-col rounded-xl border border-white/85 bg-white/90 p-4 shadow-sm dark:border-white/10 dark:bg-slate-900/70"
          >
            <div class="mb-3 flex items-center gap-2">
              <div class="relative flex-1">
                <Search class="pointer-events-none absolute left-3 top-2.5 h-4 w-4 opacity-45" />
                <input
                  v-model="versionQuery"
                  class="input-field pl-9"
                  placeholder="搜索版本号（如 1.21.4）..."
                />
              </div>
              <label class="flex cursor-pointer items-center gap-1.5 whitespace-nowrap px-2 text-xs opacity-75">
                <input
                  v-model="includeSnapshots"
                  type="checkbox"
                  class="accent-accent"
                  @change="loadRemoteVersions"
                />
                快照版
              </label>
              <button type="button" class="btn-secondary p-2" @click="loadRemoteVersions">
                <RefreshCw class="h-4 w-4" :class="loadingVersions ? 'animate-spin' : ''" />
              </button>
            </div>
            <div class="flex-1 overflow-y-auto space-y-1 pr-1">
              <button
                v-for="v in filteredVersions"
                :key="v.id"
                type="button"
                class="flex w-full items-center justify-between rounded-lg border px-3.5 py-2.5 text-left text-[13.5px] transition"
                :class="
                  selectedMc === v.id
                    ? 'border-accent/45 bg-accent/10 font-semibold text-accent'
                    : 'border-transparent hover:bg-black/[0.03] dark:hover:bg-white/[0.05]'
                "
                @click="selectedMc = v.id"
              >
                <span>{{ v.id }}</span>
                <span class="text-[11px] opacity-55">
                  {{ v.type === 'release' ? '正式版' : '快照' }} · {{ v.releaseTime.slice(0, 10) }}
                </span>
              </button>
            </div>
          </div>

          <div
            class="flex min-h-0 flex-col justify-between rounded-xl border border-white/85 bg-white/90 p-5 shadow-sm dark:border-white/10 dark:bg-slate-900/70"
          >
            <div class="space-y-4 overflow-y-auto">
              <div>
                <div class="text-xs font-medium opacity-55">已选版本</div>
                <div class="mt-1 font-display text-xl font-bold text-accent">
                  {{ selectedMc || '请选择版本' }}
                </div>
              </div>

              <div>
                <div class="mb-1.5 text-xs font-medium opacity-70">附加加载器</div>
                <div class="grid grid-cols-2 gap-1.5">
                  <button
                    v-for="l in (['vanilla', 'fabric', 'neoforge', 'forge'] as const)"
                    :key="l"
                    type="button"
                    class="rounded-lg border px-3 py-2 text-xs font-medium transition"
                    :class="
                      selectedLoader === l
                        ? 'border-accent bg-accent/10 text-accent'
                        : 'border-slate-500/15 bg-white/40 opacity-75 hover:opacity-100 dark:bg-white/5'
                    "
                    @click="selectedLoader = l"
                  >
                    {{
                      l === 'vanilla'
                        ? '纯净原版'
                        : l === 'fabric'
                          ? 'Fabric'
                          : l === 'neoforge'
                            ? 'NeoForge'
                            : 'Forge'
                    }}
                  </button>
                </div>
              </div>

              <div v-if="selectedLoader !== 'vanilla'">
                <div class="mb-1.5 text-xs font-medium opacity-70">加载器版本</div>
                <select v-model="selectedLoaderVer" class="input-field text-xs">
                  <option v-if="!loaderVersions.length" value="">暂无适配版本</option>
                  <option v-for="lv in loaderVersions" :key="lv" :value="lv">{{ lv }}</option>
                </select>
              </div>
            </div>

            <button
              type="button"
              class="btn-primary mt-4 h-11 w-full shrink-0 text-sm"
              :disabled="
                installingCore || !selectedMc || (selectedLoader !== 'vanilla' && !selectedLoaderVer)
              "
              @click="handleInstallCore"
            >
              <Download class="h-4 w-4" />
              {{ installingCore ? '正在安装...' : '开始安装' }}
            </button>
          </div>
        </div>
      </div>

      <!-- RESOURCE DETAIL & VERSION INSTANCES VIEW -->
      <div v-else-if="selectedProject" class="mx-auto max-w-[820px] space-y-4">
        <button
          type="button"
          class="inline-flex items-center gap-1.5 rounded-lg px-2.5 py-1.5 text-[13px] font-medium text-accent transition hover:bg-accent/10"
          @click="selectedProject = null"
        >
          <ArrowLeft class="h-4 w-4" />
          <span>返回{{ sectionMeta[activeCommunity].label }}列表</span>
        </button>

        <!-- Hero Card -->
        <div
          class="flex items-start gap-4 rounded-xl border border-white/85 bg-white/90 p-5 shadow-sm dark:border-white/10 dark:bg-slate-900/75"
        >
          <img
            v-if="selectedProject.iconUrl"
            :src="selectedProject.iconUrl"
            :alt="selectedProject.title"
            class="h-16 w-16 shrink-0 rounded-xl bg-slate-500/10 object-cover shadow-sm"
          />
          <div
            v-else
            class="flex h-16 w-16 shrink-0 items-center justify-center rounded-xl bg-accent/15 text-accent"
          >
            <component :is="sectionMeta[activeCommunity].icon" class="h-8 w-8" />
          </div>
          <div class="min-w-0 flex-1">
            <div class="flex items-start justify-between gap-3">
              <div class="min-w-0">
                <h2 class="truncate text-lg font-bold">{{ selectedProject.title }}</h2>
                <div class="mt-0.5 text-xs opacity-60">
                  作者：{{ selectedProject.author }} · {{ formatDownloads(selectedProject.downloads) }} 次下载
                  <span v-if="selectedProject.dateModified">
                    · 更新于 {{ formatRelativeTime(selectedProject.dateModified) }}
                  </span>
                </div>
              </div>
              <button
                type="button"
                class="btn-secondary shrink-0 h-8 px-3 text-xs"
                @click="openExternalProject(selectedProject)"
              >
                <ExternalLink class="h-3.5 w-3.5" />Modrinth 主页
              </button>
            </div>
            <div class="mt-2 flex flex-wrap gap-1.5">
              <span
                v-for="tag in prettyTags(selectedProject.categories)"
                :key="tag"
                class="rounded bg-slate-500/10 px-2 py-0.5 text-[11px] font-medium opacity-80"
              >
                {{ tag }}
              </span>
            </div>
            <p class="mt-2 text-[13px] leading-relaxed opacity-75">
              {{ selectedProject.description }}
            </p>
          </div>
        </div>

        <!-- Version Filter + List Card -->
        <div
          class="rounded-xl border border-white/85 bg-white/90 p-5 shadow-sm dark:border-white/10 dark:bg-slate-900/75"
        >
          <div class="mb-4 flex flex-wrap items-center justify-between gap-3">
            <h3 class="text-[14.5px] font-semibold">
              可下载版本实例 ({{ projectVersions.length }})
            </h3>
            <div class="flex items-center gap-2">
              <input
                v-model="detailMcFilter"
                list="mypcl-mc-versions"
                class="input-field h-8 w-36 py-1 text-xs"
                placeholder="筛选 MC 版本"
                @keyup.enter="loadProjectVersions"
              />
              <select
                v-if="activeCommunity === 'mod' || activeCommunity === 'modpack'"
                v-model="detailLoaderFilter"
                class="input-field h-8 w-32 py-1 text-xs"
                @change="loadProjectVersions"
              >
                <option value="all">全部加载器</option>
                <option value="fabric">Fabric</option>
                <option value="forge">Forge</option>
                <option value="neoforge">NeoForge</option>
                <option value="quilt">Quilt</option>
              </select>
              <button
                type="button"
                class="btn-secondary h-8 px-3 text-xs"
                @click="loadProjectVersions"
              >
                筛选
              </button>
            </div>
          </div>

          <div v-if="loadingProjectVersions" class="py-12 text-center text-sm opacity-60">
            正在获取版本列表...
          </div>
          <div
            v-else-if="projectVersions.length === 0"
            class="py-12 text-center text-sm opacity-60"
          >
            当前筛选条件下暂无可用版本文件
          </div>
          <div v-else class="space-y-2">
            <div
              v-for="ver in projectVersions"
              :key="ver.id"
              class="flex items-center justify-between gap-3 rounded-lg border border-slate-500/15 bg-white/60 px-4 py-3 transition hover:border-accent/40 dark:bg-white/[0.03]"
            >
              <div class="min-w-0 flex-1">
                <div class="flex items-center gap-2">
                  <span class="truncate text-[13.5px] font-semibold">
                    {{ ver.name || ver.versionNumber }}
                  </span>
                  <span
                    class="shrink-0 rounded px-1.5 py-0.5 text-[10.5px] font-medium"
                    :class="
                      ver.versionType === 'release'
                        ? 'bg-emerald-500/15 text-emerald-600 dark:text-emerald-400'
                        : ver.versionType === 'beta'
                          ? 'bg-amber-500/15 text-amber-600 dark:text-amber-400'
                          : 'bg-rose-500/15 text-rose-500'
                    "
                  >
                    {{
                      ver.versionType === 'release'
                        ? '正式版'
                        : ver.versionType === 'beta'
                          ? '测试版'
                          : '快照'
                    }}
                  </span>
                </div>
                <div class="mt-1 flex flex-wrap items-center gap-x-3 gap-y-0.5 text-[11.5px] opacity-60">
                  <span class="truncate max-w-[260px]">{{ ver.fileName }}</span>
                  <span v-if="ver.loaders.length">{{ ver.loaders.join(' / ') }}</span>
                  <span v-if="ver.gameVersions.length">
                    MC {{ ver.gameVersions.slice(0, 4).join(', ') }}
                    <template v-if="ver.gameVersions.length > 4">...</template>
                  </span>
                  <span>{{ formatFileSize(ver.fileSize) }}</span>
                  <span v-if="ver.datePublished">{{ ver.datePublished.slice(0, 10) }}</span>
                </div>
              </div>
              <button
                type="button"
                class="btn-primary shrink-0 h-8 px-3.5 text-xs"
                :disabled="downloadingVersionId === ver.id"
                @click="handleDownloadVersion(ver)"
              >
                <Download class="h-3.5 w-3.5" />
                {{
                  downloadingVersionId === ver.id
                    ? '下载中...'
                    : activeCommunity === 'modpack'
                      ? '下载整合包'
                      : '安装'
                }}
              </button>
            </div>
          </div>
        </div>
      </div>

      <!-- COMMUNITY RESOURCE SEARCH & LIST -->
      <div v-else class="mx-auto max-w-[820px] space-y-4">
        <!-- Search Filter Card -->
        <div
          class="rounded-xl border border-white/85 bg-white/90 px-6 py-5 shadow-sm dark:border-white/10 dark:bg-slate-900/75"
        >
          <h3 class="mb-4 text-[14.5px] font-semibold text-accent">
            {{ sectionMeta[activeCommunity].title }}
          </h3>

          <div class="grid grid-cols-[1fr_240px] gap-x-6 gap-y-3">
            <div class="grid grid-cols-[44px_1fr] items-center gap-2">
              <span class="text-[13px] opacity-80">名称</span>
              <input
                v-model="searchQuery"
                type="text"
                class="input-field h-9 rounded-[6px] py-1 text-[13px]"
                placeholder="支持中英文搜索，如 自定义局域网 / Sodium"
                @keyup.enter="runSearch"
              />
            </div>

            <div class="grid grid-cols-[44px_1fr] items-center gap-2">
              <span class="text-[13px] opacity-80">来源</span>
              <select
                v-model="filterSource"
                class="input-field h-9 rounded-[6px] py-1 text-[13px]"
              >
                <option value="all">全部</option>
                <option value="modrinth">Modrinth</option>
              </select>
            </div>

            <div class="grid grid-cols-[44px_1fr] items-center gap-2">
              <span class="text-[13px] opacity-80">版本</span>
              <input
                v-model="filterVersion"
                list="mypcl-mc-versions"
                type="text"
                class="input-field h-9 rounded-[6px] py-1 text-[13px]"
                placeholder="全部（也可自行输入）"
                @keyup.enter="runSearch"
              />
            </div>

            <div class="grid grid-cols-[44px_1fr] items-center gap-2">
              <span class="text-[13px] opacity-80">类型</span>
              <select
                v-model="filterCategory"
                class="input-field h-9 rounded-[6px] py-1 text-[13px]"
                @change="runSearch"
              >
                <option v-for="cat in categoryOptions" :key="cat.value" :value="cat.value">
                  {{ cat.label }}
                </option>
              </select>
            </div>
          </div>

          <div class="mt-4 flex flex-wrap gap-3">
            <button
              type="button"
              class="min-w-[148px] h-9 rounded-[6px] border border-accent bg-transparent px-4 text-[13px] font-medium text-accent transition hover:bg-accent hover:text-white active:scale-[0.985]"
              :disabled="searching"
              @click="runSearch"
            >
              {{ searching ? '搜索中...' : '搜索' }}
            </button>
            <button
              type="button"
              class="btn-secondary min-w-[148px] h-9 rounded-[6px] px-4 text-[13px]"
              @click="resetFilters"
            >
              重置条件
            </button>
            <button
              v-if="sectionMeta[activeCommunity].modpackAction"
              type="button"
              class="btn-secondary min-w-[148px] h-9 rounded-[6px] px-4 text-[13px]"
              @click="handleInstallLocalModpack"
            >
              安装已有整合包
            </button>
          </div>
        </div>

        <!-- Results List Card -->
        <div
          class="rounded-xl border border-white/85 bg-white/90 px-4 py-3 shadow-sm dark:border-white/10 dark:bg-slate-900/75"
        >
          <div v-if="searching" class="py-16 text-center text-sm opacity-60">
            正在搜索 {{ sectionMeta[activeCommunity].label }}...
          </div>
          <div v-else-if="hasSearched && hits.length === 0" class="py-16 text-center text-sm opacity-60">
            未找到相关资源，请尝试调整搜索条件
          </div>
          <div v-else class="divide-y divide-slate-500/10">
            <button
              v-for="hit in hits"
              :key="hit.projectId"
              type="button"
              class="flex w-full items-center gap-3.5 rounded-lg px-2.5 py-3 text-left transition hover:bg-black/[0.025] dark:hover:bg-white/[0.04]"
              @click="openProjectDetail(hit)"
            >
              <img
                v-if="hit.iconUrl"
                :src="hit.iconUrl"
                :alt="hit.title"
                class="h-12 w-12 shrink-0 rounded-lg bg-slate-500/10 object-cover"
              />
              <div
                v-else
                class="flex h-12 w-12 shrink-0 items-center justify-center rounded-lg bg-accent/15 text-accent"
              >
                <component :is="sectionMeta[activeCommunity].icon" class="h-6 w-6" />
              </div>

              <div class="min-w-0 flex-1">
                <div class="truncate text-[14.5px] font-semibold leading-snug">
                  {{ hit.title }}
                </div>
                <div class="mt-0.5 flex items-center gap-1.5 overflow-hidden">
                  <span
                    v-for="tag in prettyTags(hit.categories)"
                    :key="tag"
                    class="shrink-0 rounded bg-slate-500/10 px-1.5 py-[1px] text-[10.5px] opacity-80"
                  >
                    {{ tag }}
                  </span>
                  <span class="truncate text-[12px] opacity-60">{{ hit.description }}</span>
                </div>
                <div class="mt-1.5 flex items-center gap-6 text-[11.5px] opacity-55">
                  <span class="inline-flex items-center gap-1 min-w-[110px]">
                    <Box class="h-3 w-3" />
                    {{ loaderSummary(hit) }}
                  </span>
                  <span class="inline-flex items-center gap-1 min-w-[78px]">
                    <Download class="h-3 w-3" />
                    {{ formatDownloads(hit.downloads) }}
                  </span>
                  <span v-if="hit.dateModified" class="inline-flex items-center gap-1 min-w-[78px]">
                    <Clock class="h-3 w-3" />
                    {{ formatRelativeTime(hit.dateModified) }}
                  </span>
                  <span class="inline-flex items-center gap-1">
                    <Globe class="h-3 w-3" />
                    Modrinth
                  </span>
                </div>
              </div>
            </button>
          </div>
          <div v-if="totalHits > hits.length && hits.length > 0" class="pt-2 text-center text-[11px] opacity-45">
            共 {{ totalHits }} 个结果，当前展示前 {{ hits.length }} 项 · 点击任意条目查看版本实例与下载
          </div>
        </div>
      </div>
    </div>

    <datalist id="mypcl-mc-versions">
      <option v-for="v in popularMcVersions" :key="v" :value="v" />
    </datalist>
  </div>
</template>
