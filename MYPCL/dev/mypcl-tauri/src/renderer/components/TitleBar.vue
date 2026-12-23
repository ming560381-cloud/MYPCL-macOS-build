<script setup lang="ts">
import { computed, ref, onMounted } from 'vue';
import {
  ArrowLeft,
  Play,
  Download,
  Users,
  Globe,
  Settings,
  Sun,
  Moon,
  Terminal,
  Minus,
  Square,
  X,
  Crown,
} from 'lucide-vue-next';
import { getSelectedInstance, store, updateConfig, type NavTab } from '../store';
import { getPrestigeMeta } from '../achievements';
import SnowOverlay from './SnowOverlay.vue';
import SpringFestivalOverlay from './SpringFestivalOverlay.vue';

const tabs: Array<{ id: NavTab; label: string; icon: any }> = [
  { id: 'launch', label: '启动', icon: Play },
  { id: 'download', label: '下载', icon: Download },
  { id: 'multiplayer', label: '联机', icon: Users },
  { id: 'realms', label: 'Realms', icon: Globe },
  { id: 'settings', label: '设置', icon: Settings },
];

const isMac = computed(() => store.platform === 'darwin');
const prestigeMeta = computed(() => getPrestigeMeta(store.config?.accentPreset));
const isDark = computed(() => document.documentElement.classList.contains('dark'));
const darkUi = ref(false);

onMounted(() => {
  darkUi.value = document.documentElement.classList.contains('dark');
});

async function toggleTheme() {
  const next = store.config?.themeMode === 'dark' ? 'light' : 'dark';
  await updateConfig({ themeMode: next });
  darkUi.value = next === 'dark';
}

const winMinimize = () => window.mypcl.window.minimize();
const winToggleMax = () => window.mypcl.window.toggleMaximize();
const winClose = () => window.mypcl.window.close();

const activeIndex = computed(() => Math.max(0, tabs.findIndex((t) => t.id === store.activeTab)));
const isInstanceSubpage = computed(() => store.activeTab === 'instance');
const isVersionsSubpage = computed(() => store.activeTab === 'versions');
const isSubpage = computed(() => isInstanceSubpage.value || isVersionsSubpage.value);
const editingInstanceName = computed(() => {
  const target =
    store.instances.find((i) => i.id === store.editingInstanceId) ?? getSelectedInstance();
  return target?.name || '';
});
</script>

<template>
  <header
    data-tauri-drag-region
    class="drag-region relative z-30 flex h-[54px] shrink-0 items-center justify-between px-4"
    :class="[
      isMac ? 'pl-20' : '',
      isSubpage ? 'foil-flow text-white shadow-sm' : '',
      store.seasonalEffect === 'spring' && !isSubpage ? 'overflow-visible' : 'overflow-hidden',
    ]"
    :style="isSubpage ? { background: 'var(--accent-grad, rgb(var(--accent-rgb)))' } : undefined"
  >
    <SnowOverlay v-if="store.snowEnabled" mode="header" :on-accent="isSubpage" />
    <SpringFestivalOverlay v-else-if="store.seasonalEffect === 'spring' && !isSubpage" mode="header" />
    <!-- Subpage Back Header (版本设置 / 版本选择) -->
    <template v-if="isSubpage">
      <div data-tauri-drag-region class="relative z-10 flex items-center gap-2 min-w-0">
        <button
          type="button"
          class="no-drag flex h-8 w-8 items-center justify-center rounded-lg text-white/90 hover:bg-white/15 hover:text-white transition"
          title="返回启动页"
          @click="store.activeTab = 'launch'"
        >
          <ArrowLeft class="h-4.5 w-4.5" />
        </button>
        <span data-tauri-drag-region class="truncate text-[15px] font-semibold tracking-wide">
          <template v-if="isVersionsSubpage">版本选择</template>
          <template v-else>版本设置{{ editingInstanceName ? ` - ${editingInstanceName}` : '' }}</template>
        </span>
      </div>
    </template>

    <!-- Main Brand + Pill Tabs -->
    <template v-else>
    <!-- Brand -->
    <div data-tauri-drag-region class="relative z-10 flex items-center gap-2.5 min-w-[140px]">
      <svg
        class="h-7 w-7 shrink-0 transition-all duration-300"
        viewBox="0 0 256 256"
        :style="prestigeMeta ? { filter: `drop-shadow(0 0 8px ${prestigeMeta.glow})` } : { filter: 'drop-shadow(0 1px 2px rgba(0,0,0,0.12))' }"
      >
        <defs>
          <linearGradient id="tb-bg" x1="0" y1="0" x2="1" y2="1">
            <stop offset="0%" stop-color="rgb(var(--accent-soft-rgb))" />
            <stop offset="100%" stop-color="rgb(var(--accent-deep-rgb))" />
          </linearGradient>
        </defs>
        <polygon points="128,12 232,72 232,184 128,244 24,184 24,72" fill="url(#tb-bg)" />
        <polygon
          points="128,24 220,78 220,178 128,232 36,178 36,78"
          fill="none"
          stroke="rgba(255,255,255,0.32)"
          stroke-width="6"
        />
        <path
          d="M74 166 V98 L128 130 L182 98 V166"
          fill="none"
          stroke="#FFFFFF"
          stroke-width="22"
          stroke-linecap="round"
          stroke-linejoin="round"
        />
        <path
          d="M128 130 V182"
          fill="none"
          stroke="rgba(255,255,255,0.75)"
          stroke-width="15"
          stroke-linecap="round"
        />
      </svg>
      <div class="flex items-center gap-1.5">
        <span
          class="font-display text-[17px] font-bold tracking-tight"
          :class="prestigeMeta ? 'text-slate-900 dark:text-white' : ''"
        >
          MYPCL
        </span>
        <!-- Exclusive minimal champagne-gold crown ONLY for the ultimate hidden theme -->
        <Crown
          v-if="prestigeMeta?.id === 'genesis'"
          class="h-4 w-4 text-amber-600 dark:text-amber-300"
          :stroke-width="2"
          title="星穹创世"
        />
      </div>
    </div>

    <!-- Center Pill Navigation -->
    <nav
      class="no-drag relative flex items-center rounded-full p-1 bg-white/80 dark:bg-slate-900/75 border border-slate-900/10 dark:border-white/15 shadow-sm backdrop-blur-md"
      :style="
        prestigeMeta?.id === 'genesis'
          ? { borderColor: 'rgba(212, 175, 99, 0.45)' }
          : undefined
      "
    >
      <div
        class="foil-flow pointer-events-none absolute top-1 bottom-1 left-1 rounded-full transition-transform duration-300 ease-[cubic-bezier(0.22,1,0.36,1)] shadow-sm"
        :style="{
          width: '84px',
          transform: `translateX(${activeIndex * 84}px)`,
          background:
            'var(--accent-grad, linear-gradient(135deg, rgb(var(--accent-soft-rgb)), rgb(var(--accent-rgb))))',
        }"
      />
      <button
        v-for="tab in tabs"
        :key="tab.id"
        type="button"
        class="relative z-10 flex w-[84px] items-center justify-center gap-1.5 rounded-full py-1.5 text-[13px] font-medium transition-colors duration-200"
        :class="
          store.activeTab === tab.id
            ? 'nav-pill-active-text'
            : 'text-slate-700 hover:text-slate-950 dark:text-slate-200 dark:hover:text-white'
        "
        :style="
          store.activeTab === tab.id
            ? { color: prestigeMeta?.id === 'genesis' ? '#f5deb3' : '#ffffff' }
            : undefined
        "
        @click="store.activeTab = tab.id"
      >
        <component :is="tab.icon" class="h-3.5 w-3.5" />
        <span>{{ tab.label }}</span>
      </button>
    </nav>
    </template>

    <!-- Right Controls -->
    <div class="no-drag relative z-10 flex items-center gap-1 min-w-[140px] justify-end">
      <button
        v-if="!isSubpage"
        type="button"
        title="游戏日志"
        class="flex h-8 w-8 items-center justify-center rounded-lg text-slate-600 dark:text-slate-300 hover:bg-black/5 dark:hover:bg-white/10 transition"
        :class="store.showLogDrawer ? 'text-accent bg-accent/10' : ''"
        @click="store.showLogDrawer = !store.showLogDrawer"
      >
        <Terminal class="h-4 w-4" />
      </button>
      <button
        v-if="!isSubpage"
        type="button"
        title="切换亮/暗色"
        class="flex h-8 w-8 items-center justify-center rounded-lg text-slate-600 dark:text-slate-300 hover:bg-black/5 dark:hover:bg-white/10 transition"
        @click="toggleTheme"
      >
        <Moon v-if="store.config?.themeMode !== 'dark'" class="h-4 w-4" />
        <Sun v-else class="h-4 w-4" />
      </button>

      <template v-if="!isMac">
        <div v-if="!isSubpage" class="mx-1 h-4 w-px bg-slate-400/30" />
        <button
          type="button"
          class="flex h-8 w-8 items-center justify-center rounded-lg transition"
          :class="
            isSubpage
              ? 'text-white/90 hover:bg-white/15 hover:text-white'
              : 'text-slate-600 dark:text-slate-300 hover:bg-black/5 dark:hover:bg-white/10'
          "
          @click="winMinimize"
        >
          <Minus class="h-4 w-4" />
        </button>
        <button
          type="button"
          class="flex h-8 w-8 items-center justify-center rounded-lg transition"
          :class="
            isSubpage
              ? 'text-white/90 hover:bg-white/15 hover:text-white'
              : 'text-slate-600 dark:text-slate-300 hover:bg-black/5 dark:hover:bg-white/10'
          "
          @click="winToggleMax"
        >
          <Square class="h-3.5 w-3.5" />
        </button>
        <button
          type="button"
          class="flex h-8 w-8 items-center justify-center rounded-lg transition"
          :class="
            isSubpage
              ? 'text-white/90 hover:bg-rose-500 hover:text-white'
              : 'text-slate-600 dark:text-slate-300 hover:bg-rose-500 hover:text-white'
          "
          @click="winClose"
        >
          <X class="h-4 w-4" />
        </button>
      </template>
    </div>
  </header>
</template>
