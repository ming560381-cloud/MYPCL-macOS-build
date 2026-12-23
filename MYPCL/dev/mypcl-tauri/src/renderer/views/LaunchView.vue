<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import {
  ChevronDown,
  Crown,
  Download,
  FolderOpen,
  Link2,
  Plus,
  RefreshCw,
  ShieldCheck,
  Trash2,
  Zap,
} from 'lucide-vue-next';
import {
  getActiveAccount,
  getSelectedInstance,
  launchGame,
  notify,
  refreshAccounts,
  refreshInstances,
  refreshOfflineSkin,
  store,
  updateConfig,
} from '../store';
import SkinViewer3D from '../components/SkinViewer3D.vue';
import { getPrestigeMeta } from '../achievements';

type AuthMode = 'microsoft' | 'offline';

const activeAccount = computed(() => getActiveAccount());
const selectedInstance = computed(() => getSelectedInstance());
const prestigeMeta = computed(() => getPrestigeMeta(store.config?.accentPreset));
const rippleKey = ref(0);
const rippleActive = ref(false);
let rippleTimer: number | null = null;

function triggerLaunchRipple() {
  if (!prestigeMeta.value) return;
  rippleKey.value += 1;
  rippleActive.value = true;
  if (rippleTimer !== null) window.clearTimeout(rippleTimer);
  rippleTimer = window.setTimeout(() => {
    rippleActive.value = false;
  }, 760);
}

const authMode = ref<AuthMode>(activeAccount.value?.type === 'microsoft' ? 'microsoft' : 'offline');
const showAccountMenu = ref(false);
const showVersionModal = ref(false);
const showAddModal = ref(false);
const addTab = ref<'offline' | 'token' | 'ms'>('token');
const offlineName = ref('');
const tokenInput = ref('');
const clientIdInput = ref('');
const authBusy = ref(false);
const authError = ref('');
const avatarFailed = ref(false);
const accountMenuRef = ref<HTMLElement | null>(null);

watch(
  () => activeAccount.value?.type,
  (t) => {
    if (t === 'microsoft' || t === 'offline') {
      authMode.value = t;
    }
  }
);

watch(
  () => activeAccount.value?.uuid,
  () => {
    avatarFailed.value = false;
    if (activeAccount.value?.type === 'offline') {
      void refreshOfflineSkin(activeAccount.value.username);
    }
  }
);

const modeAccounts = computed(() =>
  store.accounts.filter((a) => a.type === authMode.value)
);

const displayAccount = computed(() => {
  if (activeAccount.value?.type === authMode.value) return activeAccount.value;
  return modeAccounts.value[0] ?? null;
});

const remoteAvatarUrl = computed(() => {
  const acc = displayAccount.value;
  if (!acc || acc.type !== 'microsoft' || !acc.uuid || avatarFailed.value) return '';
  return `https://mc-heads.net/avatar/${acc.uuid}/128`;
});

const offlineAvatarUrl = computed(() => {
  if (authMode.value !== 'offline') return '';
  return store.offlineSkinDataUrl || '';
});

const skin3dUrl = computed(() => {
  if (authMode.value === 'offline') return store.offlineSkinRawDataUrl || '';
  const acc = displayAccount.value;
  if (acc?.type === 'microsoft' && acc.uuid) {
    return `https://mc-heads.net/skin/${acc.uuid}`;
  }
  return '';
});

const skin3dSlim = computed(() =>
  authMode.value === 'offline' ? store.offlineSkinModel === 'slim' : false
);

async function switchAuthMode(mode: AuthMode) {
  authMode.value = mode;
  showAccountMenu.value = false;
  const first = store.accounts.find((a) => a.type === mode);
  if (first && first.id !== store.config?.selectedAccountId) {
    await updateConfig({ selectedAccountId: first.id });
  }
}

function openAddForMode(mode?: AuthMode) {
  const target = mode ?? authMode.value;
  addTab.value = target === 'microsoft' ? 'token' : 'offline';
  authError.value = '';
  clientIdInput.value = store.config?.msClientId || '';
  showAccountMenu.value = false;
  showAddModal.value = true;
}

async function handleImportFromRunningGame() {
  authBusy.value = true;
  authError.value = '';
  try {
    const acc = await window.mypcl.auth.importFromRunningGame();
    await refreshAccounts();
    await updateConfig({ selectedAccountId: acc.id });
    authMode.value = 'microsoft';
    tokenInput.value = '';
    showAddModal.value = false;
    notify(`已自动读取并登录正版账号：${acc.username}`, 'success');
  } catch (e: any) {
    authError.value = typeof e === 'string' ? e : e?.message || '读取失败';
  } finally {
    authBusy.value = false;
  }
}

async function handleImportToken() {
  const clean = tokenInput.value.trim();
  if (!clean) {
    authError.value = '请粘贴你本人的正版 Minecraft AccessToken';
    return;
  }
  authBusy.value = true;
  authError.value = '';
  try {
    const acc = await window.mypcl.auth.importAccessToken(clean);
    await refreshAccounts();
    await updateConfig({ selectedAccountId: acc.id });
    authMode.value = 'microsoft';
    tokenInput.value = '';
    showAddModal.value = false;
    notify(`已导入正版账号：${acc.username}`, 'success');
  } catch (e: any) {
    authError.value = typeof e === 'string' ? e : e?.message || 'Token 校验失败';
  } finally {
    authBusy.value = false;
  }
}

async function handleSelectAccount(id: string) {
  await updateConfig({ selectedAccountId: id });
  showAccountMenu.value = false;
}

async function handleRemoveAccount(id: string) {
  await window.mypcl.auth.removeAccount(id);
  await refreshAccounts();
  notify('已移除账号', 'info');
}

async function handleAddOffline() {
  if (!offlineName.value.trim()) {
    notify('请输入离线玩家名称', 'warning');
    return;
  }
  authBusy.value = true;
  try {
    const acc = await window.mypcl.auth.addOffline(offlineName.value.trim());
    await refreshAccounts();
    await updateConfig({ selectedAccountId: acc.id });
    authMode.value = 'offline';
    offlineName.value = '';
    showAddModal.value = false;
    notify(`已添加离线账号：${acc.username}`, 'success');
  } catch (e: any) {
    notify(e?.message || '添加失败', 'error');
  } finally {
    authBusy.value = false;
  }
}

async function saveClientIdAndLogin() {
  const cid = clientIdInput.value.trim();
  if (!cid) {
    authError.value = '请填写你在 Azure 注册并获批的微软 OAuth Client ID';
    return;
  }
  await updateConfig({ msClientId: cid });
  await handleMsDeviceLogin();
}

async function handleMsDeviceLogin() {
  authBusy.value = true;
  authError.value = '';
  store.deviceCode = null;
  try {
    const acc = await window.mypcl.auth.startMicrosoftDeviceLogin();
    await refreshAccounts();
    await updateConfig({ selectedAccountId: acc.id });
    authMode.value = 'microsoft';
    store.deviceCode = null;
    showAddModal.value = false;
    notify(`正版登录成功：${acc.username}`, 'success');
  } catch (e: any) {
    authError.value = typeof e === 'string' ? e : e?.message || '微软登录失败';
  } finally {
    authBusy.value = false;
  }
}

function closeAddModal() {
  if (authBusy.value && addTab.value === 'ms') {
    void window.mypcl.auth.cancelMicrosoftLogin();
    store.deviceCode = null;
    authBusy.value = false;
  }
  showAddModal.value = false;
}

watch(
  () => store.deviceCode,
  (dc) => {
    if (dc && showAddModal.value && addTab.value === 'ms') {
      void window.mypcl.window.copyText(dc.userCode).catch(() => {});
      void window.mypcl.window.openExternal(dc.verificationUri).catch(() => {});
    }
  }
);

async function copyDeviceCode() {
  if (!store.deviceCode) return;
  await window.mypcl.window.copyText(store.deviceCode.userCode);
  await window.mypcl.window.openExternal(store.deviceCode.verificationUri);
  notify('已复制设备码并打开授权页', 'success');
}

async function selectInstance(id: string) {
  await updateConfig({ selectedInstanceId: id });
  showVersionModal.value = false;
}

const isInstalling = computed(
  () => Boolean(store.installProgress && !store.installProgress.done)
);

function handleLaunchClick() {
  if (isInstalling.value) {
    notify('游戏资源正在下载中，请等待完成后再启动。', 'warning');
    return;
  }
  if (!selectedInstance.value) {
    store.activeTab = 'download';
    return;
  }
  if (!displayAccount.value) {
    openAddForMode(authMode.value);
    return;
  }
  if (displayAccount.value.id !== store.config?.selectedAccountId) {
    triggerLaunchRipple();
    void updateConfig({ selectedAccountId: displayAccount.value.id }).then(() => launchGame({}));
    return;
  }
  triggerLaunchRipple();
  void launchGame({});
}

function openInstanceSettings() {
  if (!selectedInstance.value) {
    notify('请先下载或选择一个游戏版本', 'warning');
    return;
  }
  store.editingInstanceId = selectedInstance.value.id;
  store.activeTab = 'instance';
}

function openGameDir() {
  const dir = selectedInstance.value?.gameDir || store.paths?.minecraftDir;
  if (dir) void window.mypcl.window.openPath(dir);
}

function loaderLabel(type: string): string {
  const map: Record<string, string> = {
    vanilla: '原版',
    fabric: 'Fabric',
    neoforge: 'NeoForge',
    forge: 'Forge',
    quilt: 'Quilt',
    optifine: 'OptiFine',
    unknown: '未知',
  };
  return map[type] || type;
}

function onDocClick(e: MouseEvent) {
  if (!showAccountMenu.value) return;
  if (accountMenuRef.value && !accountMenuRef.value.contains(e.target as Node)) {
    showAccountMenu.value = false;
  }
}

onMounted(() => document.addEventListener('click', onDocClick));
onBeforeUnmount(() => {
  document.removeEventListener('click', onDocClick);
  if (rippleTimer !== null) window.clearTimeout(rippleTimer);
});
</script>

<template>
  <div class="grid h-full grid-cols-[336px_1fr] gap-4">
    <!-- Left Minimal Launch Panel -->
    <aside
      class="glass-card relative flex h-full flex-col items-center justify-between overflow-hidden px-7 py-6"
      :style="
        prestigeMeta?.id === 'genesis'
          ? { borderColor: 'rgba(212, 175, 99, 0.55)' }
          : undefined
      "
    >
      <!-- Prestige Top Flowing Accent Strip -->
      <div
        v-if="prestigeMeta"
        class="foil-flow pointer-events-none absolute inset-x-0 top-0 h-[3px]"
        :style="{ backgroundImage: prestigeMeta.grad }"
      />

      <!-- Theme Exclusive Subtle Panel Texture -->
      <div
        v-if="prestigeMeta?.id === 'gold'"
        class="brushed-metal pointer-events-none absolute inset-0 opacity-80"
      />
      <template v-else-if="prestigeMeta?.id === 'enchant'">
        <span class="pointer-events-none absolute bottom-2.5 left-3 text-xs text-fuchsia-400/50">⌜</span>
        <span class="pointer-events-none absolute bottom-2.5 right-3 text-xs text-fuchsia-400/50">⌟</span>
      </template>

      <!-- Minimal Gallery Edition Caption (no gacha SR/SSR/UR/LEGEND tags) -->
      <div
        v-if="prestigeMeta"
        class="relative z-10 flex w-full items-center justify-between text-[11px]"
      >
        <span
          class="inline-flex items-center gap-1 font-medium tracking-wide"
          :class="
            prestigeMeta.id === 'genesis'
              ? 'text-amber-700 dark:text-amber-200'
              : 'text-slate-600 dark:text-slate-300'
          "
        >
          <Crown v-if="prestigeMeta.id === 'genesis'" class="h-3 w-3" />
          <span v-else class="opacity-70">✦</span>
          <span>{{ prestigeMeta.rarity }} · {{ prestigeMeta.name }}</span>
        </span>
        <span class="text-[10.5px] text-slate-400 dark:text-slate-500">{{ prestigeMeta.code }}</span>
      </div>

      <!-- Top Auth Mode Pill Switch -->
      <div class="relative z-10 flex items-center gap-2">
        <button
          type="button"
          class="inline-flex items-center gap-1.5 rounded-full px-4 py-1.5 text-[13.5px] font-medium transition-all duration-150"
          :class="
            authMode === 'microsoft'
              ? prestigeMeta
                ? 'foil-flow foil-sheen relative shadow-sm font-semibold'
                : 'bg-accent text-white shadow-sm'
              : 'text-accent hover:bg-accent/10'
          "
          :style="
            authMode === 'microsoft' && prestigeMeta
              ? { backgroundImage: prestigeMeta.grad, color: prestigeMeta.onGrad }
              : undefined
          "
          @click="switchAuthMode('microsoft')"
        >
          <ShieldCheck class="h-4 w-4" />
          <span>正版</span>
        </button>
        <button
          type="button"
          class="inline-flex items-center gap-1.5 rounded-full px-4 py-1.5 text-[13.5px] font-medium transition-all duration-150"
          :class="
            authMode === 'offline'
              ? prestigeMeta
                ? 'foil-flow foil-sheen relative shadow-sm font-semibold'
                : 'bg-accent text-white shadow-sm'
              : 'text-accent hover:bg-accent/10'
          "
          :style="
            authMode === 'offline' && prestigeMeta
              ? { backgroundImage: prestigeMeta.grad, color: prestigeMeta.onGrad }
              : undefined
          "
          @click="switchAuthMode('offline')"
        >
          <Link2 class="h-4 w-4" />
          <span>离线</span>
        </button>
      </div>

      <!-- Center Pixel Avatar + Account Selector (z-30 so dropdown always sits above launch button) -->
      <div class="relative z-30 flex w-full flex-col items-center gap-4">
        <div
          class="relative transition-all duration-300"
          :class="prestigeMeta ? 'foil-flow rounded-[14px] p-[3px] shadow-xl' : 'h-[78px] w-[78px] overflow-hidden rounded-[6px] shadow-[0_8px_22px_-8px_rgba(22,35,54,0.35)] ring-1 ring-black/5 dark:ring-white/10'"
          :style="
            prestigeMeta
              ? { backgroundImage: prestigeMeta.grad, boxShadow: `0 10px 28px -8px ${prestigeMeta.glow}` }
              : undefined
          "
        >
        <div :class="prestigeMeta ? 'h-[78px] w-[78px] overflow-hidden rounded-[11px] bg-slate-900/80' : 'h-full w-full'">
          <img
            v-if="remoteAvatarUrl"
            :src="remoteAvatarUrl"
            :alt="displayAccount?.username || 'Player'"
            class="h-full w-full object-cover"
            style="image-rendering: pixelated"
            @error="avatarFailed = true"
          />
          <img
            v-else-if="offlineAvatarUrl"
            :src="offlineAvatarUrl"
            :alt="displayAccount?.username || 'Offline Player'"
            class="h-full w-full object-cover"
            style="image-rendering: pixelated"
          />
          <!-- Crisp pixel-art default head (offline / fallback) -->
          <svg
            v-else-if="authMode === 'offline'"
            viewBox="0 0 8 8"
            class="h-full w-full"
            shape-rendering="crispEdges"
          >
            <!-- Alex-style bright pixel head -->
            <rect width="8" height="8" fill="#f3d4be" />
            <rect x="0" y="0" width="8" height="2" fill="#e58742" />
            <rect x="0" y="2" width="3" height="1" fill="#e58742" />
            <rect x="0" y="3" width="1" height="2" fill="#d97532" />
            <rect x="7" y="2" width="1" height="3" fill="#d97532" />
            <rect x="1" y="1" width="2" height="1" fill="#f09c57" />
            <rect x="5" y="0" width="2" height="1" fill="#f09c57" />
            <rect x="1" y="4" width="1" height="1" fill="#f8fafc" />
            <rect x="2" y="4" width="1" height="1" fill="#3a7d3a" />
            <rect x="5" y="4" width="1" height="1" fill="#3a7d3a" />
            <rect x="6" y="4" width="1" height="1" fill="#f8fafc" />
            <rect x="3" y="6" width="2" height="1" fill="#e6b09a" />
          </svg>
          <svg
            v-else
            viewBox="0 0 8 8"
            class="h-full w-full"
            shape-rendering="crispEdges"
          >
            <!-- Steve-style pixel head for microsoft fallback -->
            <rect width="8" height="8" fill="#b98d6e" />
            <rect x="0" y="0" width="8" height="2" fill="#463123" />
            <rect x="0" y="2" width="1" height="2" fill="#463123" />
            <rect x="7" y="2" width="1" height="2" fill="#463123" />
            <rect x="1" y="4" width="1" height="1" fill="#f8fafc" />
            <rect x="2" y="4" width="1" height="1" fill="#4b47a1" />
            <rect x="5" y="4" width="1" height="1" fill="#4b47a1" />
            <rect x="6" y="4" width="1" height="1" fill="#f8fafc" />
            <rect x="3" y="5" width="2" height="1" fill="#996d51" />
            <rect x="2" y="6" width="4" height="1" fill="#6b442f" />
          </svg>
        </div>
        <span
          v-if="prestigeMeta"
          class="star-twinkle pointer-events-none absolute -right-2 -top-2 text-sm drop-shadow"
          :style="{ color: prestigeMeta.sparkle }"
        >✦</span>
        </div>

        <!-- Account Dropdown -->
        <div ref="accountMenuRef" class="relative w-full">
          <button
            type="button"
            class="flex h-10 w-full items-center justify-between rounded-[6px] border border-accent/45 bg-white/80 px-3.5 text-[13.5px] transition hover:border-accent dark:bg-white/[0.06]"
            @click="showAccountMenu = !showAccountMenu"
          >
            <span class="truncate" :class="displayAccount ? 'font-medium' : 'opacity-55'">
              {{
                displayAccount
                  ? displayAccount.username
                  : authMode === 'microsoft'
                    ? '点击登录正版账号'
                    : '点击添加离线账号'
              }}
            </span>
            <ChevronDown
              class="h-4 w-4 shrink-0 opacity-60 transition-transform duration-150"
              :class="showAccountMenu ? 'rotate-180' : ''"
            />
          </button>

          <transition
            enter-active-class="transition duration-150 ease-out"
            enter-from-class="opacity-0 -translate-y-1"
            leave-active-class="transition duration-100 ease-in"
            leave-to-class="opacity-0 -translate-y-1"
          >
            <div
              v-if="showAccountMenu"
              class="absolute left-0 right-0 top-12 z-40 rounded-xl border border-slate-300/70 bg-white p-1.5 shadow-2xl dark:border-white/15 dark:bg-slate-900"
            >
              <div v-if="modeAccounts.length" class="max-h-40 space-y-0.5 overflow-y-auto">
                <div
                  v-for="acc in modeAccounts"
                  :key="acc.id"
                  class="group flex items-center justify-between rounded-lg px-2.5 py-2 text-[13px] transition cursor-pointer"
                  :class="
                    acc.id === displayAccount?.id
                      ? 'bg-accent/15 text-accent font-medium'
                      : 'hover:bg-slate-500/10'
                  "
                  @click="handleSelectAccount(acc.id)"
                >
                  <span class="truncate">{{ acc.username }}</span>
                  <button
                    type="button"
                    class="rounded p-1 opacity-0 transition hover:bg-rose-500/15 hover:text-rose-500 group-hover:opacity-80"
                    title="移除账号"
                    @click.stop="handleRemoveAccount(acc.id)"
                  >
                    <Trash2 class="h-3.5 w-3.5" />
                  </button>
                </div>
              </div>
              <div v-else class="px-3 py-2 text-center text-xs opacity-55">
                暂无{{ authMode === 'microsoft' ? '正版' : '离线' }}账号
              </div>

              <div class="my-1 h-px bg-slate-500/15" />

              <button
                type="button"
                class="flex w-full items-center justify-center gap-1.5 rounded-lg py-2 text-xs font-medium text-accent transition hover:bg-accent/10"
                @click="openAddForMode(authMode)"
              >
                <Plus class="h-3.5 w-3.5" />
                {{ authMode === 'microsoft' ? '添加正版账号' : '添加离线账号' }}
              </button>
            </div>
          </transition>
        </div>
      </div>

      <!-- Bottom Launch Controls -->
      <div class="w-full space-y-2.5">
        <!-- Active install progress (hidden when idle) -->
        <div
          v-if="store.installProgress"
          class="rounded-lg bg-accent/10 px-2.5 py-1.5 text-[11px]"
        >
          <div class="mb-1 flex justify-between gap-2 font-medium">
            <span class="truncate">{{ store.installProgress.stage }}</span>
            <span class="shrink-0">{{ store.installProgress.progress }}%</span>
          </div>
          <div class="h-1.5 w-full overflow-hidden rounded-full bg-white/60 dark:bg-black/30">
            <div
              class="h-full rounded-full bg-accent transition-all duration-300"
              :style="{ width: `${store.installProgress.progress}%` }"
            />
          </div>
        </div>

        <div class="relative">
          <!-- Energy Ripple Burst on Prestige Launch -->
          <div
            v-if="rippleActive && prestigeMeta"
            :key="rippleKey"
            class="pointer-events-none absolute left-1/2 top-1/2 z-30 h-20 w-20 rounded-full"
            :style="{
              border: `3px solid ${prestigeMeta.sparkle}`,
              boxShadow: `0 0 28px ${prestigeMeta.glow}, inset 0 0 20px ${prestigeMeta.glow}`,
              animation: 'rippleBurst 0.72s cubic-bezier(0.16, 1, 0.3, 1) forwards',
            }"
          />
          <button
            type="button"
            class="group relative flex h-[64px] w-full flex-col items-center justify-center rounded-[10px] transition-all duration-150 active:scale-[0.985] disabled:opacity-55 disabled:pointer-events-none"
            :class="
              prestigeMeta
                ? prestigeMeta.id === 'genesis'
                  ? 'foil-flow foil-sheen border font-bold shadow-lg hover:brightness-110'
                  : 'foil-flow foil-sheen border border-white/30 font-bold shadow-lg hover:brightness-105'
                : 'border border-accent bg-white/85 text-accent hover:bg-accent hover:text-white dark:bg-white/[0.04] dark:hover:bg-accent'
            "
            :style="
              prestigeMeta
                ? prestigeMeta.id === 'genesis'
                  ? {
                      backgroundImage: 'linear-gradient(125deg, #161d38, #24214d, #1a2844, #161d38)',
                      borderColor: 'rgba(229, 193, 123, 0.72)',
                      color: '#f5deb3',
                      boxShadow: '0 12px 28px -10px rgba(212, 175, 99, 0.34)',
                    }
                  : {
                      backgroundImage: prestigeMeta.grad,
                      color: prestigeMeta.onGrad,
                      boxShadow: `0 14px 32px -10px ${prestigeMeta.glow}`,
                    }
                : undefined
            "
            :disabled="store.launching || store.gameRunning || isInstalling"
            :title="isInstalling ? '请等待资源下载完成后再启动' : ''"
            @click="handleLaunchClick"
          >
            <span class="relative z-10 text-[16px] tracking-wide" :class="prestigeMeta ? 'font-bold' : 'font-medium'">
              <template v-if="store.gameRunning">游戏运行中</template>
              <template v-else-if="store.launching">正在启动...</template>
              <template v-else-if="isInstalling">正在下载资源...</template>
              <template v-else-if="!selectedInstance">下载游戏</template>
              <template v-else>启动游戏</template>
            </span>
            <span
              class="relative z-10 mt-0.5 text-[12px] opacity-80 transition-opacity group-hover:opacity-100"
            >
              {{
                isInstalling
                  ? `已完成 ${store.installProgress?.progress ?? 0}%`
                  : selectedInstance
                    ? selectedInstance.name
                    : '尚未安装版本'
              }}
            </span>
          </button>
        </div>

        <div class="grid grid-cols-2 gap-3">
          <button
            type="button"
            class="h-[38px] rounded-[6px] border border-slate-400/50 bg-white/75 text-[13px] font-medium transition hover:border-accent hover:text-accent active:scale-[0.985] dark:border-white/20 dark:bg-white/[0.05] dark:hover:border-accent"
            @click="store.activeTab = 'versions'"
          >
            版本选择
          </button>
          <button
            type="button"
            class="h-[38px] rounded-[6px] border border-slate-400/50 bg-white/75 text-[13px] font-medium transition hover:border-accent hover:text-accent active:scale-[0.985] dark:border-white/20 dark:bg-white/[0.05] dark:hover:border-accent"
            @click="openInstanceSettings"
          >
            版本设置
          </button>
        </div>
      </div>
    </aside>

    <!-- Right Interactive 3D Character Skin Stage -->
    <section class="relative flex h-full min-h-0 flex-col items-center justify-center">
      <SkinViewer3D
        :skin-url="skin3dUrl"
        :slim="skin3dSlim"
        :fallback-style="authMode === 'offline' ? 'alex' : 'steve'"
        :player-name="displayAccount?.username || (authMode === 'microsoft' ? '未登录正版' : '未创建角色')"
        :mode-label="authMode === 'microsoft' ? '正版' : '离线'"
        @change-skin="
          store.activeSettingsTab = 'skin';
          store.activeTab = 'settings';
        "
      />
    </section>

    <!-- Version Picker Modal -->
    <div
      v-if="showVersionModal"
      class="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/35 backdrop-blur-sm"
      @click.self="showVersionModal = false"
    >
      <div class="glass-card flex w-[460px] max-h-[75vh] flex-col p-5">
        <div class="mb-3 flex items-center justify-between">
          <h3 class="text-base font-bold">选择游戏版本</h3>
          <div class="flex items-center gap-1">
            <button
              type="button"
              class="rounded-lg p-1.5 opacity-60 transition hover:bg-black/5 hover:opacity-100 dark:hover:bg-white/10"
              title="打开游戏目录"
              @click="openGameDir"
            >
              <FolderOpen class="h-4 w-4" />
            </button>
            <button
              type="button"
              class="rounded-lg p-1.5 opacity-60 transition hover:bg-black/5 hover:opacity-100 dark:hover:bg-white/10"
              title="刷新版本列表"
              @click="refreshInstances()"
            >
              <RefreshCw class="h-4 w-4" />
            </button>
          </div>
        </div>

        <div v-if="store.instances.length" class="flex-1 space-y-1.5 overflow-y-auto pr-1">
          <button
            v-for="inst in store.instances"
            :key="inst.id"
            type="button"
            class="flex w-full items-center justify-between rounded-xl border px-3.5 py-2.5 text-left transition"
            :class="
              inst.id === selectedInstance?.id
                ? 'border-accent/50 bg-accent/10 text-accent'
                : 'border-slate-500/10 bg-white/50 hover:border-accent/35 dark:bg-white/[0.04]'
            "
            @click="selectInstance(inst.id)"
          >
            <div class="min-w-0">
              <div class="truncate text-sm font-semibold">{{ inst.name }}</div>
              <div class="text-[11.5px] opacity-65">
                {{ loaderLabel(inst.loaderType) }} · MC {{ inst.minecraftVersion }}
              </div>
            </div>
            <span
              v-if="inst.id === selectedInstance?.id"
              class="shrink-0 rounded-full bg-accent px-2 py-0.5 text-[11px] font-medium text-white"
            >
              当前
            </span>
          </button>
        </div>

        <div v-else class="flex flex-col items-center justify-center gap-3 py-10 text-sm opacity-65">
          <span>本地暂无已安装的游戏版本</span>
          <button
            type="button"
            class="btn-primary px-4 py-2 text-xs"
            @click="
              showVersionModal = false;
              store.activeTab = 'download';
            "
          >
            <Download class="h-3.5 w-3.5" />前往下载
          </button>
        </div>
      </div>
    </div>

    <!-- Add Account Modal -->
    <div
      v-if="showAddModal"
      class="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/35 backdrop-blur-sm"
      @click.self="closeAddModal"
    >
      <div class="glass-card w-[430px] p-6">
        <h3 class="text-base font-bold">
          {{ addTab === 'offline' ? '添加离线账号' : '添加正版账号' }}
        </h3>

        <div
          v-if="addTab !== 'offline'"
          class="mt-3 flex gap-1 rounded-xl bg-slate-500/10 p-1 text-xs font-medium"
        >
          <button
            type="button"
            class="flex-1 rounded-lg py-1.5 transition"
            :class="addTab === 'token' ? 'bg-white text-accent shadow-sm dark:bg-slate-800' : 'opacity-70'"
            @click="
              addTab = 'token';
              authError = '';
            "
          >
            导入 AccessToken
          </button>
          <button
            type="button"
            class="flex-1 rounded-lg py-1.5 transition"
            :class="addTab === 'ms' ? 'bg-white text-accent shadow-sm dark:bg-slate-800' : 'opacity-70'"
            @click="
              addTab = 'ms';
              authError = '';
            "
          >
            微软 OAuth（需 Client ID）
          </button>
        </div>

        <div v-if="addTab === 'offline'" class="mt-4 space-y-3">
          <input
            v-model="offlineName"
            class="input-field"
            placeholder="输入玩家名称（如 Steve）"
            @keyup.enter="handleAddOffline"
          />
          <div class="flex justify-end gap-2">
            <button type="button" class="btn-secondary px-4 py-2 text-xs" @click="closeAddModal">
              取消
            </button>
            <button class="btn-primary px-5 py-2 text-sm" :disabled="authBusy" @click="handleAddOffline">
              创建离线账号
            </button>
          </div>
        </div>

        <div v-else-if="addTab === 'token'" class="mt-4 space-y-3">
          <div class="rounded-xl border border-accent/25 bg-accent/8 p-3.5 space-y-2.5">
            <p class="text-xs leading-relaxed opacity-80">
              用官方启动器打开一次正版游戏（进到标题画面即可），点击下方按钮即可在本机自动读取并完成登录：
            </p>
            <button
              type="button"
              class="btn-primary w-full py-2.5 text-xs"
              :disabled="authBusy"
              @click="handleImportFromRunningGame"
            >
              <Zap class="h-3.5 w-3.5" />
              {{ authBusy ? '正在读取并校验...' : '从运行中的正版游戏一键读取' }}
            </button>
          </div>

          <div class="flex items-center gap-2 text-[11px] opacity-45">
            <div class="h-px flex-1 bg-slate-500/20" />
            <span>或手动粘贴</span>
            <div class="h-px flex-1 bg-slate-500/20" />
          </div>

          <input
            v-model="tokenInput"
            type="password"
            class="input-field font-mono text-xs"
            placeholder="手动粘贴 AccessToken（eyJ...）"
            @keyup.enter="handleImportToken"
          />
          <div v-if="authError" class="rounded-lg bg-rose-500/10 px-3 py-2 text-xs text-rose-500">
            {{ authError }}
          </div>
          <div class="flex justify-end gap-2">
            <button type="button" class="btn-secondary px-4 py-2 text-xs" @click="closeAddModal">
              取消
            </button>
            <button
              type="button"
              class="btn-secondary px-4 py-2 text-xs"
              :disabled="authBusy"
              @click="handleImportToken"
            >
              验证并导入
            </button>
          </div>
        </div>

        <div v-else class="mt-4 space-y-3">
          <template v-if="!store.config?.msClientId?.trim()">
            <p class="text-xs leading-relaxed opacity-70">
              微软官方要求独立启动器使用自有 Azure 应用 Client ID。填入后即可直接跳转微软官方登录页完成授权。
            </p>
            <input
              v-model="clientIdInput"
              class="input-field font-mono text-xs"
              placeholder="粘贴 Azure OAuth Client ID"
              @keyup.enter="saveClientIdAndLogin"
            />
            <div v-if="authError" class="rounded-lg bg-rose-500/10 px-3 py-2 text-xs text-rose-500">
              {{ authError }}
            </div>
            <div class="flex justify-end gap-2">
              <button type="button" class="btn-secondary px-4 py-2 text-xs" @click="closeAddModal">
                取消
              </button>
              <button
                type="button"
                class="btn-primary px-4 py-2 text-xs"
                :disabled="authBusy"
                @click="saveClientIdAndLogin"
              >
                保存并前往微软登录
              </button>
            </div>
          </template>

          <template v-else>
            <div v-if="store.deviceCode" class="rounded-xl bg-accent/10 p-4 text-center space-y-2">
              <div class="text-xs opacity-70">
                已自动复制设备码并尝试打开微软登录页，请在浏览器输入：
              </div>
              <div class="font-mono text-2xl font-bold tracking-widest text-accent">
                {{ store.deviceCode.userCode }}
              </div>
              <button
                type="button"
                class="btn-secondary px-3.5 py-1.5 text-xs"
                @click="copyDeviceCode"
              >
                重新复制并打开微软登录页
              </button>
            </div>
            <div v-else-if="authBusy" class="py-5 text-center text-sm opacity-70">
              正在连接微软登录服务...
            </div>
            <div v-if="authError" class="rounded-lg bg-rose-500/10 px-3 py-2 text-xs text-rose-500">
              {{ authError }}
            </div>
            <div class="flex justify-end gap-2">
              <button type="button" class="btn-secondary px-4 py-2 text-xs" @click="closeAddModal">
                {{ authBusy ? '取消登录' : '关闭' }}
              </button>
              <button
                v-if="!authBusy"
                type="button"
                class="btn-primary px-4 py-2 text-xs"
                @click="handleMsDeviceLogin"
              >
                前往微软登录
              </button>
            </div>
          </template>
        </div>
      </div>
    </div>
  </div>
</template>
