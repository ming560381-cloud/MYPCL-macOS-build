<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue';
import { store } from '../store';

const props = defineProps<{
  mode: 'header' | 'ambient' | 'actors';
}>();

// ==================== Ambient Canvas (Confetti, Red Packets & Pixel Fireworks) ====================
const canvasRef = ref<HTMLCanvasElement | null>(null);
const isDark = ref(
  typeof document !== 'undefined' && document.documentElement.classList.contains('dark')
);
let themeObserver: MutationObserver | null = null;
let rafFx = 0;
let lastBurst = 0;

interface Confetti {
  x: number;
  y: number;
  r: number;
  vx: number;
  vy: number;
  color: string;
  isPacket: boolean;
  rot: number;
}
interface Spark {
  x: number;
  y: number;
  vx: number;
  vy: number;
  color: string;
  life: number;
  sz: number;
}

let flakes: Confetti[] = [];
let bursts: Spark[][] = [];

function resizeFx() {
  const cv = canvasRef.value;
  if (!cv) return;
  const dpr = Math.min(window.devicePixelRatio || 1, 2);
  const w = window.innerWidth;
  const h = window.innerHeight;
  cv.width = Math.floor(w * dpr);
  cv.height = Math.floor(h * dpr);
  cv.style.width = `${w}px`;
  cv.style.height = `${h}px`;
  const ctx = cv.getContext('2d');
  if (ctx) ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
}

function seedFlakes() {
  flakes = [];
  const w = window.innerWidth || 1020;
  const h = window.innerHeight || 620;
  for (let i = 0; i < 24; i++) {
    flakes.push({
      x: Math.random() * w,
      y: Math.random() * h,
      r: 2.1 + Math.random() * 2.4,
      vy: 0.34 + Math.random() * 0.45,
      vx: (Math.random() - 0.5) * 0.34,
      color: i % 3 === 0 ? '#fbbf24' : i % 3 === 1 ? '#ef4444' : '#fda4af',
      isPacket: i % 7 === 0,
      rot: Math.random() * Math.PI,
    });
  }
}

function boomAt(cx: number, cy: number, big = true) {
  const palette = ['#fde047', '#fb923c', '#ef4444', '#fef08a', '#f472b6'];
  const n = big ? 22 : 14;
  const parts: Spark[] = [];
  for (let i = 0; i < n; i++) {
    const ang = (i / n) * Math.PI * 2 + Math.random() * 0.18;
    const spd = (big ? 1.8 : 1.2) + Math.random() * 1.5;
    parts.push({
      x: cx,
      y: cy,
      vx: Math.cos(ang) * spd,
      vy: Math.sin(ang) * spd,
      color: palette[i % palette.length],
      life: 1,
      sz: big ? 4.5 : 3.5,
    });
  }
  bursts.push(parts);
}

function onBoomEvent(e: Event) {
  const ce = e as CustomEvent<{ x: number; y: number; big?: boolean }>;
  if (ce.detail) boomAt(ce.detail.x, ce.detail.y, ce.detail.big ?? true);
}

function drawFx(ts: number) {
  const cv = canvasRef.value;
  if (!cv) return;
  const ctx = cv.getContext('2d');
  if (!ctx) return;

  const w = window.innerWidth;
  const h = window.innerHeight;
  ctx.clearRect(0, 0, w, h);

  // Auto-pause while Minecraft is running for zero game FPS impact
  if (!store.gameRunning) {
    const dark = isDark.value;
    for (const f of flakes) {
      f.x += f.vx + Math.sin(ts / 850 + f.rot) * 0.2;
      f.y += f.vy;
      f.rot += 0.022;
      if (f.y > h + 10) {
        f.y = -12;
        f.x = Math.random() * w;
      }
      ctx.save();
      ctx.translate(f.x, f.y);
      ctx.rotate(f.rot);
      ctx.globalAlpha = dark ? 0.65 : 0.48;
      if (f.isPacket) {
        ctx.fillStyle = '#dc2626';
        ctx.fillRect(-3.5, -5, 7, 10);
        ctx.fillStyle = '#fbbf24';
        ctx.fillRect(-3.5, -1, 7, 2);
      } else {
        ctx.fillStyle = f.color;
        ctx.fillRect(-f.r, -f.r * 0.6, f.r * 2, f.r * 1.2);
      }
      ctx.restore();
    }

    if (ts - lastBurst > 3200) {
      lastBurst = ts;
      const cx =
        Math.random() < 0.5
          ? w * (0.38 + Math.random() * 0.14)
          : w * (0.80 + Math.random() * 0.14);
      boomAt(cx, 88 + Math.random() * 120, true);
    }

    for (const b of bursts) {
      for (const p of b) {
        p.x += p.vx;
        p.y += p.vy;
        p.vy += 0.032;
        p.life -= 0.02;
        if (p.life > 0) {
          ctx.globalAlpha = p.life * (dark ? 0.9 : 0.68);
          ctx.fillStyle = p.color;
          ctx.fillRect(p.x - p.sz / 2, p.y - p.sz / 2, p.sz, p.sz);
        }
      }
    }
    bursts = bursts.filter((b) => b.some((p) => p.life > 0));
    ctx.globalAlpha = 1;
  }

  rafFx = window.requestAnimationFrame(drawFx);
}

// ==================== Bottom Actors: MC Blocky Sheep + Chasing Nian Beast ====================
interface PopItem {
  id: number;
  text: string;
  color: string;
}
interface WoolDrop {
  id: number;
  dx: string;
}

const sx = ref(520);
const sdir = ref<1 | -1>(1);
const nx = ref(-140);
const ndir = ref<1 | -1>(1);
const chaseState = ref<'idle' | 'chasing' | 'fleeing'>('idle');
const sheepHovered = ref(false);
const sheepSheared = ref(false);
const sheepRunningAway = ref(false);
const sheepHopping = ref(false);
const sheepJeb = ref(false);
const sheepHeadAngle = ref(0);
const sheepPops = ref<PopItem[]>([]);
const nianPops = ref<PopItem[]>([]);
const woolDrops = ref<WoolDrop[]>([]);

let nextPopId = 1;
let rafActors = 0;
let nextChaseAt = Date.now() + 5500;
let jebUntil = 0;
let clickTimes: number[] = [];
let pauseUntil = 0;

function emitBoom(x: number, y: number) {
  window.dispatchEvent(new CustomEvent('mypcl:spring-boom', { detail: { x, y, big: true } }));
}

function pushPop(list: { value: PopItem[] }, text: string, color = '#fde047') {
  const id = nextPopId++;
  list.value.push({ id, text, color });
  window.setTimeout(() => {
    list.value = list.value.filter((item) => item.id !== id);
  }, 1050);
}

function hopSheep() {
  sheepHopping.value = false;
  window.setTimeout(() => {
    sheepHopping.value = true;
    window.setTimeout(() => {
      sheepHopping.value = false;
    }, 380);
  }, 10);
}

function startChase() {
  if (chaseState.value === 'chasing' || sheepRunningAway.value) return;
  const w = window.innerWidth || 1020;
  chaseState.value = 'chasing';
  // Always chase toward the longer side of the screen for a dramatic full runway
  ndir.value = sx.value < w * 0.5 ? 1 : -1;
  sdir.value = ndir.value;
  if (ndir.value === 1) {
    sx.value = Math.max(170, Math.min(w * 0.45, sx.value));
    nx.value = sx.value - 168;
  } else {
    sx.value = Math.min(w - 200, Math.max(w * 0.55, sx.value));
    nx.value = sx.value + 168;
  }
  pushPop(nianPops, '嗷呜！', '#fde047');
}

function scareNianAway(sourceX: number, sourceY: number) {
  emitBoom(sourceX, sourceY);
  if (chaseState.value === 'chasing') {
    chaseState.value = 'fleeing';
    // Flee STRICTLY away from the explosion point!
    ndir.value = sourceX <= nx.value + 38 ? 1 : -1;
    pushPop(nianPops, '噼里啪啦！逃跑了～', '#fef08a');
    sdir.value = nx.value > sx.value ? 1 : -1;
    hopSheep();
    pushPop(sheepPops, '♥ 谢谢你！', '#fda4af');
  } else {
    pushPop(sheepPops, '🧨 噼里啪啦！新年大吉', '#fde047');
  }
}

function endChase(schedule = true) {
  chaseState.value = 'idle';
  if (schedule) nextChaseAt = Date.now() + 11_000;
}

function onSheepClick() {
  const now = Date.now();
  clickTimes = clickTimes.filter((t) => now - t < 900);
  clickTimes.push(now);
  hopSheep();
  if (clickTimes.length >= 3) {
    clickTimes = [];
    jebUntil = now + 7000;
    sheepJeb.value = true;
    pushPop(sheepPops, '🌈 jeb_ 彩虹羊！', '#f9a8d4');
    return;
  }
  const msgs: Array<[string, string]> = [
    ['♥', '#fb7185'],
    ['🧧 新年大吉', '#fde047'],
    ['恭喜发财', '#fde047'],
    ['💰 +1 元宝', '#fcd34d'],
  ];
  const [text, color] = msgs[Math.floor(Math.random() * msgs.length)];
  pushPop(sheepPops, text, color);
}

function onSheepRightClick() {
  if (sheepSheared.value) return;
  sheepSheared.value = true;
  sheepRunningAway.value = true;
  const drops = ['-24px', '0px', '22px'].map((dx) => ({ id: nextPopId++, dx }));
  woolDrops.value = drops;
  window.setTimeout(() => {
    woolDrops.value = [];
  }, 700);
  pushPop(sheepPops, '✂ 咔嚓！剪羊毛', '#f8fafc');
}

function onSheepEnter() {
  if (chaseState.value !== 'chasing' && !sheepRunningAway.value) {
    sheepHovered.value = true;
    sheepHeadAngle.value = -8;
  }
}

function onSheepLeave() {
  sheepHovered.value = false;
  sheepHeadAngle.value = 0;
}

function onClickLeftFc() {
  scareNianAway(42, (window.innerHeight || 620) - 28);
}

function onClickRightFc() {
  scareNianAway((window.innerWidth || 1020) - 42, (window.innerHeight || 620) - 28);
}

function onClickNian() {
  scareNianAway(nx.value + 38, (window.innerHeight || 620) - 34);
}

function tickActors() {
  const now = Date.now();
  const winW = window.innerWidth || 1020;

  if (!store.gameRunning) {
    if (jebUntil > 0 && now > jebUntil) {
      jebUntil = 0;
      sheepJeb.value = false;
    }

    if (chaseState.value === 'idle' && !sheepRunningAway.value && now > nextChaseAt) {
      startChase();
    }

    if (chaseState.value === 'chasing') {
      nx.value += ndir.value * 2.55;
      sx.value += ndir.value * 2.72;
      sdir.value = ndir.value;
      // Strict invariant: Nian ALWAYS trails behind Sheep (never wraps or overtakes!)
      if (ndir.value === 1 && sx.value < nx.value + 130) sx.value = nx.value + 130;
      if (ndir.value === -1 && sx.value > nx.value - 130) sx.value = nx.value - 130;

      const finishedRight = ndir.value === 1 && nx.value > winW + 40;
      const finishedLeft = ndir.value === -1 && nx.value < -115;
      if (finishedRight || finishedLeft) {
        endChase(true);
        sdir.value = finishedRight ? -1 : 1;
        sx.value = finishedRight ? winW - 145 : 90;
      }
    } else if (chaseState.value === 'fleeing') {
      nx.value += ndir.value * 5.4;
      if (nx.value > winW + 70 || nx.value < -130) {
        endChase(true);
      }
    } else if (sheepRunningAway.value) {
      sx.value += sdir.value * 4.2;
      if (sx.value > winW + 30 || sx.value < -80) {
        sheepRunningAway.value = false;
        sheepSheared.value = false;
        sdir.value = sx.value > winW ? -1 : 1;
        sx.value = sdir.value === 1 ? -50 : winW + 10;
      }
    } else if (!sheepHovered.value && now > pauseUntil) {
      sx.value += sdir.value * 0.72;
      if (Math.random() < 0.0022) {
        pauseUntil = now + 1700;
        sheepHeadAngle.value = 22;
        window.setTimeout(() => {
          if (!sheepHovered.value) sheepHeadAngle.value = 0;
        }, 1400);
      }
      if (sx.value > winW - 132) sdir.value = -1;
      if (sx.value < 64) sdir.value = 1;
    }
  }

  rafActors = window.requestAnimationFrame(tickActors);
}

onMounted(() => {
  if (props.mode === 'ambient') {
    isDark.value = document.documentElement.classList.contains('dark');
    themeObserver = new MutationObserver(() => {
      isDark.value = document.documentElement.classList.contains('dark');
    });
    themeObserver.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ['class'],
    });
    resizeFx();
    seedFlakes();
    window.addEventListener('resize', resizeFx);
    window.addEventListener('mypcl:spring-boom', onBoomEvent);
    rafFx = window.requestAnimationFrame(drawFx);
  } else if (props.mode === 'actors') {
    sx.value = Math.max(200, Math.min(window.innerWidth - 180, window.innerWidth * 0.56));
    rafActors = window.requestAnimationFrame(tickActors);
  }
});

onBeforeUnmount(() => {
  if (rafFx) window.cancelAnimationFrame(rafFx);
  if (rafActors) window.cancelAnimationFrame(rafActors);
  themeObserver?.disconnect();
  window.removeEventListener('resize', resizeFx);
  window.removeEventListener('mypcl:spring-boom', onBoomEvent);
});
</script>

<template>
  <!-- ==================== HEADER: Lanterns, Firecracker Strings & Inverted 福 ==================== -->
  <div v-if="mode === 'header'" class="pointer-events-none absolute inset-x-0 top-0 h-[82px] overflow-visible z-20">
    <div class="absolute inset-x-0 top-0 h-[2.5px] bg-gradient-to-r from-red-600/80 via-amber-400/80 to-red-600/80" />

    <!-- Left Firecracker String -->
    <svg class="sf-lantern absolute left-[122px] top-[2px] h-[64px] w-[20px]" viewBox="0 0 22 68" style="animation-delay:0.2s">
      <line x1="11" y1="0" x2="11" y2="54" stroke="#f59e0b" stroke-width="1.5" />
      <rect x="4" y="8" width="7" height="4" rx="1" fill="#dc2626" /><rect x="11" y="12" width="7" height="4" rx="1" fill="#ef4444" />
      <rect x="4" y="17" width="7" height="4" rx="1" fill="#b91c1c" /><rect x="11" y="21" width="7" height="4" rx="1" fill="#dc2626" />
      <rect x="4" y="26" width="7" height="4" rx="1" fill="#ef4444" /><rect x="11" y="30" width="7" height="4" rx="1" fill="#b91c1c" />
      <rect x="4" y="35" width="7" height="4" rx="1" fill="#dc2626" /><rect x="11" y="39" width="7" height="4" rx="1" fill="#ef4444" />
      <rect x="4" y="44" width="7" height="4" rx="1" fill="#fbbf24" />
      <rect x="11" y="48" width="7" height="4" rx="1" fill="#dc2626" />
      <circle class="sf-spark" cx="11" cy="56" r="2.8" fill="#fde047" />
    </svg>

    <!-- Left 福 Lantern -->
    <svg class="sf-lantern absolute left-[150px] top-[2px] h-[50px] w-[26px]" viewBox="0 0 28 52" style="animation-delay:0s">
      <line x1="14" y1="0" x2="14" y2="8" stroke="#fbbf24" stroke-width="1.5" />
      <rect x="9" y="7" width="10" height="3.5" rx="1" fill="#f59e0b" />
      <rect x="4" y="10.5" width="20" height="20" rx="8" fill="#dc2626" />
      <rect x="8" y="13" width="5" height="15" rx="3" fill="#f87171" opacity="0.45" />
      <text x="14" y="24.5" text-anchor="middle" font-size="11" font-weight="900" fill="#fde047">福</text>
      <rect x="9" y="30.5" width="10" height="3.5" rx="1" fill="#f59e0b" />
      <line x1="14" y1="34" x2="14" y2="48" stroke="#fbbf24" stroke-width="1.8" />
      <circle cx="14" cy="49" r="2" fill="#fde047" />
    </svg>

    <!-- Left Inverted 福 Charm -->
    <div class="sf-lantern absolute left-[186px] top-[4px]" style="animation-delay:0.9s">
      <div class="flex h-[22px] w-[22px] rotate-45 items-center justify-center rounded-[3px] border border-amber-300 bg-red-600 shadow">
        <span class="inline-block text-[11px] font-black text-amber-200" style="transform: rotate(135deg)">福</span>
      </div>
    </div>

    <!-- Right Inverted 福 Charm -->
    <div class="sf-lantern absolute right-[190px] top-[4px]" style="animation-delay:0.6s">
      <div class="flex h-[22px] w-[22px] rotate-45 items-center justify-center rounded-[3px] border border-amber-300 bg-red-600 shadow">
        <span class="inline-block text-[11px] font-black text-amber-200" style="transform: rotate(135deg)">福</span>
      </div>
    </div>

    <!-- Right 春 Lantern -->
    <svg class="sf-lantern absolute right-[150px] top-[2px] h-[50px] w-[26px]" viewBox="0 0 28 52" style="animation-delay:0.5s">
      <line x1="14" y1="0" x2="14" y2="8" stroke="#fbbf24" stroke-width="1.5" />
      <rect x="9" y="7" width="10" height="3.5" rx="1" fill="#f59e0b" />
      <rect x="4" y="10.5" width="20" height="20" rx="8" fill="#dc2626" />
      <rect x="8" y="13" width="5" height="15" rx="3" fill="#f87171" opacity="0.45" />
      <text x="14" y="24.5" text-anchor="middle" font-size="11" font-weight="900" fill="#fde047">春</text>
      <rect x="9" y="30.5" width="10" height="3.5" rx="1" fill="#f59e0b" />
      <line x1="14" y1="34" x2="14" y2="48" stroke="#fbbf24" stroke-width="1.8" />
      <circle cx="14" cy="49" r="2" fill="#fde047" />
    </svg>

    <!-- Right Firecracker String -->
    <svg class="sf-lantern absolute right-[122px] top-[2px] h-[64px] w-[20px]" viewBox="0 0 22 68" style="animation-delay:1.1s">
      <line x1="11" y1="0" x2="11" y2="54" stroke="#f59e0b" stroke-width="1.5" />
      <rect x="11" y="8" width="7" height="4" rx="1" fill="#dc2626" /><rect x="4" y="12" width="7" height="4" rx="1" fill="#ef4444" />
      <rect x="11" y="17" width="7" height="4" rx="1" fill="#b91c1c" /><rect x="4" y="21" width="7" height="4" rx="1" fill="#dc2626" />
      <rect x="11" y="26" width="7" height="4" rx="1" fill="#ef4444" /><rect x="4" y="30" width="7" height="4" rx="1" fill="#b91c1c" />
      <rect x="11" y="35" width="7" height="4" rx="1" fill="#dc2626" /><rect x="4" y="39" width="7" height="4" rx="1" fill="#ef4444" />
      <rect x="11" y="44" width="7" height="4" rx="1" fill="#fbbf24" />
      <rect x="4" y="48" width="7" height="4" rx="1" fill="#dc2626" />
      <circle class="sf-spark" cx="11" cy="56" r="2.8" fill="#fde047" />
    </svg>
  </div>

  <!-- ==================== AMBIENT: Fireworks, Confetti & Red Packets ==================== -->
  <canvas
    v-else-if="mode === 'ambient'"
    ref="canvasRef"
    class="pointer-events-none fixed inset-0 z-[5]"
  />

  <!-- ==================== ACTORS: Corner Firecrackers + MC Sheep + Chasing Nian Beast ==================== -->
  <div v-else class="pointer-events-none fixed inset-0 z-30 overflow-hidden">
    <!-- Red-Gold Floor Ribbon -->
    <div
      class="absolute inset-x-0 bottom-0 h-[8px]"
      style="background: linear-gradient(90deg, rgba(185,28,28,0.42), rgba(251,191,36,0.34), rgba(185,28,28,0.42), rgba(251,191,36,0.34), rgba(185,28,28,0.42))"
    />

    <!-- Clickable Bottom-Left Firecracker Pile -->
    <button
      type="button"
      class="pointer-events-auto absolute bottom-[4px] left-[12px] z-40 border-0 bg-transparent p-0 transition hover:scale-110 focus:outline-none cursor-pointer"
      title="点我放鞭炮！赶跑年兽！"
      @click="onClickLeftFc"
    >
      <svg viewBox="0 0 28 24" class="h-[34px] w-[40px] drop-shadow" shape-rendering="crispEdges" style="image-rendering: pixelated">
        <rect x="4" y="10" width="5" height="12" fill="#dc2626" />
        <rect x="10" y="8" width="5" height="14" fill="#ef4444" />
        <rect x="16" y="11" width="5" height="11" fill="#b91c1c" />
        <rect x="4" y="10" width="5" height="2.5" fill="#fbbf24" />
        <rect x="10" y="8" width="5" height="2.5" fill="#fbbf24" />
        <rect x="16" y="11" width="5" height="2.5" fill="#fbbf24" />
        <rect x="12" y="4" width="1.5" height="4" fill="#d6d3d1" />
        <circle class="sf-spark" cx="12.8" cy="3.5" r="2.6" fill="#fde047" />
      </svg>
    </button>

    <!-- Clickable Bottom-Right Firecracker Pile -->
    <button
      type="button"
      class="pointer-events-auto absolute bottom-[4px] right-[12px] z-40 border-0 bg-transparent p-0 transition hover:scale-110 focus:outline-none cursor-pointer"
      title="点我放鞭炮！赶跑年兽！"
      @click="onClickRightFc"
    >
      <svg viewBox="0 0 28 24" class="h-[34px] w-[40px] drop-shadow" shape-rendering="crispEdges" style="image-rendering: pixelated">
        <rect x="6" y="11" width="5" height="11" fill="#b91c1c" />
        <rect x="12" y="8" width="5" height="14" fill="#ef4444" />
        <rect x="18" y="10" width="5" height="12" fill="#dc2626" />
        <rect x="6" y="11" width="5" height="2.5" fill="#fbbf24" />
        <rect x="12" y="8" width="5" height="2.5" fill="#fbbf24" />
        <rect x="18" y="10" width="5" height="2.5" fill="#fbbf24" />
        <rect x="14" y="4" width="1.5" height="4" fill="#d6d3d1" />
        <circle class="sf-spark" cx="14.8" cy="3.5" r="2.6" fill="#fde047" />
      </svg>
    </button>

    <!-- Faithful Minecraft Blocky Sheep -->
    <div
      class="pointer-events-auto absolute bottom-[4px]"
      :style="{ left: `${sx}px` }"
    >
      <div class="pointer-events-none absolute -top-3 left-1/2">
        <span
          v-for="p in sheepPops"
          :key="p.id"
          class="sf-pop-msg absolute whitespace-nowrap text-xs font-extrabold drop-shadow"
          :style="{ color: p.color }"
        >
          {{ p.text }}
        </span>
      </div>
      <div class="pointer-events-none absolute left-1/2 top-4">
        <div
          v-for="w in woolDrops"
          :key="w.id"
          class="sf-wool-drop absolute h-3 w-3 border border-slate-300 bg-slate-100 shadow-sm"
          :style="{ '--dx': w.dx } as any"
        />
      </div>
      <span
        v-if="chaseState === 'chasing'"
        class="pointer-events-none absolute -top-5 left-1/2 -translate-x-1/2 rounded bg-red-600 px-1.5 text-[11px] font-black text-amber-200 shadow"
      >
        !
      </span>

      <button
        type="button"
        class="relative cursor-pointer border-0 bg-transparent p-0 focus:outline-none"
        :class="[
          chaseState === 'chasing' || sheepRunningAway ? 'sf-sheep-running' : 'sf-sheep-walking',
          sheepHopping ? 'sf-sheep-hop' : '',
          sheepJeb ? 'sf-sheep-jeb' : '',
        ]"
        title="左键撸羊飘爱心/红包 · 连点3下 jeb_ 彩虹羊 · 右键剪羊毛"
        @click="onSheepClick"
        @contextmenu.prevent="onSheepRightClick"
        @mouseenter="onSheepEnter"
        @mouseleave="onSheepLeave"
      >
        <div :style="{ transform: `scaleX(${sdir})`, transition: 'transform 120ms ease' }">
          <svg viewBox="0 0 26 20" class="h-[44px] w-[58px] drop-shadow-[0_4px_8px_rgba(0,0,0,0.38)]" shape-rendering="crispEdges" style="image-rendering: pixelated">
            <rect class="sf-leg-b" x="5" y="13" width="3" height="6" fill="#d6b89e" />
            <rect class="sf-leg-b" x="5" y="17.5" width="3" height="1.5" fill="#78716c" />
            <rect class="sf-leg-a" x="14" y="13" width="3" height="6" fill="#d6b89e" />
            <rect class="sf-leg-a" x="14" y="17.5" width="3" height="1.5" fill="#78716c" />
            <rect x="4" y="6" width="14" height="8" fill="#e7b6a4" />
            <rect x="5" y="7" width="12" height="5" fill="#f0c8b8" />
            <g class="sf-wool-layer" :style="{ opacity: sheepSheared ? 0 : 1 }">
              <rect x="2" y="4" width="17" height="10" fill="#f1f5f9" />
              <rect x="3" y="3" width="15" height="2" fill="#ffffff" />
              <rect x="3" y="5" width="4" height="3" fill="#e2e8f0" />
              <rect x="9" y="6" width="4" height="3" fill="#e2e8f0" />
              <rect x="14" y="9" width="4" height="3" fill="#cbd5e1" />
              <rect x="4" y="10" width="5" height="3" fill="#e2e8f0" />
              <rect x="2" y="8" width="2" height="5" fill="#cbd5e1" />
              <!-- Red festive scarf + gold bell -->
              <rect x="16" y="10" width="4" height="2" fill="#dc2626" />
              <rect x="17" y="12" width="1.5" height="3" fill="#b91c1c" />
              <rect x="19" y="11" width="1.5" height="1.5" fill="#fbbf24" />
            </g>
            <rect class="sf-leg-a" x="4" y="13" width="3" height="6" fill="#e7cab2" />
            <rect class="sf-leg-a" x="4" y="17.5" width="3" height="1.5" fill="#57534e" />
            <rect class="sf-leg-b" x="13" y="13" width="3" height="6" fill="#e7cab2" />
            <rect class="sf-leg-b" x="13" y="17.5" width="3" height="1.5" fill="#57534e" />
            <g :style="{ transformOrigin: '18px 8px', transform: `rotate(${sheepHeadAngle}deg)`, transition: 'transform 180ms ease' }">
              <rect x="17" y="4" width="8" height="7" fill="#e7c6ad" />
              <rect x="17" y="5" width="8" height="5" fill="#ecd0ba" />
              <rect class="sf-wool-layer" :style="{ opacity: sheepSheared ? 0 : 1 }" x="16" y="3" width="8" height="2.5" fill="#f8fafc" />
              <rect x="21" y="6" width="1.5" height="1.6" fill="#ffffff" />
              <rect x="22" y="6" width="1.2" height="1.6" fill="#1e293b" />
              <rect x="22.5" y="8.5" width="2.5" height="2" fill="#d9a594" />
              <rect x="23" y="9" width="1.5" height="1" fill="#be7e6b" />
            </g>
          </svg>
        </div>
      </button>
    </div>

    <!-- Chasing Pixel Nian Beast -->
    <div
      v-if="chaseState !== 'idle'"
      class="pointer-events-auto absolute bottom-[4px]"
      :style="{ left: `${nx}px` }"
    >
      <div class="pointer-events-none absolute -top-3 left-1/2">
        <span
          v-for="p in nianPops"
          :key="p.id"
          class="sf-pop-msg absolute whitespace-nowrap text-xs font-extrabold drop-shadow"
          :style="{ color: p.color }"
        >
          {{ p.text }}
        </span>
      </div>
      <button
        type="button"
        class="sf-nian-run relative cursor-pointer border-0 bg-transparent p-0 focus:outline-none"
        title="快点我！扔鞭炮赶跑年兽！"
        @click="onClickNian"
      >
        <div :style="{ transform: `scaleX(${ndir})`, transition: 'transform 120ms ease' }">
          <svg viewBox="0 0 34 26" class="h-[54px] w-[74px] drop-shadow-[0_6px_12px_rgba(185,28,28,0.5)]" shape-rendering="crispEdges" style="image-rendering: pixelated">
            <rect x="1" y="9" width="4" height="3" fill="#b91c1c" />
            <rect x="0" y="6" width="3" height="4" fill="#fbbf24" />
            <rect x="1" y="5" width="3" height="2" fill="#fde047" />
            <rect class="sf-nleg-b" x="7" y="18" width="4" height="6" fill="#991b1b" />
            <rect class="sf-nleg-b" x="7" y="22.5" width="4" height="1.8" fill="#fbbf24" />
            <rect class="sf-nleg-a" x="17" y="18" width="4" height="6" fill="#991b1b" />
            <rect class="sf-nleg-a" x="17" y="22.5" width="4" height="1.8" fill="#fbbf24" />
            <rect x="5" y="9" width="18" height="10" fill="#dc2626" />
            <rect x="6" y="8" width="16" height="2" fill="#f59e0b" />
            <rect x="8" y="10" width="3" height="2" fill="#fbbf24" />
            <rect x="13" y="12" width="3" height="2" fill="#fbbf24" />
            <rect x="6" y="17" width="15" height="2" fill="#fde047" opacity="0.8" />
            <rect class="sf-nleg-a" x="6" y="18" width="4" height="6" fill="#b91c1c" />
            <rect class="sf-nleg-a" x="6" y="22.5" width="4" height="1.8" fill="#fde047" />
            <rect class="sf-nleg-b" x="16" y="18" width="4" height="6" fill="#b91c1c" />
            <rect class="sf-nleg-b" x="16" y="22.5" width="4" height="1.8" fill="#fde047" />
            <rect x="19" y="5" width="12" height="12" fill="#dc2626" />
            <rect x="18" y="5" width="3" height="13" fill="#fbbf24" />
            <rect x="19" y="4" width="10" height="2" fill="#fde047" />
            <rect x="22" y="1" width="2.5" height="4" fill="#fde047" />
            <rect x="24" y="0" width="2.5" height="2" fill="#fef08a" />
            <rect x="27" y="2" width="2" height="3" fill="#fbbf24" />
            <rect x="25" y="7" width="4" height="1.5" fill="#fef08a" />
            <rect x="25.5" y="8.5" width="3" height="3" fill="#ffffff" />
            <rect x="27" y="9" width="1.8" height="2.2" fill="#1e293b" />
            <rect x="28" y="11" width="5" height="5" fill="#ef4444" />
            <rect x="30" y="11" width="3" height="2" fill="#991b1b" />
            <rect x="29" y="14.5" width="4" height="1.5" fill="#7f1d1d" />
            <rect x="29.5" y="14" width="1.2" height="1.8" fill="#ffffff" />
            <rect x="31.5" y="14" width="1.2" height="1.8" fill="#ffffff" />
          </svg>
        </div>
      </button>
    </div>
  </div>
</template>
