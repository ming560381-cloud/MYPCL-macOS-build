<script setup lang="ts">
import { ref, watch, nextTick } from 'vue';
import { X, Trash2, Copy } from 'lucide-vue-next';
import { store, notify } from '../store';

const scrollRef = ref<HTMLElement | null>(null);

watch(
  () => store.gameLogs.length,
  async () => {
    await nextTick();
    if (scrollRef.value) {
      scrollRef.value.scrollTop = scrollRef.value.scrollHeight;
    }
  }
);

async function copyAll() {
  const text = store.gameLogs.map((l) => `[${l.time}] [${l.stream}] ${l.text}`).join('\n');
  await window.mypcl.window.copyText(text);
  notify('已复制全部日志', 'success');
}
</script>

<template>
  <transition
    enter-active-class="transition duration-200 ease-out"
    enter-from-class="translate-y-4 opacity-0"
    leave-active-class="transition duration-150 ease-in"
    leave-to-class="translate-y-4 opacity-0"
  >
    <div
      v-if="store.showLogDrawer"
      class="fixed inset-x-4 bottom-4 z-40 glass-card flex h-[230px] flex-col overflow-hidden"
    >
      <div
        class="flex items-center justify-between border-b border-slate-500/15 px-4 py-2 text-xs font-medium"
      >
        <div class="flex items-center gap-2">
          <span
            class="h-2 w-2 rounded-full"
            :class="store.gameRunning ? 'bg-emerald-500 animate-pulse' : 'bg-slate-400'"
          />
          <span>实时游戏日志（{{ store.gameLogs.length }} 行）</span>
        </div>
        <div class="flex items-center gap-1">
          <button
            type="button"
            class="rounded-md p-1.5 hover:bg-black/5 dark:hover:bg-white/10"
            title="复制全部"
            @click="copyAll"
          >
            <Copy class="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            class="rounded-md p-1.5 hover:bg-black/5 dark:hover:bg-white/10"
            title="清空"
            @click="store.gameLogs = []"
          >
            <Trash2 class="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            class="rounded-md p-1.5 hover:bg-black/5 dark:hover:bg-white/10"
            @click="store.showLogDrawer = false"
          >
            <X class="h-3.5 w-3.5" />
          </button>
        </div>
      </div>
      <div
        ref="scrollRef"
        class="flex-1 overflow-y-auto px-4 py-2 font-mono text-[11.5px] leading-relaxed select-text"
      >
        <div v-if="!store.gameLogs.length" class="py-12 text-center opacity-50">
          暂无游戏输出，启动游戏后日志会实时显示在这里。
        </div>
        <div
          v-for="(entry, idx) in store.gameLogs"
          :key="idx"
          class="whitespace-pre-wrap break-all"
          :class="
            entry.stream === 'stderr'
              ? 'text-rose-500 dark:text-rose-400'
              : entry.stream === 'system'
                ? 'text-accent font-medium'
                : 'opacity-85'
          "
        >
          <span class="opacity-45 mr-2">[{{ entry.time }}]</span>{{ entry.text }}
        </div>
      </div>
    </div>
  </transition>
</template>
