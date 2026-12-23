<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { Crown } from 'lucide-vue-next';
import { getPrestigeMeta } from '../achievements';
import { store } from '../store';

const props = defineProps<{
  ready: boolean;
}>();

const emit = defineEmits<{
  (e: 'done'): void;
}>();

const MIN_SHOW_MS = 1280;
const FADE_OUT_MS = 440;

const minElapsed = ref(false);
const leaving = ref(false);
const finished = ref(false);
const isDark = ref(
  typeof document !== 'undefined' && document.documentElement.classList.contains('dark')
);

const prestigeMeta = computed(() => getPrestigeMeta(store.config?.accentPreset));
const isGenesis = computed(() => prestigeMeta.value?.id === 'genesis');

const accentColor = computed(() =>
  prestigeMeta.value ? prestigeMeta.value.main : 'rgb(var(--accent-rgb))'
);
const accentSoft = computed(() =>
  isGenesis.value ? '#e5c17b' : 'rgb(var(--accent-soft-rgb))'
);

const statusText = computed(() => {
  if (leaving.value || props.ready) return '准备就绪';
  return '正在初始化';
});

let minTimer: number | null = null;
let fadeTimer: number | null = null;
let themeObserver: MutationObserver | null = null;

function beginExit() {
  if (leaving.value || finished.value) return;
  leaving.value = true;
  fadeTimer = window.setTimeout(() => {
    finished.value = true;
    emit('done');
  }, FADE_OUT_MS);
}

function skipNow() {
  if (props.ready) {
    beginExit();
  }
}

watch(
  () => [props.ready, minElapsed.value] as const,
  ([isReady, elapsed]) => {
    if (isReady && elapsed) {
      beginExit();
    }
  }
);

onMounted(() => {
  isDark.value = document.documentElement.classList.contains('dark');
  themeObserver = new MutationObserver(() => {
    isDark.value = document.documentElement.classList.contains('dark');
  });
  themeObserver.observe(document.documentElement, {
    attributes: true,
    attributeFilter: ['class'],
  });

  minTimer = window.setTimeout(() => {
    minElapsed.value = true;
  }, MIN_SHOW_MS);
});

onBeforeUnmount(() => {
  if (minTimer !== null) window.clearTimeout(minTimer);
  if (fadeTimer !== null) window.clearTimeout(fadeTimer);
  themeObserver?.disconnect();
});
</script>

<template>
  <div
    v-if="!finished"
    data-tauri-drag-region
    class="fixed inset-0 z-[100] flex flex-col items-center justify-center select-none transition-all duration-[440ms] ease-[cubic-bezier(0.22,1,0.36,1)]"
    :class="[
      leaving ? 'pointer-events-none opacity-0 scale-[1.025]' : 'opacity-100 scale-100',
      isDark ? 'text-slate-100' : 'text-slate-900',
    ]"
    :style="{
      background: isDark
        ? 'radial-gradient(ellipse 65% 55% at 50% 42%, rgba(30, 41, 59, 0.96), rgba(9, 13, 24, 0.99) 75%)'
        : 'radial-gradient(ellipse 65% 55% at 50% 42%, rgba(255, 255, 255, 0.98), rgba(235, 243, 253, 0.99) 78%)',
    }"
    @click="skipNow"
  >
    <!-- Subtle single expanding pulse ring -->
    <div
      class="pointer-events-none absolute h-[148px] w-[148px] rounded-full border"
      :style="{
        borderColor: isGenesis ? 'rgba(212, 175, 99, 0.35)' : 'rgb(var(--accent-rgb) / 0.25)',
        animation: 'splashRing 1.35s cubic-bezier(0.16, 1, 0.3, 1) forwards',
      }"
    />

    <!-- Optional minimal royal crown for Genesis theme -->
    <div
      v-if="isGenesis"
      class="mb-2 opacity-0"
      style="animation: splashFadeUp 0.55s cubic-bezier(0.22, 1, 0.36, 1) 0.22s forwards"
    >
      <Crown class="h-5 w-5 text-amber-500 dark:text-amber-300" :stroke-width="1.8" />
    </div>

    <!-- Animated Hexagonal M Logo Mark -->
    <div
      class="relative flex h-[78px] w-[78px] items-center justify-center"
      style="animation: splashLogoIn 0.65s cubic-bezier(0.22, 1, 0.36, 1) forwards"
    >
      <svg viewBox="0 0 256 256" class="h-full w-full overflow-visible">
        <defs>
          <linearGradient id="splash-hex-grad" x1="0" y1="0" x2="1" y2="1">
            <stop offset="0%" :stop-color="accentSoft" />
            <stop offset="100%" :stop-color="accentColor" />
          </linearGradient>
        </defs>
        <!-- Filled hex softly fades in -->
        <polygon
          points="128,16 228,74 228,182 128,240 28,182 28,74"
          :fill="isGenesis ? '#1b2242' : 'url(#splash-hex-grad)'"
          class="opacity-0"
          style="animation: splashFillIn 0.5s ease 0.28s forwards"
        />
        <!-- Crisp outline stroke draws itself -->
        <polygon
          points="128,16 228,74 228,182 128,240 28,182 28,74"
          fill="none"
          :stroke="isGenesis ? '#e5c17b' : 'url(#splash-hex-grad)'"
          stroke-width="10"
          stroke-linejoin="round"
          pathLength="100"
          style="
            stroke-dasharray: 100;
            stroke-dashoffset: 100;
            animation: splashDraw 0.68s cubic-bezier(0.22, 1, 0.36, 1) forwards;
          "
        />
        <!-- Inner M stroke draws itself right after -->
        <path
          d="M74 166 V98 L128 130 L182 98 V166"
          fill="none"
          :stroke="isGenesis ? '#f5deb3' : '#FFFFFF'"
          stroke-width="22"
          stroke-linecap="round"
          stroke-linejoin="round"
          pathLength="100"
          style="
            stroke-dasharray: 100;
            stroke-dashoffset: 100;
            animation: splashDraw 0.52s cubic-bezier(0.22, 1, 0.36, 1) 0.26s forwards;
          "
        />
        <path
          d="M128 130 V182"
          fill="none"
          :stroke="isGenesis ? 'rgba(245,222,179,0.78)' : 'rgba(255,255,255,0.78)'"
          stroke-width="15"
          stroke-linecap="round"
          pathLength="100"
          style="
            stroke-dasharray: 100;
            stroke-dashoffset: 100;
            animation: splashDraw 0.36s cubic-bezier(0.22, 1, 0.36, 1) 0.44s forwards;
          "
        />
      </svg>
    </div>

    <!-- Wordmark -->
    <div
      class="mt-4 flex flex-col items-center gap-1 opacity-0"
      style="animation: splashFadeUp 0.5s cubic-bezier(0.22, 1, 0.36, 1) 0.28s forwards"
    >
      <div class="font-display text-[22px] font-bold tracking-[0.14em]">MYPCL</div>
      <div class="text-[11.5px] tracking-wider opacity-55">
        {{ statusText }}
      </div>
    </div>

    <!-- Minimal Hairline Progress Indicator -->
    <div
      class="mt-6 h-[2.5px] w-[128px] overflow-hidden rounded-full opacity-0"
      :class="isDark ? 'bg-white/10' : 'bg-slate-900/10'"
      style="animation: splashFadeUp 0.45s ease 0.35s forwards"
    >
      <div
        class="h-full rounded-full"
        :style="{
          background: isGenesis
            ? 'linear-gradient(90deg, #b89242, #f5deb3)'
            : 'linear-gradient(90deg, rgb(var(--accent-soft-rgb)), rgb(var(--accent-rgb)))',
          animation: 'splashProgress 1.15s cubic-bezier(0.22, 1, 0.36, 1) 0.12s forwards',
        }"
      />
    </div>
  </div>
</template>

<style scoped>
@keyframes splashLogoIn {
  0% {
    opacity: 0;
    transform: scale(0.86);
  }
  100% {
    opacity: 1;
    transform: scale(1);
  }
}

@keyframes splashDraw {
  to {
    stroke-dashoffset: 0;
  }
}

@keyframes splashFillIn {
  from {
    opacity: 0;
  }
  to {
    opacity: 1;
  }
}

@keyframes splashFadeUp {
  0% {
    opacity: 0;
    transform: translateY(10px);
  }
  100% {
    opacity: 1;
    transform: translateY(0);
  }
}

@keyframes splashRing {
  0% {
    opacity: 0.6;
    transform: scale(0.55);
  }
  100% {
    opacity: 0;
    transform: scale(1.45);
  }
}

@keyframes splashProgress {
  0% {
    width: 0%;
  }
  65% {
    width: 78%;
  }
  100% {
    width: 100%;
  }
}
</style>
