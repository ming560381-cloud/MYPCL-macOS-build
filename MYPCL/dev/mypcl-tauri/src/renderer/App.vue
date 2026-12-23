<script setup lang="ts">
import { onBeforeUnmount, onMounted, computed, ref } from 'vue';
import { Crown, Sparkles } from 'lucide-vue-next';
import TitleBar from './components/TitleBar.vue';
import LogDrawer from './components/LogDrawer.vue';
import SnowOverlay from './components/SnowOverlay.vue';
import ChristmasDrowned from './components/ChristmasDrowned.vue';
import SpringFestivalOverlay from './components/SpringFestivalOverlay.vue';
import PrestigeBackdrop from './components/PrestigeBackdrop.vue';
import SplashScreen from './components/SplashScreen.vue';
import LaunchView from './views/LaunchView.vue';
import DownloadView from './views/DownloadView.vue';
import MultiplayerView from './views/MultiplayerView.vue';
import RealmsView from './views/RealmsView.vue';
import SettingsView from './views/SettingsView.vue';
import InstanceSettingsView from './views/InstanceSettingsView.vue';
import VersionSelectView from './views/VersionSelectView.vue';
import { store, bootstrapApp, updateConfig } from './store';
import { checkForUpdates, installPendingUpdate, updateState } from './updater';
import {
  achState,
  dismissCurrentReveal,
  loadAchievements,
  tickPlayMinute,
} from './achievements';

const currentView = computed(() => {
  switch (store.activeTab) {
    case 'download':
      return DownloadView;
    case 'multiplayer':
      return MultiplayerView;
    case 'realms':
      return RealmsView;
    case 'settings':
      return SettingsView;
    case 'instance':
      return InstanceSettingsView;
    case 'versions':
      return VersionSelectView;
    default:
      return LaunchView;
  }
});

const currentReveal = computed(() => achState.revealQueue[0] ?? null);
const showSplash = ref(true);
let achTimer: number | null = null;

function equipCurrentReveal() {
  if (!currentReveal.value) return;
  void updateConfig({ accentPreset: currentReveal.value.id });
  dismissCurrentReveal();
}

onMounted(async () => {
  await bootstrapApp();
  void loadAchievements();
  achTimer = window.setInterval(() => {
    tickPlayMinute(
      store.gameRunning,
      store.mpStatus.peers.some((p) => !p.isSelf)
    );
  }, 60_000);
  // Silently check GitHub Releases for newer version shortly after launch
  setTimeout(() => {
    void checkForUpdates(true);
  }, 2500);
});

onBeforeUnmount(() => {
  if (achTimer !== null) window.clearInterval(achTimer);
});
</script>

<template>
  <div class="app-canvas relative flex h-screen w-screen flex-col overflow-hidden">
    <div class="canvas-grid pointer-events-none absolute inset-0" />
    <PrestigeBackdrop />
    <SnowOverlay v-if="store.snowEnabled" mode="ambient" />
    <SpringFestivalOverlay v-else-if="store.seasonalEffect === 'spring'" mode="ambient" />

    <TitleBar />
    <ChristmasDrowned
      v-if="store.snowEnabled && store.activeTab !== 'instance' && store.activeTab !== 'versions'"
    />
    <SpringFestivalOverlay
      v-else-if="
        store.seasonalEffect === 'spring' &&
        store.activeTab !== 'instance' &&
        store.activeTab !== 'versions' &&
        store.activeTab !== 'download'
      "
      mode="actors"
    />

    <main
      class="relative z-10 flex-1 min-h-0"
      :class="
        store.activeTab === 'instance' ||
        store.activeTab === 'versions' ||
        store.activeTab === 'download'
          ? 'p-0'
          : 'px-4 pb-4 pt-1'
      "
    >
      <transition name="page" mode="out-in">
        <component v-if="store.ready" :is="currentView" :key="store.activeTab" />
        <div v-else class="h-full" />
      </transition>
    </main>

    <SplashScreen v-if="showSplash" :ready="store.ready" @done="showSplash = false" />

    <LogDrawer />

    <!-- Auto Update Modal -->
    <div
      v-if="updateState.showModal && updateState.available"
      class="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/40 backdrop-blur-sm"
      @click.self="!updateState.downloading && (updateState.showModal = false)"
    >
      <div class="glass-card w-[420px] p-6 space-y-4">
        <div>
          <h3 class="text-base font-bold text-accent">
            发现新版本 v{{ updateState.version }}
          </h3>
          <p class="mt-0.5 text-xs opacity-60">
            当前版本 v{{ store.appVersion }} · 支持自动下载校验并重启更新
          </p>
        </div>

        <div
          v-if="updateState.body"
          class="max-h-40 overflow-y-auto whitespace-pre-wrap rounded-xl bg-slate-500/10 p-3 text-xs leading-relaxed opacity-85"
        >
          {{ updateState.body }}
        </div>

        <div v-if="updateState.downloading" class="space-y-1.5">
          <div class="flex justify-between text-xs font-medium">
            <span>{{ updateState.statusText }}</span>
            <span class="text-accent">{{ updateState.progress }}%</span>
          </div>
          <div class="h-2 w-full overflow-hidden rounded-full bg-slate-500/20">
            <div
              class="h-full rounded-full bg-accent transition-all duration-200"
              :style="{ width: `${updateState.progress}%` }"
            />
          </div>
        </div>

        <div v-if="updateState.error" class="rounded-lg bg-rose-500/10 px-3 py-2 text-xs text-rose-500">
          {{ updateState.error }}
        </div>

        <div class="flex justify-end gap-2">
          <button
            type="button"
            class="btn-secondary px-4 py-2 text-xs"
            :disabled="updateState.downloading"
            @click="updateState.showModal = false"
          >
            稍后再说
          </button>
          <button
            type="button"
            class="btn-primary px-5 py-2 text-xs"
            :disabled="updateState.downloading"
            @click="installPendingUpdate"
          >
            {{ updateState.downloading ? '正在更新...' : '立即更新并重启' }}
          </button>
        </div>
      </div>
    </div>

    <!-- Celebratory Prestige Card Unlock Modal -->
    <transition
      enter-active-class="transition duration-300 ease-out"
      enter-from-class="opacity-0 scale-95"
      leave-active-class="transition duration-200 ease-in"
      leave-to-class="opacity-0 scale-95"
    >
      <div
        v-if="currentReveal"
        class="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/60 backdrop-blur-md"
        @click.self="dismissCurrentReveal"
      >
        <div
          class="relative w-[380px] overflow-hidden rounded-2xl border border-white/25 bg-slate-900/90 p-6 text-center text-white shadow-2xl"
          :style="{ boxShadow: `0 24px 60px -12px ${currentReveal.glow}, 0 0 0 1px rgba(255,255,255,0.18)` }"
        >
          <!-- Ambient Halo -->
          <div
            class="pointer-events-none absolute -top-20 left-1/2 h-48 w-48 -translate-x-1/2 rounded-full blur-3xl opacity-60"
            :style="{ background: currentReveal.main }"
          />

          <div class="relative z-10 space-y-4">
            <div class="inline-flex items-center gap-1.5 rounded-full border border-white/20 bg-white/10 px-3 py-1 text-[11px] font-semibold tracking-wider text-amber-200">
              <Crown v-if="currentReveal.id === 'genesis'" class="h-3.5 w-3.5" />
              <Sparkles v-else class="h-3.5 w-3.5" />
              解锁典藏主题
              <span v-if="achState.revealQueue.length > 1" class="opacity-70">
                (1/{{ achState.revealQueue.length }})
              </span>
            </div>

            <!-- Illustrated Card Preview -->
            <div
              class="relative mx-auto flex h-[136px] w-[240px] flex-col justify-between overflow-hidden rounded-xl border border-white/40 p-3.5 text-left shadow-xl"
            >
              <img
                :src="currentReveal.bgImage"
                :alt="currentReveal.name"
                class="pointer-events-none absolute inset-0 h-full w-full object-cover"
              />
              <div class="pointer-events-none absolute inset-0 bg-gradient-to-t from-slate-950/80 via-slate-950/25 to-slate-950/15" />
              <div class="relative z-10 flex items-center justify-between">
                <span class="rounded bg-black/35 px-1.5 py-0.5 text-[10px] font-bold tracking-wider text-white backdrop-blur-sm">
                  {{ currentReveal.rarity }}
                </span>
                <Crown v-if="currentReveal.id === 'genesis'" class="h-4 w-4 text-amber-200 drop-shadow" />
                <Sparkles v-else class="h-4 w-4 text-white/90 drop-shadow" />
              </div>
              <div class="relative z-10">
                <div class="text-lg font-extrabold text-white drop-shadow">
                  {{ currentReveal.name }}
                </div>
                <div class="mt-0.5 text-[11px] text-white/90 drop-shadow-sm">
                  {{ currentReveal.desc }}
                </div>
              </div>
            </div>

            <div class="text-xs leading-relaxed text-slate-300">
              已永久收录至「设置 → 外观主题」，随时可切换装备！
            </div>

            <div class="flex items-center justify-center gap-2.5 pt-1">
              <button
                type="button"
                class="rounded-xl border border-white/20 bg-white/10 px-4 py-2 text-xs font-medium text-white transition hover:bg-white/20"
                @click="dismissCurrentReveal"
              >
                稍后查看
              </button>
              <button
                type="button"
                class="foil-flow rounded-xl px-5 py-2 text-xs font-bold text-white shadow-lg transition hover:brightness-110 active:scale-[0.98]"
                :style="{ background: currentReveal.grad, boxShadow: `0 8px 20px -6px ${currentReveal.glow}` }"
                @click="equipCurrentReveal"
              >
                立即装备
              </button>
            </div>
          </div>
        </div>
      </div>
    </transition>

    <!-- Toast Stack -->
    <div class="pointer-events-none fixed right-5 top-16 z-50 flex flex-col gap-2">
      <transition-group
        enter-active-class="transition duration-200 ease-out"
        enter-from-class="translate-x-6 opacity-0"
        leave-active-class="transition duration-150 ease-in"
        leave-to-class="translate-x-6 opacity-0"
      >
        <div
          v-for="t in store.toasts"
          :key="t.id"
          class="pointer-events-auto glass-card max-w-sm px-4 py-2.5 text-xs font-medium shadow-lg"
          :class="
            t.type === 'error'
              ? '!border-rose-500/40 text-rose-600 dark:text-rose-400'
              : t.type === 'success'
                ? '!border-emerald-500/40 text-emerald-700 dark:text-emerald-300'
                : t.type === 'warning'
                  ? '!border-amber-500/40 text-amber-700 dark:text-amber-300'
                  : ''
          "
        >
          {{ t.text }}
        </div>
      </transition-group>
    </div>
  </div>
</template>
