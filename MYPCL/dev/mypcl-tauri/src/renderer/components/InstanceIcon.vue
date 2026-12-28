<script setup lang="ts">
import { computed } from 'vue';

const props = withDefaults(
  defineProps<{
    loaderType?: string;
    overrideIcon?: string;
    size?: 'sm' | 'md' | 'lg';
    damaged?: boolean;
  }>(),
  {
    loaderType: 'vanilla',
    overrideIcon: '',
    size: 'md',
    damaged: false,
  }
);

const kind = computed(() => {
  if (props.damaged) return 'damaged';
  if (props.overrideIcon === 'grass') return 'vanilla';
  if (props.overrideIcon === 'anvil') return 'forge';
  if (props.overrideIcon === 'diamond') return 'diamond';
  if (props.overrideIcon === 'command') return 'command';
  const l = (props.loaderType || 'vanilla').toLowerCase();
  if (['vanilla', 'forge', 'neoforge', 'fabric', 'quilt', 'optifine'].includes(l)) return l;
  return 'unknown';
});

const tileBg = computed(() => {
  switch (kind.value) {
    case 'vanilla':
      return 'linear-gradient(145deg, #f0fdf4 0%, #dcfce7 100%)';
    case 'forge':
      return 'linear-gradient(145deg, #334155 0%, #1e293b 100%)';
    case 'neoforge':
      return 'linear-gradient(145deg, #431407 0%, #1c1917 100%)';
    case 'fabric':
      return 'linear-gradient(145deg, #fdf8f0 0%, #ede0cb 100%)';
    case 'quilt':
      return 'linear-gradient(145deg, #f3e8ff 0%, #e0e7ff 100%)';
    case 'optifine':
      return 'linear-gradient(145deg, #991b1b 0%, #450a0a 100%)';
    case 'diamond':
      return 'linear-gradient(145deg, #ecfeff 0%, #cffafe 100%)';
    case 'command':
      return 'linear-gradient(145deg, #fff7ed 0%, #ffedd5 100%)';
    case 'damaged':
      return 'linear-gradient(145deg, #fff1f2 0%, #ffe4e6 100%)';
    default:
      return 'linear-gradient(145deg, #f1f5f9 0%, #e2e8f0 100%)';
  }
});

const sizeClass = computed(() => {
  if (props.size === 'sm') return 'h-8 w-8 rounded-[9px]';
  if (props.size === 'lg') return 'h-12 w-12 rounded-[13px]';
  return 'h-10 w-10 rounded-[11px]';
});
</script>

<template>
  <div
    class="relative flex shrink-0 items-center justify-center overflow-hidden shadow-[0_4px_12px_-4px_rgba(15,23,42,0.22),0_1px_0_rgba(255,255,255,0.65)_inset] ring-1 ring-black/[0.08] dark:ring-white/[0.14]"
    :class="sizeClass"
    :style="{ background: tileBg }"
  >
    <!-- Soft subtle top sheen -->
    <div
      class="pointer-events-none absolute inset-x-0 top-0 h-1/2"
      style="background: linear-gradient(180deg, rgba(255,255,255,0.28), transparent)"
    />

    <!-- ==================== VANILLA: Crisp Textured Minecraft Grass Block ==================== -->
    <svg
      v-if="kind === 'vanilla'"
      viewBox="0 0 24 24"
      class="relative z-10 h-[72%] w-[72%] drop-shadow-[0_2px_3px_rgba(20,83,45,0.25)]"
    >
      <!-- Top Grass Face -->
      <polygon points="12,2.5 21,7 12,11.5 3,7" fill="#77bf3b" />
      <polygon points="12,2.5 16.5,4.75 12,7 7.5,4.75" fill="#8ad149" />
      <polygon points="16.5,4.75 21,7 16.5,9.25 12,7" fill="#6ab030" />
      <polygon points="7.5,4.75 12,7 7.5,9.25 3,7" fill="#73b837" />
      <polygon points="12,7 16.5,9.25 12,11.5 7.5,9.25" fill="#64a82e" />
      <!-- subtle highlight pixels on top -->
      <rect x="10.2" y="4.2" width="1.8" height="1.2" fill="#a0e05a" transform="rotate(-26 11 4.8)" opacity="0.8" />
      <rect x="13.5" y="6.2" width="1.6" height="1.1" fill="#92d64c" transform="rotate(26 14 6.8)" opacity="0.7" />
      <!-- Left Dirt Face -->
      <polygon points="3,7 12,11.5 12,21.5 3,17" fill="#8c603a" />
      <polygon points="3,7 7.5,9.25 7.5,14.2 3,12" fill="#7d5330" opacity="0.55" />
      <polygon points="7.5,14.2 12,16.5 12,21.5 7.5,19.2" fill="#724a29" opacity="0.5" />
      <rect x="5" y="13.5" width="1.8" height="1.6" fill="#613e22" opacity="0.65" />
      <rect x="9" y="16.5" width="1.6" height="1.6" fill="#9c7048" opacity="0.6" />
      <!-- Left Grass Overhang -->
      <polygon points="3,7 12,11.5 12,14.2 10.2,13.3 10.2,14.5 8.4,13.6 8.4,12.4 6.4,11.4 6.4,12.8 4.7,11.9 4.7,10.5 3,9.7" fill="#5da62a" />
      <!-- Right Shaded Dirt Face -->
      <polygon points="12,11.5 21,7 21,17 12,21.5" fill="#664326" />
      <polygon points="16.5,9.25 21,7 21,12 16.5,14.25" fill="#593a20" opacity="0.55" />
      <rect x="13.5" y="16.2" width="1.6" height="1.6" fill="#4f331c" opacity="0.7" />
      <rect x="17.8" y="13.5" width="1.8" height="1.5" fill="#7c5534" opacity="0.55" />
      <!-- Right Grass Overhang -->
      <polygon points="12,11.5 21,7 21,9.7 19.3,10.5 19.3,11.9 17.5,12.8 17.5,11.4 15.6,12.4 15.6,13.6 13.8,14.5 13.8,13.3 12,14.2" fill="#488720" />
    </svg>

    <!-- ==================== FORGE: Iconic Forged Steel Anvil ==================== -->
    <svg
      v-else-if="kind === 'forge'"
      viewBox="0 0 24 24"
      class="relative z-10 h-[70%] w-[70%] drop-shadow-[0_2px_4px_rgba(0,0,0,0.45)]"
    >
      <!-- Top Anvil Horn & Table -->
      <path
        d="M3 8.5 H21 V11 C21 12.1 19.2 12.5 17 12.5 H15.2 C14.6 13.8 14.6 15.2 15.8 16.6 L18 18 V19.8 H6 V18 L8.2 16.6 C9.4 15.2 9.4 13.8 8.8 12.5 H7 C4.6 12.5 3 11.2 3 8.5 Z"
        fill="#e2e8f0"
      />
      <!-- Metallic bottom shading -->
      <path
        d="M8.8 12.5 H15.2 C14.6 13.8 14.6 15.2 15.8 16.6 L18 18 V19.8 H6 V18 L8.2 16.6 C9.4 15.2 9.4 13.8 8.8 12.5 Z"
        fill="#94a3b8"
      />
      <!-- Anvil base bar -->
      <rect x="6" y="18" width="12" height="1.8" rx="0.5" fill="#cbd5e1" />
      <!-- Crisp top edge highlight -->
      <rect x="4" y="8.5" width="16" height="1.6" rx="0.6" fill="#ffffff" opacity="0.9" />
      <!-- Subtle warm ember glint -->
      <circle cx="19.2" cy="6.2" r="1.1" fill="#fb923c" />
      <circle cx="16.4" cy="4.8" r="0.7" fill="#fde047" opacity="0.85" />
    </svg>

    <!-- ==================== NEOFORGE: Ember Fox Flame Crest ==================== -->
    <svg
      v-else-if="kind === 'neoforge'"
      viewBox="0 0 24 24"
      class="relative z-10 h-[72%] w-[72%] drop-shadow-[0_2px_4px_rgba(234,88,12,0.4)]"
    >
      <!-- Left & Right Fox Ears -->
      <polygon points="4.5,11 6.5,4.2 10.5,8.6" fill="#f97316" />
      <polygon points="19.5,11 17.5,4.2 13.5,8.6" fill="#ea580c" />
      <polygon points="6.2,9.8 7.1,6.4 9.2,8.8" fill="#fef3c7" />
      <polygon points="17.8,9.8 16.9,6.4 14.8,8.8" fill="#fde68a" />
      <!-- Fox Head Shield -->
      <polygon points="4.5,11 12,7.8 19.5,11 17,17.2 12,20.2 7,17.2" fill="#f97316" />
      <!-- Cheeks -->
      <polygon points="4.5,11 10.2,14 12,20.2 7,17.2" fill="#fff7ed" />
      <polygon points="19.5,11 13.8,14 12,20.2 17,17.2" fill="#ffedd5" />
      <!-- Eyes & Nose -->
      <circle cx="9.2" cy="12.2" r="1" fill="#1c1917" />
      <circle cx="14.8" cy="12.2" r="1" fill="#1c1917" />
      <polygon points="10.8,16.8 13.2,16.8 12,18.4" fill="#1c1917" />
    </svg>

    <!-- ==================== FABRIC: Iconic Layered Parchment Scroll ==================== -->
    <svg
      v-else-if="kind === 'fabric'"
      viewBox="0 0 24 24"
      class="relative z-10 h-[72%] w-[72%] drop-shadow-[0_2px_3px_rgba(120,90,60,0.28)]"
    >
      <!-- Back woven linen layer -->
      <rect x="6" y="4.5" width="12.5" height="15" rx="2" fill="#d6c6ac" transform="rotate(-6 12 12)" />
      <!-- Front cream fabric sheet -->
      <rect x="5.5" y="4.5" width="12.5" height="15" rx="2" fill="#fffdf9" stroke="#b89f7d" stroke-width="1" transform="rotate(6 12 12)" />
      <!-- Woven thread lines -->
      <path d="M9 9.5 H15.5 M8.5 12.5 H15 M8.2 15.5 H13.5" stroke="#c7b293" stroke-width="1.2" stroke-linecap="round" transform="rotate(6 12 12)" />
      <!-- Folded corner accent -->
      <polygon points="14.2,4.6 18,8.4 14.2,8.4" fill="#e5d5bc" transform="rotate(6 12 12)" />
    </svg>

    <!-- ==================== QUILT: 2x2 Pastel Patchwork ==================== -->
    <svg
      v-else-if="kind === 'quilt'"
      viewBox="0 0 24 24"
      class="relative z-10 h-[68%] w-[68%] drop-shadow-[0_2px_3px_rgba(88,28,135,0.22)]"
    >
      <rect x="3.5" y="3.5" width="7.8" height="7.8" rx="2" fill="#8b5cf6" />
      <rect x="12.7" y="3.5" width="7.8" height="7.8" rx="2" fill="#f472b6" />
      <rect x="3.5" y="12.7" width="7.8" height="7.8" rx="2" fill="#38bdf8" />
      <rect x="12.7" y="12.7" width="7.8" height="7.8" rx="2" fill="#a78bfa" />
      <circle cx="12" cy="12" r="2.2" fill="#ffffff" />
      <circle cx="12" cy="12" r="1.1" fill="#6366f1" />
    </svg>

    <!-- ==================== OPTIFINE: Crisp Crimson OF Emblem ==================== -->
    <div
      v-else-if="kind === 'optifine'"
      class="relative z-10 font-serif text-[15px] font-black tracking-tighter text-amber-100 drop-shadow-[0_1px_2px_rgba(0,0,0,0.45)]"
    >
      OF
    </div>

    <!-- ==================== DIAMOND (Custom Override) ==================== -->
    <svg
      v-else-if="kind === 'diamond'"
      viewBox="0 0 24 24"
      class="relative z-10 h-[70%] w-[70%] drop-shadow-[0_2px_3px_rgba(8,145,178,0.3)]"
    >
      <polygon points="12,3 20.5,9.5 12,21 3.5,9.5" fill="#22d3ee" />
      <polygon points="12,3 16.5,9.5 12,11 7.5,9.5" fill="#cffafe" />
      <polygon points="3.5,9.5 7.5,9.5 12,21" fill="#06b6d4" />
      <polygon points="20.5,9.5 16.5,9.5 12,21" fill="#0891b2" />
    </svg>

    <!-- ==================== COMMAND (Custom Override) ==================== -->
    <svg
      v-else-if="kind === 'command'"
      viewBox="0 0 24 24"
      class="relative z-10 h-[70%] w-[70%]"
    >
      <rect x="3.5" y="3.5" width="17" height="17" rx="3" fill="#d97706" />
      <rect x="6" y="6" width="12" height="12" rx="1.5" fill="#fef3c7" opacity="0.9" />
      <circle cx="9.5" cy="9.5" r="1.4" fill="#10b981" />
      <circle cx="14.5" cy="9.5" r="1.4" fill="#3b82f6" />
      <circle cx="9.5" cy="14.5" r="1.4" fill="#f43f5e" />
      <circle cx="14.5" cy="14.5" r="1.4" fill="#f59e0b" />
    </svg>

    <!-- ==================== DAMAGED / UNKNOWN: Subtle Cracked Block ==================== -->
    <svg
      v-else
      viewBox="0 0 24 24"
      class="relative z-10 h-[68%] w-[68%]"
      :class="kind === 'damaged' ? 'text-rose-500' : 'text-slate-500'"
    >
      <path
        d="M12 3 L20 7.5 V16.5 L12 21 L4 16.5 V7.5 Z"
        fill="currentColor"
        opacity="0.2"
        stroke="currentColor"
        stroke-width="1.6"
        stroke-linejoin="round"
      />
      <path d="M12 8 V13 M12 16 H12.01" stroke="currentColor" stroke-width="2" stroke-linecap="round" />
    </svg>
  </div>
</template>
