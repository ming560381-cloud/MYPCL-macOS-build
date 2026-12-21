<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import { Globe, RefreshCw, Play, Download, ChevronDown, ChevronUp, ShieldCheck } from 'lucide-vue-next';
import type { RealmServerInfo } from '@shared/types';
import { store, notify, launchGame, refreshAccounts, updateConfig } from '../store';

const servers = ref<RealmServerInfo[]>([]);
const loading = ref(false);
const errorText = ref('');
const targetVersion = ref('1.21.4');
const selectedInstId = ref('');
const showConfig = ref(false);

const clientIdInput = ref(store.config?.msClientId ?? '');
const tokenInput = ref('');
const authBusy = ref(false);

const msAccount = computed(() => store.accounts.find((a) => a.type === 'microsoft') ?? null);

const compatibleInstances = computed(() => {
  const norm = targetVersion.value.trim().toLowerCase();
  return store.instances
    .filter((i) => i.isValid && i.minecraftVersion.trim().toLowerCase() === norm)
    .sort((a, b) => {
      const rank = (x: typeof a) => {
        if (x.id === store.config?.preferredRealmsInstanceId) return 0;
        if (x.loaderType === 'fabric' || x.loaderType === 'quilt' || x.loaderType === 'optifine') return 1;
        if (x.loaderType === 'vanilla') return 2;
        return 3;
      };
      return rank(a) - rank(b);
    });
});

async function refresh() {
  if (!msAccount.value) {
    servers.value = [];
    errorText.value = '';
    return;
  }
  loading.value = true;
  errorText.value = '';
  try {
    const res = await window.mypcl.realms.listWorlds();
    if (res.status !== 'success') {
      errorText.value = res.errorMessage || '获取 Realms 列表失败。';
      servers.value = [];
      return;
    }
    servers.value = res.servers;
    const activeVer = res.servers.find((s) => s.activeVersion)?.activeVersion;
    targetVersion.value = await window.mypcl.realms.resolveTargetVersion(activeVer);
    if (!compatibleInstances.value.some((i) => i.id === selectedInstId.value)) {
      selectedInstId.value = compatibleInstances.value[0]?.id ?? '';
    }
  } catch (e: any) {
    errorText.value = e?.message || '请求 Realms 失败。';
  } finally {
    loading.value = false;
  }
}

async function handleJoinRealm(realm: RealmServerInfo) {
  if (!realm.canJoin) return;
  if (!selectedInstId.value) {
    store.activeTab = 'download';
    notify(`请先下载安装 Minecraft ${targetVersion.value}`, 'info');
    return;
  }
  await updateConfig({ preferredRealmsInstanceId: selectedInstId.value });
  await launchGame({
    instanceId: selectedInstId.value,
    realmId: String(realm.id),
  });
}

async function saveClientId() {
  await updateConfig({ msClientId: clientIdInput.value.trim() });
  notify('已保存微软 Client ID', 'success');
}

async function importFromRunningGame() {
  authBusy.value = true;
  try {
    const acc = await window.mypcl.auth.importFromRunningGame();
    await refreshAccounts();
    notify(`已自动读取并登录正版账号：${acc.username}`, 'success');
    await refresh();
  } catch (e: any) {
    notify(typeof e === 'string' ? e : e?.message || '读取失败', 'error');
  } finally {
    authBusy.value = false;
  }
}

async function importToken() {
  if (!tokenInput.value.trim()) {
    notify('请先粘贴 Minecraft AccessToken', 'warning');
    return;
  }
  authBusy.value = true;
  try {
    const acc = await window.mypcl.auth.importAccessToken(tokenInput.value.trim());
    tokenInput.value = '';
    await refreshAccounts();
    notify(`已导入正版账号：${acc.username}`, 'success');
    await refresh();
  } catch (e: any) {
    notify(typeof e === 'string' ? e : e?.message || 'Token 校验失败', 'error');
  } finally {
    authBusy.value = false;
  }
}

async function startMsLogin() {
  authBusy.value = true;
  try {
    const acc = await window.mypcl.auth.startMicrosoftDeviceLogin();
    await refreshAccounts();
    notify(`正版登录成功：${acc.username}`, 'success');
    await refresh();
  } catch (e: any) {
    notify(typeof e === 'string' ? e : e?.message || '微软登录失败', 'error');
  } finally {
    authBusy.value = false;
  }
}

onMounted(async () => {
  targetVersion.value = await window.mypcl.realms.resolveTargetVersion();
  selectedInstId.value = compatibleInstances.value[0]?.id ?? '';
  if (msAccount.value) await refresh();
});
</script>

<template>
  <div class="flex h-full flex-col gap-4 overflow-y-auto pr-1">
    <!-- Top Control Card -->
    <div class="glass-card p-5">
      <div class="flex items-center justify-between gap-4">
        <div class="space-y-1 min-w-0">
          <div class="flex items-center gap-2">
            <Globe class="h-5 w-5 text-accent" />
            <h2 class="text-base font-bold">Minecraft Realms（官方 Java 版）</h2>
          </div>
          <div class="flex items-center gap-2 text-xs opacity-70">
            <ShieldCheck v-if="msAccount" class="h-3.5 w-3.5 text-emerald-500" />
            <span>
              {{ msAccount ? `当前正版：${msAccount.username}` : '尚未登录微软正版账号' }}
            </span>
          </div>
        </div>
        <button
          type="button"
          class="btn-primary shrink-0 px-4 py-2 text-sm"
          :disabled="loading"
          @click="refresh"
        >
          <RefreshCw class="h-4 w-4" :class="loading ? 'animate-spin' : ''" />
          刷新列表
        </button>
      </div>

      <div v-if="msAccount" class="mt-4 flex items-center gap-3">
        <span class="whitespace-nowrap text-xs font-medium opacity-70">启动客户端：</span>
        <select
          v-if="compatibleInstances.length"
          v-model="selectedInstId"
          class="input-field max-w-md text-xs"
        >
          <option v-for="inst in compatibleInstances" :key="inst.id" :value="inst.id">
            {{ inst.name }}（{{ inst.loaderType }} · MC {{ inst.minecraftVersion }}）
          </option>
        </select>
        <div v-else class="text-xs text-rose-500">
          本地暂未安装匹配版本（需 Minecraft {{ targetVersion }}），点击卡片右侧可直接跳转下载。
        </div>
      </div>
    </div>

    <!-- Not Signed In -->
    <div v-if="!msAccount" class="glass-card p-6 text-center space-y-3">
      <div class="mx-auto flex h-12 w-12 items-center justify-center rounded-2xl bg-accent/12 text-accent">
        <ShieldCheck class="h-6 w-6" />
      </div>
      <div class="text-base font-bold">需要微软正版账号</div>
      <p class="mx-auto max-w-md text-xs leading-relaxed opacity-65">
        官方 Realms 仅支持正版 Java 账号。你可以直接导入本人正版 AccessToken，或在配置 Azure Client ID 后使用微软 OAuth 登录。
      </p>
      <div class="flex justify-center gap-2 pt-1">
        <button
          type="button"
          class="btn-primary px-4 py-2 text-xs"
          :disabled="authBusy"
          @click="importFromRunningGame"
        >
          {{ authBusy ? '正在读取...' : '从运行中游戏一键读取' }}
        </button>
        <button type="button" class="btn-secondary px-4 py-2 text-xs" @click="showConfig = true">
          手动导入 / 配置
        </button>
      </div>
    </div>

    <!-- Error / Server List -->
    <div v-else class="glass-card p-5 space-y-3">
      <div v-if="errorText" class="rounded-xl bg-rose-500/10 border border-rose-500/25 px-4 py-3 text-xs text-rose-600 dark:text-rose-400">
        {{ errorText }}
      </div>

      <div v-if="loading" class="py-8 text-center text-sm opacity-60">
        正在从 Mojang Realms 获取服务器列表...
      </div>

      <div v-else-if="!servers.length && !errorText" class="py-8 text-center text-sm opacity-55">
        当前正版账号下暂无拥有或受邀的 Java Realms 服务器。
      </div>

      <div
        v-for="r in servers"
        :key="r.id"
        class="glass-card-hover flex items-center justify-between gap-4 rounded-2xl bg-white/55 dark:bg-white/[0.04] border border-white/70 dark:border-white/10 p-4"
      >
        <div class="min-w-0 flex-1 space-y-1">
          <div class="flex items-center gap-2">
            <span class="truncate text-[15px] font-bold">{{ r.cleanName }}</span>
            <span
              class="rounded-full px-2 py-0.5 text-[10.5px] font-semibold text-white"
              :class="r.expired ? 'bg-rose-500' : r.state === 'OPEN' ? 'bg-emerald-500' : 'bg-slate-500'"
            >
              {{ r.expired ? '已过期' : r.state === 'OPEN' ? '开启中' : '已关闭' }}
            </span>
          </div>
          <div class="truncate text-xs opacity-75">
            {{ r.cleanMotd || (r.minigameName ? `小游戏：${r.minigameName}` : 'Minecraft Java Realms') }}
          </div>
          <div class="text-[11.5px] opacity-60" :title="r.onlinePlayers.join(', ') || '当前无人在线'">
            服主：{{ r.owner || '-' }} · 在线：{{ r.onlinePlayers.length }} / {{ r.maxPlayers }}
            <span v-if="r.activeVersion"> · MC {{ r.activeVersion }}</span>
          </div>
        </div>

        <button
          type="button"
          class="btn-primary shrink-0 px-4 py-2 text-xs"
          :disabled="!r.canJoin"
          @click="handleJoinRealm(r)"
        >
          <Play v-if="selectedInstId" class="h-3.5 w-3.5 fill-current" />
          <Download v-else class="h-3.5 w-3.5" />
          {{ !r.canJoin ? '不可进入' : selectedInstId ? '进入 Realm' : `下载 ${targetVersion}` }}
        </button>
      </div>
    </div>

    <!-- Collapsible Auth Config Card -->
    <div class="glass-card overflow-hidden">
      <button
        type="button"
        class="flex w-full items-center justify-between px-5 py-3.5 text-sm font-semibold hover:bg-white/40 dark:hover:bg-white/5 transition"
        @click="showConfig = !showConfig"
      >
        <span>正版凭据与 OAuth 配置</span>
        <ChevronUp v-if="showConfig" class="h-4 w-4 opacity-60" />
        <ChevronDown v-else class="h-4 w-4 opacity-60" />
      </button>
      <div v-if="showConfig" class="border-t border-slate-500/10 p-5 space-y-3">
        <div class="grid grid-cols-[130px_1fr_auto] items-center gap-3">
          <span class="text-xs opacity-75">导入正版 Token</span>
          <input
            v-model="tokenInput"
            type="password"
            class="input-field font-mono text-xs"
            placeholder="粘贴本人 Minecraft AccessToken（自动识别角色）"
            @keyup.enter="importToken"
          />
          <button type="button" class="btn-primary px-3.5 py-2 text-xs" :disabled="authBusy" @click="importToken">
            {{ authBusy ? '校验中...' : '验证导入' }}
          </button>
        </div>
        <div class="grid grid-cols-[130px_1fr_auto] items-center gap-3">
          <span class="text-xs opacity-75">微软 Client ID</span>
          <input v-model="clientIdInput" class="input-field text-xs" placeholder="填入已获批的 Azure Client ID" />
          <div class="flex gap-2">
            <button type="button" class="btn-secondary px-3.5 py-2 text-xs" @click="saveClientId">保存</button>
            <button type="button" class="btn-primary px-3.5 py-2 text-xs" :disabled="authBusy" @click="startMsLogin">
              {{ authBusy ? '登录中...' : '微软登录' }}
            </button>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>
