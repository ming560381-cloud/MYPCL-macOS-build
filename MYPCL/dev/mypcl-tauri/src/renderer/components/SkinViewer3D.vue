<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { Pause, Play, RotateCcw, Shirt, Footprints, Crown } from 'lucide-vue-next';
import { store } from '../store';
import { getPrestigeMeta } from '../achievements';

const props = withDefaults(
  defineProps<{
    skinUrl?: string;
    slim?: boolean;
    fallbackStyle?: 'alex' | 'steve';
    playerName?: string;
    modeLabel?: string;
  }>(),
  {
    skinUrl: '',
    slim: false,
    fallbackStyle: 'alex',
    playerName: 'Player',
    modeLabel: '离线',
  }
);

const emit = defineEmits<{
  (e: 'change-skin'): void;
}>();

const prestigeMeta = computed(() => getPrestigeMeta(store.config?.accentPreset));

type PoseMode = 'idle' | 'walk' | 'still';
const pose = ref<PoseMode>('idle');

const yaw = ref(-24);
const pitch = ref(-6);
const dragging = ref(false);
let dragStartX = 0;
let dragStartY = 0;
let dragBaseYaw = 0;
let dragBasePitch = 0;

// Animated joint angles
const swing = ref(0);
const breathe = ref(0);
let rafId = 0;
let startTs = 0;

// Pixel scale factor (1 Minecraft pixel = 7.5 CSS px)
const PX = 7.5;
const detectedSlim = ref<boolean | null>(null);
const effectiveSlim = computed(() => detectedSlim.value ?? props.slim);
const armW = computed(() => (effectiveSlim.value ? 3 : 4));

function detectIsSlimSkin(src: HTMLImageElement | HTMLCanvasElement): boolean | null {
  const sw = src instanceof HTMLImageElement ? src.naturalWidth || src.width : src.width;
  const sh = src instanceof HTMLImageElement ? src.naturalHeight || src.height : src.height;
  if (sw < 64 || sh < 64) return null;
  const c = document.createElement('canvas');
  c.width = 64;
  c.height = 64;
  const ctx = c.getContext('2d');
  if (!ctx) return null;
  ctx.drawImage(src, 0, 0, 64, 64);
  const data = ctx.getImageData(0, 0, 64, 64).data;
  const alphaAt = (x: number, y: number) => data[(y * 64 + x) * 4 + 3];
  const colsTransparent = (xs: number[], y0: number, y1: number) =>
    xs.every((x) => {
      for (let y = y0; y <= y1; y++) {
        if (alphaAt(x, y) !== 0) return false;
      }
      return true;
    });
  const colsHavePixels = (x: number, y0: number, y1: number) => {
    for (let y = y0; y <= y1; y++) {
      if (alphaAt(x, y) > 0) return true;
    }
    return false;
  };
  // Slim (Alex 3px) leaves cols 54..55 of right arm and 46..47 of left arm completely transparent.
  const rightTailEmpty = colsTransparent([54, 55], 20, 31);
  const leftTailEmpty = colsTransparent([46, 47], 52, 63);
  const rightBodyPresent = colsHavePixels(53, 20, 31);
  const leftBodyPresent = colsHavePixels(45, 52, 63);
  if (rightTailEmpty && leftTailEmpty && rightBodyPresent && leftBodyPresent) {
    return true;
  }
  return false;
}

interface CubeFaces {
  front: string;
  back: string;
  left: string;
  right: string;
  top: string;
  bottom: string;
}

interface SkinParts {
  head: CubeFaces;
  hat: CubeFaces;
  body: CubeFaces;
  jacket: CubeFaces;
  rightArm: CubeFaces;
  rightSleeve: CubeFaces;
  leftArm: CubeFaces;
  leftSleeve: CubeFaces;
  rightLeg: CubeFaces;
  rightPants: CubeFaces;
  leftLeg: CubeFaces;
  leftPants: CubeFaces;
  hasOverlay: boolean;
}

const parts = ref<SkinParts | null>(null);

function cropFace(
  src: HTMLImageElement | HTMLCanvasElement,
  sx: number,
  sy: number,
  sw: number,
  sh: number,
  flipX = false
): string {
  const c = document.createElement('canvas');
  c.width = sw;
  c.height = sh;
  const ctx = c.getContext('2d');
  if (!ctx) return '';
  ctx.imageSmoothingEnabled = false;
  if (flipX) {
    ctx.translate(sw, 0);
    ctx.scale(-1, 1);
  }
  ctx.drawImage(src, sx, sy, sw, sh, 0, 0, sw, sh);
  return c.toDataURL('image/png');
}

function makeFallbackCanvas(kind: 'alex' | 'steve'): HTMLCanvasElement {
  const c = document.createElement('canvas');
  c.width = 64;
  c.height = 64;
  const ctx = c.getContext('2d')!;
  const isAlex = kind === 'alex';

  const skin = isAlex ? '#f3d4be' : '#b98d6e';
  const skinDark = isAlex ? '#e5bea5' : '#9e7458';
  const hair = isAlex ? '#d97532' : '#463123';
  const hairHi = isAlex ? '#f09c57' : '#5e4230';
  const eye = isAlex ? '#3a7d3a' : '#4b47a1';
  const shirt = isAlex ? '#6d9b4d' : '#00a8a8';
  const shirtDark = isAlex ? '#547c39' : '#008787';
  const pants = isAlex ? '#5b524d' : '#3a4c9f';
  const pantsDark = isAlex ? '#453e3a' : '#2a3775';
  const shoe = isAlex ? '#6d5e55' : '#4b4b4b';
  const fill = (x: number, y: number, w: number, h: number, col: string) => {
    ctx.fillStyle = col;
    ctx.fillRect(x, y, w, h);
  };

  // Head faces (8x8x8)
  fill(0, 8, 32, 8, skin);
  fill(8, 0, 8, 8, hair);
  fill(16, 0, 8, 8, skinDark);
  // Hair top/back/sides
  fill(0, 8, 8, 3, hair);
  fill(16, 8, 8, 3, hair);
  fill(24, 8, 8, 8, hair);
  fill(25, 9, 4, 2, hairHi);
  fill(8, 8, 8, 2, hair);
  fill(9, 8, 3, 1, hairHi);
  fill(8, 10, 3, 1, isAlex ? hair : skin);
  if (isAlex) {
    fill(24, 15, 3, 3, hair); // side ponytail feel
  }
  // Eyes & mouth
  fill(9, 12, 1, 1, '#ffffff');
  fill(10, 12, 1, 1, eye);
  fill(13, 12, 1, 1, eye);
  fill(14, 12, 1, 1, '#ffffff');
  fill(11, 14, 2, 1, isAlex ? '#dfa894' : '#7b5038');

  // Body (8x12x4)
  fill(16, 20, 24, 12, shirt);
  fill(20, 16, 8, 4, shirt);
  fill(28, 16, 8, 4, shirtDark);
  fill(22, 20, 4, 1, skin);
  fill(20, 29, 8, 3, shirtDark);
  fill(20, 31, 8, 1, isAlex ? '#6d4b37' : shirtDark); // belt

  // Right arm (4x12x4) & Left arm (64x64)
  const w = isAlex ? 3 : 4;
  fill(40, 20, 4 + w + 4 + w, 12, skin);
  fill(40, 20, 4 + w + 4 + w, 4, shirt);
  fill(44, 16, w, 4, shirt);
  fill(44 + w, 16, w, 4, skinDark);

  fill(32, 52, 4 + w + 4 + w, 12, skin);
  fill(32, 52, 4 + w + 4 + w, 4, shirt);
  fill(36, 48, w, 4, shirt);
  fill(36 + w, 48, w, 4, skinDark);

  // Right leg & Left leg
  fill(0, 20, 16, 12, pants);
  fill(0, 30, 16, 2, shoe);
  fill(4, 16, 4, 4, pantsDark);
  fill(8, 16, 4, 4, shoe);

  fill(16, 52, 16, 12, pants);
  fill(16, 62, 16, 2, shoe);
  fill(20, 48, 4, 4, pantsDark);
  fill(24, 48, 4, 4, shoe);

  return c;
}

function buildPartsFromSource(src: HTMLImageElement | HTMLCanvasElement, isLegacy: boolean) {
  const autoSlim = isLegacy ? false : detectIsSlimSkin(src);
  detectedSlim.value = autoSlim;
  const w = (autoSlim ?? props.slim) ? 3 : 4;
  const head: CubeFaces = {
    front: cropFace(src, 8, 8, 8, 8),
    back: cropFace(src, 24, 8, 8, 8),
    right: cropFace(src, 0, 8, 8, 8),
    left: cropFace(src, 16, 8, 8, 8),
    top: cropFace(src, 8, 0, 8, 8),
    bottom: cropFace(src, 16, 0, 8, 8),
  };
  const hat: CubeFaces = {
    front: cropFace(src, 40, 8, 8, 8),
    back: cropFace(src, 56, 8, 8, 8),
    right: cropFace(src, 32, 8, 8, 8),
    left: cropFace(src, 48, 8, 8, 8),
    top: cropFace(src, 40, 0, 8, 8),
    bottom: cropFace(src, 48, 0, 8, 8),
  };
  const body: CubeFaces = {
    front: cropFace(src, 20, 20, 8, 12),
    back: cropFace(src, 32, 20, 8, 12),
    right: cropFace(src, 16, 20, 4, 12),
    left: cropFace(src, 28, 20, 4, 12),
    top: cropFace(src, 20, 16, 8, 4),
    bottom: cropFace(src, 28, 16, 8, 4),
  };
  const emptyFaces: CubeFaces = {
    front: '',
    back: '',
    left: '',
    right: '',
    top: '',
    bottom: '',
  };
  const jacket: CubeFaces = isLegacy
    ? emptyFaces
    : {
        front: cropFace(src, 20, 36, 8, 12),
        back: cropFace(src, 32, 36, 8, 12),
        right: cropFace(src, 16, 36, 4, 12),
        left: cropFace(src, 28, 36, 4, 12),
        top: cropFace(src, 20, 32, 8, 4),
        bottom: cropFace(src, 28, 32, 8, 4),
      };
  const rightArm: CubeFaces = {
    front: cropFace(src, 44, 20, w, 12),
    back: cropFace(src, 44 + w + 4, 20, w, 12),
    right: cropFace(src, 40, 20, 4, 12),
    left: cropFace(src, 44 + w, 20, 4, 12),
    top: cropFace(src, 44, 16, w, 4),
    bottom: cropFace(src, 44 + w, 16, w, 4),
  };
  const rightSleeve: CubeFaces = isLegacy
    ? emptyFaces
    : {
        front: cropFace(src, 44, 36, w, 12),
        back: cropFace(src, 44 + w + 4, 36, w, 12),
        right: cropFace(src, 40, 36, 4, 12),
        left: cropFace(src, 44 + w, 36, 4, 12),
        top: cropFace(src, 44, 32, w, 4),
        bottom: cropFace(src, 44 + w, 32, w, 4),
      };
  const leftArm: CubeFaces = isLegacy
    ? {
        front: cropFace(src, 44, 20, w, 12, true),
        back: cropFace(src, 44 + w + 4, 20, w, 12, true),
        right: cropFace(src, 44 + w, 20, 4, 12, true),
        left: cropFace(src, 40, 20, 4, 12, true),
        top: cropFace(src, 44, 16, w, 4, true),
        bottom: cropFace(src, 44 + w, 16, w, 4, true),
      }
    : {
        front: cropFace(src, 36, 52, w, 12),
        back: cropFace(src, 36 + w + 4, 52, w, 12),
        right: cropFace(src, 32, 52, 4, 12),
        left: cropFace(src, 36 + w, 52, 4, 12),
        top: cropFace(src, 36, 48, w, 4),
        bottom: cropFace(src, 36 + w, 48, w, 4),
      };
  const leftSleeve: CubeFaces = isLegacy
    ? emptyFaces
    : {
        front: cropFace(src, 52, 52, w, 12),
        back: cropFace(src, 52 + w + 4, 52, w, 12),
        right: cropFace(src, 48, 52, 4, 12),
        left: cropFace(src, 52 + w, 52, 4, 12),
        top: cropFace(src, 52, 48, w, 4),
        bottom: cropFace(src, 52 + w, 48, w, 4),
      };
  const rightLeg: CubeFaces = {
    front: cropFace(src, 4, 20, 4, 12),
    back: cropFace(src, 12, 20, 4, 12),
    right: cropFace(src, 0, 20, 4, 12),
    left: cropFace(src, 8, 20, 4, 12),
    top: cropFace(src, 4, 16, 4, 4),
    bottom: cropFace(src, 8, 16, 4, 4),
  };
  const rightPants: CubeFaces = isLegacy
    ? emptyFaces
    : {
        front: cropFace(src, 4, 36, 4, 12),
        back: cropFace(src, 12, 36, 4, 12),
        right: cropFace(src, 0, 36, 4, 12),
        left: cropFace(src, 8, 36, 4, 12),
        top: cropFace(src, 4, 32, 4, 4),
        bottom: cropFace(src, 8, 32, 4, 4),
      };
  const leftLeg: CubeFaces = isLegacy
    ? {
        front: cropFace(src, 4, 20, 4, 12, true),
        back: cropFace(src, 12, 20, 4, 12, true),
        right: cropFace(src, 8, 20, 4, 12, true),
        left: cropFace(src, 0, 20, 4, 12, true),
        top: cropFace(src, 4, 16, 4, 4, true),
        bottom: cropFace(src, 8, 16, 4, 4, true),
      }
    : {
        front: cropFace(src, 20, 52, 4, 12),
        back: cropFace(src, 28, 52, 4, 12),
        right: cropFace(src, 16, 52, 4, 12),
        left: cropFace(src, 24, 52, 4, 12),
        top: cropFace(src, 20, 48, 4, 4),
        bottom: cropFace(src, 24, 48, 4, 4),
      };
  const leftPants: CubeFaces = isLegacy
    ? emptyFaces
    : {
        front: cropFace(src, 4, 52, 4, 12),
        back: cropFace(src, 12, 52, 4, 12),
        right: cropFace(src, 0, 52, 4, 12),
        left: cropFace(src, 8, 52, 4, 12),
        top: cropFace(src, 4, 48, 4, 4),
        bottom: cropFace(src, 8, 48, 4, 4),
      };

  parts.value = {
    head,
    hat,
    body,
    jacket,
    rightArm,
    rightSleeve,
    leftArm,
    leftSleeve,
    rightLeg,
    rightPants,
    leftLeg,
    leftPants,
    hasOverlay: !isLegacy,
  };
}

function loadTexture() {
  const url = props.skinUrl?.trim();
  if (!url) {
    buildPartsFromSource(makeFallbackCanvas(props.fallbackStyle), false);
    return;
  }
  const img = new Image();
  img.crossOrigin = 'anonymous';
  img.onload = () => {
    const isLegacy = img.height <= img.width / 2;
    buildPartsFromSource(img, isLegacy);
  };
  img.onerror = () => {
    buildPartsFromSource(makeFallbackCanvas(props.fallbackStyle), false);
  };
  img.src = url;
}

function cubeStyle(wPx: number, hPx: number, dPx: number) {
  return {
    width: `${wPx}px`,
    height: `${hPx}px`,
    '--cw': `${wPx}px`,
    '--ch': `${hPx}px`,
    '--cd': `${dPx}px`,
  } as Record<string, string>;
}

function onPointerDown(e: PointerEvent) {
  dragging.value = true;
  dragStartX = e.clientX;
  dragStartY = e.clientY;
  dragBaseYaw = yaw.value;
  dragBasePitch = pitch.value;
  (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
}

function onPointerMove(e: PointerEvent) {
  if (!dragging.value) return;
  const dx = e.clientX - dragStartX;
  const dy = e.clientY - dragStartY;
  yaw.value = dragBaseYaw + dx * 0.55;
  pitch.value = Math.max(-35, Math.min(28, dragBasePitch - dy * 0.35));
}

function onPointerUp() {
  dragging.value = false;
}

function resetView() {
  yaw.value = -24;
  pitch.value = -6;
}

function animate(ts: number) {
  if (!startTs) startTs = ts;
  const t = (ts - startTs) / 1000;
  if (pose.value === 'idle') {
    swing.value = Math.sin(t * 1.45) * 4.5;
    breathe.value = Math.sin(t * 2.1) * 1.4;
    if (!dragging.value) {
      yaw.value += Math.sin(t * 0.45) * 0.04;
    }
  } else if (pose.value === 'walk') {
    swing.value = Math.sin(t * 4.4) * 28;
    breathe.value = Math.abs(Math.cos(t * 4.4)) * -3.5;
  } else {
    swing.value = 0;
    breathe.value = 0;
  }
  rafId = window.requestAnimationFrame(animate);
}

watch(
  () => [props.skinUrl, props.slim, props.fallbackStyle],
  () => loadTexture()
);

onMounted(() => {
  loadTexture();
  rafId = window.requestAnimationFrame(animate);
});

onBeforeUnmount(() => {
  if (rafId) window.cancelAnimationFrame(rafId);
});
</script>

<template>
  <div class="relative flex h-full w-full flex-col items-center justify-center select-none">
    <!-- Subtle Accent Ambient Halo -->
    <div
      class="pointer-events-none absolute h-[310px] w-[310px] rounded-full blur-[68px] transition-colors duration-500"
      style="background: rgb(var(--accent-rgb) / 0.16)"
    />

    <!-- Warm Subtle Christmas Star Glow behind tree -->
    <div
      v-if="store.snowEnabled"
      class="pointer-events-none absolute left-[18%] top-[24%] h-[130px] w-[130px] rounded-full bg-amber-300/15 blur-[42px]"
    />
    <!-- Spring Festival Warm Red-Gold Glow & Mini Couplet Banner -->
    <template v-else-if="store.seasonalEffect === 'spring'">
      <div
        class="pointer-events-none absolute left-[18%] top-[22%] h-[140px] w-[140px] rounded-full bg-red-500/15 blur-[46px]"
      />
      <div
        class="pointer-events-none absolute top-2 left-1/2 -translate-x-1/2 z-10 rounded-md border border-amber-400/55 bg-red-700/90 px-4 py-1 text-[11px] font-bold tracking-[0.26em] text-amber-200 shadow-md"
      >
        恭喜发财 · 新春大吉
      </div>
    </template>

    <!-- Subtle Top-Right Prestige Theme Stage Badge (fixed valid Tailwind v3 opacity) -->
    <div
      v-if="prestigeMeta"
      class="pointer-events-none absolute right-2 top-2 z-20 flex items-center gap-1.5 rounded-full border border-slate-900/10 bg-white/80 px-3 py-1 text-[11px] font-semibold text-slate-800 shadow-sm backdrop-blur-md dark:border-white/15 dark:bg-slate-900/75 dark:text-slate-100"
      :style="
        prestigeMeta.id === 'genesis'
          ? { borderColor: 'rgba(212, 175, 99, 0.55)' }
          : undefined
      "
    >
      <Crown v-if="prestigeMeta.id === 'genesis'" class="h-3 w-3 text-amber-600 dark:text-amber-300" />
      <span v-else :style="{ color: prestigeMeta.main }">✦</span>
      <span>{{ prestigeMeta.name }}</span>
    </div>

    <!-- Interactive 3D Stage -->
    <div
      class="stage-wrap relative flex h-[340px] w-full flex-1 items-center justify-center"
      :class="dragging ? 'cursor-grabbing' : 'cursor-grab'"
      title="拖动旋转视角 · 双击重置"
      @pointerdown="onPointerDown"
      @pointermove="onPointerMove"
      @pointerup="onPointerUp"
      @pointercancel="onPointerUp"
      @dblclick="resetView"
    >
      <!-- Snowy Frosted Pedestal -->
      <div
        class="pointer-events-none absolute bottom-[30px] h-[44px] w-[268px] rounded-full border border-white/70 shadow-[0_16px_34px_-10px_rgb(var(--accent-rgb)/0.35)] dark:border-white/15"
        style="
          background: radial-gradient(
            ellipse at center,
            rgba(255, 255, 255, 0.85) 0%,
            rgb(var(--accent-soft-rgb) / 0.22) 55%,
            transparent 100%
          );
          transform: rotateX(68deg);
        "
      />
      <div
        class="pointer-events-none absolute bottom-[44px] h-[16px] w-[112px] rounded-full bg-slate-900/20 blur-md dark:bg-black/45"
      />

      <!-- Exclusive Genesis Flat Celestial Star Pedestal Ring (fixed flat under feet) -->
      <div
        v-if="store.config?.accentPreset === 'genesis'"
        class="pointer-events-none absolute bottom-[50px] z-0 flex h-[230px] w-[230px] items-center justify-center"
        style="transform: translateY(50%) perspective(520px) rotateX(75deg)"
      >
        <div
          class="absolute inset-0 rounded-full opacity-45 blur-md"
          style="
            background: radial-gradient(
              circle,
              rgba(253, 224, 71, 0.34) 0%,
              rgba(167, 139, 250, 0.24) 48%,
              transparent 74%
            );
          "
        />
        <div
          class="relative h-[206px] w-[206px] rounded-full"
          style="animation: genesisSpin 16s linear infinite"
        >
          <div
            class="absolute inset-0 rounded-full"
            style="
              background: conic-gradient(
                from 0deg,
                rgba(253, 230, 138, 0.85),
                rgba(196, 181, 253, 0.8),
                rgba(103, 232, 249, 0.82),
                rgba(249, 168, 212, 0.8),
                rgba(253, 230, 138, 0.85)
              );
              -webkit-mask: radial-gradient(farthest-side, transparent calc(100% - 2.5px), #000 calc(100% - 1.5px));
              mask: radial-gradient(farthest-side, transparent calc(100% - 2.5px), #000 calc(100% - 1.5px));
            "
          />
          <div
            class="absolute inset-[14px] rounded-full border border-dashed border-amber-200/70"
          />
          <span class="absolute -top-1 left-1/2 h-2 w-2 -translate-x-1/2 rotate-45 bg-amber-100 shadow-[0_0_8px_2px_rgba(253,224,71,0.75)]" />
          <span class="absolute -bottom-1 left-1/2 h-2 w-2 -translate-x-1/2 rotate-45 bg-cyan-100 shadow-[0_0_8px_2px_rgba(103,232,249,0.75)]" />
        </div>
      </div>

      <!-- Flat Subtle Floor Aura for Row-2 Prestige Themes (opacity animation on INNER child so rotateX stays flat!) -->
      <div
        v-else-if="prestigeMeta"
        class="pointer-events-none absolute bottom-[50px] z-0 flex h-[226px] w-[226px] items-center justify-center"
        style="transform: translateY(50%) perspective(520px) rotateX(75deg)"
      >
        <div
          class="h-full w-full rounded-full"
          :style="{
            background: `radial-gradient(circle, ${prestigeMeta.glow} 0%, transparent 66%)`,
            border: `1.5px solid ${prestigeMeta.main}48`,
            animation: 'auraBreathe 4.2s ease-in-out infinite',
          }"
        />
      </div>

      <!-- Pixel-art Minecraft Christmas Tree (Left of character) -->
      <svg
        v-if="store.snowEnabled"
        viewBox="0 0 24 32"
        class="pointer-events-none absolute bottom-[48px] left-[calc(50%-156px)] h-[142px] w-[108px] drop-shadow-[0_10px_18px_rgba(15,23,42,0.22)]"
        shape-rendering="crispEdges"
      >
        <!-- Soft snow base under tree -->
        <rect x="6" y="30" width="12" height="2" fill="#e0f2fe" opacity="0.8" />
        <!-- Trunk -->
        <rect x="10" y="25" width="4" height="6" fill="#6b4423" />
        <rect x="11" y="25" width="2" height="6" fill="#7c502b" />
        <!-- Bottom tier foliage -->
        <rect x="2" y="21" width="20" height="4" fill="#14532d" />
        <rect x="3" y="19" width="18" height="3" fill="#166534" />
        <rect x="4" y="18" width="16" height="2" fill="#15803d" />
        <!-- Snow tips -->
        <rect x="2" y="21" width="3" height="1" fill="#f8fafc" />
        <rect x="19" y="21" width="3" height="1" fill="#f8fafc" />
        <rect x="8" y="22" width="2" height="1" fill="#e0f2fe" />
        <!-- Mid tier foliage -->
        <rect x="4" y="14" width="16" height="4" fill="#15803d" />
        <rect x="5" y="12" width="14" height="3" fill="#16a34a" />
        <rect x="6" y="11" width="12" height="2" fill="#15803d" />
        <rect x="4" y="14" width="3" height="1" fill="#f8fafc" />
        <rect x="17" y="14" width="3" height="1" fill="#f8fafc" />
        <rect x="12" y="15" width="2" height="1" fill="#e0f2fe" />
        <!-- Top tier foliage -->
        <rect x="7" y="8" width="10" height="3" fill="#16a34a" />
        <rect x="8" y="6" width="8" height="2" fill="#22c55e" />
        <rect x="10" y="4" width="4" height="2" fill="#16a34a" />
        <rect x="7" y="8" width="2" height="1" fill="#f8fafc" />
        <rect x="15" y="8" width="2" height="1" fill="#f8fafc" />
        <!-- Garland ribbon -->
        <rect x="6" y="20" width="2" height="1" fill="#fef08a" opacity="0.85" />
        <rect x="10" y="21" width="2" height="1" fill="#fef08a" opacity="0.85" />
        <rect x="14" y="20" width="2" height="1" fill="#fef08a" opacity="0.85" />
        <rect x="8" y="13" width="2" height="1" fill="#fef08a" opacity="0.85" />
        <rect x="13" y="14" width="2" height="1" fill="#fef08a" opacity="0.85" />
        <!-- Twinkling Ornaments -->
        <rect x="5" y="22" width="2" height="2" fill="#ef4444" class="ornament-blink-a" />
        <rect x="14" y="22" width="2" height="2" fill="#38bdf8" class="ornament-blink-b" />
        <rect x="18" y="23" width="1" height="1" fill="#facc15" class="ornament-blink-c" />
        <rect x="7" y="15" width="2" height="2" fill="#facc15" class="ornament-blink-b" />
        <rect x="15" y="16" width="2" height="2" fill="#ef4444" class="ornament-blink-a" />
        <rect x="10" y="9" width="2" height="2" fill="#38bdf8" class="ornament-blink-c" />
        <rect x="13" y="8" width="1" height="1" fill="#ef4444" class="ornament-blink-a" />
        <!-- Glowing Golden Star Topper -->
        <rect x="11" y="0" width="2" height="4" fill="#fde047" class="ornament-blink-star" />
        <rect x="10" y="1" width="4" height="2" fill="#facc15" class="ornament-blink-star" />
        <rect x="11" y="1" width="2" height="2" fill="#fef9c3" />
      </svg>

      <!-- Pixel-art Minecraft Gift Boxes (Right of character) -->
      <svg
        v-if="store.snowEnabled"
        viewBox="0 0 28 18"
        class="pointer-events-none absolute bottom-[45px] left-[calc(50%+66px)] h-[58px] w-[90px] drop-shadow-[0_8px_14px_rgba(15,23,42,0.22)]"
        shape-rendering="crispEdges"
      >
        <!-- Red large gift box -->
        <rect x="2" y="6" width="12" height="11" fill="#dc2626" />
        <rect x="1" y="4" width="14" height="3" fill="#ef4444" />
        <rect x="2" y="7" width="12" height="1" fill="#991b1b" opacity="0.5" />
        <!-- Gold ribbon -->
        <rect x="7" y="4" width="2" height="13" fill="#fde047" />
        <rect x="2" y="10" width="12" height="2" fill="#facc15" />
        <!-- Bow -->
        <rect x="5" y="2" width="2" height="2" fill="#fde047" />
        <rect x="9" y="2" width="2" height="2" fill="#fde047" />
        <rect x="7" y="3" width="2" height="1" fill="#f59e0b" />

        <!-- Icy-cyan small gift box -->
        <rect x="17" y="10" width="9" height="7" fill="#0284c7" />
        <rect x="16" y="8" width="11" height="2" fill="#38bdf8" />
        <!-- White ribbon -->
        <rect x="20.5" y="8" width="2" height="9" fill="#f8fafc" />
        <rect x="17" y="12.5" width="9" height="1.5" fill="#e0f2fe" />
        <!-- Bow -->
        <rect x="19" y="6.5" width="2" height="1.5" fill="#ffffff" />
        <rect x="22" y="6.5" width="2" height="1.5" fill="#ffffff" />
      </svg>

      <!-- Spring Festival Pixel Tangerine Tree (Left of character) -->
      <svg
        v-if="store.seasonalEffect === 'spring'"
        viewBox="0 0 26 34"
        class="pointer-events-none absolute bottom-[46px] left-[calc(50%-160px)] h-[142px] w-[108px] drop-shadow-[0_10px_18px_rgba(127,29,29,0.28)]"
        shape-rendering="crispEdges"
      >
        <rect x="7" y="26" width="12" height="7" fill="#b91c1c" />
        <rect x="6" y="24" width="14" height="2.5" fill="#fbbf24" />
        <rect x="10" y="28" width="6" height="3" fill="#fde047" opacity="0.9" />
        <rect x="11.5" y="18" width="3" height="6" fill="#78350f" />
        <rect x="4" y="11" width="18" height="8" fill="#15803d" />
        <rect x="6" y="6" width="14" height="13" fill="#16a34a" />
        <rect x="8" y="4" width="10" height="4" fill="#22c55e" />
        <rect x="6" y="13" width="2.5" height="2.5" fill="#f97316" />
        <rect x="16" y="11" width="2.5" height="2.5" fill="#fb923c" />
        <rect x="11" y="7" width="2.5" height="2.5" fill="#f97316" />
        <rect x="13" y="15" width="2.5" height="2.5" fill="#fbbf24" />
        <rect x="8" y="16" width="2.5" height="2.5" fill="#f97316" />
        <rect x="19" y="16" width="3" height="4" fill="#dc2626" />
        <rect x="19" y="17.5" width="3" height="1" fill="#fde047" />
        <rect x="3" y="15" width="3" height="4" fill="#dc2626" />
        <rect x="3" y="19" width="3" height="1" fill="#fbbf24" />
      </svg>

      <!-- Spring Festival Pixel Red Gift Box & Sparkling Firecracker Barrel (Right of character) -->
      <svg
        v-if="store.seasonalEffect === 'spring'"
        viewBox="0 0 34 26"
        class="pointer-events-none absolute bottom-[44px] left-[calc(50%+62px)] h-[70px] w-[96px] drop-shadow-[0_8px_14px_rgba(127,29,29,0.28)]"
        shape-rendering="crispEdges"
      >
        <rect x="2" y="12" width="13" height="13" fill="#b91c1c" />
        <rect x="1" y="10" width="15" height="3" fill="#dc2626" />
        <rect x="7.5" y="10" width="2" height="15" fill="#fbbf24" />
        <rect x="2" y="17" width="13" height="2" fill="#fde047" />
        <rect x="5" y="8" width="2.5" height="2" fill="#fbbf24" />
        <rect x="9.5" y="8" width="2.5" height="2" fill="#fbbf24" />
        <rect x="18" y="10" width="13" height="15" rx="1" fill="#dc2626" />
        <rect x="17" y="10" width="15" height="2.5" fill="#fbbf24" />
        <rect x="17" y="21" width="15" height="2.5" fill="#fbbf24" />
        <rect x="20" y="13" width="2" height="7" fill="#ef4444" />
        <rect x="24" y="13" width="2" height="7" fill="#b91c1c" />
        <rect x="28" y="13" width="2" height="7" fill="#ef4444" />
        <rect x="20" y="6" width="1.5" height="4" fill="#d6d3d1" />
        <rect x="24" y="5" width="1.5" height="5" fill="#d6d3d1" />
        <rect x="28" y="7" width="1.5" height="3" fill="#d6d3d1" />
        <circle class="sf-spark" cx="24.5" cy="4" r="2.6" fill="#fde047" />
        <circle class="sf-spark" cx="20.5" cy="5.5" r="2" fill="#fb923c" style="animation-delay:0.15s" />
      </svg>

      <!-- Tiny Floating Snow-Star Sparkles -->
      <div
        v-if="store.snowEnabled"
        class="pointer-events-none absolute left-[calc(50%-130px)] top-[28%] h-2 w-2 rounded-full bg-amber-200/90 blur-[0.5px] ornament-blink-b"
      />
      <div
        v-if="store.snowEnabled"
        class="pointer-events-none absolute left-[calc(50%+108px)] top-[32%] h-2 w-2 rounded-full bg-sky-200/90 blur-[0.5px] ornament-blink-a"
      />

      <!-- 3D Minecraft Rig -->
      <div
        v-if="parts"
        class="mc-scene"
        :style="{
          transform: `rotateX(${pitch}deg) rotateY(${yaw}deg) translateY(${breathe}px)`,
        }"
      >
        <!-- Head (8x8x8) -->
        <div
          class="mc-part mc-head"
          :style="{
            ...cubeStyle(8 * PX, 8 * PX, 8 * PX),
            transform: `translate(-50%, -50%) translateY(${-10 * PX}px) rotateY(${Math.sin(swing * 0.04) * 5}deg)`,
          }"
        >
          <div class="mc-face front" :style="{ backgroundImage: `url(${parts.head.front})` }" />
          <div class="mc-face back" :style="{ backgroundImage: `url(${parts.head.back})` }" />
          <div class="mc-face left" :style="{ backgroundImage: `url(${parts.head.left})` }" />
          <div class="mc-face right" :style="{ backgroundImage: `url(${parts.head.right})` }" />
          <div class="mc-face top" :style="{ backgroundImage: `url(${parts.head.top})` }" />
          <div class="mc-face bottom" :style="{ backgroundImage: `url(${parts.head.bottom})` }" />

          <!-- Hat Overlay Layer -->
          <div
            class="mc-part mc-overlay"
            :style="{
              ...cubeStyle(9 * PX, 9 * PX, 9 * PX),
              transform: 'translate(-50%, -50%)',
            }"
          >
            <div class="mc-face front" :style="{ backgroundImage: `url(${parts.hat.front})` }" />
            <div class="mc-face back" :style="{ backgroundImage: `url(${parts.hat.back})` }" />
            <div class="mc-face left" :style="{ backgroundImage: `url(${parts.hat.left})` }" />
            <div class="mc-face right" :style="{ backgroundImage: `url(${parts.hat.right})` }" />
            <div class="mc-face top" :style="{ backgroundImage: `url(${parts.hat.top})` }" />
            <div class="mc-face bottom" :style="{ backgroundImage: `url(${parts.hat.bottom})` }" />
          </div>
        </div>

        <!-- Body (8x12x4) -->
        <div
          class="mc-part"
          :style="{
            ...cubeStyle(8 * PX, 12 * PX, 4 * PX),
            transform: 'translate(-50%, -50%)',
          }"
        >
          <div class="mc-face front" :style="{ backgroundImage: `url(${parts.body.front})` }" />
          <div class="mc-face back" :style="{ backgroundImage: `url(${parts.body.back})` }" />
          <div class="mc-face left" :style="{ backgroundImage: `url(${parts.body.left})` }" />
          <div class="mc-face right" :style="{ backgroundImage: `url(${parts.body.right})` }" />
          <div class="mc-face top" :style="{ backgroundImage: `url(${parts.body.top})` }" />
          <div class="mc-face bottom" :style="{ backgroundImage: `url(${parts.body.bottom})` }" />
          <div
            v-if="parts.hasOverlay"
            class="mc-part mc-overlay"
            :style="{
              ...cubeStyle(8.5 * PX, 12.5 * PX, 4.5 * PX),
              transform: 'translate(-50%, -50%)',
            }"
          >
            <div class="mc-face front" :style="{ backgroundImage: `url(${parts.jacket.front})` }" />
            <div class="mc-face back" :style="{ backgroundImage: `url(${parts.jacket.back})` }" />
            <div class="mc-face left" :style="{ backgroundImage: `url(${parts.jacket.left})` }" />
            <div class="mc-face right" :style="{ backgroundImage: `url(${parts.jacket.right})` }" />
            <div class="mc-face top" :style="{ backgroundImage: `url(${parts.jacket.top})` }" />
            <div class="mc-face bottom" :style="{ backgroundImage: `url(${parts.jacket.bottom})` }" />
          </div>
        </div>

        <!-- Right Arm -->
        <div
          class="mc-part mc-limb"
          :style="{
            ...cubeStyle(armW * PX, 12 * PX, 4 * PX),
            transform: `translate(-50%, -50%) translateX(${-(4 + armW / 2) * PX}px) rotateX(${swing}deg) rotateZ(${pose === 'idle' ? 3 : 0}deg)`,
          }"
        >
          <div class="mc-face front" :style="{ backgroundImage: `url(${parts.rightArm.front})` }" />
          <div class="mc-face back" :style="{ backgroundImage: `url(${parts.rightArm.back})` }" />
          <div class="mc-face left" :style="{ backgroundImage: `url(${parts.rightArm.left})` }" />
          <div class="mc-face right" :style="{ backgroundImage: `url(${parts.rightArm.right})` }" />
          <div class="mc-face top" :style="{ backgroundImage: `url(${parts.rightArm.top})` }" />
          <div class="mc-face bottom" :style="{ backgroundImage: `url(${parts.rightArm.bottom})` }" />
          <div
            v-if="parts.hasOverlay"
            class="mc-part mc-overlay"
            :style="{
              ...cubeStyle((armW + 0.5) * PX, 12.5 * PX, 4.5 * PX),
              transform: 'translate(-50%, -50%)',
            }"
          >
            <div class="mc-face front" :style="{ backgroundImage: `url(${parts.rightSleeve.front})` }" />
            <div class="mc-face back" :style="{ backgroundImage: `url(${parts.rightSleeve.back})` }" />
            <div class="mc-face left" :style="{ backgroundImage: `url(${parts.rightSleeve.left})` }" />
            <div class="mc-face right" :style="{ backgroundImage: `url(${parts.rightSleeve.right})` }" />
            <div class="mc-face top" :style="{ backgroundImage: `url(${parts.rightSleeve.top})` }" />
            <div class="mc-face bottom" :style="{ backgroundImage: `url(${parts.rightSleeve.bottom})` }" />
          </div>
        </div>

        <!-- Left Arm -->
        <div
          class="mc-part mc-limb"
          :style="{
            ...cubeStyle(armW * PX, 12 * PX, 4 * PX),
            transform: `translate(-50%, -50%) translateX(${(4 + armW / 2) * PX}px) rotateX(${-swing}deg) rotateZ(${pose === 'idle' ? -3 : 0}deg)`,
          }"
        >
          <div class="mc-face front" :style="{ backgroundImage: `url(${parts.leftArm.front})` }" />
          <div class="mc-face back" :style="{ backgroundImage: `url(${parts.leftArm.back})` }" />
          <div class="mc-face left" :style="{ backgroundImage: `url(${parts.leftArm.left})` }" />
          <div class="mc-face right" :style="{ backgroundImage: `url(${parts.leftArm.right})` }" />
          <div class="mc-face top" :style="{ backgroundImage: `url(${parts.leftArm.top})` }" />
          <div class="mc-face bottom" :style="{ backgroundImage: `url(${parts.leftArm.bottom})` }" />
          <div
            v-if="parts.hasOverlay"
            class="mc-part mc-overlay"
            :style="{
              ...cubeStyle((armW + 0.5) * PX, 12.5 * PX, 4.5 * PX),
              transform: 'translate(-50%, -50%)',
            }"
          >
            <div class="mc-face front" :style="{ backgroundImage: `url(${parts.leftSleeve.front})` }" />
            <div class="mc-face back" :style="{ backgroundImage: `url(${parts.leftSleeve.back})` }" />
            <div class="mc-face left" :style="{ backgroundImage: `url(${parts.leftSleeve.left})` }" />
            <div class="mc-face right" :style="{ backgroundImage: `url(${parts.leftSleeve.right})` }" />
            <div class="mc-face top" :style="{ backgroundImage: `url(${parts.leftSleeve.top})` }" />
            <div class="mc-face bottom" :style="{ backgroundImage: `url(${parts.leftSleeve.bottom})` }" />
          </div>
        </div>

        <!-- Right Leg -->
        <div
          class="mc-part mc-limb"
          :style="{
            ...cubeStyle(4 * PX, 12 * PX, 4 * PX),
            transform: `translate(-50%, -50%) translate(${-2 * PX}px, ${12 * PX}px) rotateX(${pose === 'walk' ? -swing : 0}deg)`,
          }"
        >
          <div class="mc-face front" :style="{ backgroundImage: `url(${parts.rightLeg.front})` }" />
          <div class="mc-face back" :style="{ backgroundImage: `url(${parts.rightLeg.back})` }" />
          <div class="mc-face left" :style="{ backgroundImage: `url(${parts.rightLeg.left})` }" />
          <div class="mc-face right" :style="{ backgroundImage: `url(${parts.rightLeg.right})` }" />
          <div class="mc-face top" :style="{ backgroundImage: `url(${parts.rightLeg.top})` }" />
          <div class="mc-face bottom" :style="{ backgroundImage: `url(${parts.rightLeg.bottom})` }" />
          <div
            v-if="parts.hasOverlay"
            class="mc-part mc-overlay"
            :style="{
              ...cubeStyle(4.5 * PX, 12.5 * PX, 4.5 * PX),
              transform: 'translate(-50%, -50%)',
            }"
          >
            <div class="mc-face front" :style="{ backgroundImage: `url(${parts.rightPants.front})` }" />
            <div class="mc-face back" :style="{ backgroundImage: `url(${parts.rightPants.back})` }" />
            <div class="mc-face left" :style="{ backgroundImage: `url(${parts.rightPants.left})` }" />
            <div class="mc-face right" :style="{ backgroundImage: `url(${parts.rightPants.right})` }" />
            <div class="mc-face top" :style="{ backgroundImage: `url(${parts.rightPants.top})` }" />
            <div class="mc-face bottom" :style="{ backgroundImage: `url(${parts.rightPants.bottom})` }" />
          </div>
        </div>

        <!-- Left Leg -->
        <div
          class="mc-part mc-limb"
          :style="{
            ...cubeStyle(4 * PX, 12 * PX, 4 * PX),
            transform: `translate(-50%, -50%) translate(${2 * PX}px, ${12 * PX}px) rotateX(${pose === 'walk' ? swing : 0}deg)`,
          }"
        >
          <div class="mc-face front" :style="{ backgroundImage: `url(${parts.leftLeg.front})` }" />
          <div class="mc-face back" :style="{ backgroundImage: `url(${parts.leftLeg.back})` }" />
          <div class="mc-face left" :style="{ backgroundImage: `url(${parts.leftLeg.left})` }" />
          <div class="mc-face right" :style="{ backgroundImage: `url(${parts.leftLeg.right})` }" />
          <div class="mc-face top" :style="{ backgroundImage: `url(${parts.leftLeg.top})` }" />
          <div class="mc-face bottom" :style="{ backgroundImage: `url(${parts.leftLeg.bottom})` }" />
          <div
            v-if="parts.hasOverlay"
            class="mc-part mc-overlay"
            :style="{
              ...cubeStyle(4.5 * PX, 12.5 * PX, 4.5 * PX),
              transform: 'translate(-50%, -50%)',
            }"
          >
            <div class="mc-face front" :style="{ backgroundImage: `url(${parts.leftPants.front})` }" />
            <div class="mc-face back" :style="{ backgroundImage: `url(${parts.leftPants.back})` }" />
            <div class="mc-face left" :style="{ backgroundImage: `url(${parts.leftPants.left})` }" />
            <div class="mc-face right" :style="{ backgroundImage: `url(${parts.leftPants.right})` }" />
            <div class="mc-face top" :style="{ backgroundImage: `url(${parts.leftPants.top})` }" />
            <div class="mc-face bottom" :style="{ backgroundImage: `url(${parts.leftPants.bottom})` }" />
          </div>
        </div>
      </div>
    </div>

    <!-- Minimal Floating Glass Control Pill (fixed valid Tailwind v3 opacity) -->
    <div
      class="mb-4 flex items-center gap-2 rounded-full border border-slate-900/10 bg-white/80 px-3.5 py-1.5 text-slate-800 shadow-sm backdrop-blur-md dark:border-white/15 dark:bg-slate-900/75 dark:text-slate-100"
      :style="
        prestigeMeta?.id === 'genesis'
          ? { borderColor: 'rgba(212, 175, 99, 0.55)' }
          : undefined
      "
    >
      <span
        class="h-2 w-2 rounded-full"
        :class="prestigeMeta ? '' : 'bg-accent'"
        :style="
          prestigeMeta
            ? { background: prestigeMeta.main, boxShadow: `0 0 8px ${prestigeMeta.glow}` }
            : undefined
        "
      />
      <span class="max-w-[120px] truncate text-[12.5px] font-semibold">{{ playerName }}</span>
      <span class="text-[11px] opacity-55">{{ modeLabel }}</span>

      <div class="mx-1 h-3.5 w-px bg-slate-500/20" />

      <button
        type="button"
        title="呼吸待机"
        class="rounded-full p-1.5 transition"
        :class="pose === 'idle' ? 'bg-accent/15 text-accent' : 'opacity-60 hover:opacity-100'"
        @click="pose = 'idle'"
      >
        <Play class="h-3.5 w-3.5" />
      </button>
      <button
        type="button"
        title="行走摆动"
        class="rounded-full p-1.5 transition"
        :class="pose === 'walk' ? 'bg-accent/15 text-accent' : 'opacity-60 hover:opacity-100'"
        @click="pose = 'walk'"
      >
        <Footprints class="h-3.5 w-3.5" />
      </button>
      <button
        type="button"
        title="静止"
        class="rounded-full p-1.5 transition"
        :class="pose === 'still' ? 'bg-accent/15 text-accent' : 'opacity-60 hover:opacity-100'"
        @click="pose = 'still'"
      >
        <Pause class="h-3.5 w-3.5" />
      </button>
      <button
        type="button"
        title="重置视角"
        class="rounded-full p-1.5 opacity-60 transition hover:opacity-100"
        @click="resetView"
      >
        <RotateCcw class="h-3.5 w-3.5" />
      </button>

      <div class="mx-1 h-3.5 w-px bg-slate-500/20" />

      <button
        type="button"
        class="inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[11.5px] font-medium text-accent transition hover:bg-accent/10"
        @click="emit('change-skin')"
      >
        <Shirt class="h-3.5 w-3.5" />换肤
      </button>
    </div>
  </div>
</template>

<style scoped>
.stage-wrap {
  perspective: 950px;
}

.mc-scene {
  position: absolute;
  left: 50%;
  bottom: 185px;
  width: 0;
  height: 0;
  transform-style: preserve-3d;
}

.mc-part {
  position: absolute;
  left: 0;
  top: 0;
  transform-style: preserve-3d;
}

.mc-limb {
  transform-origin: center 16.67%;
}

.mc-head {
  transform-origin: center 100%;
}

.mc-overlay {
  left: 50%;
  top: 50%;
  pointer-events: none;
}

.mc-face {
  position: absolute;
  background-repeat: no-repeat;
  background-size: 100% 100%;
  image-rendering: pixelated;
  backface-visibility: hidden;
}

.mc-overlay > .mc-face {
  backface-visibility: visible;
}

.mc-face.front {
  width: var(--cw);
  height: var(--ch);
  transform: translateZ(calc(var(--cd) / 2));
}
.mc-face.back {
  width: var(--cw);
  height: var(--ch);
  transform: rotateY(180deg) translateZ(calc(var(--cd) / 2));
}
.mc-face.right {
  width: var(--cd);
  height: var(--ch);
  left: calc((var(--cw) - var(--cd)) / 2);
  transform: rotateY(-90deg) translateZ(calc(var(--cw) / 2));
}
.mc-face.left {
  width: var(--cd);
  height: var(--ch);
  left: calc((var(--cw) - var(--cd)) / 2);
  transform: rotateY(90deg) translateZ(calc(var(--cw) / 2));
}
.mc-face.top {
  width: var(--cw);
  height: var(--cd);
  top: calc((var(--ch) - var(--cd)) / 2);
  transform: rotateX(90deg) translateZ(calc(var(--ch) / 2));
}
.mc-face.bottom {
  width: var(--cw);
  height: var(--cd);
  top: calc((var(--ch) - var(--cd)) / 2);
  transform: rotateX(-90deg) translateZ(calc(var(--ch) / 2));
}

@keyframes ornamentPulse {
  0%, 100% { opacity: 1; }
  50% { opacity: 0.45; }
}

.ornament-blink-a {
  animation: ornamentPulse 2.2s ease-in-out infinite;
}
.ornament-blink-b {
  animation: ornamentPulse 2.8s ease-in-out 0.7s infinite;
}
.ornament-blink-c {
  animation: ornamentPulse 1.9s ease-in-out 1.2s infinite;
}
.ornament-blink-star {
  animation: ornamentPulse 2.4s ease-in-out infinite;
  filter: drop-shadow(0 0 4px rgba(253, 224, 71, 0.85));
}
</style>
