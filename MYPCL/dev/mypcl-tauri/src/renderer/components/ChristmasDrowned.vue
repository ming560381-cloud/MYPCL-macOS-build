<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue';
import { recordDrownedBonk } from '../achievements';

// Authentic Minecraft pixel-art Christmas Drowned snowball loop (6.4s)
// Interactive: click the peeking Baby Drowned like Whack-a-Mole to drop a snowball on his head!
const CYCLE_MS = 6400;

const drownedY = ref(50);
const headTilt = ref(0);
const armRotate = ref(-10);
const showHeldSnowball = ref(false);

const ballActive = ref(false);
const ballStyle = ref<Record<string, string>>({});
const splatActive = ref(false);
const splatStyle = ref<Record<string, string>>({});

// Whack-a-Drowned bonk state
const bonkActive = ref(false);
const bonkStartMs = ref(0);
const bonkScaleX = ref(1);
const bonkScaleY = ref(1);
const bonkRotate = ref(0);
const bonkBallY = ref(-34);
const bonkBallVisible = ref(false);
const bonkBurstVisible = ref(false);
const bonkBurstScale = ref(0.4);
const bonkBurstOpacity = ref(0);
const bonkPopText = ref('');
const bonkPopY = ref(0);
const bonkPopOpacity = ref(0);

const canHit = computed(() => !bonkActive.value && drownedY.value < 34);

interface SplatParticle {
  id: number;
  x: number;
  y: number;
  size: number;
  color: string;
  opacity: number;
}
const splatParticles = ref<SplatParticle[]>([]);

const SPLAT_PIXELS = [
  { angle: 0.2, dist: 38, size: 7, color: '#ffffff' },
  { angle: 0.85, dist: 50, size: 5, color: '#dbeafe' },
  { angle: 1.5, dist: 32, size: 8, color: '#f0f9ff' },
  { angle: 2.1, dist: 46, size: 6, color: '#ffffff' },
  { angle: 2.8, dist: 40, size: 7, color: '#bae6fd' },
  { angle: 3.45, dist: 52, size: 5, color: '#ffffff' },
  { angle: 4.1, dist: 34, size: 6, color: '#e0f2fe' },
  { angle: 4.75, dist: 48, size: 8, color: '#ffffff' },
  { angle: 5.4, dist: 38, size: 5, color: '#bae6fd' },
  { angle: 5.95, dist: 44, size: 6, color: '#f0f9ff' },
];

let rafId = 0;
let startTs = 0;

function easeOutCubic(t: number): number {
  return 1 - Math.pow(1 - t, 3);
}

function easeInOutQuad(t: number): number {
  return t < 0.5 ? 2 * t * t : 1 - Math.pow(-2 * t + 2, 2) / 2;
}

function whackDrowned() {
  if (!canHit.value) return;
  bonkActive.value = true;
  bonkStartMs.value = performance.now();
  ballActive.value = false;
  splatActive.value = false;
  showHeldSnowball.value = false;

  const res = recordDrownedBonk();
  bonkPopText.value = res.counted ? `+1 ❄️ (${Math.min(10, res.count)}/10)` : '砸中啦！';
}

function step(ts: number) {
  if (!startTs) startTs = ts;

  if (bonkActive.value) {
    const elapsed = (ts - bonkStartMs.value) / 1000;
    if (elapsed < 0.16) {
      // Snowball drops fast straight onto Santa hat
      const p = elapsed / 0.16;
      bonkBallVisible.value = true;
      bonkBallY.value = -36 + p * 42;
      bonkScaleX.value = 1;
      bonkScaleY.value = 1;
      bonkRotate.value = 0;
      bonkBurstVisible.value = false;
      bonkPopOpacity.value = 0;
    } else if (elapsed < 0.52) {
      // BONK! Squash & dizzy wobble + snowflake burst + floating +1
      const p = (elapsed - 0.16) / 0.36;
      bonkBallVisible.value = false;
      bonkBurstVisible.value = true;
      bonkBurstScale.value = 0.4 + p * 1.4;
      bonkBurstOpacity.value = Math.max(0, 1 - p * 1.25);
      bonkScaleX.value = 1.22 - p * 0.22;
      bonkScaleY.value = 0.58 + p * 0.28;
      bonkRotate.value = Math.sin(p * Math.PI * 3) * 14 * (1 - p);
      bonkPopOpacity.value = Math.min(1, p * 4);
      bonkPopY.value = -10 - p * 18;
    } else if (elapsed < 0.95) {
      // Duck quickly straight down behind snowbank like Whack-a-Mole!
      const p = (elapsed - 0.52) / 0.43;
      bonkBurstVisible.value = false;
      drownedY.value = easeInOutQuad(p) * 56;
      bonkScaleX.value = 1;
      bonkScaleY.value = 0.88 + p * 0.12;
      bonkRotate.value = 0;
      bonkPopOpacity.value = Math.max(0, 1 - p * 1.2);
      bonkPopY.value = -28 - p * 12;
    } else {
      // Reset loop cleanly to hidden phase so he peeks back up after a short pause
      bonkActive.value = false;
      bonkBallVisible.value = false;
      bonkBurstVisible.value = false;
      bonkPopOpacity.value = 0;
      bonkScaleX.value = 1;
      bonkScaleY.value = 1;
      bonkRotate.value = 0;
      drownedY.value = 54;
      startTs = ts - 0; // start a fresh cycle from hidden pause
    }
    rafId = window.requestAnimationFrame(step);
    return;
  }

  const t = ((ts - startTs) % CYCLE_MS) / 1000;

  if (t < 0.8) {
    drownedY.value = 54;
    headTilt.value = 0;
    armRotate.value = -10;
    showHeldSnowball.value = false;
  } else if (t < 1.35) {
    const p = (t - 0.8) / 0.55;
    drownedY.value = 54 * (1 - easeOutCubic(p));
    headTilt.value = 0;
    armRotate.value = -10;
    showHeldSnowball.value = p > 0.5;
  } else if (t < 2.15) {
    const p = (t - 1.35) / 0.8;
    const e = easeInOutQuad(p);
    drownedY.value = 0;
    headTilt.value = -e * 6;
    armRotate.value = -10 - e * 62;
    showHeldSnowball.value = true;
  } else if (t < 2.42) {
    const p = (t - 2.15) / 0.27;
    drownedY.value = -Math.sin(p * Math.PI) * 3;
    headTilt.value = -6 + p * 12;
    armRotate.value = -72 + p * 112;
    showHeldSnowball.value = p < 0.3;
  } else if (t < 3.25) {
    const p = (t - 2.42) / 0.83;
    drownedY.value = 0;
    headTilt.value = 6 - p * 6;
    armRotate.value = 40 - p * 48;
    showHeldSnowball.value = false;
  } else if (t < 3.85) {
    const p = (t - 3.25) / 0.6;
    drownedY.value = easeInOutQuad(p) * 54;
    headTilt.value = 0;
    armRotate.value = -8;
    showHeldSnowball.value = false;
  } else {
    drownedY.value = 54;
    headTilt.value = 0;
    armRotate.value = -10;
    showHeldSnowball.value = false;
  }

  // Pixel snowball flying directly at the viewer (2.23s -> 2.9s)
  if (t >= 2.23 && t < 2.9) {
    ballActive.value = true;
    const p = (t - 2.23) / 0.67;
    const startX = 188;
    const startY = 34;
    const targetX = Math.max(380, window.innerWidth * 0.5);
    const targetY = Math.max(200, window.innerHeight * 0.44);
    const x = startX + (targetX - startX) * p;
    const y = startY + (targetY - startY) * p - Math.sin(p * Math.PI) * 55;
    const scale = 0.28 + Math.pow(p, 1.5) * 2.45;
    const opacity = p < 0.9 ? 1 : 1 - (p - 0.9) / 0.1;
    ballStyle.value = {
      transform: `translate(${x}px, ${y}px) scale(${scale})`,
      opacity: String(opacity),
    };
  } else {
    ballActive.value = false;
  }

  // Square pixel snowflake particle burst (2.86s -> 3.65s)
  if (t >= 2.86 && t < 3.65) {
    splatActive.value = true;
    const p = (t - 2.86) / 0.79;
    const targetX = Math.max(380, window.innerWidth * 0.5);
    const targetY = Math.max(200, window.innerHeight * 0.44);
    const spread = Math.pow(p, 0.55);
    const fade = 1 - Math.pow(p, 1.3);
    splatStyle.value = {
      transform: `translate(${targetX}px, ${targetY}px)`,
      opacity: String(Math.max(0, fade)),
    };
    splatParticles.value = SPLAT_PIXELS.map((cfg, idx) => ({
      id: idx,
      x: Math.cos(cfg.angle) * cfg.dist * spread * 1.9,
      y: Math.sin(cfg.angle) * cfg.dist * spread * 1.65 + p * 32,
      size: cfg.size,
      color: cfg.color,
      opacity: Math.max(0, fade),
    }));
  } else {
    splatActive.value = false;
  }

  rafId = window.requestAnimationFrame(step);
}

onMounted(() => {
  rafId = window.requestAnimationFrame(step);
});

onBeforeUnmount(() => {
  if (rafId) window.cancelAnimationFrame(rafId);
});
</script>

<template>
  <div class="pointer-events-none fixed inset-0 z-40 overflow-hidden">
    <!-- Clip box sitting right behind the 54px titlebar snowdrift ridge -->
    <div class="absolute left-[146px] top-[0px] h-[51px] w-[84px] overflow-hidden">
      <button
        type="button"
        class="relative flex h-full w-full items-end justify-center bg-transparent border-0 p-0 will-change-transform no-drag focus:outline-none"
        :class="canHit ? 'pointer-events-auto cursor-pointer' : 'pointer-events-none'"
        :title="canHit ? '点击砸他一雪球！' : ''"
        :style="{
          transform: `translateY(${drownedY}px) scale(${bonkScaleX}, ${bonkScaleY}) rotate(${bonkRotate}deg)`,
          transformOrigin: 'center bottom',
        }"
        @click="whackDrowned"
      >
        <!-- Faithful Minecraft Java Baby Drowned (big head, tiny body) + Santa Hat -->
        <svg
          viewBox="2 0.5 14 19.5"
          class="h-[51px] w-[54px] overflow-visible"
          shape-rendering="crispEdges"
          style="image-rendering: pixelated"
        >
          <rect x="6" y="16" width="4" height="4" fill="#3a5e56" />
          <rect x="6" y="16" width="2" height="2" fill="#4f786d" />
          <rect x="8" y="17" width="2" height="2" fill="#2c4842" />
          <rect x="7" y="16" width="2" height="1" fill="#6b8f83" />
          <rect x="4" y="16.5" width="2" height="2.5" fill="#4d7a6f" />
          <rect x="4" y="18" width="2" height="1" fill="#32524a" />

          <g :style="{ transform: `rotate(${headTilt}deg)`, transformOrigin: '8px 16px' }">
            <rect x="4" y="8" width="8" height="8" fill="#517e73" />
            <rect x="4" y="8" width="2" height="1" fill="#3c5e56" />
            <rect x="6" y="8" width="2" height="1" fill="#487067" />
            <rect x="8" y="8" width="2" height="1" fill="#324e48" />
            <rect x="10" y="8" width="2" height="1" fill="#3f655c" />
            <rect x="4" y="9" width="1" height="2" fill="#2d4741" />
            <rect x="5" y="9" width="2" height="1" fill="#5a8f82" />
            <rect x="8" y="9" width="1" height="1" fill="#36574f" />
            <rect x="11" y="9" width="1" height="3" fill="#2e4a44" />
            <rect x="4" y="11" width="1" height="1" fill="#476e65" />
            <rect x="7" y="10" width="2" height="2" fill="#4a756b" />
            <rect x="9" y="11" width="2" height="1" fill="#395b53" />
            <rect x="4" y="10" width="1" height="1" fill="#233b36" />
            <rect x="11" y="10" width="1" height="1" fill="#233b36" />
            <rect x="5" y="12" width="2" height="1" fill="#8ff7e3" />
            <rect x="5" y="12" width="1" height="1" fill="#c7fff4" />
            <rect x="9" y="12" width="2" height="1" fill="#8ff7e3" />
            <rect x="10" y="12" width="1" height="1" fill="#c7fff4" />
            <rect x="7" y="13" width="2" height="1" fill="#2d4f47" />
            <rect x="5" y="13" width="1" height="1" fill="#3c6259" />
            <rect x="10" y="13" width="1" height="1" fill="#3a5e56" />
            <rect x="4" y="14" width="2" height="2" fill="#3b6359" />
            <rect x="6" y="14" width="4" height="1" fill="#25423c" />
            <rect x="6" y="15" width="1" height="1" fill="#49756a" />
            <rect x="7" y="15" width="2" height="1" fill="#32524a" />
            <rect x="9" y="15" width="3" height="1" fill="#456d63" />

            <!-- Santa Hat -->
            <rect x="3" y="6" width="10" height="2" fill="#f8fafc" />
            <rect x="3" y="7" width="10" height="1" fill="#dbeafe" />
            <rect x="4" y="6" width="8" height="1" fill="#ffffff" />
            <rect x="4" y="4" width="7" height="2" fill="#dc2626" />
            <rect x="5" y="4" width="2" height="1" fill="#ef4444" />
            <rect x="5" y="2" width="5" height="2" fill="#dc2626" />
            <rect x="6" y="2" width="2" height="1" fill="#ef4444" />
            <rect x="7" y="1" width="5" height="1" fill="#b91c1c" />
            <rect x="10" y="2" width="3" height="2" fill="#b91c1c" />
            <rect x="12" y="3" width="2" height="2" fill="#991b1b" />
            <rect x="12" y="4.5" width="2.2" height="2.2" fill="#ffffff" />
            <rect x="12" y="5.7" width="2.2" height="1" fill="#dbeafe" />
          </g>

          <g :style="{ transform: `rotate(${armRotate}deg)`, transformOrigin: '10.5px 17px' }">
            <rect x="10" y="14" width="2" height="4" fill="#4d7a6f" />
            <rect x="10" y="14" width="2" height="1" fill="#3a5e56" />
            <rect x="10" y="17" width="2" height="1" fill="#32524a" />
            <g v-if="showHeldSnowball">
              <rect x="9.5" y="10" width="4" height="4" fill="#d9ecff" />
              <rect x="10" y="9.5" width="3" height="5" fill="#f0f9ff" />
              <rect x="9" y="10.5" width="5" height="3" fill="#ffffff" />
              <rect x="10" y="10.5" width="2" height="2" fill="#ffffff" />
              <rect x="12" y="12.5" width="1" height="1" fill="#bae6fd" />
            </g>
          </g>
        </svg>
      </button>
    </div>

    <!-- Whack-a-Drowned dropping snowball onto his head -->
    <div
      v-if="bonkBallVisible"
      class="absolute left-[176px] top-[0px] h-7 w-7 will-change-transform"
      :style="{ transform: `translateY(${bonkBallY}px)` }"
    >
      <svg viewBox="0 0 12 12" class="h-full w-full drop-shadow-[0_0_8px_rgba(186,230,253,0.9)]" shape-rendering="crispEdges">
        <rect x="3" y="1" width="6" height="1" fill="#9cc9e8" />
        <rect x="2" y="2" width="8" height="1" fill="#d8effd" />
        <rect x="1" y="3" width="10" height="6" fill="#d8effd" />
        <rect x="2" y="3" width="8" height="6" fill="#ffffff" />
        <rect x="2" y="9" width="8" height="1" fill="#bddff5" />
        <rect x="3" y="10" width="6" height="1" fill="#93c5e6" />
      </svg>
    </div>

    <!-- Whack-a-Drowned head snowflake burst -->
    <div
      v-if="bonkBurstVisible"
      class="absolute left-[168px] top-[4px] h-10 w-12"
      :style="{ transform: `scale(${bonkBurstScale})`, opacity: bonkBurstOpacity }"
    >
      <span class="absolute left-0 top-1 h-2 w-2 bg-white shadow" />
      <span class="absolute right-0 top-0 h-2.5 w-2.5 bg-sky-100 shadow" />
      <span class="absolute left-4 top-0 h-2 w-2 bg-sky-200" />
      <span class="absolute left-1 bottom-1 h-2 w-2 bg-white" />
      <span class="absolute right-2 bottom-0 h-2 w-2 bg-sky-100" />
    </div>

    <!-- Floating +1 pop above the snowbank -->
    <div
      v-if="bonkPopOpacity > 0.02"
      class="absolute left-[146px] top-[46px] w-[96px] text-center text-[11px] font-bold text-sky-500 drop-shadow-[0_1px_2px_rgba(255,255,255,0.9)] dark:text-sky-300"
      :style="{ transform: `translateY(${bonkPopY}px)`, opacity: bonkPopOpacity }"
    >
      {{ bonkPopText }}
    </div>

    <!-- Official Minecraft-style 16x16 Snowball flying toward viewer -->
    <div
      v-if="ballActive"
      class="absolute left-0 top-0 -ml-5 -mt-5 h-10 w-10 will-change-transform"
      :style="ballStyle"
    >
      <svg
        viewBox="0 0 12 12"
        class="h-full w-full drop-shadow-[0_0_12px_rgba(186,230,253,0.85)]"
        shape-rendering="crispEdges"
      >
        <rect x="3" y="1" width="6" height="1" fill="#9cc9e8" />
        <rect x="2" y="2" width="8" height="1" fill="#d8effd" />
        <rect x="1" y="3" width="10" height="6" fill="#d8effd" />
        <rect x="2" y="3" width="8" height="6" fill="#ffffff" />
        <rect x="3" y="2" width="4" height="2" fill="#ffffff" />
        <rect x="2" y="9" width="8" height="1" fill="#bddff5" />
        <rect x="3" y="10" width="6" height="1" fill="#93c5e6" />
        <rect x="7" y="7" width="2" height="2" fill="#cfe9fa" />
        <rect x="4" y="8" width="2" height="1" fill="#e0f2fe" />
      </svg>
    </div>

    <!-- Square Minecraft particle burst -->
    <div v-if="splatActive" class="absolute left-0 top-0" :style="splatStyle">
      <div
        v-for="p in splatParticles"
        :key="p.id"
        class="absolute"
        :style="{
          width: `${p.size}px`,
          height: `${p.size}px`,
          background: p.color,
          transform: `translate(${p.x - p.size / 2}px, ${p.y - p.size / 2}px)`,
          opacity: p.opacity,
        }"
      />
    </div>
  </div>
</template>
