import { reactive } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import type { AccentPreset } from '@shared/types';
import bgHolo from './assets/themes/holo.jpg';
import bgGold from './assets/themes/gold.jpg';
import bgEnchant from './assets/themes/enchant.jpg';
import bgDiamond from './assets/themes/diamond.jpg';
import bgCorona from './assets/themes/corona.jpg';
import bgAbyss from './assets/themes/abyss.jpg';
import bgGenesis from './assets/themes/genesis.jpg';

export interface PrestigeThemeMeta {
  id: AccentPreset;
  name: string;
  rarity: string;
  code: string;
  desc: string;
  clue: string;
  grad: string;
  main: string;
  glow: string;
  sparkle: string;
  onGrad: string;
  bgImage: string;
  /** Whether the underlying illustration is naturally bright (affects light/dark scrim) */
  brightArt?: boolean;
}

export const PRESTIGE_THEMES: PrestigeThemeMeta[] = [
  {
    id: 'holo',
    name: '镭射全息',
    rarity: 'SR · 全息',
    code: 'PRISM // 01',
    desc: '莫兰迪虹彩水晶与镜面云水',
    clue: '集齐 5 张不同皮肤并累计切换 10 次',
    grad: 'linear-gradient(125deg, #6366f1, #8b5cf6, #ec4899, #0ea5e9)',
    main: '#7c3aed',
    glow: 'rgba(139, 92, 246, 0.30)',
    sparkle: '#e9d5ff',
    onGrad: '#ffffff',
    bgImage: bgHolo,
    brightArt: true,
  },
  {
    id: 'gold',
    name: '至臻黑金',
    rarity: 'SSR · 至臻',
    code: 'OBSIDIAN // 02',
    desc: '黑曜大理石神殿与香槟金细纹',
    clue: '累计启动游戏 30 次且游玩满 20 小时',
    grad: 'linear-gradient(125deg, #3f311b, #a1782c, #d4a64a, #5c4520)',
    main: '#c5983e',
    glow: 'rgba(197, 152, 62, 0.32)',
    sparkle: '#fde68a',
    onGrad: '#ffffff',
    bgImage: bgGold,
  },
  {
    id: 'enchant',
    name: '附魔紫曜',
    rarity: 'UR · 附魔',
    code: 'NETHER // 03',
    desc: '暮紫石柱祭坛与柔和光柱',
    clue: '拥有 ≥3 个实例（含 2 个 Mod 实例）且 ≥30 个 Mod',
    grad: 'linear-gradient(125deg, #3b1c6e, #6d28d9, #a855f7, #4c1d95)',
    main: '#9333ea',
    glow: 'rgba(147, 51, 234, 0.34)',
    sparkle: '#e9d5ff',
    onGrad: '#ffffff',
    bgImage: bgEnchant,
  },
  {
    id: 'diamond',
    name: '棱镜冰钻',
    rarity: 'SR · 折射',
    code: 'GLACIER // 04',
    desc: '冰晶拱门远眺雪山与淡青极光',
    clue: '开启飘雪启动 7 天，并砸中小溺尸 10 次',
    grad: 'linear-gradient(125deg, #0369a1, #0ea5e9, #38bdf8, #4f46e5)',
    main: '#0284c7',
    glow: 'rgba(14, 165, 233, 0.30)',
    sparkle: '#bae6fd',
    onGrad: '#ffffff',
    bgImage: bgDiamond,
    brightArt: true,
  },
  {
    id: 'corona',
    name: '日冕熔焰',
    rarity: 'SSR · 炽焰',
    code: 'ECLIPSE // 05',
    desc: '暮绯日全食与静谧火山云海',
    clue: '与好友联机 5 天，且单次联机满 30 分钟',
    grad: 'linear-gradient(125deg, #7f1d1d, #c2410c, #d97706, #991b1b)',
    main: '#ea580c',
    glow: 'rgba(234, 88, 12, 0.32)',
    sparkle: '#fed7aa',
    onGrad: '#ffffff',
    bgImage: bgCorona,
  },
  {
    id: 'abyss',
    name: '深海星磷',
    rarity: 'UR · 秘境',
    code: 'TRENCH // 06',
    desc: '静谧透光海沟与微光水母',
    clue: '深夜（23:00-05:00）深色模式游玩 3 次（每次 ≥15 分钟）',
    grad: 'linear-gradient(125deg, #0f4c5c, #0e7490, #0d9488, #3730a3)',
    main: '#0d9488',
    glow: 'rgba(13, 148, 136, 0.30)',
    sparkle: '#99f6e4',
    onGrad: '#ffffff',
    bgImage: bgAbyss,
  },
];

export const GENESIS_THEME: PrestigeThemeMeta = {
  id: 'genesis',
  name: '星穹创世',
  rarity: 'LEGEND · 终极隐藏',
  code: 'CELESTIA // ∞',
  desc: '云海星象观星台 · 专属贴地星盘',
  clue: '集齐上方全部 6 张典藏闪卡后自动唤醒',
  grad: 'linear-gradient(120deg, #4338ca, #7c3aed, #b45309, #0e7490)',
  main: '#d97706',
  glow: 'rgba(217, 119, 6, 0.34)',
  sparkle: '#fef3c7',
  onGrad: '#ffffff',
  bgImage: bgGenesis,
};

export function getPrestigeMeta(id?: string): PrestigeThemeMeta | null {
  if (!id) return null;
  if (id === GENESIS_THEME.id) return GENESIS_THEME;
  return PRESTIGE_THEMES.find((t) => t.id === id) ?? null;
}

export const ALL_SECRET_IDS: AccentPreset[] = [
  ...PRESTIGE_THEMES.map((t) => t.id),
  GENESIS_THEME.id,
];

interface LiveDiskStats {
  instanceCount: number;
  modInstanceCount: number;
  modCount: number;
  skinCount: number;
}

export const achState = reactive({
  loaded: false,
  unlocked: [] as string[],
  skinSwitchCount: 0,
  launchCount: 0,
  playMinutes: 0,
  snowLaunchDays: [] as string[],
  drownedBonkCount: 0,
  mpDays: [] as string[],
  mpMaxSessionMinutes: 0,
  midnightSessions: 0,
  live: {
    instanceCount: 0,
    modInstanceCount: 0,
    modCount: 0,
    skinCount: 0,
  } as LiveDiskStats,
  revealQueue: [] as PrestigeThemeMeta[],
});

let lastBonkTs = 0;
let activeGameStartTs: number | null = null;
let activeGameIsMidnightDark = false;
let activeGameMidnightCounted = false;
let activeMpPeerStartTs: number | null = null;

function todayKey(): string {
  const d = new Date();
  const y = d.getFullYear();
  const m = String(d.getMonth() + 1).padStart(2, '0');
  const day = String(d.getDate()).padStart(2, '0');
  return `${y}-${m}-${day}`;
}

function isMidnightHour(): boolean {
  const h = new Date().getHours();
  return h >= 23 || h < 5;
}

export async function loadAchievements(): Promise<void> {
  try {
    const raw = await invoke<Record<string, any>>('ach_get_state');
    achState.unlocked = Array.isArray(raw.unlocked) ? raw.unlocked : [];
    achState.skinSwitchCount = Number(raw.skinSwitchCount || 0);
    achState.launchCount = Number(raw.launchCount || 0);
    achState.playMinutes = Number(raw.playMinutes || 0);
    achState.snowLaunchDays = Array.isArray(raw.snowLaunchDays) ? raw.snowLaunchDays : [];
    achState.drownedBonkCount = Number(raw.drownedBonkCount || 0);
    achState.mpDays = Array.isArray(raw.mpDays) ? raw.mpDays : [];
    achState.mpMaxSessionMinutes = Number(raw.mpMaxSessionMinutes || 0);
    achState.midnightSessions = Number(raw.midnightSessions || 0);
    if (raw._live) {
      achState.live = {
        instanceCount: Number(raw._live.instanceCount || 0),
        modInstanceCount: Number(raw._live.modInstanceCount || 0),
        modCount: Number(raw._live.modCount || 0),
        skinCount: Number(raw._live.skinCount || 0),
      };
    }
    achState.loaded = true;
    evaluateUnlocks(false);
  } catch {
    achState.loaded = true;
  }
}

async function saveAchievements(): Promise<void> {
  try {
    await invoke('ach_save_state', {
      payload: {
        unlocked: [...achState.unlocked],
        skinSwitchCount: achState.skinSwitchCount,
        launchCount: achState.launchCount,
        playMinutes: achState.playMinutes,
        snowLaunchDays: [...achState.snowLaunchDays],
        drownedBonkCount: achState.drownedBonkCount,
        mpDays: [...achState.mpDays],
        mpMaxSessionMinutes: achState.mpMaxSessionMinutes,
        midnightSessions: achState.midnightSessions,
      },
    });
  } catch {
    // ignore transient write errors
  }
}

function tryUnlock(id: AccentPreset, meta: PrestigeThemeMeta, notifyModal: boolean): boolean {
  if (achState.unlocked.includes(id)) return false;
  achState.unlocked.push(id);
  if (notifyModal) {
    achState.revealQueue.push(meta);
  }
  return true;
}

export function evaluateUnlocks(notifyModal = true): void {
  if (!achState.loaded) return;
  let changed = false;

  if (achState.live.skinCount >= 5 && achState.skinSwitchCount >= 10) {
    changed = tryUnlock('holo', PRESTIGE_THEMES[0], notifyModal) || changed;
  }
  if (achState.launchCount >= 30 && achState.playMinutes >= 1200) {
    changed = tryUnlock('gold', PRESTIGE_THEMES[1], notifyModal) || changed;
  }
  if (
    achState.live.instanceCount >= 3 &&
    achState.live.modInstanceCount >= 2 &&
    achState.live.modCount >= 30
  ) {
    changed = tryUnlock('enchant', PRESTIGE_THEMES[2], notifyModal) || changed;
  }
  if (achState.snowLaunchDays.length >= 7 && achState.drownedBonkCount >= 10) {
    changed = tryUnlock('diamond', PRESTIGE_THEMES[3], notifyModal) || changed;
  }
  if (achState.mpDays.length >= 5 && achState.mpMaxSessionMinutes >= 30) {
    changed = tryUnlock('corona', PRESTIGE_THEMES[4], notifyModal) || changed;
  }
  if (achState.midnightSessions >= 3) {
    changed = tryUnlock('abyss', PRESTIGE_THEMES[5], notifyModal) || changed;
  }

  const allSix = PRESTIGE_THEMES.every((t) => achState.unlocked.includes(t.id));
  if (allSix) {
    changed = tryUnlock('genesis', GENESIS_THEME, notifyModal) || changed;
  }

  if (changed) {
    void saveAchievements();
  }
}

export function isThemeUnlocked(id: AccentPreset): boolean {
  if (!ALL_SECRET_IDS.includes(id)) return true;
  return achState.unlocked.includes(id);
}

export function getPrestigeProgress(id: AccentPreset): {
  unlocked: boolean;
  pct: number;
  label: string;
} {
  const unlocked = isThemeUnlocked(id);
  if (unlocked) {
    return { unlocked: true, pct: 100, label: '已解锁' };
  }
  switch (id) {
    case 'holo': {
      const s = Math.min(1, achState.live.skinCount / 5);
      const sw = Math.min(1, achState.skinSwitchCount / 10);
      return {
        unlocked: false,
        pct: Math.round(((s + sw) / 2) * 100),
        label: `皮肤 ${achState.live.skinCount}/5 · 切换 ${achState.skinSwitchCount}/10`,
      };
    }
    case 'gold': {
      const l = Math.min(1, achState.launchCount / 30);
      const h = Math.min(1, achState.playMinutes / 1200);
      return {
        unlocked: false,
        pct: Math.round(((l + h) / 2) * 100),
        label: `启动 ${achState.launchCount}/30 · ${(achState.playMinutes / 60).toFixed(1)}/20h`,
      };
    }
    case 'enchant': {
      const i = Math.min(1, achState.live.instanceCount / 3);
      const mi = Math.min(1, achState.live.modInstanceCount / 2);
      const m = Math.min(1, achState.live.modCount / 30);
      return {
        unlocked: false,
        pct: Math.round(((i + mi + m) / 3) * 100),
        label: `实例 ${achState.live.instanceCount}/3 · Mod ${achState.live.modCount}/30`,
      };
    }
    case 'diamond': {
      const d = Math.min(1, achState.snowLaunchDays.length / 7);
      const b = Math.min(1, achState.drownedBonkCount / 10);
      return {
        unlocked: false,
        pct: Math.round(((d + b) / 2) * 100),
        label: `飘雪 ${achState.snowLaunchDays.length}/7天 · 砸中 ${achState.drownedBonkCount}/10`,
      };
    }
    case 'corona': {
      const d = Math.min(1, achState.mpDays.length / 5);
      const m = Math.min(1, achState.mpMaxSessionMinutes / 30);
      return {
        unlocked: false,
        pct: Math.round(((d + m) / 2) * 100),
        label: `联机 ${achState.mpDays.length}/5天 · 最长 ${achState.mpMaxSessionMinutes}/30m`,
      };
    }
    case 'abyss': {
      return {
        unlocked: false,
        pct: Math.round(Math.min(1, achState.midnightSessions / 3) * 100),
        label: `深夜 ${achState.midnightSessions}/3 次`,
      };
    }
    case 'genesis': {
      const count = PRESTIGE_THEMES.filter((t) => achState.unlocked.includes(t.id)).length;
      return {
        unlocked: false,
        pct: Math.round((count / 6) * 100),
        label: `已集齐 ${count} / 6`,
      };
    }
    default:
      return { unlocked: true, pct: 100, label: '' };
  }
}

export function dismissCurrentReveal(): void {
  achState.revealQueue.shift();
}

export function recordSkinSwitch(): void {
  achState.skinSwitchCount += 1;
  void loadAchievements().then(() => {
    evaluateUnlocks(true);
    void saveAchievements();
  });
}

export function recordGameLaunch(snowEnabled: boolean, isDark: boolean): void {
  achState.launchCount += 1;
  if (snowEnabled) {
    const today = todayKey();
    if (!achState.snowLaunchDays.includes(today)) {
      achState.snowLaunchDays.push(today);
    }
  }
  activeGameStartTs = Date.now();
  activeGameIsMidnightDark = isDark && isMidnightHour();
  activeGameMidnightCounted = false;
  evaluateUnlocks(true);
  void saveAchievements();
}

export function tickPlayMinute(gameRunning: boolean, hasRemotePeer: boolean): void {
  if (!achState.loaded) return;
  let dirty = false;

  if (gameRunning) {
    achState.playMinutes += 1;
    dirty = true;
    if (
      activeGameStartTs &&
      activeGameIsMidnightDark &&
      !activeGameMidnightCounted &&
      Date.now() - activeGameStartTs >= 15 * 60 * 1000
    ) {
      activeGameMidnightCounted = true;
      achState.midnightSessions += 1;
    }
  } else {
    activeGameStartTs = null;
  }

  if (hasRemotePeer) {
    const today = todayKey();
    if (!achState.mpDays.includes(today)) {
      achState.mpDays.push(today);
      dirty = true;
    }
    if (!activeMpPeerStartTs) {
      activeMpPeerStartTs = Date.now();
    } else {
      const mins = Math.floor((Date.now() - activeMpPeerStartTs) / 60000);
      if (mins > achState.mpMaxSessionMinutes) {
        achState.mpMaxSessionMinutes = mins;
        dirty = true;
      }
    }
  } else {
    activeMpPeerStartTs = null;
  }

  if (dirty) {
    evaluateUnlocks(true);
    void saveAchievements();
  }
}

/**
 * Whack-a-Drowned click handler. Enforces a 10-second cooldown so progress
 * is earned across distinct appearances rather than spam-clicking.
 */
export function recordDrownedBonk(): { counted: boolean; count: number } {
  const now = Date.now();
  if (now - lastBonkTs < 10_000) {
    return { counted: false, count: achState.drownedBonkCount };
  }
  lastBonkTs = now;
  achState.drownedBonkCount += 1;
  evaluateUnlocks(true);
  void saveAchievements();
  return { counted: true, count: achState.drownedBonkCount };
}
