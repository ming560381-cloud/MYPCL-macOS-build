<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from 'vue';

const props = withDefaults(
  defineProps<{
    mode?: 'header' | 'ambient';
    onAccent?: boolean;
  }>(),
  {
    mode: 'ambient',
    onAccent: false,
  }
);

const canvasRef = ref<HTMLCanvasElement | null>(null);

interface Flake {
  x: number;
  y: number;
  r: number;
  vy: number;
  vx: number;
  alpha: number;
  phase: number;
  wobble: number;
}

let rafId = 0;
let width = 0;
let height = 0;
let flakes: Flake[] = [];
let ro: ResizeObserver | null = null;
let snowHeights: number[] = [];

function isDarkTheme(): boolean {
  return document.documentElement.classList.contains('dark');
}

function buildDriftProfile(w: number) {
  const step = 4;
  const count = Math.ceil(w / step) + 2;
  snowHeights = new Array(count);
  for (let i = 0; i < count; i++) {
    const x = i * step;
    // Layered organic snowbank waves matching the minimalist ridge look
    const h =
      2.6 +
      Math.sin(x * 0.014 + 0.6) * 1.4 +
      Math.sin(x * 0.039 + 2.1) * 0.9 +
      Math.sin(x * 0.087 + 1.3) * 0.55 +
      Math.cos(x * 0.17 + 0.2) * 0.3;
    snowHeights[i] = Math.max(1.2, Math.min(5.6, h));
  }
}

function initFlakes() {
  const count =
    props.mode === 'header'
      ? Math.max(26, Math.round(width / 32))
      : Math.max(46, Math.round((width * height) / 18000));
  flakes = Array.from({ length: count }, () => ({
    x: Math.random() * width,
    y: Math.random() * height,
    r:
      props.mode === 'header'
        ? 1.0 + Math.random() * 1.8
        : 1.1 + Math.random() * 2.5,
    vy:
      props.mode === 'header'
        ? 0.34 + Math.random() * 0.48
        : 0.36 + Math.random() * 0.72,
    vx: (Math.random() - 0.42) * 0.32,
    alpha:
      props.mode === 'header'
        ? 0.5 + Math.random() * 0.48
        : 0.42 + Math.random() * 0.52,
    phase: Math.random() * Math.PI * 2,
    wobble: 0.18 + Math.random() * 0.4,
  }));
}

function resize() {
  const canvas = canvasRef.value;
  if (!canvas) return;
  const parent = canvas.parentElement;
  if (!parent) return;
  const dpr = Math.min(window.devicePixelRatio || 1, 2);
  width = parent.clientWidth;
  height = parent.clientHeight;
  canvas.width = Math.max(1, Math.floor(width * dpr));
  canvas.height = Math.max(1, Math.floor(height * dpr));
  const ctx = canvas.getContext('2d');
  if (ctx) {
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  }
  if (props.mode === 'header') {
    buildDriftProfile(width);
  }
  initFlakes();
}

function draw() {
  const canvas = canvasRef.value;
  if (!canvas) return;
  const ctx = canvas.getContext('2d');
  if (!ctx) return;

  ctx.clearRect(0, 0, width, height);

  const dark = isDarkTheme();
  const brightText = dark || props.onAccent;
  const flakeRgb = brightText ? '238, 246, 255' : '255, 255, 255';
  const strokeRgb = brightText ? '220, 238, 255' : '116, 162, 224';

  // Snowflakes
  for (const f of flakes) {
    f.phase += 0.015;
    f.x += f.vx + Math.sin(f.phase) * f.wobble;
    f.y += f.vy;

    if (f.y > height + 4) {
      f.y = -4;
      f.x = Math.random() * width;
    }
    if (f.x < -6) f.x = width + 4;
    if (f.x > width + 6) f.x = -4;

    if (!brightText) {
      // Crisp cool-blue drop halo + bright snowflake core so flakes read clearly on light mode
      ctx.beginPath();
      ctx.arc(f.x, f.y, f.r + 1.1, 0, Math.PI * 2);
      ctx.fillStyle = `rgba(116, 162, 224, ${Math.min(0.45, f.alpha * 0.42)})`;
      ctx.fill();
      ctx.beginPath();
      ctx.arc(f.x, f.y, f.r * 0.9, 0, Math.PI * 2);
      ctx.fillStyle = `rgba(255, 255, 255, ${Math.min(1, f.alpha + 0.15)})`;
      ctx.fill();
    } else {
      ctx.beginPath();
      ctx.arc(f.x, f.y, f.r, 0, Math.PI * 2);
      ctx.fillStyle = `rgba(${flakeRgb}, ${Math.min(1, f.alpha + 0.1)})`;
      ctx.fill();
    }
  }

  // Organic snowdrift ridge along bottom edge of titlebar
  if (props.mode === 'header' && snowHeights.length > 1) {
    const step = 4;
    ctx.beginPath();
    ctx.moveTo(0, height);
    for (let i = 0; i < snowHeights.length; i++) {
      const x = i * step;
      const y = height - snowHeights[i] - (brightText ? 0 : 1.0);
      if (i === 0) {
        ctx.lineTo(x, y);
      } else {
        const prevX = (i - 1) * step;
        const prevY = height - snowHeights[i - 1] - (brightText ? 0 : 1.0);
        const midX = (prevX + x) * 0.5;
        const midY = (prevY + y) * 0.5;
        ctx.quadraticCurveTo(prevX, prevY, midX, midY);
      }
    }
    ctx.lineTo(width, height);
    ctx.closePath();

    const grad = ctx.createLinearGradient(0, height - 8, 0, height);
    if (dark) {
      grad.addColorStop(0, 'rgba(232, 243, 255, 0.92)');
      grad.addColorStop(1, 'rgba(198, 222, 250, 0.78)');
    } else if (props.onAccent) {
      grad.addColorStop(0, 'rgba(255, 255, 255, 0.98)');
      grad.addColorStop(1, 'rgba(230, 244, 255, 0.88)');
    } else {
      grad.addColorStop(0, 'rgba(255, 255, 255, 0.98)');
      grad.addColorStop(1, 'rgba(186, 218, 255, 0.88)');
    }
    ctx.fillStyle = grad;
    ctx.fill();

    // Subtle crisp top highlight / outline
    ctx.beginPath();
    for (let i = 0; i < snowHeights.length; i++) {
      const x = i * step;
      const y = height - snowHeights[i] - (brightText ? 0 : 1.0);
      if (i === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
    ctx.strokeStyle = `rgba(${strokeRgb}, ${brightText ? 0.5 : 0.65})`;
    ctx.lineWidth = brightText ? 0.8 : 1.1;
    ctx.stroke();
  }

  rafId = window.requestAnimationFrame(draw);
}

watch(
  () => props.mode,
  () => resize()
);

onMounted(() => {
  resize();
  const canvas = canvasRef.value;
  if (canvas?.parentElement) {
    ro = new ResizeObserver(() => resize());
    ro.observe(canvas.parentElement);
  }
  rafId = window.requestAnimationFrame(draw);
});

onBeforeUnmount(() => {
  if (rafId) window.cancelAnimationFrame(rafId);
  ro?.disconnect();
});
</script>

<template>
  <canvas
    ref="canvasRef"
    class="pointer-events-none absolute inset-0 h-full w-full"
    :class="mode === 'header' ? 'z-0' : 'z-[2]'"
  />
</template>
