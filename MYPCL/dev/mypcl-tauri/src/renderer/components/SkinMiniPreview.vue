<script setup lang="ts">
import { onMounted, ref, watch } from 'vue';

const props = withDefaults(
  defineProps<{
    src: string;
    slim?: boolean;
  }>(),
  {
    slim: false,
  }
);

const canvasRef = ref<HTMLCanvasElement | null>(null);

function draw() {
  const canvas = canvasRef.value;
  if (!canvas || !props.src) return;
  const ctx = canvas.getContext('2d');
  if (!ctx) return;

  const img = new Image();
  img.onload = () => {
    const isLegacy = img.height <= img.width / 2;
    let isSlim = props.slim;
    if (!isLegacy && img.width >= 64 && img.height >= 64) {
      const probe = document.createElement('canvas');
      probe.width = 64;
      probe.height = 64;
      const pctx = probe.getContext('2d');
      if (pctx) {
        pctx.drawImage(img, 0, 0, 64, 64);
        const d = pctx.getImageData(0, 0, 64, 64).data;
        const a = (x: number, y: number) => d[(y * 64 + x) * 4 + 3];
        let tailEmpty = true;
        let bodyPresent = false;
        for (let y = 20; y <= 31; y++) {
          if (a(54, y) !== 0 || a(55, y) !== 0) tailEmpty = false;
          if (a(53, y) > 0) bodyPresent = true;
        }
        for (let y = 52; y <= 63; y++) {
          if (a(46, y) !== 0 || a(47, y) !== 0) tailEmpty = false;
          if (a(45, y) > 0) bodyPresent = true;
        }
        if (tailEmpty && bodyPresent) isSlim = true;
      }
    }
    const w = isSlim ? 3 : 4;
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    ctx.imageSmoothingEnabled = false;

    // 16x32 logical Minecraft front figure rendered at 4x scale (64x128)
    const S = 4;
    const drawPart = (
      sx: number,
      sy: number,
      sw: number,
      sh: number,
      dx: number,
      dy: number,
      flipX = false
    ) => {
      if (flipX) {
        ctx.save();
        ctx.translate((dx + sw) * S, dy * S);
        ctx.scale(-1, 1);
        ctx.drawImage(img, sx, sy, sw, sh, 0, 0, sw * S, sh * S);
        ctx.restore();
      } else {
        ctx.drawImage(img, sx, sy, sw, sh, dx * S, dy * S, sw * S, sh * S);
      }
    };

    // Base layer
    drawPart(8, 8, 8, 8, 4, 0); // head
    drawPart(20, 20, 8, 12, 4, 8); // body
    drawPart(44, 20, w, 12, 4 - w, 8); // right arm (viewer left)
    if (isLegacy) {
      drawPart(44, 20, w, 12, 12, 8, true); // left arm mirrored
      drawPart(4, 20, 4, 12, 4, 20); // right leg
      drawPart(4, 20, 4, 12, 8, 20, true); // left leg mirrored
    } else {
      drawPart(36, 52, w, 12, 12, 8); // left arm
      drawPart(4, 20, 4, 12, 4, 20); // right leg
      drawPart(20, 52, 4, 12, 8, 20); // left leg
    }

    // Second (overlay) layer
    drawPart(40, 8, 8, 8, 4, 0); // hat
    if (!isLegacy) {
      drawPart(20, 36, 8, 12, 4, 8); // jacket
      drawPart(44, 36, w, 12, 4 - w, 8); // right sleeve
      drawPart(52, 52, w, 12, 12, 8); // left sleeve
      drawPart(4, 36, 4, 12, 4, 20); // right pants
      drawPart(4, 52, 4, 12, 8, 20); // left pants
    }
  };
  img.src = props.src;
}

watch(() => [props.src, props.slim], draw);
onMounted(draw);
</script>

<template>
  <canvas
    ref="canvasRef"
    width="64"
    height="128"
    class="h-[92px] w-[46px] drop-shadow-[0_6px_10px_rgba(15,23,42,0.22)]"
    style="image-rendering: pixelated"
  />
</template>
