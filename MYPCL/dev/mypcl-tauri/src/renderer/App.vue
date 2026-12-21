<script setup lang="ts">
import { onMounted, computed } from 'vue';
import TitleBar from './components/TitleBar.vue';
import LogDrawer from './components/LogDrawer.vue';
import SnowOverlay from './components/SnowOverlay.vue';
import ChristmasDrowned from './components/ChristmasDrowned.vue';
import LaunchView from './views/LaunchView.vue';
import DownloadView from './views/DownloadView.vue';
import MultiplayerView from './views/MultiplayerView.vue';
import RealmsView from './views/RealmsView.vue';
import SettingsView from './views/SettingsView.vue';
import InstanceSettingsView from './views/InstanceSettingsView.vue';
import VersionSelectView from './views/VersionSelectView.vue';
import { store, bootstrapApp } from './store';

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

onMounted(() => {
  void bootstrapApp();
});
</script>

<template>
  <div class="app-canvas relative flex h-screen w-screen flex-col overflow-hidden">
    <div class="canvas-grid pointer-events-none absolute inset-0" />
    <SnowOverlay v-if="store.snowEnabled" mode="ambient" />

    <TitleBar />
    <ChristmasDrowned
      v-if="store.snowEnabled && store.activeTab !== 'instance' && store.activeTab !== 'versions'"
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
        <div v-else class="flex h-full items-center justify-center text-sm opacity-60">
          正在初始化 MYPCL...
        </div>
      </transition>
    </main>

    <LogDrawer />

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
