<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue';
import { getPrestigeMeta } from '../achievements';
import { store } from '../store';

const meta = computed(() => getPrestigeMeta(store.config?.accentPreset));
const isDark = ref(document.documentElement.classList.contains('dark'));
let themeObserver: MutationObserver | null = null;

/**
 * Calm, refined readability scrim over the illustrated wallpaper.
 * Keeps the left panel crisp for text while letting the right-side artwork breathe.
 */
const scrimStyle = computed(() => {
  const m = meta.value;
  if (!m) return {};
  if (isDark.value) {
    return m.brightArt
      ? {
          background:
            'linear-gradient(90deg, rgba(10,14,24,0.68) 0%, rgba(10,14,24,0.46) 46%, rgba(10,14,24,0.34) 100%)',
        }
      : {
          background:
            'linear-gradient(90deg, rgba(8,12,22,0.52) 0%, rgba(8,12,22,0.22) 48%, rgba(8,12,22,0.16) 100%)',
        };
  }
  // Light mode: gentle frosted veil so dark text stays effortless to read
  return m.brightArt
    ? {
        background:
          'linear-gradient(90deg, rgba(248,250,252,0.58) 0%, rgba(248,250,252,0.22) 52%, rgba(248,250,252,0.14) 100%)',
      }
    : {
        background:
          'linear-gradient(90deg, rgba(248,250,252,0.72) 0%, rgba(248,250,252,0.38) 48%, rgba(248,250,252,0.28) 100%)',
      };
});

/** Top edge gentle readability band so titlebar text & buttons are always crisp */
const topScrimStyle = computed(() => ({
  background: isDark.value
    ? 'linear-gradient(180deg, rgba(8,12,22,0.52) 0%, transparent 100%)'
    : 'linear-gradient(180deg, rgba(255,255,255,0.62) 0%, transparent 100%)',
}));

onMounted(() => {
  isDark.value = document.documentElement.classList.contains('dark');
  themeObserver = new MutationObserver(() => {
    isDark.value = document.documentElement.classList.contains('dark');
  });
  themeObserver.observe(document.documentElement, {
    attributes: true,
    attributeFilter: ['class'],
  });
});

onBeforeUnmount(() => {
  themeObserver?.disconnect();
});
</script>

<template>
  <div v-if="meta" class="pointer-events-none fixed inset-0 z-0 overflow-hidden">
    <!-- Bundled High-Craft Theme Illustration with Smooth Crossfade -->
    <transition
      enter-active-class="transition-opacity duration-500 ease-out"
      enter-from-class="opacity-0"
      leave-active-class="transition-opacity duration-400 ease-in"
      leave-to-class="opacity-0"
    >
      <img
        :key="meta.id"
        :src="meta.bgImage"
        :alt="meta.name"
        class="absolute inset-0 h-full w-full object-cover object-center select-none"
        draggable="false"
      />
    </transition>

    <!-- Exclusive Genesis Subtle Living Observatory Sky (zero glare!) -->
    <div
      v-if="meta.id === 'genesis'"
      class="pointer-events-none absolute inset-0 overflow-hidden"
      :class="isDark ? 'opacity-100' : 'opacity-65'"
    >
      <div
        class="absolute left-[66%] top-[44%] h-[460px] w-[460px] -translate-x-1/2 -translate-y-1/2 rounded-full border"
        style="
          border-color: rgba(229, 193, 123, 0.22);
          animation: spinSlow 48s linear infinite;
        "
      />
      <div
        class="absolute left-[66%] top-[44%] h-[340px] w-[340px] -translate-x-1/2 -translate-y-1/2 rounded-full border border-dashed"
        style="
          border-color: rgba(229, 193, 123, 0.18);
          animation: spinRev 36s linear infinite;
        "
      />
      <div
        class="absolute left-[44%] top-[19%] h-[1.5px] w-[140px] rounded-full"
        style="
          background: linear-gradient(90deg, transparent, rgba(245, 222, 179, 0.85), rgba(255, 255, 255, 0.95));
          animation: shootStar 8.5s ease-in-out infinite;
        "
      />
    </div>

    <!-- Balanced Anti-Glare Readability Scrim -->
    <div
      class="absolute inset-0 transition-all duration-300"
      :style="scrimStyle"
    />

    <!-- Top Titlebar Soft Scrim -->
    <div
      class="absolute inset-x-0 top-0 h-[78px] transition-all duration-300"
      :style="topScrimStyle"
    />
  </div>
</template>
