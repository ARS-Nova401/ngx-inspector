import type {
  DpiMode,
  GameProfile,
  InspectorParameter,
  ScanFolderEntry,
  WorkspaceWidth,
} from '../types/domain';

export interface DisplayEnvironment {
  screenWidth: number;
  screenHeight: number;
  viewportWidth: number;
  devicePixelRatio: number;
}

export interface ComputedDpiLayout {
  mode: DpiMode;
  autoDetectedScale: 100 | 125 | 150 | 175 | 200;
  effectiveScalePercent: 100 | 125 | 150 | 175 | 200;
  pixelsPerPoint: number;
  rootFontSizePx: number;
  sidebarWidthPx: number;
  controlHeightPx: number;
  containerPaddingPx: number;
  detectionReason: string;
}

export function getWorkspaceWidthClass(width: WorkspaceWidth): string {
  switch (width) {
    case 'full':
      return 'max-w-none';
    case 'wide':
      return 'max-w-[1800px]';
    case 'contained':
    default:
      return 'max-w-[1440px]';
  }
}

/**
 * Automatically determines Windows / monitor High-DPI scaling from screen resolution
 * and OS `devicePixelRatio` scaling settings, while honoring manual preset overrides
 * and clamping safely on small viewports.
 */
export function computeAutoAndEffectiveDpi(
  mode: DpiMode,
  env: DisplayEnvironment,
): ComputedDpiLayout {
  const dpr = Number.isFinite(env.devicePixelRatio) && env.devicePixelRatio > 0 ? env.devicePixelRatio : 1;
  const physicalWidth = Math.round(env.screenWidth * dpr);

  let autoDetectedScale: 100 | 125 | 150 | 175 | 200 = 100;
  let detectionReason = '';

  if (dpr >= 1.9) {
    autoDetectedScale = 200;
    detectionReason = `Windows 200% OS scaling (${dpr.toFixed(2)}x DPR, ${physicalWidth}px physical width)`;
  } else if (dpr >= 1.65) {
    autoDetectedScale = 175;
    detectionReason = `Windows 175% OS scaling (${dpr.toFixed(2)}x DPR, ${physicalWidth}px physical width)`;
  } else if (dpr >= 1.4 || env.screenWidth >= 3440) {
    autoDetectedScale = 150;
    detectionReason =
      dpr >= 1.4
        ? `Windows 150% OS scaling (${dpr.toFixed(2)}x DPR)`
        : `Ultra-wide / 4K screen (${env.screenWidth}×${env.screenHeight})`;
  } else if (dpr >= 1.15 || env.screenWidth >= 2560) {
    autoDetectedScale = 125;
    detectionReason =
      dpr >= 1.15
        ? `Windows 125% OS scaling (${dpr.toFixed(2)}x DPR)`
        : `QHD+ resolution (${env.screenWidth}×${env.screenHeight})`;
  } else {
    autoDetectedScale = 100;
    detectionReason = `Standard 100% scaling (${env.screenWidth}×${env.screenHeight} @ ${dpr.toFixed(2)}x DPR)`;
  }

  const targetPercent = mode === 'auto' ? autoDetectedScale : mode;
  const rawPpp = targetPercent / 100;

  // Clamp effective layout expansion on narrow viewports so UI never clips horizontally
  const maxViewportSafePpp =
    env.viewportWidth < 640 ? 1.1 : env.viewportWidth < 1024 ? 1.25 : 2.0;
  const clampedPpp = Math.min(rawPpp, maxViewportSafePpp);

  return {
    mode,
    autoDetectedScale,
    effectiveScalePercent: targetPercent,
    pixelsPerPoint: Number(rawPpp.toFixed(2)),
    rootFontSizePx: Math.round(16 * Math.min(clampedPpp, 1.38)),
    sidebarWidthPx: Math.round(268 * Math.min(clampedPpp, 1.25)),
    controlHeightPx: Math.max(40, Math.round(38 * Math.min(clampedPpp, 1.35))),
    containerPaddingPx: Math.max(16, Math.round(20 * Math.min(clampedPpp, 1.3))),
    detectionReason,
  };
}

function escapeXml(val: string): string {
  return val
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;')
    .replaceAll("'", '&apos;');
}

/**
 * Exports a game's NVIDIA Profile Inspector overrides to Orbmu2k `.nip` XML format.
 */
export function exportGameToNipXml(
  game: GameProfile,
  parameters: InspectorParameter[],
): string {
  const entries: string[] = [];

  for (const param of parameters) {
    const val = game.driverOverrides[param.id] ?? param.defaultValue;
    if (val !== param.defaultValue) {
      const opt = param.options.find((o) => o.value === val);
      if (opt) {
        const decId = parseInt(param.hexSettingId, 16);
        const decVal = parseInt(opt.hexDword, 16);
        entries.push(
          [
            '      <ProfileSetting>',
            `        <SettingNameInfo>${escapeXml(param.name)}</SettingNameInfo>`,
            `        <SettingID>${Number.isNaN(decId) ? param.hexSettingId : decId}</SettingID>`,
            `        <SettingValue>${Number.isNaN(decVal) ? opt.hexDword : decVal}</SettingValue>`,
            `        <ValueType>${param.valueType}</ValueType>`,
            '      </ProfileSetting>',
          ].join('\n'),
        );
      }
    }
  }

  return [
    '<?xml version="1.0" encoding="utf-16"?>',
    '<ArrayOfProfile>',
    '  <Profile>',
    `    <ProfileName>${escapeXml(game.title)}</ProfileName>`,
    '    <Executeables>',
    `      <string>${escapeXml(game.executable.toLowerCase())}</string>`,
    '    </Executeables>',
    '    <Settings>',
    ...(entries.length > 0 ? entries : ['      <!-- Driver Defaults -->']),
    '    </Settings>',
    '  </Profile>',
    '</ArrayOfProfile>',
  ].join('\n');
}

/**
 * Parses an Orbmu2k `.nip` XML file and maps matching SettingIDs back into driverOverrides.
 */
export function importNipXmlOverrides(
  xml: string,
  parameters: InspectorParameter[],
): { matchedOverrides: Record<string, string>; importedCount: number; error?: string } {
  const trimmed = xml.trim();
  if (!trimmed.includes('<Profile')) {
    return {
      matchedOverrides: {},
      importedCount: 0,
      error: 'Invalid .nip file: expected <Profile> XML element.',
    };
  }

  const byDec = new Map<number, InspectorParameter>();
  const byHex = new Map<string, InspectorParameter>();
  for (const p of parameters) {
    const dec = parseInt(p.hexSettingId, 16);
    if (!Number.isNaN(dec)) byDec.set(dec, p);
    byHex.set(p.hexSettingId.toLowerCase(), p);
  }

  const matchedOverrides: Record<string, string> = {};
  const blockRegex = /<ProfileSetting>([\s\S]*?)<\/ProfileSetting>/gi;
  let match: RegExpExecArray | null;

  while ((match = blockRegex.exec(trimmed)) !== null) {
    const block = match[1];
    const idMatch = block.match(/<SettingID>([^<]+)<\/SettingID>/i);
    const valMatch = block.match(/<SettingValue>([^<]+)<\/SettingValue>/i);
    if (!idMatch || !valMatch) continue;

    const rawId = idMatch[1].trim();
    const rawVal = valMatch[1].trim();

    const param = rawId.toLowerCase().startsWith('0x')
      ? byHex.get(rawId.toLowerCase())
      : byDec.get(Number(rawId));
    if (!param) continue;

    const valNum = rawVal.toLowerCase().startsWith('0x')
      ? parseInt(rawVal, 16)
      : Number(rawVal);

    const opt = param.options.find((o) => {
      const optNum = parseInt(o.hexDword, 16);
      return o.value === rawVal || (!Number.isNaN(valNum) && optNum === valNum);
    });

    if (opt && opt.value !== param.defaultValue) {
      matchedOverrides[param.id] = opt.value;
    }
  }

  return {
    matchedOverrides,
    importedCount: Object.keys(matchedOverrides).length,
  };
}

/**
 * Validates custom Windows installation folder paths for game scanning.
 */
export function validateWindowsScanFolder(
  inputPath: string,
  existing: ScanFolderEntry[],
): { valid: boolean; normalized: string; error?: string } {
  const normalized = inputPath.trim().replace(/\//g, '\\').replace(/\\+$/, '');
  if (!normalized) {
    return {
      valid: false,
      normalized,
      error: 'Enter a Windows installation directory path (e.g. D:\\SteamLibrary\\steamapps\\common).',
    };
  }
  if (!/^[A-Za-z]:\\/.test(normalized) && !normalized.startsWith('\\\\')) {
    return {
      valid: false,
      normalized,
      error: 'Folder path must start with a Windows drive letter (e.g. D:\\Games) or UNC share.',
    };
  }
  if (existing.some((e) => e.path.toLowerCase() === normalized.toLowerCase())) {
    return {
      valid: false,
      normalized,
      error: 'This directory is already included in the scanner list.',
    };
  }
  return { valid: true, normalized };
}
