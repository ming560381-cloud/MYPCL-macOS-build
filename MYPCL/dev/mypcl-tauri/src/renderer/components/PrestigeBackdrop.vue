<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { getPrestigeMeta } from '../achievements';
import { store } from '../store';

const canvasRef = ref<HTMLCanvasElement | null>(null);
const cursorX = ref(55);
const cursorY = ref(45);
const cursorActive = ref(false);
const wipeKey = ref(0);
const wipeGrad = ref('');
const wipeVisible = ref(false);

const meta = computed(() => getPrestigeMeta(store.config?.accentPreset));
const isDark = ref(document.documentElement.classList.contains('dark'));

let themeObserver: MutationObserver | null = null;
let rafId = 0;
let wipeTimer: number | null = null;
let width = 0;
let height = 0;

interface FxParticle {
  x: number;
  y: number;
  r: number;
  vx: number;
  vy: number;
  alpha: number;
  phase: number;
  glyph: string;
}

const RUNES = ['ᔑ', 'ᒲ', 'ᒷ', '∷', 'ᑑ', '⎓', 'ℸ', '⟊', '✦', '✧'];
let particles: FxParticle[] = [];

function seedParticles(id?: string) {
  particles = [];
  if (!id || !width || !height) return;
  const count =
    id === 'corona' ? 44 : id === 'abyss' ? 30 : id === 'gold' ? 34 : id === 'enchant' ? 28 : 38;
  for (let i = 0; i < count; i++) {
    const rises = id === 'corona' || id === 'abyss' || id === 'gold' || id === 'enchant';
    particles.push({
      x: Math.random() * width,
      y: Math.random() * height,
      r: id === 'abyss' ? 2 + Math.random() * 5.8 : 1.1 + Math.random() * 2.5,
      vx: (Math.random() - 0.5) * 0.28,
      vy: rises ? -(0.22 + Math.random() * 0.58) : 0.05 + Math.random() * 0.2,
      alpha: 0.25 + Math.random() * 0.65,
      phase: Math.random() * Math.PI * 2,
      glyph: RUNES[i % RUNES.length],
    });
  }
}

function resizeCanvas() {
  const cv = canvasRef.value;
  if (!cv) return;
  const dpr = Math.min(window.devicePixelRatio || 1, 2);
  width = window.innerWidth;
  height = window.innerHeight;
  cv.width = Math.floor(width * dpr);
  cv.height = Math.floor(height * dpr);
  cv.style.width = `${width}px`;
  cv.style.height = `${height}px`;
  const ctx = cv.getContext('2d');
  if (ctx) ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  seedParticles(meta.value?.id);
}

function drawFrame(ts: number) {
  const cv = canvasRef.value;
  const active = meta.value;
  if (!cv || !active || store.gameRunning) {
    if (cv) {
      const ctx = cv.getContext('2d');
      ctx?.clearRect(0, 0, width, height);
    }
    rafId = window.requestAnimationFrame(drawFrame);
    return;
  }

  const ctx = cv.getContext('2d');
  if (!ctx) return;
  const t = ts / 1000;
  const dark = isDark.value;
  ctx.clearRect(0, 0, width, height);

  for (const p of particles) {
    p.x += p.vx + Math.sin(t * 0.9 + p.phase) * 0.14;
    p.y += p.vy;
    if (p.y < -16) {
      p.y = height + 16;
      p.x = Math.random() * width;
    }
    if (p.y > height + 16) {
      p.y = -16;
      p.x = Math.random() * width;
    }
    if (p.x < -16) p.x = width + 16;
    if (p.x > width + 16) p.x = -16;

    const pulse = 0.52 + 0.48 * Math.sin(t * 2.1 + p.phase);
    const a = p.alpha * pulse * (dark ? 0.95 : 0.62);

    if (active.id === 'corona') {
      ctx.fillStyle = `rgba(253, ${Math.floor(130 + 95 * pulse)}, 68, ${a})`;
      ctx.beginPath();
      ctx.arc(p.x, p.y, p.r, 0, Math.PI * 2);
      ctx.fill();
    } else if (active.id === 'abyss') {
      ctx.strokeStyle = dark
        ? `rgba(103, 232, 249, ${a * 0.85})`
        : `rgba(8, 145, 178, ${a * 0.68})`;
      ctx.fillStyle = dark
        ? `rgba(45, 212, 191, ${a * 0.18})`
        : `rgba(45, 212, 191, ${a * 0.14})`;
      ctx.lineWidth = 1.1;
      ctx.beginPath();
      ctx.arc(p.x, p.y, p.r, 0, Math.PI * 2);
      ctx.fill();
      ctx.stroke();
    } else if (active.id === 'enchant') {
      ctx.font = `700 ${Math.round(11 + p.r * 2.4)}px monospace`;
      ctx.fillStyle = dark
        ? `rgba(232, 121, 249, ${a * 0.88})`
        : `rgba(126, 34, 206, ${a * 0.56})`;
      ctx.fillText(p.glyph, p.x, p.y);
    } else if (active.id === 'gold') {
      ctx.fillStyle = dark
        ? `rgba(253, 230, 138, ${a * 0.9})`
        : `rgba(180, 130, 32, ${a * 0.55})`;
      ctx.fillRect(p.x, p.y, p.r, p.r);
    } else if (active.id === 'diamond') {
      ctx.save();
      ctx.translate(p.x, p.y);
      ctx.rotate(t * 0.55 + p.phase);
      ctx.fillStyle = dark
        ? `rgba(186, 230, 253, ${a * 0.9})`
        : `rgba(14, 165, 233, ${a * 0.5})`;
      ctx.fillRect(-p.r, -p.r, p.r * 2, p.r * 2);
      ctx.restore();
    } else if (active.id === 'genesis') {
      const hue = (t * 36 + p.phase * 90) % 360;
      ctx.fillStyle = dark
        ? `hsla(${hue}, 95%, 80%, ${a * 0.92})`
        : `hsla(${hue}, 82%, 58%, ${a * 0.62})`;
      ctx.beginPath();
      ctx.arc(p.x, p.y, p.r * 0.95, 0, Math.PI * 2);
      ctx.fill();
    } else {
      ctx.fillStyle = dark
        ? `rgba(255, 255, 255, ${a * 0.88})`
        : `rgba(139, 92, 246, ${a * 0.45})`;
      ctx.beginPath();
      ctx.arc(p.x, p.y, p.r * 0.85, 0, Math.PI * 2);
      ctx.fill();
    }
  }

  rafId = window.requestAnimationFrame(drawFrame);
}

function onPointerMove(e: MouseEvent) {
  if (!meta.value) return;
  cursorActive.value = true;
  cursorX.value = (e.clientX / Math.max(1, window.innerWidth)) * 100;
  cursorY.value = (e.clientY / Math.max(1, window.innerHeight)) * 100;
}

function onPointerLeave() {
  cursorActive.value = false;
}

const cursorGlintStyle = computed(() => {
  const m = meta.value;
  if (!m || !cursorActive.value) return { opacity: '0' };
  const strong = m.id === 'holo' || m.id === 'genesis';
  return {
    opacity: isDark.value ? (strong ? '0.9' : '0.68') : strong ? '0.65' : '0.45',
    background: strong
      ? `radial-gradient(circle 320px at ${cursorX.value}% ${cursorY.value}%, rgba(255,255,255,0.22), rgba(167,139,250,0.12) 44%, transparent 74%)`
      : `radial-gradient(circle 280px at ${cursorX.value}% ${cursorY.value}%, ${m.glow.replace(/0\.\d+\)$/, '0.19)')}, transparent 72%)`,
  };
});

watch(
  () => store.config?.accentPreset,
  (next, prev) => {
    const nextMeta = getPrestigeMeta(next);
    seedParticles(nextMeta?.id);
    if (prev && next !== prev && nextMeta) {
      wipeGrad.value = nextMeta.grad;
      wipeKey.value += 1;
      wipeVisible.value = true;
      if (wipeTimer !== null) window.clearTimeout(wipeTimer);
      wipeTimer = window.setTimeout(() => {
        wipeVisible.value = false;
      }, 620);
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
  resizeCanvas();
  window.addEventListener('resize', resizeCanvas);
  window.addEventListener('mousemove', onPointerMove);
  window.addEventListener('mouseleave', onPointerLeave);
  rafId = window.requestAnimationFrame(drawFrame);
});

onBeforeUnmount(() => {
  if (rafId) window.cancelAnimationFrame(rafId);
  if (wipeTimer !== null) window.clearTimeout(wipeTimer);
  themeObserver?.disconnect();
  window.removeEventListener('resize', resizeCanvas);
  window.removeEventListener('mousemove', onPointerMove);
  window.removeEventListener('mouseleave', onPointerLeave);
});
</script>

<template>
  <div class="pointer-events-none fixed inset-0 z-0 overflow-hidden">
    <template v-if="meta">
      <!-- ==================== CORONA: Total Solar Eclipse Black Sun ==================== -->
      <div
        v-if="meta.id === 'corona'"
        class="absolute inset-0 transition-opacity duration-500"
        :class="isDark ? 'opacity-100' : 'opacity-65'"
      >
        <div
          class="absolute right-[10%] top-1/2 h-[390px] w-[390px] -translate-y-1/2"
        >
          <div
            class="absolute -inset-16 rounded-full"
            style="
              background: radial-gradient(
                circle,
                rgba(249, 115, 22, 0.5) 0%,
                rgba(225, 29, 72, 0.24) 44%,
                transparent 72%
              );
              animation: auraBreathe 4.6s ease-in-out infinite;
            "
          />
          <div
            class="absolute inset-0 rounded-full blur-[3px]"
            style="
              background: conic-gradient(
                from 0deg,
                #fde047,
                #f97316,
                #e11d48,
                #fb923c,
                #fde047
              );
              animation: spinSlow 20s linear infinite;
            "
          />
          <div
            class="absolute inset-[9px] rounded-full"
            :style="{
              background: isDark ? '#120608' : '#3a1417',
              boxShadow: '0 0 46px rgba(251,146,60,0.62) inset',
            }"
          />
        </div>
      </div>

      <!-- ==================== ABYSS: Underwater Caustics + Jellyfish ==================== -->
      <div
        v-else-if="meta.id === 'abyss'"
        class="absolute inset-0 transition-opacity duration-500"
        :class="isDark ? 'opacity-100' : 'opacity-72'"
      >
        <div
          class="absolute left-[34%] -top-[22%] h-[145%] w-[135px]"
          style="
            background: linear-gradient(180deg, rgba(103, 232, 249, 0.28), transparent 76%);
            animation: raySway 7.5s ease-in-out infinite;
          "
        />
        <div
          class="absolute left-[56%] -top-[22%] h-[145%] w-[180px]"
          style="
            background: linear-gradient(180deg, rgba(45, 212, 191, 0.22), transparent 74%);
            animation: raySway 9.2s ease-in-out 1.4s infinite;
          "
        />
        <div
          class="absolute left-[78%] -top-[22%] h-[145%] w-[100px]"
          style="
            background: linear-gradient(180deg, rgba(129, 140, 248, 0.22), transparent 72%);
            animation: raySway 8.4s ease-in-out 2.2s infinite;
          "
        />
        <!-- Drifting Bioluminescent Jellyfish Silhouettes -->
        <svg
          viewBox="0 0 60 80"
          class="absolute right-[6%] top-[16%] w-[68px]"
          :class="isDark ? 'opacity-42' : 'opacity-30'"
          style="animation: floatGentle 5.4s ease-in-out infinite"
        >
          <path d="M10 34 C10 10 50 10 50 34 Z" :fill="isDark ? '#2dd4bf' : '#0891b2'" />
          <path
            d="M18 34 Q14 54 20 72 M26 34 Q28 56 24 76 M34 34 Q38 52 34 74 M42 34 Q48 54 40 70"
            :stroke="isDark ? '#67e8f9' : '#0284c7'"
            stroke-width="2"
            fill="none"
            stroke-linecap="round"
          />
        </svg>
        <svg
          viewBox="0 0 60 80"
          class="absolute left-[38%] top-[32%] w-[44px]"
          :class="isDark ? 'opacity-30' : 'opacity-22'"
          style="animation: floatGentle 6.8s ease-in-out 1s infinite"
        >
          <path d="M10 34 C10 10 50 10 50 34 Z" fill="#818cf8" />
          <path
            d="M20 34 Q18 52 22 68 M30 34 Q32 54 28 70 M40 34 Q44 50 38 66"
            stroke="#a5b4fc"
            stroke-width="2"
            fill="none"
            stroke-linecap="round"
          />
        </svg>
        <div
          class="absolute inset-x-0 bottom-0 h-20"
          :style="{
            background: isDark
              ? 'linear-gradient(0deg, rgba(4,12,26,0.6), transparent)'
              : 'linear-gradient(0deg, rgba(14,116,144,0.12), transparent)',
          }"
        />
      </div>

      <!-- ==================== ENCHANT: Altar Beam & Arcane Rings ==================== -->
      <div
        v-else-if="meta.id === 'enchant'"
        class="absolute inset-0 transition-opacity duration-500"
        :class="isDark ? 'opacity-100' : 'opacity-72'"
      >
        <div
          class="absolute bottom-0 left-[54%] h-full w-[300px] blur-md"
          style="
            background: linear-gradient(
              0deg,
              rgba(168, 85, 247, 0.34),
              rgba(232, 121, 249, 0.14) 44%,
              transparent 84%
            );
          "
        />
        <div
          class="absolute left-[68%] top-1/2 h-[390px] w-[390px] -translate-x-1/2 -translate-y-1/2 rounded-full border border-dashed"
          :class="isDark ? 'border-fuchsia-300/35' : 'border-purple-500/25'"
          style="animation: spinSlow 28s linear infinite"
        />
        <div
          class="absolute left-[68%] top-1/2 h-[300px] w-[300px] -translate-x-1/2 -translate-y-1/2 rounded-full border"
          :class="isDark ? 'border-purple-400/28' : 'border-purple-500/20'"
          style="animation: spinRev 22s linear infinite"
        />
      </div>

      <!-- ==================== GOLD: Luxury Brushed Black Card ==================== -->
      <div
        v-else-if="meta.id === 'gold'"
        class="brushed-metal absolute inset-0 transition-opacity duration-500"
        :class="isDark ? 'opacity-100' : 'opacity-65'"
      >
        <div
          class="absolute -right-20 -top-24 h-[520px] w-[520px] rounded-full border"
          :class="isDark ? 'border-amber-200/18' : 'border-amber-600/18'"
        />
        <div
          class="absolute right-0 -top-6 h-[360px] w-[360px] rounded-full border"
          :class="isDark ? 'border-amber-300/22' : 'border-amber-600/20'"
        />
        <div
          class="absolute -top-[10%] left-[52%] h-[130%] w-[160px]"
          style="
            background: linear-gradient(180deg, rgba(253, 230, 138, 0.16), transparent 68%);
            transform: skewX(-18deg);
          "
        />
      </div>

      <!-- ==================== DIAMOND: Arctic Aurora & Faceted Crystals ==================== -->
      <div
        v-else-if="meta.id === 'diamond'"
        class="absolute inset-0 transition-opacity duration-500"
        :class="isDark ? 'opacity-100' : 'opacity-78'"
      >
        <div
          class="absolute -inset-[20%] blur-2xl"
          style="
            background: linear-gradient(
              115deg,
              transparent 20%,
              rgba(56, 189, 248, 0.18) 42%,
              rgba(129, 140, 248, 0.18) 56%,
              transparent 74%
            );
            animation: raySway 9.5s ease-in-out infinite;
          "
        />
        <svg
          viewBox="0 0 120 120"
          class="absolute right-[6%] top-[18%] w-[124px]"
          :class="isDark ? 'opacity-36' : 'opacity-28'"
          style="animation: floatGentle 5.8s ease-in-out infinite"
        >
          <polygon
            points="60,8 106,40 88,108 32,108 14,40"
            fill="rgba(186,230,253,0.22)"
            stroke="#7dd3fc"
            stroke-width="1.5"
          />
          <line x1="60" y1="8" x2="60" y2="108" stroke="rgba(255,255,255,0.42)" stroke-width="1" />
          <line x1="14" y1="40" x2="106" y2="40" stroke="rgba(255,255,255,0.42)" stroke-width="1" />
        </svg>
        <svg
          viewBox="0 0 120 120"
          class="absolute left-[38%] top-[24%] w-[74px]"
          :class="isDark ? 'opacity-26' : 'opacity-22'"
          style="animation: floatGentle 7.2s ease-in-out 1.2s infinite"
        >
          <polygon
            points="60,10 100,60 60,110 20,60"
            fill="rgba(129,140,248,0.20)"
            stroke="#bae6fd"
            stroke-width="1.5"
          />
        </svg>
      </div>

      <!-- ==================== HOLO: Full-Canvas Pokemon Foil Surface ==================== -->
      <div v-else-if="meta.id === 'holo'" class="absolute inset-0">
        <div
          class="prism-mesh absolute inset-0"
          :class="isDark ? 'opacity-60' : 'opacity-45'"
        />
        <div
          class="foil-flow absolute inset-0"
          style="
            background: linear-gradient(
              125deg,
              rgba(34, 211, 238, 0.14),
              rgba(167, 139, 250, 0.16),
              rgba(244, 114, 182, 0.14),
              rgba(253, 224, 71, 0.11),
              rgba(52, 211, 153, 0.13)
            );
          "
        />
      </div>

      <!-- ==================== GENESIS: Celestial Nebula + Orbits + Shooting Stars ==================== -->
      <div
        v-else-if="meta.id === 'genesis'"
        class="absolute inset-0 transition-opacity duration-500"
        :class="isDark ? 'opacity-100' : 'opacity-72'"
      >
        <div
          class="absolute left-[68%] top-[48%] h-[440px] w-[440px] -translate-x-1/2 -translate-y-1/2 rounded-full border"
          :class="isDark ? 'border-amber-200/24' : 'border-amber-500/22'"
          style="animation: spinSlow 36s linear infinite"
        />
        <div
          class="absolute left-[68%] top-[48%] h-[330px] w-[330px] -translate-x-1/2 -translate-y-1/2 rounded-full border border-dashed"
          :class="isDark ? 'border-violet-200/34' : 'border-violet-500/26'"
          style="animation: spinRev 24s linear infinite"
        />
        <!-- Shooting Stars -->
        <div
          class="absolute left-[42%] top-[18%] h-[2px] w-[150px] rounded-full"
          style="
            background: linear-gradient(90deg, transparent, #fef08a, #ffffff);
            box-shadow: 0 0 12px #fde047;
            animation: shootStar 5.8s ease-in-out infinite;
          "
        />
        <div
          class="absolute left-[58%] top-[12%] h-[2px] w-[115px] rounded-full"
          style="
            background: linear-gradient(90deg, transparent, #67e8f9, #ffffff);
            box-shadow: 0 0 10px #67e8f9;
            animation: shootStar 7.4s ease-in-out 2.8s infinite;
          "
        />
      </div>

      <!-- Ambient Particle Canvas (paused while Minecraft is running!) -->
      <canvas ref="canvasRef" class="absolute inset-0 h-full w-full" />

      <!-- Interactive Cursor Holographic Glint -->
      <div
        class="absolute inset-0 transition-opacity duration-200"
        style="mix-blend-mode: screen"
        :style="cursorGlintStyle"
      />
    </template>

    <!-- Full-Screen Prism Wipe Transition on Theme Switch -->
    <div
      v-if="wipeVisible"
      :key="wipeKey"
      class="fixed -inset-y-16 left-0 z-50 w-[68%] blur-2xl"
      :style="{
        backgroundImage: wipeGrad,
        animation: 'wipeAcross 0.6s cubic-bezier(0.22, 1, 0.36, 1) forwards',
      }"
    />
  </div>
</template>
