<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import {
  ChevronUp,
  Download,
  FolderPlus,
  PackageOpen,
  Trash2,
} from 'lucide-vue-next';
import type { LocalInstanceInfo, SavedGameDir } from '@shared/types';
import InstanceIcon from '../components/InstanceIcon.vue';
import { notify, refreshInstances, store, updateConfig } from '../store';

interface FolderItem {
  id: string;
  name: string;
  path: string;
  removable: boolean;
}

const officialGameDir = ref<string | null>(null);
const regularOpen = ref(true);
const moddedOpen = ref(true);
const invalidOpen = ref(true);

const showAddModal = ref(false);
const pendingPath = ref('');
const pendingName = ref('');

function normPath(p: string): string {
  return p.replace(/[\\/]+$/, '').replace(/\//g, '\\').toLowerCase();
}

const folders = computed<FolderItem[]>(() => {
  const list: FolderItem[] = [];
  const seen = new Set<string>();

  const pushUnique = (item: FolderItem) => {
    const key = normPath(item.path);
    if (!key || seen.has(key)) return;
    seen.add(key);
    list.push(item);
  };

  if (store.paths?.minecraftDir) {
    pushUnique({
      id: 'default',
      name: '当前文件夹',
      path: store.paths.minecraftDir,
      removable: false,
    });
  }
  if (officialGameDir.value) {
    pushUnique({
      id: 'official',
      name: '官方启动器文件夹',
      path: officialGameDir.value,
      removable: false,
    });
  }
  for (const saved of store.config?.savedGameDirs ?? []) {
    pushUnique({
      id: `custom:${saved.path}`,
      name: saved.name || guessDirName(saved.path),
      path: saved.path,
      removable: true,
    });
  }
  return list;
});

function guessDirName(dirPath: string): string {
  const parts = dirPath.replace(/[\\/]+$/, '').split(/[\\/]/).filter(Boolean);
  if (!parts.length) return '自定义文件夹';
  const last = parts[parts.length - 1];
  if (last.toLowerCase() === '.minecraft' && parts.length >= 2) {
    return parts[parts.length - 2];
  }
  return last;
}

const activeGameDirKey = computed(() => normPath(store.config?.gameDir || ''));

const regularVersions = computed(() =>
  store.instances.filter((i) => i.isValid && i.loaderType === 'vanilla')
);
const moddedVersions = computed(() =>
  store.instances.filter((i) => i.isValid && i.loaderType !== 'vanilla')
);
const invalidVersions = computed(() =>
  store.instances.filter((i) => !i.isValid)
);

function loaderBadgeClass(type: string): string {
  switch (type) {
    case 'forge':
      return 'bg-slate-700/15 text-slate-700 dark:bg-slate-300/15 dark:text-slate-200';
    case 'neoforge':
      return 'bg-orange-500/15 text-orange-700 dark:text-orange-300';
    case 'fabric':
      return 'bg-amber-700/15 text-amber-800 dark:bg-amber-200/15 dark:text-amber-200';
    case 'quilt':
      return 'bg-purple-500/15 text-purple-700 dark:text-purple-300';
    case 'optifine':
      return 'bg-rose-500/15 text-rose-700 dark:text-rose-300';
    default:
      return 'bg-emerald-500/15 text-emerald-700 dark:text-emerald-300';
  }
}

function loaderLabel(type: string): string {
  const map: Record<string, string> = {
    vanilla: '原版',
    fabric: 'Fabric',
    neoforge: 'NeoForge',
    forge: 'Forge',
    quilt: 'Quilt',
    optifine: 'OptiFine',
    unknown: '未知',
  };
  return map[type] || type;
}

async function selectFolder(dirPath: string) {
  await updateConfig({ gameDir: dirPath, selectedInstanceId: '' });
  await refreshInstances();
}

async function startAddFolder() {
  const picked = await window.mypcl.window.pickDirectory(store.config?.gameDir);
  if (!picked) return;
  pendingPath.value = picked;
  pendingName.value = guessDirName(picked);
  showAddModal.value = true;
}

async function confirmAddFolder() {
  const p = pendingPath.value.trim();
  const n = pendingName.value.trim() || guessDirName(p);
  if (!p) return;
  const current: SavedGameDir[] = [...(store.config?.savedGameDirs ?? [])];
  if (!current.some((s) => normPath(s.path) === normPath(p))) {
    current.push({ name: n, path: p });
  }
  await updateConfig({ savedGameDirs: current, gameDir: p, selectedInstanceId: '' });
  await refreshInstances();
  showAddModal.value = false;
  notify(`已添加并切换到「${n}」`, 'success');
}

async function removeCustomFolder(dirPath: string) {
  const next = (store.config?.savedGameDirs ?? []).filter(
    (s) => normPath(s.path) !== normPath(dirPath)
  );
  const patch: any = { savedGameDirs: next };
  if (normPath(store.config?.gameDir || '') === normPath(dirPath) && store.paths?.minecraftDir) {
    patch.gameDir = store.paths.minecraftDir;
    patch.selectedInstanceId = '';
  }
  await updateConfig(patch);
  await refreshInstances();
  notify('已移除文件夹', 'info');
}

async function pickInstance(inst: LocalInstanceInfo) {
  await updateConfig({ selectedInstanceId: inst.id });
  store.activeTab = 'launch';
}

const importingModpack = ref(false);

async function handleImportModpack() {
  if (importingModpack.value) return;
  const archive = await window.mypcl.window.pickFile([
    { name: 'Minecraft 整合包', extensions: ['mrpack', 'zip'] },
  ]);
  if (!archive) return;

  importingModpack.value = true;
  try {
    const res = await window.mypcl.minecraft.importModpack(archive);
    await refreshInstances();
    if (res.note) {
      notify(res.note, 'warning');
    } else {
      notify(`已成功导入整合包「${res.instanceName}」（共 ${res.downloadedFiles} 个文件）`, 'success');
    }
    if (res.instance) {
      await updateConfig({ selectedInstanceId: res.instance.id });
    }
  } catch (e: any) {
    notify(typeof e === 'string' ? e : e?.message || '导入整合包失败', 'error');
  } finally {
    importingModpack.value = false;
  }
}

onMounted(async () => {
  try {
    officialGameDir.value = await window.mypcl.minecraft.getOfficialGameDir();
  } catch {
    officialGameDir.value = null;
  }
  await refreshInstances();
});
</script>

<template>
  <div class="grid h-full grid-cols-[260px_1fr]">
    <!-- Left Folder List Rail -->
    <aside
      class="flex flex-col border-r border-slate-500/15 bg-white/85 py-5 overflow-y-auto dark:bg-slate-900/60"
    >
      <div class="px-5 pb-2 text-[12px] font-medium opacity-55">文件夹列表</div>

      <div class="space-y-0.5 px-2">
        <div
          v-for="folder in folders"
          :key="folder.id"
          class="group relative flex cursor-pointer items-center justify-between rounded-lg px-3 py-2.5 transition"
          :class="
            activeGameDirKey === normPath(folder.path)
              ? 'bg-accent/10'
              : 'hover:bg-black/5 dark:hover:bg-white/5'
          "
          @click="selectFolder(folder.path)"
        >
          <span
            v-if="activeGameDirKey === normPath(folder.path)"
            class="absolute left-0 top-2 bottom-2 w-[3px] rounded-r bg-accent"
          />
          <div class="min-w-0 pr-2">
            <div
              class="truncate text-[13.5px]"
              :class="
                activeGameDirKey === normPath(folder.path)
                  ? 'font-semibold text-accent'
                  : 'font-medium'
              "
            >
              {{ folder.name }}
            </div>
            <div class="mt-0.5 truncate font-mono text-[11px] opacity-55">
              {{ folder.path }}
            </div>
          </div>
          <button
            v-if="folder.removable"
            type="button"
            class="shrink-0 rounded p-1 opacity-0 transition hover:bg-rose-500/15 hover:text-rose-500 group-hover:opacity-75"
            title="从列表移除"
            @click.stop="removeCustomFolder(folder.path)"
          >
            <Trash2 class="h-3.5 w-3.5" />
          </button>
        </div>
      </div>

      <div class="mx-5 my-4 h-px bg-slate-500/15" />

      <div class="px-5 pb-2 text-[12px] font-medium opacity-55">添加或导入</div>

      <div class="space-y-1 px-2">
        <button
          type="button"
          class="flex w-full items-center gap-2.5 rounded-lg px-3 py-2.5 text-[13.5px] font-medium transition hover:bg-black/5 dark:hover:bg-white/5"
          @click="startAddFolder"
        >
          <FolderPlus class="h-4.5 w-4.5 opacity-75" />
          <span>添加已有文件夹</span>
        </button>
        <button
          type="button"
          class="flex w-full items-center gap-2.5 rounded-lg px-3 py-2.5 text-[13.5px] font-medium transition hover:bg-black/5 disabled:opacity-50 dark:hover:bg-white/5"
          :disabled="importingModpack"
          @click="handleImportModpack"
        >
          <PackageOpen class="h-4.5 w-4.5 opacity-75" />
          <span>{{ importingModpack ? '正在导入整合包...' : '导入整合包' }}</span>
        </button>
      </div>
    </aside>

    <!-- Right Grouped Versions -->
    <div class="h-full overflow-y-auto px-8 py-6">
      <div class="mx-auto max-w-[760px] space-y-4">
        <!-- Import Progress Bar -->
        <div
          v-if="store.installProgress"
          class="rounded-xl border border-accent/30 bg-accent/10 px-4 py-3 text-xs"
        >
          <div class="mb-1.5 flex justify-between gap-2 font-medium">
            <span class="truncate">{{ store.installProgress.stage }}</span>
            <span class="shrink-0 text-accent">{{ store.installProgress.progress }}%</span>
          </div>
          <div class="h-1.5 w-full overflow-hidden rounded-full bg-white/40 dark:bg-black/30">
            <div
              class="h-full rounded-full bg-accent transition-all duration-300"
              :style="{ width: `${store.installProgress.progress}%` }"
            />
          </div>
        </div>

        <!-- Empty State -->
        <div
          v-if="store.instances.length === 0"
          class="flex flex-col items-center justify-center gap-3 rounded-xl border border-white/85 bg-white/85 py-16 text-sm shadow-sm dark:border-white/10 dark:bg-slate-900/70"
        >
          <div class="opacity-60">当前文件夹中未找到游戏版本</div>
          <div class="flex gap-2.5">
            <button
              v-if="officialGameDir && activeGameDirKey !== normPath(officialGameDir)"
              type="button"
              class="btn-secondary px-4 py-2 text-xs"
              @click="selectFolder(officialGameDir)"
            >
              切换到官方启动器文件夹
            </button>
            <button
              type="button"
              class="btn-primary px-4 py-2 text-xs"
              @click="store.activeTab = 'download'"
            >
              <Download class="h-3.5 w-3.5" />前往下载版本
            </button>
          </div>
        </div>

        <!-- 常规版本 -->
        <section
          v-if="regularVersions.length"
          class="rounded-xl border border-white/85 bg-white/90 shadow-sm overflow-hidden dark:border-white/10 dark:bg-slate-900/70"
        >
          <button
            type="button"
            class="flex w-full items-center justify-between px-5 py-3.5 text-left transition hover:bg-black/[0.02] dark:hover:bg-white/[0.03]"
            @click="regularOpen = !regularOpen"
          >
            <span class="text-[14px] font-semibold">常规版本 ({{ regularVersions.length }})</span>
            <ChevronUp
              class="h-4 w-4 opacity-55 transition-transform duration-150"
              :class="regularOpen ? '' : 'rotate-180'"
            />
          </button>

          <div v-if="regularOpen" class="space-y-1 px-3 pb-3">
            <button
              v-for="inst in regularVersions"
              :key="inst.id"
              type="button"
              class="flex w-full items-center gap-3.5 rounded-lg px-3 py-2.5 text-left transition"
              :class="
                inst.id === store.config?.selectedInstanceId
                  ? 'bg-accent/10 ring-1 ring-accent/35'
                  : 'hover:bg-black/[0.035] dark:hover:bg-white/[0.05]'
              "
              @click="pickInstance(inst)"
            >
              <InstanceIcon :loader-type="inst.loaderType" size="md" />
              <div class="min-w-0 flex-1">
                <div class="truncate text-[14px] font-medium">{{ inst.name }}</div>
                <div class="mt-0.5 flex items-center gap-1.5 text-[11.5px]">
                  <span
                    class="rounded px-1.5 py-0.5 text-[10px] font-semibold leading-none"
                    :class="loaderBadgeClass(inst.loaderType)"
                  >
                    {{ loaderLabel(inst.loaderType) }}
                  </span>
                  <span class="opacity-60">{{ inst.minecraftVersion }}</span>
                </div>
              </div>
              <span
                v-if="inst.id === store.config?.selectedInstanceId"
                class="shrink-0 rounded-full bg-accent/15 px-2.5 py-0.5 text-[11px] font-medium text-accent"
              >
                当前
              </span>
            </button>
          </div>
        </section>

        <!-- Mod 加载器版本 -->
        <section
          v-if="moddedVersions.length"
          class="rounded-xl border border-white/85 bg-white/90 shadow-sm overflow-hidden dark:border-white/10 dark:bg-slate-900/70"
        >
          <button
            type="button"
            class="flex w-full items-center justify-between px-5 py-3.5 text-left transition hover:bg-black/[0.02] dark:hover:bg-white/[0.03]"
            @click="moddedOpen = !moddedOpen"
          >
            <span class="text-[14px] font-semibold">Mod 版本 ({{ moddedVersions.length }})</span>
            <ChevronUp
              class="h-4 w-4 opacity-55 transition-transform duration-150"
              :class="moddedOpen ? '' : 'rotate-180'"
            />
          </button>

          <div v-if="moddedOpen" class="space-y-1 px-3 pb-3">
            <button
              v-for="inst in moddedVersions"
              :key="inst.id"
              type="button"
              class="flex w-full items-center gap-3.5 rounded-lg px-3 py-2.5 text-left transition"
              :class="
                inst.id === store.config?.selectedInstanceId
                  ? 'bg-accent/10 ring-1 ring-accent/35'
                  : 'hover:bg-black/[0.035] dark:hover:bg-white/[0.05]'
              "
              @click="pickInstance(inst)"
            >
              <InstanceIcon :loader-type="inst.loaderType" size="md" />
              <div class="min-w-0 flex-1">
                <div class="truncate text-[14px] font-medium">{{ inst.name }}</div>
                <div class="mt-0.5 flex items-center gap-1.5 text-[11.5px]">
                  <span
                    class="rounded px-1.5 py-0.5 text-[10px] font-semibold leading-none"
                    :class="loaderBadgeClass(inst.loaderType)"
                  >
                    {{ loaderLabel(inst.loaderType) }}
                  </span>
                  <span class="opacity-60">
                    {{ inst.minecraftVersion }}
                    <span v-if="inst.loaderVersion"> · {{ inst.loaderVersion }}</span>
                  </span>
                </div>
              </div>
              <span
                v-if="inst.id === store.config?.selectedInstanceId"
                class="shrink-0 rounded-full bg-accent/15 px-2.5 py-0.5 text-[11px] font-medium text-accent"
              >
                当前
              </span>
            </button>
          </div>
        </section>

        <!-- 无效版本 -->
        <section
          v-if="invalidVersions.length"
          class="rounded-xl border border-rose-500/20 bg-white/90 shadow-sm overflow-hidden dark:bg-slate-900/70"
        >
          <button
            type="button"
            class="flex w-full items-center justify-between px-5 py-3.5 text-left"
            @click="invalidOpen = !invalidOpen"
          >
            <span class="text-[14px] font-semibold text-rose-500">已损坏 ({{ invalidVersions.length }})</span>
            <ChevronUp
              class="h-4 w-4 opacity-55 transition-transform duration-150"
              :class="invalidOpen ? '' : 'rotate-180'"
            />
          </button>
          <div v-if="invalidOpen" class="space-y-1 px-3 pb-3">
            <div
              v-for="inst in invalidVersions"
              :key="inst.id"
              class="rounded-lg px-3 py-2 text-xs opacity-65"
            >
              {{ inst.name }} — 配置文件损坏或缺失
            </div>
          </div>
        </section>
      </div>
    </div>

    <!-- Add Folder Modal -->
    <div
      v-if="showAddModal"
      class="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/35 backdrop-blur-sm"
      @click.self="showAddModal = false"
    >
      <div class="glass-card w-[420px] p-5 space-y-3">
        <h3 class="text-base font-bold">添加已有游戏文件夹</h3>
        <div class="truncate rounded-lg bg-slate-500/10 px-3 py-2 font-mono text-[11px] opacity-75">
          {{ pendingPath }}
        </div>
        <input
          v-model="pendingName"
          class="input-field"
          placeholder="给这个文件夹起个名字（如：修真、HMCL）"
          @keyup.enter="confirmAddFolder"
        />
        <div class="flex justify-end gap-2">
          <button type="button" class="btn-secondary px-4 py-1.5 text-xs" @click="showAddModal = false">取消</button>
          <button type="button" class="btn-primary px-4 py-1.5 text-xs" @click="confirmAddFolder">添加并切换</button>
        </div>
      </div>
    </div>
  </div>
</template>
