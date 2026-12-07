import { INSPECTOR_PARAMETERS } from '../data/catalog';
import type { GameProfile } from '../types/domain';

export interface NipSettingEntry {
  settingId: number;
  settingIdHex: string;
  settingNameInfo: string;
  settingValue: string;
  valueType: string;
}

export interface NipDiffItem {
  settingId: number;
  settingIdHex: string;
  settingName: string;
  valueType: string;
  status: 'Added' | 'Modified' | 'Unchanged';
  currentValue?: string;
  currentValueLabel?: string;
  incomingValue: string;
  incomingValueLabel: string;
}

export interface NipDiffResult {
  targetExe: string;
  profileName: string;
  currentSource: string;
  items: NipDiffItem[];
  addedCount: number;
  modifiedCount: number;
  unchangedCount: number;
}

export interface BackupEntry {
  fileName: string;
  backupPath: string;
  targetLabel: string;
  createdAt: string;
  sizeBytes: number;
  settingCount: number;
  /** Optional inline XML used strictly in non-desktop web preview rollback */
  previewXml?: string;
}

export interface RemoteProfileEntry {
  id: string;
  title: string;
  author: string;
  description: string;
  executables: string[];
  min_driver: string;
  nip_url: string;
  sha256: string;
}

export interface ProfileRegistryManifest {
  registry_name: string;
  updated_at: string;
  profiles: RemoteProfileEntry[];
}

export type DrsPresetId =
  | 'ultra_low_latency'
  | 'dlss_max_clarity'
  | 'stutter_shader_opt';

export interface DrsPresetDefinition {
  id: DrsPresetId;
  title: string;
  subtitle: string;
  summary: string;
  scopeNote: string;
  settings: NipSettingEntry[];
}

export const COMMON_REFRESH_RATES = [60, 75, 120, 144, 165, 240, 360] as const;

export const ALLOWED_REGISTRY_HOSTS = [
  'raw.githubusercontent.com',
  'gist.githubusercontent.com',
  'github.com',
  'objects.githubusercontent.com',
] as const;

export const DRS_SETTING_NAMES: Record<number, string> = {
  0x0005f543: 'Ultra Low Latency (Low Latency Mode)',
  0x10835002: 'Frame Rate Limiter V3',
  0x00a879cf: 'Vertical Sync',
  0x005a375c: 'Vertical Sync - Tear Control',
  0x1194f158: 'G-SYNC - Application Mode',
  0x10a879cf: 'G-SYNC - Application State',
  0x007ba09e: 'Maximum Pre-Rendered Frames',
  0x20fdd1f9: 'Triple Buffering (OpenGL)',
  0xb0d384c0: 'NVIDIA Smooth Motion',
  0xb0cc0875: 'Smooth Motion - Enabled APIs',
  0x104d6667: 'DLSS-MFG - Fixed Frame Generation Count',
  0x10308298: 'DLSS-MFG - Frame Generation Mode',
  0x10562d0f: 'DLSS-MFG - Dynamic Frame Generation Count',
  0x10cf4125: 'DLSS-MFG - Dynamic Target FPS',
  0x10e41e01: 'NGX - DLSS-SR Override',
  0x10e41e02: 'NGX - DLSS-RR Override',
  0x10e41e03: 'NGX - DLSS-FG Override',
  0x10e41e04: 'NGX - DLSS-NR DLL Override',
  0x10e41e05: 'NGX - DLSS-NR Streamline Override',
  0x10e41df1: 'NGX - DLSS-FG Forced Preset',
  0x10e41df3: 'NGX - DLSS-SR Forced Render Preset',
  0x10e41df4: 'NGX - DLSS-SR Force DLAA',
  0x10e41df5: 'NGX - DLSS-SR Forced Scaling Ratio',
  0x10e41df7: 'NGX - DLSS-RR Forced Ray Reconstruction Preset',
  0x10e41df8: 'NGX - DLSS-NR Forced Preset',
  0x10afb768: 'NGX - DLSS-SR Forced Quality',
  0x00634291: 'NGX - Model Preset Profile',
  0x00d56821: 'DSR / DLDSR - Resolution Factors',
  0x001179f1: 'DSR - Smoothness',
  0x0064b541: 'Preferred Refresh Rate',
  0x00dd48fb: 'RTX HDR - Enable',
  0x00432f84: 'RTX HDR - Driver Flags',
  0x20d690f8: 'Vulkan/OpenGL Present Method',
  0x107efc5b: 'Antialiasing - Mode',
  0x10d773d2: 'Antialiasing - Setting',
  0x00d55f7d: 'Antialiasing Compatibility (DX9)',
  0x00e32f8a: 'Antialiasing Compatibility (DX1x)',
  0x10d48a85: 'Antialiasing - Transparency Supersampling',
  0x0098c1ac: 'Multi-Frame Sampled AA (MFAA)',
  0x1074c972: 'Enable FXAA',
  0x10d2bb16: 'Anisotropic Filtering Mode',
  0x101e61a9: 'Anisotropic Filtering Setting',
  0x00ce2691: 'Texture Filtering - Quality',
  0x00738e8f: 'Texture Filtering - LOD Bias (DX)',
  0x0019bb68: 'Texture Filtering - Negative LOD Bias',
  0x00e73211: 'Texture Filtering - Anisotropic Sample Optimization',
  0x002ecaf2: 'Texture Filtering - Trilinear Optimization',
  0x1057eb71: 'Power Management Mode',
  0x00ac8497: 'Shader Cache Size',
  0x20c1221e: 'Threaded Optimization',
  0x000f00ba: 'rBAR - Feature',
  0x000f00bb: 'rBAR - Options',
  0x000f00ff: 'rBAR - Size Limit',
  0x50166c5e: 'CUDA - Force P2 State',
};

export function toHexSettingId(settingId: number): string {
  return `0x${(settingId >>> 0).toString(16).toUpperCase().padStart(8, '0')}`;
}

export function parseU32Flexible(raw: string): number | null {
  const trimmed = raw.trim();
  if (!trimmed) return null;
  if (/^0x[0-9a-f]+$/i.test(trimmed)) {
    const parsed = Number.parseInt(trimmed.slice(2), 16);
    return Number.isFinite(parsed) ? parsed >>> 0 : null;
  }
  if (/^-?\d+$/.test(trimmed)) {
    const parsed = Number.parseInt(trimmed, 10);
    return Number.isFinite(parsed) ? parsed >>> 0 : null;
  }
  return null;
}

export function normalizeSettingValue(raw: string): string {
  const num = parseU32Flexible(raw);
  return num !== null ? String(num) : raw.trim();
}

export function lookupDrsSettingName(settingId: number, fallbackInfo?: string): string {
  const key = settingId >>> 0;
  if (DRS_SETTING_NAMES[key]) return DRS_SETTING_NAMES[key];
  const hex = toHexSettingId(key);
  const catalogMatch = INSPECTOR_PARAMETERS.find(
    (p) => p.hexSettingId.toLowerCase() === hex.toLowerCase(),
  );
  if (catalogMatch) return catalogMatch.name;
  if (fallbackInfo && fallbackInfo.trim()) return fallbackInfo.trim();
  return `DRS Setting (${hex})`;
}

export function formatDrsValueLabel(settingId: number, rawValue: string): string {
  const num = parseU32Flexible(rawValue);
  if (num === null) return rawValue.trim() || 'Default';
  const key = settingId >>> 0;

  switch (key) {
    case 0x0005f543:
      if (num === 0) return 'Off (0x0)';
      if (num === 1) return 'On (0x1)';
      if (num === 2) return 'Ultra (0x2)';
      return toHexSettingId(num);
    case 0x10835002:
      return num === 0 ? 'Off / Unlimited (0x0)' : `${num} FPS (${toHexSettingId(num)})`;
    case 0x00a879cf:
      if (num === 0x60925292) return 'Use 3D Application Setting';
      if (num === 0x08416747) return 'Force Off';
      if (num === 0x47814940) return 'Force On';
      if (num === 0x18888888) return 'Fast Sync';
      if (num === 0x32610244) return '1/2 Refresh Rate';
      return toHexSettingId(num);
    case 0x005a375c:
      if (num === 0x96861077) return 'Standard';
      if (num === 0x99941284) return 'Adaptive';
      return toHexSettingId(num);
    case 0x1194f158:
      if (num === 0) return 'Off';
      if (num === 1) return 'Fullscreen Only';
      if (num === 2) return 'Fullscreen + Windowed';
      return toHexSettingId(num);
    case 0x10a879cf:
      if (num === 0) return 'Allow';
      if (num === 1) return 'Force Off';
      if (num === 2) return 'Disallow';
      if (num === 3) return 'ULMB';
      if (num === 4) return 'Fixed Refresh Rate';
      return toHexSettingId(num);
    case 0x10d2bb16:
      if (num === 0) return 'Application-Controlled';
      if (num === 1) return 'User-Defined / Off';
      return toHexSettingId(num);
    case 0x101e61a9:
      if (num === 0) return 'Application-Controlled';
      if (num === 4 || num === 8 || num === 16) return `${num}x Anisotropic`;
      return `${num}x (${toHexSettingId(num)})`;
    case 0x00738e8f: {
      if (num === 0xfffffff4) return '-1.5000 (0xFFFFFFF4)';
      if (num === 0xfffffff8) return '-1.0000 (0xFFFFFFF8)';
      if (num === 0xfffffffc) return '-0.5000 (0xFFFFFFFC)';
      if (num === 0) return '+0.0000 (Default)';
      if (num === 4) return '+0.5000 (0x00000004)';
      const signed = num | 0;
      const bias = signed / 8;
      return `${bias >= 0 ? '+' : ''}${bias.toFixed(4)} (${toHexSettingId(num)})`;
    }
    case 0x0019bb68:
      if (num === 0) return 'Allow (0x0)';
      if (num === 1) return 'Clamp (0x1)';
      return toHexSettingId(num);
    case 0x00ac8497:
      if (num === 0) return 'Disabled';
      if (num === 0x00001000) return 'Driver Default (4 GB)';
      if (num === 0x00002800) return '10 GB (0x00002800)';
      if (num === 0x00019000) return '100 GB (0x00019000)';
      if (num === 0xffffffff) return 'Unlimited (0xFFFFFFFF)';
      return `${num} MB (${toHexSettingId(num)})`;
    case 0x1057eb71:
      if (num === 0) return 'Normal (0x0)';
      if (num === 1) return 'Prefer Maximum Performance (0x1)';
      if (num === 5) return 'Adaptive (0x5)';
      return toHexSettingId(num);
    case 0x20c1221e:
      if (num === 0) return 'Auto';
      if (num === 1) return 'On';
      if (num === 2) return 'Off';
      return toHexSettingId(num);
    case 0x20d690f8:
      if (num === 0) return 'Prefer Native';
      if (num === 1) return 'Prefer Layered on DXGI Swapchain';
      if (num === 2) return 'Auto';
      return toHexSettingId(num);
    case 0x000f00ba:
      return num === 1 ? 'Enabled (0x1)' : num === 0 ? 'Disabled (0x0)' : toHexSettingId(num);
    case 0x000f00bb:
      if (num === 1) return 'Enabled — Standard (0x1)';
      if (num === 0x00010000) return 'Enabled — Heavy Streaming (0x10000)';
      return num === 0 ? 'Default (0x0)' : toHexSettingId(num);
    case 0x000f00ff:
      if (num === 0x40000000) return '1.0 GB Cap (0x40000000)';
      if (num === 0x80000000) return '2.0 GB Cap (0x80000000)';
      return num === 0 ? 'Driver Default' : toHexSettingId(num);
    case 0x10e41e01:
    case 0x10e41e02:
    case 0x10e41e03:
    case 0x10e41e04:
    case 0x10e41e05:
      return num === 1 ? 'Force Latest Driver NGX Override' : num === 0 ? 'Application-Controlled' : toHexSettingId(num);
    case 0x10e41df3:
      if (num === 3) return 'Preset C (CNN)';
      if (num === 5) return 'Preset E (CNN)';
      if (num === 6) return 'Preset F (DLAA CNN)';
      if (num === 10) return 'Preset J (Transformer Gen-1)';
      if (num === 11) return 'Preset K (Latest Transformer)';
      return num === 0 ? 'Default' : `Preset 0x${num.toString(16).toUpperCase()}`;
    case 0x104d6667:
      if (num === 0) return 'N/A';
      if (num >= 1 && num <= 5) return `${num + 1}x Frame Gen`;
      return `${num} (${toHexSettingId(num)})`;
    case 0x10308298:
      if (num === 0) return 'N/A';
      if (num === 2) return 'Fixed Multiplier';
      if (num === 4) return 'Dynamic Target FPS';
      return toHexSettingId(num);
    case 0xb0d384c0:
      return num === 1 ? 'On (Driver Smooth Motion)' : num === 0 ? 'Off' : toHexSettingId(num);
    case 0x00432f84:
      if (num === 0x00) return 'Off';
      if (num === 0x06) return 'On — No Deband';
      if (num === 0x0a) return 'On — Medium Deband';
      if (num === 0x02) return 'On — Very High Deband';
      return toHexSettingId(num);
    default:
      return `${toHexSettingId(num)} (${num})`;
  }
}

export function computeReflexFpsCap(refreshRateHz: number): number {
  const clampedHz = Math.max(33, Math.min(540, Math.round(refreshRateHz || 144)));
  return Math.max(30, clampedHz - 3);
}

/**
 * Builds the 3 curated 1-click NVIDIA DRS presets for either a specific game executable or the
 * Global Base Profile. Enforces per-game scoping for Power Management Mode (Prefer Maximum Performance).
 */
export function buildCuratedDrsPresets(
  refreshRateHz: number,
  isGlobal: boolean,
): DrsPresetDefinition[] {
  const fpsCap = computeReflexFpsCap(refreshRateHz);
  const hzLabel = Math.max(33, Math.min(540, Math.round(refreshRateHz || 144)));

  const stutterSettings: NipSettingEntry[] = [
    {
      settingId: 0x00ac8497,
      settingIdHex: '0x00AC8497',
      settingNameInfo: 'Shader Cache Size',
      settingValue: String(0x00002800), // 10 GB (10240)
      valueType: 'Dword',
    },
  ];

  if (!isGlobal) {
    stutterSettings.push({
      settingId: 0x1057eb71,
      settingIdHex: '0x1057EB71',
      settingNameInfo: 'Power Management Mode',
      settingValue: '1', // Prefer Maximum Performance (per-game only!)
      valueType: 'Dword',
    });
  }

  return [
    {
      id: 'ultra_low_latency',
      title: 'Ultra-Low Latency & G-Sync Reflex+',
      subtitle: `Low Latency Ultra · ${fpsCap} FPS Cap (${hzLabel}Hz - 3) · V-Sync Force On`,
      summary:
        'Locks frame pacing strictly inside your VRR / G-SYNC window while eliminating pre-rendered frame queues and screen tearing.',
      scopeNote: isGlobal
        ? `Applies globally (${fpsCap} FPS cap derived from ${hzLabel}Hz monitor).`
        : `Applies per-game (${fpsCap} FPS cap derived from ${hzLabel}Hz monitor).`,
      settings: [
        {
          settingId: 0x0005f543,
          settingIdHex: '0x0005F543',
          settingNameInfo: 'Ultra Low Latency (Low Latency Mode)',
          settingValue: '2',
          valueType: 'Dword',
        },
        {
          settingId: 0x10835002,
          settingIdHex: '0x10835002',
          settingNameInfo: 'Frame Rate Limiter V3',
          settingValue: String(fpsCap),
          valueType: 'Dword',
        },
        {
          settingId: 0x00a879cf,
          settingIdHex: '0x00A879CF',
          settingNameInfo: 'Vertical Sync',
          settingValue: String(0x47814940),
          valueType: 'Dword',
        },
      ],
    },
    {
      id: 'dlss_max_clarity',
      title: 'DLSS / DLAA Max Clarity',
      subtitle: 'LOD Bias -0.5 · Negative LOD Allow · 16x AF · Resizable BAR Enabled',
      summary:
        'Restores crisp oblique-angle texture detail under temporal upscaling (DLSS / DLAA) and unlocks PCIe Resizable BAR aperture flags.',
      scopeNote: isGlobal
        ? 'Applies globally across DirectX & Vulkan titles.'
        : 'Applies per-game without modifying game files on disk.',
      settings: [
        {
          settingId: 0x00738e8f,
          settingIdHex: '0x00738E8F',
          settingNameInfo: 'Texture Filtering - LOD Bias (DX)',
          settingValue: String(0xfffffffc), // -0.5000
          valueType: 'Dword',
        },
        {
          settingId: 0x0019bb68,
          settingIdHex: '0x0019BB68',
          settingNameInfo: 'Texture Filtering - Negative LOD Bias',
          settingValue: '0', // Allow
          valueType: 'Dword',
        },
        {
          settingId: 0x10d2bb16,
          settingIdHex: '0x10D2BB16',
          settingNameInfo: 'Anisotropic Filtering Mode',
          settingValue: '1', // User-defined (required by NVAPI for 0x101E61A9)
          valueType: 'Dword',
        },
        {
          settingId: 0x101e61a9,
          settingIdHex: '0x101E61A9',
          settingNameInfo: 'Anisotropic Filtering Setting',
          settingValue: '16',
          valueType: 'Dword',
        },
        {
          settingId: 0x000f00ba,
          settingIdHex: '0x000F00BA',
          settingNameInfo: 'rBAR - Feature',
          settingValue: '1',
          valueType: 'Dword',
        },
        {
          settingId: 0x000f00bb,
          settingIdHex: '0x000F00BB',
          settingNameInfo: 'rBAR - Options',
          settingValue: '1',
          valueType: 'Dword',
        },
      ],
    },
    {
      id: 'stutter_shader_opt',
      title: 'Stutter & Shader Optimization',
      subtitle: isGlobal
        ? 'Shader Cache 10 GB (Power Mode per-game only)'
        : 'Shader Cache 10 GB · Power Management Prefer Max Performance',
      summary:
        'Expands the NVIDIA DX/Vulkan shader cache to prevent pipeline eviction hitching and pins GPU boost clocks strictly while the game is running.',
      scopeNote: isGlobal
        ? 'Power Management Mode is intentionally omitted for Global Base Profile to avoid high desktop idle power.'
        : 'Power Management Mode (Prefer Maximum Performance) is scoped strictly to this game executable.',
      settings: stutterSettings,
    },
  ];
}

function escapeXml(value: string): string {
  return value
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&apos;');
}

function unescapeXml(value: string): string {
  return value
    .replace(/&apos;/g, "'")
    .replace(/&quot;/g, '"')
    .replace(/&gt;/g, '>')
    .replace(/&lt;/g, '<')
    .replace(/&amp;/g, '&');
}

export function generateNipXmlFromSettings(
  profileName: string,
  targetExe: string,
  settings: NipSettingEntry[],
): string {
  const isGlobal =
    !targetExe.trim() ||
    targetExe.trim().toLowerCase() === 'global' ||
    targetExe.trim().toLowerCase().includes('base profile');

  const exeBlock = isGlobal
    ? '    <Executeables />'
    : `    <Executeables>\n      <string>${escapeXml(targetExe.trim().toLowerCase())}</string>\n    </Executeables>`;

  const deduped = new Map<number, NipSettingEntry>();
  for (const s of settings) {
    deduped.set(s.settingId >>> 0, s);
  }

  const settingBlocks = Array.from(deduped.values())
    .map(
      (s) => `      <ProfileSetting>
        <SettingNameInfo>${escapeXml(s.settingNameInfo)}</SettingNameInfo>
        <SettingID>${s.settingId >>> 0}</SettingID>
        <SettingValue>${escapeXml(normalizeSettingValue(s.settingValue))}</SettingValue>
        <ValueType>${escapeXml(s.valueType || 'Dword')}</ValueType>
      </ProfileSetting>`,
    )
    .join('\n');

  return `<?xml version="1.0" encoding="utf-8"?>
<ArrayOfProfile>
  <Profile>
    <ProfileName>${escapeXml(profileName)}</ProfileName>
${exeBlock}
    <Settings>
${settingBlocks}
    </Settings>
  </Profile>
</ArrayOfProfile>
`;
}

export function generatePresetsNipXml(
  presets: DrsPresetDefinition[],
  targetExe: string,
  profileName: string,
): string {
  const combined: NipSettingEntry[] = [];
  for (const preset of presets) {
    combined.push(...preset.settings);
  }
  return generateNipXmlFromSettings(profileName, targetExe, combined);
}

export interface ParsedClientNipProfile {
  profileName: string;
  executables: string[];
  settings: NipSettingEntry[];
}

export function parseClientNipXml(xml: string): ParsedClientNipProfile {
  const profileNameMatch = xml.match(/<ProfileName>([\s\S]*?)<\/ProfileName>/i);
  const profileName = profileNameMatch ? unescapeXml(profileNameMatch[1].trim()) : 'Imported Profile';

  const executables: string[] = [];
  const exeSectionMatch = xml.match(/<Execute?ables>([\s\S]*?)<\/Execute?ables>/i);
  if (exeSectionMatch) {
    const strRegex = /<string>([\s\S]*?)<\/string>/gi;
    let m: RegExpExecArray | null;
    while ((m = strRegex.exec(exeSectionMatch[1])) !== null) {
      const val = unescapeXml(m[1].trim());
      if (val) executables.push(val);
    }
  }

  const settings: NipSettingEntry[] = [];
  const settingRegex = /<ProfileSetting>([\s\S]*?)<\/ProfileSetting>/gi;
  let match: RegExpExecArray | null;
  while ((match = settingRegex.exec(xml)) !== null) {
    const block = match[1];
    const idMatch = block.match(/<SettingID>([\s\S]*?)<\/SettingID>/i);
    const valMatch = block.match(/<SettingValue>([\s\S]*?)<\/SettingValue>/i);
    const nameMatch = block.match(/<SettingNameInfo>([\s\S]*?)<\/SettingNameInfo>/i);
    const typeMatch = block.match(/<ValueType>([\s\S]*?)<\/ValueType>/i);
    if (!idMatch || !valMatch) continue;
    const idNum = parseU32Flexible(unescapeXml(idMatch[1]));
    if (idNum === null) continue;
    const settingIdHex = toHexSettingId(idNum);
    const rawInfo = nameMatch ? unescapeXml(nameMatch[1].trim()) : '';
    settings.push({
      settingId: idNum,
      settingIdHex,
      settingNameInfo: lookupDrsSettingName(idNum, rawInfo),
      settingValue: normalizeSettingValue(unescapeXml(valMatch[1])),
      valueType: typeMatch ? unescapeXml(typeMatch[1].trim()) || 'Dword' : 'Dword',
    });
  }

  return { profileName, executables, settings };
}

/**
 * Computes a client-side `.nip` diff against a scanned `GameProfile`'s current `driverOverrides`
 * (used in Web Preview or as immediate fallback when Tauri desktop IPC is unavailable).
 */
export function computeClientNipDiff(
  targetExe: string,
  incomingXml: string,
  currentGame?: GameProfile | null,
): NipDiffResult {
  const parsed = parseClientNipXml(incomingXml);
  const currentById = new Map<number, string>();

  if (currentGame) {
    for (const [paramId, rawOptVal] of Object.entries(currentGame.driverOverrides)) {
      const param = INSPECTOR_PARAMETERS.find((p) => p.id === paramId);
      if (!param) continue;
      const settingId = parseU32Flexible(param.hexSettingId);
      if (settingId === null) continue;
      const opt = param.options.find((o) => o.value === rawOptVal);
      const rawDword = opt?.hexDword ?? rawOptVal;
      currentById.set(settingId >>> 0, normalizeSettingValue(rawDword));
    }
  }

  const items: NipDiffItem[] = [];
  let addedCount = 0;
  let modifiedCount = 0;
  let unchangedCount = 0;

  for (const inc of parsed.settings) {
    const key = inc.settingId >>> 0;
    const curVal = currentById.get(key);
    const incVal = normalizeSettingValue(inc.settingValue);
    const incLabel = formatDrsValueLabel(key, incVal);

    if (curVal !== undefined) {
      const curLabel = formatDrsValueLabel(key, curVal);
      if (curVal === incVal) {
        unchangedCount += 1;
        items.push({
          settingId: key,
          settingIdHex: inc.settingIdHex,
          settingName: lookupDrsSettingName(key, inc.settingNameInfo),
          valueType: inc.valueType,
          status: 'Unchanged',
          currentValue: curVal,
          currentValueLabel: curLabel,
          incomingValue: incVal,
          incomingValueLabel: incLabel,
        });
      } else {
        modifiedCount += 1;
        items.push({
          settingId: key,
          settingIdHex: inc.settingIdHex,
          settingName: lookupDrsSettingName(key, inc.settingNameInfo),
          valueType: inc.valueType,
          status: 'Modified',
          currentValue: curVal,
          currentValueLabel: curLabel,
          incomingValue: incVal,
          incomingValueLabel: incLabel,
        });
      }
    } else {
      addedCount += 1;
      items.push({
        settingId: key,
        settingIdHex: inc.settingIdHex,
        settingName: lookupDrsSettingName(key, inc.settingNameInfo),
        valueType: inc.valueType,
        status: 'Added',
        incomingValue: incVal,
        incomingValueLabel: incLabel,
      });
    }
  }

  return {
    targetExe: targetExe.trim() || 'Global',
    profileName: parsed.profileName,
    currentSource: currentGame
      ? `Active Profile (${currentGame.title})`
      : 'NVIDIA Driver Defaults (No Active Overrides)',
    items,
    addedCount,
    modifiedCount,
    unchangedCount,
  };
}

export function filterNipXmlBySettingIds(
  xml: string,
  selectedSettingIds: number[],
): string {
  const parsed = parseClientNipXml(xml);
  const allow = new Set(selectedSettingIds.map((id) => id >>> 0));
  const filtered = parsed.settings.filter((s) => allow.has(s.settingId >>> 0));
  return generateNipXmlFromSettings(
    parsed.profileName,
    parsed.executables[0] ?? 'Global',
    filtered,
  );
}

/**
 * Maps applied `.nip` settings back into `GameProfile.driverOverrides` keys so the
 * Inspector tab reflects applied presets and remote profiles seamlessly.
 */
export function mapNipXmlToInspectorOverrides(
  xml: string,
  selectedSettingIds?: number[],
): Record<string, string> {
  const parsed = parseClientNipXml(xml);
  const allow = selectedSettingIds
    ? new Set(selectedSettingIds.map((id) => id >>> 0))
    : null;
  const overrides: Record<string, string> = {};

  for (const s of parsed.settings) {
    const key = s.settingId >>> 0;
    if (allow && !allow.has(key)) continue;
    const hex = toHexSettingId(key);
    const param = INSPECTOR_PARAMETERS.find(
      (p) => p.hexSettingId.toLowerCase() === hex.toLowerCase(),
    );
    if (!param) continue;
    const incNum = parseU32Flexible(s.settingValue);
    const matchedOpt = param.options.find((opt) => {
      if (incNum !== null) {
        const optNum = parseU32Flexible(opt.hexDword);
        if (optNum !== null && optNum === incNum) return true;
      }
      return opt.value.toLowerCase() === s.settingValue.toLowerCase();
    });
    if (matchedOpt) {
      overrides[param.id] = matchedOpt.value;
    } else if (param.id === 'frame_rate_limiter_v3' && incNum !== null && incNum > 0) {
      // Snap to nearest supported Inspector option label or keep exact numeric cap
      const closest = param.options
        .filter((o) => /^\d+$/.test(o.value))
        .reduce<string | null>((best, opt) => {
          if (!best) return opt.value;
          return Math.abs(Number(opt.value) - incNum) < Math.abs(Number(best) - incNum)
            ? opt.value
            : best;
        }, null);
      overrides[param.id] = closest ?? String(incNum);
    }
  }

  return overrides;
}

/**
 * Pure FIPS 180-4 SHA-256 over UTF-8 strings (matches Rust `sha2::Sha256` & Node `crypto.createHash('sha256')`).
 */
const SHA256_K = new Uint32Array([
  0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
  0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
  0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
  0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
  0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
  0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
  0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
  0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
]);

export function computeSha256HexSync(input: string): string {
  const bytes = new TextEncoder().encode(input);
  const bitLen = bytes.length * 8;
  const totalLen = (((bytes.length + 9 + 63) >> 6) << 6);
  const buf = new Uint8Array(totalLen);
  buf.set(bytes);
  buf[bytes.length] = 0x80;
  const view = new DataView(buf.buffer);
  view.setUint32(totalLen - 8, Math.floor(bitLen / 0x100000000), false);
  view.setUint32(totalLen - 4, bitLen >>> 0, false);

  let h0 = 0x6a09e667;
  let h1 = 0xbb67ae85;
  let h2 = 0x3c6ef372;
  let h3 = 0xa54ff53a;
  let h4 = 0x510e527f;
  let h5 = 0x9b05688c;
  let h6 = 0x1f83d9ab;
  let h7 = 0x5be0cd19;
  const w = new Uint32Array(64);

  for (let offset = 0; offset < totalLen; offset += 64) {
    for (let i = 0; i < 16; i += 1) {
      w[i] = view.getUint32(offset + i * 4, false);
    }
    for (let i = 16; i < 64; i += 1) {
      const s0 =
        ((w[i - 15] >>> 7) | (w[i - 15] << 25)) ^
        ((w[i - 15] >>> 18) | (w[i - 15] << 14)) ^
        (w[i - 15] >>> 3);
      const s1 =
        ((w[i - 2] >>> 17) | (w[i - 2] << 15)) ^
        ((w[i - 2] >>> 19) | (w[i - 2] << 13)) ^
        (w[i - 2] >>> 10);
      w[i] = (w[i - 16] + s0 + w[i - 7] + s1) >>> 0;
    }

    let a = h0;
    let b = h1;
    let c = h2;
    let d = h3;
    let e = h4;
    let f = h5;
    let g = h6;
    let h = h7;

    for (let i = 0; i < 64; i += 1) {
      const S1 = ((e >>> 6) | (e << 26)) ^ ((e >>> 11) | (e << 21)) ^ ((e >>> 25) | (e << 7));
      const ch = (e & f) ^ (~e & g);
      const temp1 = (h + S1 + ch + SHA256_K[i] + w[i]) >>> 0;
      const S0 = ((a >>> 2) | (a << 30)) ^ ((a >>> 13) | (a << 19)) ^ ((a >>> 22) | (a << 10));
      const maj = (a & b) ^ (a & c) ^ (b & c);
      const temp2 = (S0 + maj) >>> 0;

      h = g;
      g = f;
      f = e;
      e = (d + temp1) >>> 0;
      d = c;
      c = b;
      b = a;
      a = (temp1 + temp2) >>> 0;
    }

    h0 = (h0 + a) >>> 0;
    h1 = (h1 + b) >>> 0;
    h2 = (h2 + c) >>> 0;
    h3 = (h3 + d) >>> 0;
    h4 = (h4 + e) >>> 0;
    h5 = (h5 + f) >>> 0;
    h6 = (h6 + g) >>> 0;
    h7 = (h7 + h) >>> 0;
  }

  return [h0, h1, h2, h3, h4, h5, h6, h7]
    .map((n) => (n >>> 0).toString(16).padStart(8, '0'))
    .join('');
}

export function validateClientRegistryUrl(rawUrl: string): { ok: true; url: string } | { ok: false; error: string } {
  const trimmed = rawUrl.trim();
  if (!trimmed) return { ok: false, error: 'Registry URL cannot be empty.' };
  let parsed: URL;
  try {
    parsed = new URL(trimmed);
  } catch {
    return { ok: false, error: 'Enter a valid HTTPS GitHub raw registry URL.' };
  }
  if (parsed.protocol !== 'https:') {
    return { ok: false, error: 'Only HTTPS URLs are allowed for remote registries.' };
  }
  const host = parsed.hostname.toLowerCase();
  if (
    host === 'localhost' ||
    host.startsWith('127.') ||
    host.startsWith('10.') ||
    host.startsWith('192.168.') ||
    host.startsWith('169.254.') ||
    host.startsWith('[')
  ) {
    return { ok: false, error: 'Blocked loopback or private network host.' };
  }
  if (!ALLOWED_REGISTRY_HOSTS.includes(host as (typeof ALLOWED_REGISTRY_HOSTS)[number])) {
    return {
      ok: false,
      error: `Host '${host}' is not allowed. Use raw.githubusercontent.com, github.com, or gist.githubusercontent.com.`,
    };
  }
  return { ok: true, url: parsed.toString() };
}

interface StarterProfileSeed {
  id: string;
  title: string;
  author: string;
  description: string;
  executables: string[];
  min_driver: string;
  fileName: string;
  settings: NipSettingEntry[];
}

const STARTER_SEEDS: StarterProfileSeed[] = [
  {
    id: 'starter_cp2077_dlaa_reflex',
    title: 'Cyberpunk 2077 — DLAA Clarity + G-Sync Reflex+',
    author: 'ARS-Nova401 Curated',
    description:
      'Pairs Transformer Preset K driver override with -0.5 DX LOD Bias, 16x AF, Resizable BAR, and 10 GB shader cache for zero-hitch path tracing.',
    executables: ['Cyberpunk2077.exe'],
    min_driver: '572.16',
    fileName: 'cyberpunk2077_dlaa_reflex.nip',
    settings: [
      { settingId: 0x0005f543, settingIdHex: '0x0005F543', settingNameInfo: 'Ultra Low Latency (Low Latency Mode)', settingValue: '2', valueType: 'Dword' },
      { settingId: 0x00a879cf, settingIdHex: '0x00A879CF', settingNameInfo: 'Vertical Sync', settingValue: String(0x47814940), valueType: 'Dword' },
      { settingId: 0x00738e8f, settingIdHex: '0x00738E8F', settingNameInfo: 'Texture Filtering - LOD Bias (DX)', settingValue: String(0xfffffffc), valueType: 'Dword' },
      { settingId: 0x0019bb68, settingIdHex: '0x0019BB68', settingNameInfo: 'Texture Filtering - Negative LOD Bias', settingValue: '0', valueType: 'Dword' },
      { settingId: 0x10d2bb16, settingIdHex: '0x10D2BB16', settingNameInfo: 'Anisotropic Filtering Mode', settingValue: '1', valueType: 'Dword' },
      { settingId: 0x101e61a9, settingIdHex: '0x101E61A9', settingNameInfo: 'Anisotropic Filtering Setting', settingValue: '16', valueType: 'Dword' },
      { settingId: 0x000f00ba, settingIdHex: '0x000F00BA', settingNameInfo: 'rBAR - Feature', settingValue: '1', valueType: 'Dword' },
      { settingId: 0x000f00bb, settingIdHex: '0x000F00BB', settingNameInfo: 'rBAR - Options', settingValue: '1', valueType: 'Dword' },
      { settingId: 0x10e41e01, settingIdHex: '0x10E41E01', settingNameInfo: 'NGX - DLSS-SR Override', settingValue: '1', valueType: 'Dword' },
      { settingId: 0x10e41df3, settingIdHex: '0x10E41DF3', settingNameInfo: 'NGX - DLSS-SR Forced Render Preset', settingValue: '11', valueType: 'Dword' },
    ],
  },
  {
    id: 'starter_eldenring_smooth_stutter',
    title: 'Elden Ring — Shader Stutter & Smooth Motion Pacing',
    author: 'ARS-Nova401 Curated',
    description:
      'Expands shader cache to 10 GB, enables per-game Prefer Maximum Performance, and locks crisp 16x AF without touching anti-cheat binaries.',
    executables: ['eldenring.exe'],
    min_driver: '566.36',
    fileName: 'eldenring_stutter_opt.nip',
    settings: [
      { settingId: 0x00ac8497, settingIdHex: '0x00AC8497', settingNameInfo: 'Shader Cache Size', settingValue: String(0x00002800), valueType: 'Dword' },
      { settingId: 0x1057eb71, settingIdHex: '0x1057EB71', settingNameInfo: 'Power Management Mode', settingValue: '1', valueType: 'Dword' },
      { settingId: 0x10d2bb16, settingIdHex: '0x10D2BB16', settingNameInfo: 'Anisotropic Filtering Mode', settingValue: '1', valueType: 'Dword' },
      { settingId: 0x101e61a9, settingIdHex: '0x101E61A9', settingNameInfo: 'Anisotropic Filtering Setting', settingValue: '16', valueType: 'Dword' },
      { settingId: 0x0005f543, settingIdHex: '0x0005F543', settingNameInfo: 'Ultra Low Latency (Low Latency Mode)', settingValue: '2', valueType: 'Dword' },
    ],
  },
  {
    id: 'starter_cs2_esports_latency',
    title: 'Counter-Strike 2 — Esports Zero-Queue Latency',
    author: 'ARS-Nova401 Curated',
    description:
      'Pure NVAPI DRS profile safe for VAC: Ultra Low Latency, V-Sync Force Off, Maximum Pre-Rendered Frames = 1, and per-game Maximum Performance.',
    executables: ['cs2.exe'],
    min_driver: '560.94',
    fileName: 'cs2_esports_latency.nip',
    settings: [
      { settingId: 0x0005f543, settingIdHex: '0x0005F543', settingNameInfo: 'Ultra Low Latency (Low Latency Mode)', settingValue: '2', valueType: 'Dword' },
      { settingId: 0x00a879cf, settingIdHex: '0x00A879CF', settingNameInfo: 'Vertical Sync', settingValue: String(0x08416747), valueType: 'Dword' },
      { settingId: 0x007ba09e, settingIdHex: '0x007BA09E', settingNameInfo: 'Maximum Pre-Rendered Frames', settingValue: '1', valueType: 'Dword' },
      { settingId: 0x1057eb71, settingIdHex: '0x1057EB71', settingNameInfo: 'Power Management Mode', settingValue: '1', valueType: 'Dword' },
    ],
  },
  {
    id: 'starter_alanwake2_clarity',
    title: 'Alan Wake 2 — Transformer Clarity & rBAR Boost',
    author: 'ARS-Nova401 Curated',
    description:
      'Enforces latest NGX DLSS-SR Transformer Preset K with -0.5 LOD bias, 16x AF, and Resizable BAR enabled for high-bitrate path-traced foliage.',
    executables: ['AlanWake2.exe'],
    min_driver: '572.16',
    fileName: 'alanwake2_clarity.nip',
    settings: [
      { settingId: 0x10e41e01, settingIdHex: '0x10E41E01', settingNameInfo: 'NGX - DLSS-SR Override', settingValue: '1', valueType: 'Dword' },
      { settingId: 0x10e41df3, settingIdHex: '0x10E41DF3', settingNameInfo: 'NGX - DLSS-SR Forced Render Preset', settingValue: '11', valueType: 'Dword' },
      { settingId: 0x00738e8f, settingIdHex: '0x00738E8F', settingNameInfo: 'Texture Filtering - LOD Bias (DX)', settingValue: String(0xfffffffc), valueType: 'Dword' },
      { settingId: 0x0019bb68, settingIdHex: '0x0019BB68', settingNameInfo: 'Texture Filtering - Negative LOD Bias', settingValue: '0', valueType: 'Dword' },
      { settingId: 0x10d2bb16, settingIdHex: '0x10D2BB16', settingNameInfo: 'Anisotropic Filtering Mode', settingValue: '1', valueType: 'Dword' },
      { settingId: 0x101e61a9, settingIdHex: '0x101E61A9', settingNameInfo: 'Anisotropic Filtering Setting', settingValue: '16', valueType: 'Dword' },
      { settingId: 0x000f00ba, settingIdHex: '0x000F00BA', settingNameInfo: 'rBAR - Feature', settingValue: '1', valueType: 'Dword' },
      { settingId: 0x000f00bb, settingIdHex: '0x000F00BB', settingNameInfo: 'rBAR - Options', settingValue: '1', valueType: 'Dword' },
    ],
  },
  {
    id: 'starter_bioshock2_dlss5_clarity',
    title: 'BioShock 2 Remastered — DLSS 5 + Legacy DX11 Clarity',
    author: 'ARS-Nova401 Curated',
    description:
      'Optimized companion DRS profile for BioShock 2 Remastered (DX11): disables driver MSAA conflicts, forces 16x AF + -0.5 LOD bias + 10 GB shader cache.',
    executables: ['Bioshock2HD.exe', 'Bioshock2.exe'],
    min_driver: '560.00',
    fileName: 'bioshock2_dlss5_clarity.nip',
    settings: [
      { settingId: 0x10d2bb16, settingIdHex: '0x10D2BB16', settingNameInfo: 'Anisotropic Filtering Mode', settingValue: '1', valueType: 'Dword' },
      { settingId: 0x101e61a9, settingIdHex: '0x101E61A9', settingNameInfo: 'Anisotropic Filtering Setting', settingValue: '16', valueType: 'Dword' },
      { settingId: 0x00738e8f, settingIdHex: '0x00738E8F', settingNameInfo: 'Texture Filtering - LOD Bias (DX)', settingValue: String(0xfffffffc), valueType: 'Dword' },
      { settingId: 0x0019bb68, settingIdHex: '0x0019BB68', settingNameInfo: 'Texture Filtering - Negative LOD Bias', settingValue: '0', valueType: 'Dword' },
      { settingId: 0x00ac8497, settingIdHex: '0x00AC8497', settingNameInfo: 'Shader Cache Size', settingValue: String(0x00002800), valueType: 'Dword' },
      { settingId: 0x1057eb71, settingIdHex: '0x1057EB71', settingNameInfo: 'Power Management Mode', settingValue: '1', valueType: 'Dword' },
    ],
  },
  {
    id: 'starter_witcher3_ng_clarity',
    title: 'The Witcher 3 Next-Gen — DX12 Clarity & Shader Boost',
    author: 'ARS-Nova401 Curated',
    description:
      'Eliminates DX12 traversal stutter with 10 GB shader cache while sharpening distant Novigrad textures with -0.5 LOD bias and 16x AF.',
    executables: ['witcher3.exe'],
    min_driver: '566.36',
    fileName: 'witcher3_ng_clarity.nip',
    settings: [
      { settingId: 0x00ac8497, settingIdHex: '0x00AC8497', settingNameInfo: 'Shader Cache Size', settingValue: String(0x00002800), valueType: 'Dword' },
      { settingId: 0x00738e8f, settingIdHex: '0x00738E8F', settingNameInfo: 'Texture Filtering - LOD Bias (DX)', settingValue: String(0xfffffffc), valueType: 'Dword' },
      { settingId: 0x0019bb68, settingIdHex: '0x0019BB68', settingNameInfo: 'Texture Filtering - Negative LOD Bias', settingValue: '0', valueType: 'Dword' },
      { settingId: 0x10d2bb16, settingIdHex: '0x10D2BB16', settingNameInfo: 'Anisotropic Filtering Mode', settingValue: '1', valueType: 'Dword' },
      { settingId: 0x101e61a9, settingIdHex: '0x101E61A9', settingNameInfo: 'Anisotropic Filtering Setting', settingValue: '16', valueType: 'Dword' },
      { settingId: 0x1057eb71, settingIdHex: '0x1057EB71', settingNameInfo: 'Power Management Mode', settingValue: '1', valueType: 'Dword' },
    ],
  },
  {
    id: 'starter_doom_eternal_reflex',
    title: 'DOOM Eternal — Vulkan Ultra-Low Latency & 16x AF',
    author: 'ARS-Nova401 Curated',
    description:
      'Tuned for ultra-high refresh Vulkan displays: Ultra Low Latency + G-Sync Force On V-Sync + 16x Anisotropic Filtering.',
    executables: ['DOOMEternalx64vk.exe'],
    min_driver: '560.94',
    fileName: 'doom_eternal_reflex.nip',
    settings: [
      { settingId: 0x0005f543, settingIdHex: '0x0005F543', settingNameInfo: 'Ultra Low Latency (Low Latency Mode)', settingValue: '2', valueType: 'Dword' },
      { settingId: 0x00a879cf, settingIdHex: '0x00A879CF', settingNameInfo: 'Vertical Sync', settingValue: String(0x47814940), valueType: 'Dword' },
      { settingId: 0x10d2bb16, settingIdHex: '0x10D2BB16', settingNameInfo: 'Anisotropic Filtering Mode', settingValue: '1', valueType: 'Dword' },
      { settingId: 0x101e61a9, settingIdHex: '0x101E61A9', settingNameInfo: 'Anisotropic Filtering Setting', settingValue: '16', valueType: 'Dword' },
    ],
  },
  {
    id: 'starter_fallout_nv_stutter',
    title: 'Fallout: New Vegas — DX9 Frame Pacing & Shader Cache',
    author: 'ARS-Nova401 Curated',
    description:
      'Stabilizes legacy DX9/dgVoodoo2 frame pacing with 16x AF, 10 GB shader cache, and per-game Maximum Performance clocks.',
    executables: ['FalloutNV.exe'],
    min_driver: '551.86',
    fileName: 'fallout_nv_stutter.nip',
    settings: [
      { settingId: 0x00ac8497, settingIdHex: '0x00AC8497', settingNameInfo: 'Shader Cache Size', settingValue: String(0x00002800), valueType: 'Dword' },
      { settingId: 0x10d2bb16, settingIdHex: '0x10D2BB16', settingNameInfo: 'Anisotropic Filtering Mode', settingValue: '1', valueType: 'Dword' },
      { settingId: 0x101e61a9, settingIdHex: '0x101E61A9', settingNameInfo: 'Anisotropic Filtering Setting', settingValue: '16', valueType: 'Dword' },
      { settingId: 0x1057eb71, settingIdHex: '0x1057EB71', settingNameInfo: 'Power Management Mode', settingValue: '1', valueType: 'Dword' },
    ],
  },
];

const BUNDLED_STARTER_NIP_MAP: Record<string, string> = {};

const BUILT_STARTER_PROFILES: RemoteProfileEntry[] = STARTER_SEEDS.map((seed) => {
  const xml = generateNipXmlFromSettings(seed.title, seed.executables[0], seed.settings);
  BUNDLED_STARTER_NIP_MAP[seed.id] = xml;
  return {
    id: seed.id,
    title: seed.title,
    author: seed.author,
    description: seed.description,
    executables: seed.executables,
    min_driver: seed.min_driver,
    nip_url: `https://raw.githubusercontent.com/ARS-Nova401/ngx-inspector/main/profiles/${seed.fileName}`,
    sha256: computeSha256HexSync(xml),
  };
});

export const DEFAULT_STARTER_REGISTRY: ProfileRegistryManifest = {
  registry_name: 'ngx-inspector Curated Starter Registry (Built-In)',
  updated_at: '2026-12-03T00:00:00Z',
  profiles: BUILT_STARTER_PROFILES,
};

export function getBundledStarterNipXml(profileId: string): string | null {
  return BUNDLED_STARTER_NIP_MAP[profileId] ?? null;
}

export function verifyStarterProfileSha256(profile: RemoteProfileEntry): {
  ok: boolean;
  xml: string | null;
  actualSha256: string | null;
} {
  const xml = getBundledStarterNipXml(profile.id);
  if (!xml) return { ok: false, xml: null, actualSha256: null };
  const actualSha256 = computeSha256HexSync(xml);
  return {
    ok: actualSha256.toLowerCase() === profile.sha256.trim().toLowerCase(),
    xml,
    actualSha256,
  };
}

/**
 * Collects a normalized lowercase set of all target executables across active registries
 * for cross-referencing against scanned games (`"Profile Available"` badges in Library).
 */
export function collectMatchingExecutables(
  registries: ProfileRegistryManifest[],
): Set<string> {
  const out = new Set<string>();
  for (const reg of registries) {
    for (const profile of reg.profiles) {
      for (const exe of profile.executables) {
        const clean = exe.trim().toLowerCase();
        if (clean) out.add(clean);
      }
    }
  }
  return out;
}

export function isValidRegistryManifest(raw: unknown): raw is ProfileRegistryManifest {
  if (!raw || typeof raw !== 'object' || Array.isArray(raw)) return false;
  const obj = raw as Record<string, unknown>;
  if (typeof obj.registry_name !== 'string' || !obj.registry_name.trim()) return false;
  if (typeof obj.updated_at !== 'string') return false;
  if (!Array.isArray(obj.profiles)) return false;
  for (const entry of obj.profiles) {
    if (!entry || typeof entry !== 'object' || Array.isArray(entry)) return false;
    const p = entry as Record<string, unknown>;
    if (
      typeof p.id !== 'string' ||
      typeof p.title !== 'string' ||
      typeof p.author !== 'string' ||
      typeof p.description !== 'string' ||
      typeof p.min_driver !== 'string' ||
      typeof p.nip_url !== 'string' ||
      typeof p.sha256 !== 'string' ||
      !Array.isArray(p.executables) ||
      p.executables.length === 0
    ) {
      return false;
    }
    if (!/^[a-f0-9]{64}$/i.test(p.sha256.trim())) return false;
    if (!validateClientRegistryUrl(p.nip_url).ok) return false;
  }
  return true;
}

export function buildShareableRegistryEntry(
  game: GameProfile,
  nipXml: string,
  author = 'Community Contributor',
): { entry: RemoteProfileEntry; sha256: string; jsonText: string } {
  const sha256 = computeSha256HexSync(nipXml);
  const slug = (game.executable || game.title || game.id || 'profile')
    .replace(/\.exe$/i, '')
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '_')
    .replace(/^_+|_+$/g, '') || 'custom_profile';
  const overrideCount = Object.keys(game.driverOverrides ?? {}).length;
  const entry: RemoteProfileEntry = {
    id: `community_${slug}`,
    title: `${game.title} — Community DRS Profile`,
    author: author.trim() || 'Community Contributor',
    description: `${game.api} driver profile exported from ngx-inspector for ${game.executable} (${overrideCount} driver override${overrideCount === 1 ? '' : 's'}). Replace nip_url with your hosted GitHub/Gist raw URL before publishing.`,
    executables: [game.executable],
    min_driver: game.dlss5?.installed ? '572.16' : '560.00',
    nip_url: `https://raw.githubusercontent.com/ARS-Nova401/ngx-inspector/main/profiles/${slug}.nip`,
    sha256,
  };
  return {
    entry,
    sha256,
    jsonText: JSON.stringify(entry, null, 2),
  };
}

