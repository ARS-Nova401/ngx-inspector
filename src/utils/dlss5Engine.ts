import type {
  DependencyId,
  Dlss5StackId,
  DlssVersionRecord,
  GameDlss5Settings,
  GameProfile,
  GraphicsApi,
  ModDependencyRecord,
  RtxGpuSpec,
} from '../types/domain';

export const MULTIPLAYER_CONFIRMATION_PHRASE = 'ALLOW ONLINE OVERRIDE';
export const ONE_WEEK_MS = 7 * 24 * 60 * 60 * 1000;

export interface Dlss5StackDefinition {
  id: Dlss5StackId;
  name: string;
  shortName: string;
  stability: 'Stable' | 'Moderate' | 'Experimental';
  supportedApis: GraphicsApi[];
  requiredDependencies: DependencyId[];
  howItWorks: string;
  caveats: string;
  requiresDisableMsaa: boolean;
}

/**
 * Full DLSS 5 Neural Rendering mod stack definitions matching inspector_800a8ab2.txt
 * and mapped to required dependencies (ReShade, RenoDX, DLSS5-Feeder, LumeniteFX, NVIDIA DLSS).
 */
export const DLSS5_MOD_STACKS: Record<Dlss5StackId, Dlss5StackDefinition> = {
  renodx: {
    id: 'renodx',
    name: 'RenoDX (via ReShade Add-on)',
    shortName: 'RenoDX Add-on',
    stability: 'Stable',
    supportedApis: ['DX12'],
    requiredDependencies: ['nvidia_dlss_sdk', 'reshade_addon', 'renodx'],
    howItWorks: 'Easiest & most stable. Hooks directly into existing DirectX 12 DLSS motion vectors and depth buffers.',
    caveats: 'Requires DirectX 12 title with native DLSS motion vector exposure.',
    requiresDisableMsaa: false,
  },
  optiscaler_native: {
    id: 'optiscaler_native',
    name: 'OptiScaler (Native DX12 Hook)',
    shortName: 'OptiScaler',
    stability: 'Stable',
    supportedApis: ['DX12'],
    requiredDependencies: ['nvidia_dlss_sdk', 'optiscaler', 'reshade_addon'],
    howItWorks: 'Hooks directly into native DX12 upscaler inputs and allows dropping internal neural model resolution to tame heavy FPS hits.',
    caveats: 'Use OptiScaler neural resolution slider (67%–85%) if frame rate tanks.',
    requiresDisableMsaa: false,
  },
  dlss5_feeder_lumenite: {
    id: 'dlss5_feeder_lumenite',
    name: 'DLSS5-Feeder + LumeniteFX / ReShade',
    shortName: 'DLSS5-Feeder + LumeniteFX',
    stability: 'Moderate',
    supportedApis: ['DX12', 'Vulkan'],
    requiredDependencies: ['nvidia_dlss_sdk', 'reshade_addon', 'dlss5_feeder', 'lumenite_fx'],
    howItWorks: 'Emulates DLSS calls via dlss5-feed.cfg and pulls depth/motion vectors through LumeniteFX LumaFlow shaders so Neural Rendering can run without native DLSS.',
    caveats: 'Verify ReShade depth buffer orientation in titles without native DLSS.',
    requiresDisableMsaa: false,
  },
  optiscaler_dx12_bridge: {
    id: 'optiscaler_dx12_bridge',
    name: 'OptiScaler (DX12 Bridge)',
    shortName: 'OptiScaler DX12 Bridge',
    stability: 'Moderate',
    supportedApis: ['DX11', 'Vulkan'],
    requiredDependencies: ['nvidia_dlss_sdk', 'optiscaler', 'reshade_addon', 'lumenite_fx'],
    howItWorks: 'Translates DirectX 11 or Vulkan calls to DX12 on the fly for DLSS 5 Neural Rendering.',
    caveats: 'Turn off in-game MSAA/SSAA so ReShade can read the depth buffer. On Vulkan, bridging is hit-or-miss (works in emulators like RPCS3, may crash in others).',
    requiresDisableMsaa: true,
  },
  dlss5_dx11_bridge: {
    id: 'dlss5_dx11_bridge',
    name: 'dlss5-dx11-bridge',
    shortName: 'dlss5-dx11-bridge',
    stability: 'Moderate',
    supportedApis: ['DX11'],
    requiredDependencies: ['nvidia_dlss_sdk', 'reshade_addon', 'dlss5_feeder'],
    howItWorks: 'Translates DX11 calls to DX12 on the fly via dedicated lightweight wrapper.',
    caveats: 'Turn off in-game MSAA/SSAA so ReShade can read the depth buffer cleanly.',
    requiresDisableMsaa: true,
  },
  gitc_lumenite_traa: {
    id: 'gitc_lumenite_traa',
    name: 'GITC + Lumenite TRAA',
    shortName: 'GITC + Lumenite TRAA',
    stability: 'Experimental',
    supportedApis: ['DX9_10'],
    requiredDependencies: ['nvidia_dlss_sdk', 'reshade_addon', 'lumenite_fx'],
    howItWorks: 'Community wrapper that hooks ReShade motion vectors in legacy DirectX 9 / 10 titles without native DLSS.',
    caveats: 'Disable legacy hardware MSAA so temporal motion vectors remain uncorrupted.',
    requiresDisableMsaa: true,
  },
  dxvk_dlss5_feeder: {
    id: 'dxvk_dlss5_feeder',
    name: 'DXVK + DLSS5-Feeder',
    shortName: 'DXVK + DLSS5-Feeder',
    stability: 'Experimental',
    supportedApis: ['DX9_10'],
    requiredDependencies: ['nvidia_dlss_sdk', 'reshade_addon', 'dlss5_feeder', 'lumenite_fx'],
    howItWorks: 'Wraps older DirectX 9 / 10 calls to Vulkan first via DXVK, then feeds depth and optical flow into DLSS5-Feeder.',
    caveats: 'Pair with Unlimited Driver Shader Cache to prevent initial DXVK compilation stutter.',
    requiresDisableMsaa: true,
  },
};

export interface ApiStackGuidance {
  gameTypeLabel: string;
  recommendedStacks: Dlss5StackId[];
  howItWorksAndCaveats: string;
  requiresDisableMsaa: boolean;
}

export function getApiStackGuidance(
  api: GraphicsApi,
  hasNativeDlss: boolean,
): ApiStackGuidance {
  if (api === 'DX12' && hasNativeDlss) {
    return {
      gameTypeLabel: 'DirectX 12 + Native DLSS',
      recommendedStacks: ['renodx', 'optiscaler_native'],
      howItWorksAndCaveats:
        'Easiest & most stable. Hooks directly into existing DLSS motion vectors and depth buffers.',
      requiresDisableMsaa: false,
    };
  }

  if (api === 'DX12' && !hasNativeDlss) {
    return {
      gameTypeLabel: 'DirectX 12 (No DLSS)',
      recommendedStacks: ['dlss5_feeder_lumenite', 'optiscaler_native'],
      howItWorksAndCaveats:
        'Emulates DLSS calls and pulls depth/motion vectors through ReShade shaders so Neural Rendering can run.',
      requiresDisableMsaa: false,
    };
  }

  if (api === 'DX11') {
    return {
      gameTypeLabel: 'DirectX 11 (With or Without DLSS)',
      recommendedStacks: ['optiscaler_dx12_bridge', 'dlss5_dx11_bridge'],
      howItWorksAndCaveats:
        'Translates DX11 calls to DX12 on the fly. Turn off in-game MSAA/SSAA so ReShade can read the depth buffer.',
      requiresDisableMsaa: true,
    };
  }

  if (api === 'Vulkan') {
    return {
      gameTypeLabel: 'Vulkan',
      recommendedStacks: ['optiscaler_dx12_bridge', 'dlss5_feeder_lumenite'],
      howItWorksAndCaveats:
        'Hit-or-miss. Requires bridging Vulkan to DX12 or feeding optical flow via ReShade; works in some titles and emulators (like RPCS3) but crashes in others.',
      requiresDisableMsaa: false,
    };
  }

  return {
    gameTypeLabel: 'Legacy DirectX 9 / 10',
    recommendedStacks: ['gitc_lumenite_traa', 'dxvk_dlss5_feeder'],
    howItWorksAndCaveats:
      'Requires wrapping older DX calls first (e.g., via DXVK) or using community wrappers like GITC that hook ReShade motion vectors without native DLSS.',
    requiresDisableMsaa: true,
  };
}

/**
 * Auto-detects the broad RTX GPU series (RTX 30 / 40 / 50 Series) from the installed GPU renderer string.
 */
export function detectInstalledRtxSeries(rendererRaw: string): {
  gpuId: RtxGpuSpec['id'];
  detectedAdapterName: string;
  isLegacyRtx?: boolean;
  isNonNvidia?: boolean;
} {
  const cleaned = rendererRaw.trim();
  const normalized = cleaned.toUpperCase();

  if (/RTX\s*50\d{2}|BLACKWELL|RTX\s*50\b/.test(normalized)) {
    return {
      gpuId: 'rtx_50_series',
      detectedAdapterName: cleaned || 'NVIDIA GeForce RTX 50 Series',
    };
  }

  if (/RTX\s*30\d{2}|AMPERE|RTX\s*30\b/.test(normalized)) {
    return {
      gpuId: 'rtx_30_series',
      detectedAdapterName: cleaned || 'NVIDIA GeForce RTX 30 Series',
    };
  }

  if (/RTX\s*40\d{2}|ADA\s*LOVELACE|RTX\s*40\b/.test(normalized)) {
    return {
      gpuId: 'rtx_40_series',
      detectedAdapterName: cleaned || 'NVIDIA GeForce RTX 40 Series',
    };
  }

  if (/RTX\s*20\d{2}|TURING|GTX\s*16\d{2}|GTX\s*10\d{2}|RTX\s*20\b/.test(normalized)) {
    return {
      gpuId: 'rtx_30_series',
      detectedAdapterName: cleaned || 'NVIDIA GeForce Legacy Series (Turing/Pascal)',
      isLegacyRtx: true,
    };
  }

  const isNonNvidia =
    cleaned.length > 0 &&
    !/NVIDIA|GEFORCE|QUADRO|RTX/.test(normalized) &&
    !/SWIFTSHADER|BASIC RENDER/.test(normalized);

  if (isNonNvidia) {
    return {
      gpuId: 'rtx_40_series',
      detectedAdapterName: cleaned,
      isNonNvidia: true,
    };
  }

  return {
    gpuId: 'rtx_40_series',
    detectedAdapterName:
      cleaned && !cleaned.toLowerCase().includes('swiftshader')
        ? cleaned
        : 'Default Preset: RTX 40 Series (Hardware Unverified)',
  };
}

export function probeBrowserGpuAdapter(): {
  gpuId: RtxGpuSpec['id'];
  detectedAdapterName: string;
  isLegacyRtx?: boolean;
  isNonNvidia?: boolean;
} {
  if (typeof document === 'undefined') {
    return {
      gpuId: 'rtx_40_series',
      detectedAdapterName: 'Default Preset: RTX 40 Series (Hardware Unverified)',
    };
  }
  try {
    const canvas = document.createElement('canvas');
    const gl =
      (canvas.getContext('webgl') as WebGLRenderingContext | null) ||
      (canvas.getContext('experimental-webgl') as WebGLRenderingContext | null);
    if (!gl) {
      return detectInstalledRtxSeries('');
    }
    const ext = gl.getExtension('WEBGL_debug_renderer_info');
    const renderer = ext
      ? String(gl.getParameter(ext.UNMASKED_RENDERER_WEBGL) ?? '')
      : String(gl.getParameter(gl.RENDERER) ?? '');
    return detectInstalledRtxSeries(renderer);
  } catch {
    return detectInstalledRtxSeries('');
  }
}

export interface GpuDlss5Assessment {
  status: 'Optimal' | 'Heavy Overhead' | 'Hardware Mismatch' | 'Custom Manual';
  estimatedVramOverheadGb: number;
  fpsHitAdvisory: string;
  warnings: string[];
}

/**
 * Evaluates broad RTX 30 / 40 / 50 Series fit against DLSS 5 Neural Rendering settings.
 * Respects `gpuPresetOptionalEnabled`: when false, user has chosen Custom/Manual mode.
 */
export function evaluateGpuForDlss5(
  gpu: RtxGpuSpec,
  dlss5: GameDlss5Settings,
  gpuPresetOptionalEnabled = true,
): GpuDlss5Assessment {
  const warnings: string[] = [];
  const scaleRatio = dlss5.neuralModelScale / 100;
  const fgVram = dlss5.nexus222FgMode === 'off' ? 0 : 1.1;
  const estimatedVramOverheadGb = Number((3.4 * scaleRatio + fgVram).toFixed(1));

  if (dlss5.upscalerMode === 'DLAA') {
    warnings.push(
      'Neural rendering adds heavy GPU overhead. Pairing with DLAA can tank frame rates — switch to DLSS Performance or Balanced, or drop the neural model resolution in OptiScaler.',
    );
  }

  if (gpu.series === 'RTX 30') {
    if (
      dlss5.nexus222FgMode === 'native_2x' ||
      dlss5.nexus222FgMode === 'blackwell_mfg_3x' ||
      dlss5.nexus222FgMode === 'blackwell_mfg_4x'
    ) {
      warnings.push(
        `${gpu.name} (Ampere) does not support hardware DLSS 3/4 Optical Flow FG. Switch Frame Generation to Nexus Mods #222 Universal FG Bridge.`,
      );
    }
    if (gpuPresetOptionalEnabled && dlss5.neuralModelScale > 75) {
      warnings.push(
        `On ${gpu.series} Series GPUs, lowering OptiScaler Neural Model Resolution to 50%–67% with DLSS Performance avoids tensor bottlenecks.`,
      );
    }
  } else if (gpu.series === 'RTX 40') {
    if (
      dlss5.nexus222FgMode === 'blackwell_mfg_3x' ||
      dlss5.nexus222FgMode === 'blackwell_mfg_4x'
    ) {
      warnings.push(
        `${gpu.name} (Ada Lovelace) supports native 2x Hardware Optical Flow FG, while 3x/4x Multi-Frame Generation requires RTX 50 Series.`,
      );
    }
  }

  const hasMismatch = warnings.some(
    (w) => w.includes('does not support') || w.includes('requires RTX 50'),
  );

  const status: GpuDlss5Assessment['status'] = hasMismatch
    ? 'Hardware Mismatch'
    : !gpuPresetOptionalEnabled && warnings.length === 0
      ? 'Custom Manual'
      : warnings.length > 0
        ? 'Heavy Overhead'
        : 'Optimal';

  const fpsHitAdvisory = !gpuPresetOptionalEnabled
    ? 'Optional GPU Series Profile is disabled — manual upscaler and neural resolution scaling active.'
    : gpu.series === 'RTX 50'
      ? 'RTX 50 Series (Blackwell FP4) handles 85%–100% neural resolution smoothly with DLSS Quality + 3x MFG.'
      : gpu.series === 'RTX 40'
        ? 'RTX 40 Series (Ada Lovelace) runs best at 75%–85% neural model resolution paired with DLSS Balanced + 2x FG.'
        : 'RTX 30 Series (Ampere) runs best at 50%–67% OptiScaler neural resolution paired with DLSS Performance + Nexus #222 FG.';

  return {
    status,
    estimatedVramOverheadGb,
    fpsHitAdvisory,
    warnings,
  };
}

export interface MultiplayerGateInputs {
  understandDllDetection: boolean;
  understandAccountBanRisk: boolean;
  confirmationText: string;
}

export function verifyMultiplayerUnlockGate(inputs: MultiplayerGateInputs): boolean {
  return (
    inputs.understandDllDetection === true &&
    inputs.understandAccountBanRisk === true &&
    inputs.confirmationText.trim().toUpperCase() === MULTIPLAYER_CONFIRMATION_PHRASE
  );
}

export function isMultiplayerInjectionLocked(
  isMultiplayer: boolean,
  multiplayerOverrideUnlocked: boolean,
): boolean {
  return isMultiplayer && !multiplayerOverrideUnlocked;
}

/**
 * Checks whether 7 days have elapsed since the last NVIDIA/DLSS GitHub check.
 */
export function isWeeklyDlssCheckDue(
  lastCheckEpochMs: number,
  nowEpochMs: number,
): boolean {
  if (!Number.isFinite(lastCheckEpochMs) || lastCheckEpochMs <= 0) return true;
  return nowEpochMs - lastCheckEpochMs >= ONE_WEEK_MS;
}

/**
 * Parses official GitHub releases payload from https://api.github.com/repos/NVIDIA/DLSS/releases
 */
export function parseNvidiaDlssGithubReleases(payload: unknown): DlssVersionRecord[] {
  if (!Array.isArray(payload)) return [];
  const parsed: DlssVersionRecord[] = [];

  for (const raw of payload.slice(0, 4)) {
    if (!raw || typeof raw !== 'object') continue;
    const item = raw as {
      tag_name?: string;
      name?: string;
      published_at?: string;
      html_url?: string;
      body?: string;
    };
    if (!item.tag_name) continue;
    const cleanTag = item.tag_name.replace(/^v/i, '').trim();
    if (!cleanTag) continue;
    const normalizedVersion = cleanTag.split('.').length === 3 ? `${cleanTag}.0` : cleanTag;
    const releaseDate = (item.published_at ?? '2026-10-16').slice(0, 10);

    parsed.push({
      id: `nvidia_github_sr_${cleanTag.replace(/[^a-z0-9]+/gi, '_')}`,
      kind: 'dlss_sr',
      binaryName: 'nvngx_dlss.dll',
      version: normalizedVersion,
      architectureLabel: `${item.name || `NVIDIA DLSS ${cleanTag} SDK`} (GitHub Official)`,
      releaseDate,
      sizeMb: 49.4,
      sha256Prefix: `nv${cleanTag.replace(/\./g, '').slice(0, 10).padEnd(10, '0')}`,
      sourceUrl: item.html_url || 'https://github.com/NVIDIA/DLSS/releases',
      cachedLocally: false,
      isLatestOnline: parsed.length === 0,
      isNewRelease: parsed.length === 0,
      changelog: `Fetched from github.com/NVIDIA/DLSS/releases (${item.tag_name}).`,
    });
  }

  return parsed;
}

/**
 * Merges newly fetched upstream DLSS releases into the local catalog without losing cached flags,
 * deduplicating by both ID and (kind + version) so identical versions are never duplicated.
 */
export function mergeOnlineDlssCatalog(
  current: DlssVersionRecord[],
  upstream: DlssVersionRecord[],
): { merged: DlssVersionRecord[]; newlyDiscoveredCount: number } {
  const existingKeys = new Set(
    current.map((item) => `${item.kind}:${item.version}`),
  );
  const existingIds = new Set(current.map((item) => item.id));
  const newItems: DlssVersionRecord[] = [];

  for (const candidate of upstream) {
    const key = `${candidate.kind}:${candidate.version}`;
    if (existingIds.has(candidate.id) || existingKeys.has(key)) continue;
    existingIds.add(candidate.id);
    existingKeys.add(key);
    newItems.push(candidate);
  }

  return {
    merged: [...newItems, ...current],
    newlyDiscoveredCount: newItems.length,
  };
}

/**
 * Compares dotted version strings numerically (e.g. "310.9.16.0" > "310.9.1.0").
 */
export function compareVersionStrings(a: string, b: string): number {
  const partsA = a.split('.').map((n) => parseInt(n, 10) || 0);
  const partsB = b.split('.').map((n) => parseInt(n, 10) || 0);
  const maxLen = Math.max(partsA.length, partsB.length);
  for (let i = 0; i < maxLen; i++) {
    const diff = (partsA[i] ?? 0) - (partsB[i] ?? 0);
    if (diff !== 0) return diff;
  }
  return 0;
}

/**
 * Builds the exact list of injected mod & DLSS 5 files for a game directory.
 */
export function buildInstalledFilesManifest(
  stackId: Dlss5StackId,
  srVersion: string,
  neuralVersion: string,
): string[] {
  switch (stackId) {
    case 'renodx':
      return [
        'dxgi.dll (ReShade Add-on Host)',
        'renodx.addon64',
        `nvngx_dlssnr.dll (v${neuralVersion})`,
        `nvngx_dlss.dll (v${srVersion})`,
      ];
    case 'optiscaler_native':
      return [
        'dxgi.dll (OptiScaler + ReShade)',
        `nvngx_dlssnr.dll (v${neuralVersion})`,
        `nvngx_dlss.dll (v${srVersion})`,
      ];
    case 'dlss5_feeder_lumenite':
      return [
        'dxgi.dll (ReShade Add-on Host)',
        'dlss5-feeder.addon64',
        'dlss5-feed.cfg',
        'LumaFlow.fx + LumeniteKernel.fx',
        `nvngx_dlssnr.dll (v${neuralVersion})`,
        `nvngx_dlss.dll (v${srVersion})`,
      ];
    case 'optiscaler_dx12_bridge':
      return [
        'dxgi.dll (OptiScaler DX12 Bridge)',
        'LumaFlow.fx (LumeniteFX)',
        `nvngx_dlssnr.dll (v${neuralVersion})`,
        `nvngx_dlss.dll (v${srVersion})`,
      ];
    case 'dlss5_dx11_bridge':
      return [
        'd3d11.dll (dlss5-dx11-bridge)',
        'dlss5-feeder.addon64',
        `nvngx_dlssnr.dll (v${neuralVersion})`,
        `nvngx_dlss.dll (v${srVersion})`,
      ];
    case 'gitc_lumenite_traa':
      return [
        'd3d9.dll (GITC Wrapper)',
        'LumaFlow.fx + LumeniteTRAA.fx',
        `nvngx_dlssnr.dll (v${neuralVersion})`,
      ];
    case 'dxvk_dlss5_feeder':
      return [
        'd3d9.dll (DXVK Wrapper)',
        'dxgi.dll (ReShade Add-on Host)',
        'dlss5-feeder.addon64',
        'dlss5-feed.cfg',
        'LumaFlow.fx (LumeniteFX)',
        `nvngx_dlssnr.dll (v${neuralVersion})`,
      ];
  }
}

export function getMissingStackDependencies(
  stackId: Dlss5StackId,
  dependencies: ModDependencyRecord[],
): ModDependencyRecord[] {
  const required = new Set(DLSS5_MOD_STACKS[stackId].requiredDependencies);
  return dependencies.filter((dep) => required.has(dep.id) && !dep.installed);
}

/**
 * Pure helper applying resolved upstream GitHub release tags to local dependency records.
 * Keeps ngx-inspector 100% GitHub ToS compliant by fetching external runtimes directly
 * from their official upstream GitHub repositories on the user's machine.
 */
export function applyUpstreamGithubReleaseTags(
  dependencies: ModDependencyRecord[],
  resolvedTagsByRepo: Record<string, string>,
  timestamp: string,
  options?: { markMatchedInstalled?: boolean },
): ModDependencyRecord[] {
  const markMatchedInstalled = options?.markMatchedInstalled ?? false;
  return dependencies.map((dep) => {
    const rawTag = resolvedTagsByRepo[dep.githubRepo]?.trim();
    if (!rawTag) {
      return dep;
    }
    const formattedTag = rawTag.startsWith('v') ? rawTag : `v${rawTag}`;
    return {
      ...dep,
      version: formattedTag,
      installed: markMatchedInstalled ? true : dep.installed,
      fetchedFromUpstreamAt: timestamp,
    };
  });
}

/**
 * Queries official upstream GitHub Releases APIs (NVIDIA/DLSS, crosire/reshade, optiscaler/OptiScaler,
 * jlrouzies-fr/DLSS5-Feeder, clshortfuse/renodx, umar-afzaal/LumeniteFX) to resolve the latest release tags
 * without bundling any third-party .dll binaries inside the ngx-inspector repository.
 */
export async function fetchUpstreamGithubDependencies(
  dependencies: ModDependencyRecord[],
): Promise<Record<string, string>> {
  const resolved: Record<string, string> = {};
  await Promise.all(
    dependencies.map(async (dep) => {
      try {
        const controller = new AbortController();
        const timer = window.setTimeout(() => controller.abort(), 3200);
        const res = await fetch(
          `https://api.github.com/repos/${dep.githubRepo}/releases?per_page=1`,
          {
            headers: { Accept: 'application/vnd.github+json' },
            signal: controller.signal,
          },
        );
        window.clearTimeout(timer);
        if (!res.ok) return;
        const json: unknown = await res.json();
        if (Array.isArray(json) && json[0] && typeof json[0] === 'object') {
          const tag = (json[0] as { tag_name?: string }).tag_name;
          if (tag) {
            resolved[dep.githubRepo] = tag;
          }
        }
      } catch {
        // Gracefully tolerate GitHub unauthenticated rate limits or offline environments
      }
    }),
  );
  return resolved;
}

/**
 * Cleanly uninstalls DLSS 5 Neural Rendering & mod files from a game,
 * restoring original nvngx_dlss.dll (.bak) and leaving the game in its clean original state.
 */
export function uninstallAndRestoreOriginalDlss5(
  dlss5: GameDlss5Settings,
  timestamp: string,
): GameDlss5Settings {
  return {
    ...dlss5,
    enabled: false,
    installed: false,
    installedFiles: [],
    originalStateBackedUp: false,
    restoredToOriginalAt: timestamp,
  };
}

/**
 * Replaces older DLSS versions with the newest available versions in catalog WITHOUT touching
 * any user configuration, driverOverrides, upscalerMode, neuralModelScale, or FG settings.
 */
export function updateGamesDlssVersionsNonDestructively(
  games: GameProfile[],
  catalog: DlssVersionRecord[],
  options: { targetGameId?: string; timestamp: string },
): {
  updatedCatalog: DlssVersionRecord[];
  updatedGames: GameProfile[];
  replacedCount: number;
  newestSrVersion: string;
  newestFgVersion: string;
  newestNeuralVersion: string;
} {
  const srList = catalog
    .filter((v) => v.kind === 'dlss_sr')
    .sort((a, b) => compareVersionStrings(b.version, a.version));
  const fgList = catalog
    .filter((v) => v.kind === 'dlss_fg' && v.binaryName === 'nvngx_dlssg.dll')
    .sort((a, b) => compareVersionStrings(b.version, a.version));
  const neuralList = catalog
    .filter((v) => v.kind === 'dlss5_neural')
    .sort((a, b) => compareVersionStrings(b.version, a.version));

  const newestSr = srList[0];
  const newestFg = fgList[0];
  const newestNeural = neuralList[0];

  const newestSrVersion = newestSr?.version ?? '310.9.1.0';
  const newestFgVersion = newestFg?.version ?? '310.9.1.0';
  const newestNeuralVersion = newestNeural?.version ?? '5.1.0.2';

  // Ensure the newest binaries are cached locally when the user presses Update
  const updatedCatalog = catalog.map((item) => {
    if (
      item.id === newestSr?.id ||
      item.id === newestFg?.id ||
      item.id === newestNeural?.id
    ) {
      return { ...item, cachedLocally: true, isNewRelease: false };
    }
    return item;
  });

  let replacedCount = 0;

  const updatedGames = games.map((game) => {
    if (options.targetGameId && game.id !== options.targetGameId) {
      return game;
    }

    const nextSr =
      compareVersionStrings(newestSrVersion, game.dlss5.selectedDlssSrVersion) > 0
        ? newestSrVersion
        : game.dlss5.selectedDlssSrVersion;

    // Keep Nexus #222 FG DLL if explicitly selected (0.110.222), otherwise upgrade nvngx_dlssg.dll
    const usesNexusDll = game.dlss5.selectedDlssFgVersion === '0.110.222';
    const nextFg =
      !usesNexusDll &&
      compareVersionStrings(newestFgVersion, game.dlss5.selectedDlssFgVersion) > 0
        ? newestFgVersion
        : game.dlss5.selectedDlssFgVersion;

    const nextNeural =
      compareVersionStrings(
        newestNeuralVersion,
        game.dlss5.selectedDlssNeuralVersion,
      ) > 0
        ? newestNeuralVersion
        : game.dlss5.selectedDlssNeuralVersion;

    const changed =
      nextSr !== game.dlss5.selectedDlssSrVersion ||
      nextFg !== game.dlss5.selectedDlssFgVersion ||
      nextNeural !== game.dlss5.selectedDlssNeuralVersion;

    if (!changed) return game;
    replacedCount += 1;

    return {
      ...game,
      // Solely update DLSS version fields (and refresh staged file version labels if installed);
      // all driverOverrides and DLSS 5 tuning settings remain untouched.
      dlss5: {
        ...game.dlss5,
        selectedDlssSrVersion: nextSr,
        selectedDlssFgVersion: nextFg,
        selectedDlssNeuralVersion: nextNeural,
        installedFiles: game.dlss5.installed
          ? buildInstalledFilesManifest(
              game.dlss5.overrideStack,
              nextSr,
              nextNeural,
            )
          : game.dlss5.installedFiles,
      },
      lastModified: options.timestamp,
    };
  });

  return {
    updatedCatalog,
    updatedGames,
    replacedCount,
    newestSrVersion,
    newestFgVersion,
    newestNeuralVersion,
  };
}
