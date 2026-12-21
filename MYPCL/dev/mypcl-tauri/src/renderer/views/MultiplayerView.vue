<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue';
import {
  Users,
  Copy,
  Download,
  Play,
  Square,
  Radio,
  Wifi,
  ArrowRight,
  CheckCircle2,
  RefreshCw,
} from 'lucide-vue-next';
import { store, notify, launchGame } from '../store';

const lanPort = ref(25565);
const roomCodeInput = ref('');
const guestLocalPort = ref(25570);
const busy = ref(false);
const detectingPort = ref(false);
const detectedInfo = ref<{ port: number; motd?: string | null; source: string } | null>(null);
const userEditedPort = ref(false);
let detectTimer: number | null = null;

async function scanLanPort(forceApply = false) {
  if (store.mpStatus.running && store.mpStatus.mode === 'host') return;
  if (detectingPort.value) return;
  detectingPort.value = true;
  try {
    const hit = await window.mypcl.multiplayer.detectLanPort();
    detectedInfo.value = hit;
    if (hit && (forceApply || !userEditedPort.value || lanPort.value === 25565)) {
      lanPort.value = hit.port;
      userEditedPort.value = false;
    }
  } catch {
    // ignore transient probe errors
  } finally {
    detectingPort.value = false;
  }
}

onMounted(() => {
  void scanLanPort(false);
  detectTimer = window.setInterval(() => {
    void scanLanPort(false);
  }, 2500);
});

onBeforeUnmount(() => {
  if (detectTimer !== null) {
    window.clearInterval(detectTimer);
    detectTimer = null;
  }
});

async function installEasyTier() {
  busy.value = true;
  try {
    await window.mypcl.multiplayer.downloadEasyTier();
  } catch (e: any) {
    notify(e?.message || '下载 EasyTier 失败', 'error');
  } finally {
    busy.value = false;
  }
}

async function createRoom() {
  busy.value = true;
  try {
    // Auto-match active LAN port right before hosting if user didn't override it
    if (!userEditedPort.value && lanPort.value === 25565) {
      await scanLanPort(false);
    }
    await window.mypcl.multiplayer.hostRoom({ lanPort: Number(lanPort.value) });
    notify('房间已创建！将房间码发给 Windows / macOS 好友即可加入', 'success');
  } catch (e: any) {
    notify(e?.message || '创建房间失败', 'error');
  } finally {
    busy.value = false;
  }
}

async function joinRoom() {
  if (!roomCodeInput.value.trim()) {
    notify('请先粘贴房主发来的房间码（MYPCL-...）', 'warning');
    return;
  }
  busy.value = true;
  try {
    await window.mypcl.multiplayer.joinRoom({
      roomCode: roomCodeInput.value.trim(),
      localPort: Number(guestLocalPort.value) || 25570,
    });
    notify('正在加入房间，连接成功后即可点击「启动并进服」', 'success');
  } catch (e: any) {
    notify(e?.message || '加入房间失败', 'error');
  } finally {
    busy.value = false;
  }
}

async function stopRoom() {
  await window.mypcl.multiplayer.stop();
  notify('已断开联机', 'info');
}

async function copyText(text: string | undefined, label: string) {
  if (!text) return;
  await window.mypcl.window.copyText(text);
  notify(`已复制${label}`, 'success');
}
</script>

<template>
  <div class="flex h-full flex-col gap-4 overflow-y-auto pr-1">
    <!-- EasyTier Engine Check Banner -->
    <div
      v-if="!store.mpStatus.binaryInstalled"
      class="glass-card flex items-center justify-between gap-4 border-amber-400/40 bg-amber-50/70 dark:bg-amber-950/30 p-4"
    >
      <div class="flex items-center gap-3">
        <div class="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-amber-500/15 text-amber-600 dark:text-amber-400">
          <Download class="h-5 w-5" />
        </div>
        <div>
          <div class="text-sm font-semibold">首次使用需下载开源 P2P 内核（EasyTier）</div>
          <div class="text-xs opacity-70">
            免管理员权限 / 免虚拟网卡，自动匹配当前平台（{{ store.platform }} / {{ store.arch }}），Windows 与 macOS 好友完全互通。
          </div>
          <div v-if="store.mpDownloadProgress" class="mt-1.5 flex items-center gap-2 text-xs text-accent">
            <span>{{ store.mpDownloadProgress.stage }}</span>
            <span>{{ store.mpDownloadProgress.progress }}%</span>
          </div>
        </div>
      </div>
      <button type="button" class="btn-primary shrink-0 px-4 py-2 text-sm" :disabled="busy" @click="installEasyTier">
        <Download class="h-4 w-4" />
        {{ busy ? '下载中...' : '一键安装内核' }}
      </button>
    </div>

    <!-- Active Session Panel -->
    <div
      v-if="store.mpStatus.running"
      class="glass-card p-5 space-y-4"
      style="border-color: rgb(var(--accent-rgb) / 0.45)"
    >
      <div class="flex items-center justify-between">
        <div class="flex items-center gap-2.5">
          <span class="flex h-9 w-9 items-center justify-center rounded-xl bg-emerald-500/15 text-emerald-500">
            <Radio class="h-5 w-5 animate-pulse" />
          </span>
          <div>
            <div class="text-base font-bold">
              {{ store.mpStatus.mode === 'host' ? '房间已开启（你是房主）' : '已接入好友房间' }}
            </div>
            <div class="text-xs opacity-65">
              通过 EasyTier P2P 组网 · {{ store.mpStatus.peers.length }} 个在线节点
            </div>
          </div>
        </div>
        <div class="flex items-center gap-2">
          <button
            v-if="store.mpStatus.mode === 'guest' && store.mpStatus.localJoinAddress"
            type="button"
            class="btn-primary px-4 py-2 text-sm"
            @click="launchGame({ serverAddress: store.mpStatus.localJoinAddress })"
          >
            <Play class="h-4 w-4 fill-current" />启动并进服
          </button>
          <button type="button" class="btn-secondary px-3.5 py-2 text-sm hover:!text-rose-500" @click="stopRoom">
            <Square class="h-3.5 w-3.5 fill-current" />断开
          </button>
        </div>
      </div>

      <div class="grid grid-cols-2 gap-3">
        <div class="rounded-xl bg-white/60 dark:bg-white/[0.05] p-3">
          <div class="text-[11px] opacity-55">房间邀请码（发给好友）</div>
          <div class="mt-1 flex items-center gap-2">
            <span class="flex-1 truncate font-mono text-xs font-semibold">{{ store.mpStatus.roomCode }}</span>
            <button
              type="button"
              class="btn-secondary px-2.5 py-1 text-xs shrink-0"
              @click="copyText(store.mpStatus.roomCode, '房间码')"
            >
              <Copy class="h-3.5 w-3.5" />复制
            </button>
          </div>
        </div>
        <div class="rounded-xl bg-white/60 dark:bg-white/[0.05] p-3">
          <div class="text-[11px] opacity-55">
            {{ store.mpStatus.mode === 'host' ? '房主映射端口' : '本地多人直连地址' }}
          </div>
          <div class="mt-1 flex items-center gap-2">
            <span class="flex-1 font-mono text-sm font-bold text-accent">{{ store.mpStatus.localJoinAddress }}</span>
            <button
              type="button"
              class="btn-secondary px-2.5 py-1 text-xs shrink-0"
              @click="copyText(store.mpStatus.localJoinAddress, '连接地址')"
            >
              <Copy class="h-3.5 w-3.5" />复制
            </button>
          </div>
        </div>
      </div>

      <!-- Peer Table -->
      <div v-if="store.mpStatus.peers.length" class="rounded-xl border border-slate-500/15 overflow-hidden">
        <div class="grid grid-cols-4 bg-slate-500/5 px-3 py-1.5 text-[11px] font-semibold opacity-65">
          <span>节点名</span>
          <span>虚拟 IP</span>
          <span>连接方式</span>
          <span class="text-right">延迟</span>
        </div>
        <div
          v-for="p in store.mpStatus.peers"
          :key="p.ipv4"
          class="grid grid-cols-4 items-center border-t border-slate-500/10 px-3 py-2 text-xs"
        >
          <span class="font-medium truncate">
            {{ p.hostname }}
            <span v-if="p.isSelf" class="ml-1 rounded bg-accent/15 px-1.5 py-0.5 text-[10px] text-accent">本机</span>
          </span>
          <span class="font-mono opacity-75">{{ p.ipv4 }}</span>
          <span>
            <span
              class="rounded-full px-2 py-0.5 text-[10.5px] font-medium"
              :class="
                p.cost === 'p2p'
                  ? 'bg-emerald-500/15 text-emerald-600 dark:text-emerald-400'
                  : p.isSelf
                    ? 'bg-slate-500/15 opacity-70'
                    : 'bg-sky-500/15 text-sky-600 dark:text-sky-400'
              "
            >
              {{ p.isSelf ? 'Local' : p.cost.toUpperCase() }} {{ p.tunnelProto !== '-' ? `· ${p.tunnelProto}` : '' }}
            </span>
          </span>
          <span class="text-right font-mono">
            {{ p.latencyMs !== null ? `${p.latencyMs.toFixed(1)} ms` : '-' }}
          </span>
        </div>
      </div>
    </div>

    <!-- Dual Cards: Host / Join -->
    <div class="grid grid-cols-2 gap-4">
      <div class="glass-card glass-card-hover flex flex-col justify-between p-5">
        <div>
          <div class="flex items-center gap-2.5">
            <div class="flex h-10 w-10 items-center justify-center rounded-xl bg-accent/15 text-accent">
              <Wifi class="h-5 w-5" />
            </div>
            <div>
              <h3 class="text-base font-bold">我是房主 · 创建房间</h3>
              <p class="text-xs opacity-60">先在单人世界按 Esc → 对局域网开放</p>
            </div>
          </div>

          <div class="mt-4 space-y-2">
            <div class="flex items-center justify-between gap-2">
              <label class="text-xs font-medium opacity-75">局域网端口号</label>
              <div class="flex items-center gap-1.5">
                <span
                  v-if="detectedInfo"
                  class="inline-flex items-center gap-1 rounded-full bg-emerald-500/15 px-2 py-0.5 text-[10.5px] font-medium text-emerald-600 dark:text-emerald-400"
                  :title="detectedInfo.motd ? `世界：${detectedInfo.motd}` : '已检测到本机局域网世界'"
                >
                  <span class="h-1.5 w-1.5 rounded-full bg-emerald-500" />
                  已自动识别 {{ detectedInfo.port }}
                </span>
                <span v-else class="text-[10.5px] opacity-45">等待游戏开启局域网...</span>
                <button
                  type="button"
                  class="rounded p-1 opacity-60 transition hover:bg-black/5 hover:opacity-100 dark:hover:bg-white/10"
                  title="立即重新检测游戏局域网端口"
                  @click="scanLanPort(true)"
                >
                  <RefreshCw class="h-3 w-3" :class="detectingPort ? 'animate-spin' : ''" />
                </button>
              </div>
            </div>
            <input
              v-model.number="lanPort"
              type="number"
              min="1"
              max="65535"
              class="input-field font-mono no-spinner"
              @input="userEditedPort = true"
            />
            <p class="text-[11px] opacity-50">
              <template v-if="detectedInfo?.motd">
                已匹配：{{ detectedInfo.motd }}
              </template>
              <template v-else>
                在游戏内点「对局域网开放」后会自动填入，无需手动抄写
              </template>
            </p>
          </div>
        </div>

        <button
          type="button"
          class="btn-primary mt-5 h-10 w-full text-sm"
          :disabled="busy || !store.mpStatus.binaryInstalled"
          @click="createRoom"
        >
          <Users class="h-4 w-4" />生成房间码并开房
        </button>
      </div>

      <div class="glass-card glass-card-hover flex flex-col justify-between p-5">
        <div>
          <div class="flex items-center gap-2.5">
            <div class="flex h-10 w-10 items-center justify-center rounded-xl bg-emerald-500/15 text-emerald-600 dark:text-emerald-400">
              <ArrowRight class="h-5 w-5" />
            </div>
            <div>
              <h3 class="text-base font-bold">我是好友 · 加入房间</h3>
              <p class="text-xs opacity-60">粘贴 Windows / macOS 房主的邀请码</p>
            </div>
          </div>

          <div class="mt-4 space-y-2.5">
            <div>
              <label class="block text-xs font-medium opacity-75 mb-1">房间邀请码</label>
              <input v-model="roomCodeInput" class="input-field font-mono text-xs" placeholder="MYPCL-..." />
            </div>
            <div>
              <label class="block text-xs font-medium opacity-75 mb-1">本地映射端口</label>
              <input v-model.number="guestLocalPort" type="number" min="1" max="65535" class="input-field font-mono text-xs no-spinner" />
              <p class="mt-1 text-[10.5px] opacity-50">任意未占用端口即可（进游戏填 127.0.0.1:{{ guestLocalPort || 25570 }}）</p>
            </div>
          </div>
        </div>

        <button
          type="button"
          class="btn-primary mt-4 h-10 w-full text-sm"
          :disabled="busy || !store.mpStatus.binaryInstalled"
          @click="joinRoom"
        >
          <CheckCircle2 class="h-4 w-4" />立即加入房间
        </button>
      </div>
    </div>

    <!-- Compact Kernel Log -->
    <div v-if="store.mpStatus.logs.length" class="glass-card p-4">
      <div class="mb-2 text-xs font-semibold opacity-60">联机核心日志</div>
      <div class="max-h-28 overflow-y-auto font-mono text-[11px] leading-relaxed opacity-75 space-y-0.5 select-text">
        <div v-for="(line, i) in store.mpStatus.logs.slice(-12)" :key="i" class="break-all">
          {{ line }}
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.no-spinner::-webkit-outer-spin-button,
.no-spinner::-webkit-inner-spin-button {
  -webkit-appearance: none;
  margin: 0;
}
.no-spinner {
  -moz-appearance: textfield;
}
</style>
