import type {
  Dlss5InstallStatus,
  GameDlss5Settings,
  GameProfile,
  GraphicsApi,
  LauncherName,
  LibrarySortBy,
  ModLoadedStatus,
  NeuralVerifiedStatus,
} from '../types/domain';
import { DLSS5_MOD_STACKS } from './dlss5Engine';

export type StatusTone = 'good' | 'warn' | 'bad' | 'neutral';

export interface StatusCellDescriptor<S extends string> {
  state: S;
  label: string;
  detail: string;
  tone: StatusTone;
}

export interface ThreePartGameStatus {
  filesInstalled: StatusCellDescriptor<Dlss5InstallStatus>;
  modLoadedLastLaunch: StatusCellDescriptor<ModLoadedStatus>;
  neuralRenderingVerified: StatusCellDescriptor<NeuralVerifiedStatus>;
  overallCardSummary: string;
  needsRepair: boolean;
  hasFilesOnDisk: boolean;
}

export interface FileDriftSummary {
  hasDrift: boolean;
  headline: string;
  explanation: string;
  changedFiles: string[];
  missingFiles: string[];
}

export interface LibraryFilterCriteria {
  searchQuery: string;
  launcherFilter: LauncherName | 'All' | 'ALL';
  apiFilter: GraphicsApi | 'All' | 'ALL';
  dlss5ActiveOnly: boolean;
  sortBy: LibrarySortBy;
}

/**
 * Resolves the effective on-disk installation status without falsely assuming
 * runtime activation when only static DLLs exist.
 */
export function resolveEffectiveInstallStatus(dlss5: GameDlss5Settings): Dlss5InstallStatus {
  if (dlss5.installStatus) {
    return dlss5.installStatus;
  }
  if ((dlss5.changedFiles?.length ?? 0) > 0) {
    return 'files_changed';
  }
  if ((dlss5.missingFiles?.length ?? 0) > 0 && !dlss5.installed) {
    return 'incomplete';
  }
  return dlss5.installed ? 'verified' : 'not_installed';
}

/**
 * Derives the three separate, evidence-backed per-game states:
 * 1. Files installed (proven by manifest + disk file verification)
 * 2. Mod loaded on last launch (proven strictly by fresh runtime hook logs; never assumed from DLL presence)
 * 3. Neural Rendering verified (proven strictly by fresh neural runtime log evidence)
 */
export function deriveThreePartGameStatus(game: GameProfile): ThreePartGameStatus {
  const { dlss5 } = game;
  const installState = resolveEffectiveInstallStatus(dlss5);
  const changedCount = dlss5.changedFiles?.length ?? 0;
  const missingCount = dlss5.missingFiles?.length ?? 0;

  let filesInstalled: StatusCellDescriptor<Dlss5InstallStatus>;
  switch (installState) {
    case 'verified':
      filesInstalled = {
        state: 'verified',
        label: 'Verified',
        detail:
          dlss5.installedFiles.length > 0
            ? `${dlss5.installedFiles.length} staged files verified on disk`
            : 'All staged files verified on disk',
        tone: 'good',
      };
      break;
    case 'external_detected':
      filesInstalled = {
        state: 'external_detected',
        label: 'External files',
        detail: 'Pre-existing external DLSS 5 hooks detected in game folder',
        tone: 'good',
      };
      break;
    case 'files_changed': {
      const parts: string[] = [];
      if (changedCount > 0) parts.push(`${changedCount} modified`);
      if (missingCount > 0) parts.push(`${missingCount} missing`);
      filesInstalled = {
        state: 'files_changed',
        label: 'Files changed',
        detail: parts.length > 0 ? parts.join(', ') : 'Staged files differ from last installation',
        tone: 'warn',
      };
      break;
    }
    case 'incomplete':
      filesInstalled = {
        state: 'incomplete',
        label: 'Incomplete',
        detail:
          missingCount > 0
            ? `${missingCount} required runtime file${missingCount === 1 ? '' : 's'} missing`
            : 'Partial mod files detected — repair recommended',
        tone: 'warn',
      };
      break;
    case 'not_installed':
    default:
      filesInstalled = {
        state: 'not_installed',
        label: 'Not installed',
        detail: dlss5.restoredToOriginalAt
          ? `Restored to original state (${dlss5.restoredToOriginalAt})`
          : 'Original unmodified game folder',
        tone: 'neutral',
      };
      break;
  }

  const canTrustRuntimeEvidence =
    installState === 'verified' || installState === 'external_detected';

  let modLoadedLastLaunch: StatusCellDescriptor<ModLoadedStatus>;
  if (!canTrustRuntimeEvidence) {
    modLoadedLastLaunch = {
      state: 'not_verified',
      label: 'Not verified',
      detail:
        installState === 'not_installed'
          ? 'Mod files are not installed'
          : 'Files changed since last verified session',
      tone: 'neutral',
    };
  } else if (dlss5.modLoadedStatus === 'loaded') {
    modLoadedLastLaunch = {
      state: 'loaded',
      label: 'Loaded',
      detail: dlss5.modLoadedDetail || 'Confirmed in game folder log on last launch',
      tone: 'good',
    };
  } else if (dlss5.modLoadedStatus === 'error') {
    modLoadedLastLaunch = {
      state: 'error',
      label: 'Load error',
      detail: dlss5.modLoadedDetail || 'Proxy hook reported an error on last launch',
      tone: 'bad',
    };
  } else {
    modLoadedLastLaunch = {
      state: 'not_verified',
      label: 'Not verified',
      detail: dlss5.modLoadedDetail || 'No fresh hook log from last launch',
      tone: 'neutral',
    };
  }

  let neuralRenderingVerified: StatusCellDescriptor<NeuralVerifiedStatus>;
  if (!canTrustRuntimeEvidence) {
    neuralRenderingVerified = {
      state: 'not_verified',
      label: 'Not verified',
      detail:
        installState === 'not_installed'
          ? 'Neural runtime not installed'
          : 'Verify or repair files before checking runtime',
      tone: 'neutral',
    };
  } else if (
    modLoadedLastLaunch.state === 'loaded' &&
    dlss5.neuralVerifiedStatus === 'verified'
  ) {
    neuralRenderingVerified = {
      state: 'verified',
      label: 'Verified',
      detail: dlss5.neuralVerifiedDetail || 'Neural pipeline confirmed in last launch log',
      tone: 'good',
    };
  } else if (dlss5.neuralVerifiedStatus === 'error') {
    neuralRenderingVerified = {
      state: 'error',
      label: 'Error',
      detail: dlss5.neuralVerifiedDetail || 'Neural runtime reported an initialization error',
      tone: 'bad',
    };
  } else {
    neuralRenderingVerified = {
      state: 'not_verified',
      label: 'Not verified',
      detail:
        dlss5.neuralVerifiedDetail ||
        (modLoadedLastLaunch.state === 'loaded'
          ? 'Hook loaded, but neural pipeline log was not found'
          : 'Launch game to generate runtime log proof'),
      tone: 'neutral',
    };
  }

  const needsRepair = installState === 'files_changed' || installState === 'incomplete';
  const hasFilesOnDisk =
    installState === 'verified' ||
    installState === 'external_detected' ||
    installState === 'files_changed' ||
    installState === 'incomplete';

  let overallCardSummary = 'Not Installed';
  if (neuralRenderingVerified.state === 'verified') {
    overallCardSummary = 'Neural Rendering Verified';
  } else if (modLoadedLastLaunch.state === 'loaded') {
    overallCardSummary = 'Mod Loaded · Neural Not Verified';
  } else if (installState === 'files_changed') {
    overallCardSummary = 'Files Changed · Repair Available';
  } else if (installState === 'incomplete') {
    overallCardSummary = 'Incomplete · Repair Available';
  } else if (installState === 'verified') {
    overallCardSummary = 'Files Installed · Not Verified';
  } else if (installState === 'external_detected') {
    overallCardSummary = 'External Files · Not Verified';
  }

  return {
    filesInstalled,
    modLoadedLastLaunch,
    neuralRenderingVerified,
    overallCardSummary,
    needsRepair,
    hasFilesOnDisk,
  };
}

/**
 * Summarizes post-install file drift without guessing unverified causes
 * (never claims "Steam update detected").
 */
export function describeFileChanges(dlss5: GameDlss5Settings): FileDriftSummary {
  const installState = resolveEffectiveInstallStatus(dlss5);
  const changedFiles = (dlss5.changedFiles ?? []).map(sanitizeRelativeArtifactName);
  const missingFiles = (dlss5.missingFiles ?? []).map(sanitizeRelativeArtifactName);
  const hasDrift =
    installState === 'files_changed' ||
    installState === 'incomplete' ||
    changedFiles.length > 0 ||
    missingFiles.length > 0;

  if (!hasDrift) {
    return {
      hasDrift: false,
      headline: 'No file changes detected',
      explanation: 'All staged files match the last recorded installation state.',
      changedFiles: [],
      missingFiles: [],
    };
  }

  if (installState === 'files_changed' || changedFiles.length > 0) {
    return {
      hasDrift: true,
      headline: 'Files changed',
      explanation:
        'One or more game-folder files differ from the last recorded installation state. Nothing was overwritten automatically — review the changes below and click Repair if you want to restore the selected DLSS 5 stack.',
      changedFiles,
      missingFiles,
    };
  }

  return {
    hasDrift: true,
    headline: 'Incomplete installation files',
    explanation:
      'One or more required runtime files are missing from the game folder. Click Repair to stage the missing components without overwriting unrelated files.',
    changedFiles,
    missingFiles,
  };
}

/**
 * Strips directory prefixes so only safe relative or bare filenames appear in UI/diagnostics.
 */
export function sanitizeRelativeArtifactName(raw: string): string {
  const trimmed = raw.trim();
  if (!trimmed) return '';
  // Strip Windows drive root or UNC prefix if accidentally included
  const withoutDrive = trimmed
    .replace(/^[A-Za-z]:[\\/]+/, '')
    .replace(/^\\\\[^\\/]+[\\/]+[^\\/]+[\\/]+/, '')
    .replace(/^\/+(?:Users|home|mnt|var|tmp|opt)\/[^/]+\//i, '');
  // Redact any embedded Users/<username> segment
  return withoutDrive.replace(/Users[\\/]+[^\\/]+[\\/]+/gi, '');
}

const SAFE_LEAF_FILE_RE =
  /([A-Za-z0-9_.-]+\.(?:exe|dll|ini|fx|fxh|addon64|addon32|conf|log|json|nip))$/i;

function replacePathMatchWithSafeToken(match: string): string {
  const cleaned = match.replace(/[),.;:'"]+$/, '');
  const trailing = match.slice(cleaned.length);
  const leaf = SAFE_LEAF_FILE_RE.exec(cleaned);
  if (leaf) {
    return `<redacted-path>/${leaf[1]}${trailing}`;
  }
  return `<redacted-path>${trailing}`;
}

/**
 * Removes Windows usernames, local drive/UNC/POSIX paths, environment user paths,
 * email addresses, and bearer/API tokens from diagnostic strings.
 */
export function redactSensitivePathsAndTokens(raw?: string | null): string {
  if (!raw) return 'None';
  const trimmed = raw.trim();
  if (!trimmed) return 'None';

  let out = trimmed;

  // Redact tokens / credentials
  out = out.replace(/\b(?:ghp|gho|ghu|ghs|ghr)_[A-Za-z0-9_]+\b/g, '<redacted-token>');
  out = out.replace(/\bgithub_pat_[A-Za-z0-9_]+\b/g, '<redacted-token>');
  out = out.replace(/\bBearer\s+[A-Za-z0-9._~+/=-]+/gi, 'Bearer <redacted-token>');

  // Redact email addresses
  out = out.replace(/\b[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}\b/g, '<redacted-email>');

  // Redact UNC paths: \\server\share\...
  out = out.replace(/\\\\[^\s"'<>|]+/g, replacePathMatchWithSafeToken);

  // Redact Windows drive paths (including spaces inside common folders up to file extension or quote/end)
  out = out.replace(
    /[A-Za-z]:[\\/](?:[^\s\\/:*?"<>|]+[\\/])*[^\s\\/:*?"<>|]+(?:\s+[^\s\\/:*?"<>|]+)*(?:[\\/][^\s\\/:*?"<>|]+)*/g,
    replacePathMatchWithSafeToken
  );
  // Catch bare drive roots like C:\ or D:/
  out = out.replace(/\b[A-Za-z]:[\\/]+/g, '<redacted-path>');

  // Redact %USERPROFILE% / %APPDATA% / %LOCALAPPDATA% paths
  out = out.replace(
    /%(?:USERPROFILE|APPDATA|LOCALAPPDATA|HOMEPATH)%[^\s"']*/gi,
    replacePathMatchWithSafeToken
  );

  // Redact POSIX /Users/<name>/... or /home/<name>/... or /mnt/<drive>/...
  out = out.replace(
    /\/(?:Users|home|mnt|var\/folders|private\/var)\/[^\s"']+/gi,
    replacePathMatchWithSafeToken
  );

  return out;
}

export interface BuildDiagnosticsOptions {
  appVersion: string;
  game: GameProfile;
  lastError?: string | null;
}

function formatRendererLabel(api: GraphicsApi, hasNativeDlss: boolean): string {
  const apiText = api === 'DX9_10' ? 'Legacy DX9 / DX10' : api;
  return `${apiText} (${hasNativeDlss ? 'Native DLSS' : 'No Native DLSS'})`;
}

/**
 * Builds a concise, human-readable plain-text diagnostics summary suitable for clipboard sharing.
 * Guaranteed free of Windows usernames, local directory paths, and automatic network activity.
 */
export function buildGameDiagnosticsReport({
  appVersion,
  game,
  lastError,
}: BuildDiagnosticsOptions): string {
  const threePart = deriveThreePartGameStatus(game);
  const drift = describeFileChanges(game.dlss5);
  const stackMeta = DLSS5_MOD_STACKS[game.dlss5.overrideStack];
  const exeLeaf = sanitizeRelativeArtifactName(game.executable) || 'unknown.exe';
  const arch = game.exeArchitecture ?? 'x64';
  const effectiveError = redactSensitivePathsAndTokens(lastError ?? game.dlss5.lastError ?? null);

  const lines: string[] = [
    `ngx-inspector Diagnostics (v${appVersion.replace(/^v/i, '')})`,
    `Game: ${game.title} (${exeLeaf}, ${arch}, ${game.launcher})`,
    `Detected Renderer: ${formatRendererLabel(game.api, game.hasNativeDlss)}`,
    `Selected Stack: ${stackMeta ? `${stackMeta.shortName} [${game.dlss5.overrideStack}]` : game.dlss5.overrideStack}`,
    `DLL Versions: DLSS SR v${game.dlss5.selectedDlssSrVersion} | DLSS FG v${game.dlss5.selectedDlssFgVersion} | Neural Runtime v${game.dlss5.selectedDlssNeuralVersion}`,
    `Files Installed: ${threePart.filesInstalled.label} (${redactSensitivePathsAndTokens(threePart.filesInstalled.detail)})`,
    `Mod Loaded (Last Launch): ${threePart.modLoadedLastLaunch.label} (${redactSensitivePathsAndTokens(threePart.modLoadedLastLaunch.detail)})`,
    `Neural Rendering Verified: ${threePart.neuralRenderingVerified.label} (${redactSensitivePathsAndTokens(threePart.neuralRenderingVerified.detail)})`,
  ];

  if (drift.changedFiles.length > 0) {
    lines.push(`Changed Files: ${drift.changedFiles.join(', ')}`);
  }
  if (drift.missingFiles.length > 0) {
    lines.push(`Missing Files: ${drift.missingFiles.join(', ')}`);
  }
  if (game.isMultiplayer) {
    lines.push(
      `Multiplayer Safety: ${game.dlss5.multiplayerOverrideUnlocked ? 'Override Unlocked' : 'Locked'}${
        game.antiCheatName ? ` (${game.antiCheatName})` : ''
      }`
    );
  }
  lines.push(`Last Error: ${effectiveError}`);

  return lines.join('\n');
}

function statusSortRank(game: GameProfile): number {
  const s = deriveThreePartGameStatus(game);
  if (s.needsRepair) return 0;
  if (s.neuralRenderingVerified.state === 'verified') return 1;
  if (s.modLoadedLastLaunch.state === 'loaded') return 2;
  if (s.hasFilesOnDisk) return 3;
  return 4;
}

/**
 * Shared pure filter + sort pipeline used by both GameLibraryView and the Game Detail Modal's
 * Previous / Next Game navigation so stepping through games always matches the visible library order.
 */
export function filterAndSortLibraryGames(
  games: GameProfile[],
  criteria: LibraryFilterCriteria
): GameProfile[] {
  const q = criteria.searchQuery.trim().toLowerCase();

  const filtered = games.filter((game) => {
    const matchesSearch =
      !q ||
      game.title.toLowerCase().includes(q) ||
      game.executable.toLowerCase().includes(q) ||
      game.launcher.toLowerCase().includes(q) ||
      game.api.toLowerCase().includes(q) ||
      game.genre.toLowerCase().includes(q) ||
      (game.steamAppId ?? '').toLowerCase().includes(q);
    const matchesLauncher =
      criteria.launcherFilter === 'All' ||
      criteria.launcherFilter === 'ALL' ||
      game.launcher === criteria.launcherFilter;
    const matchesApi =
      criteria.apiFilter === 'All' ||
      criteria.apiFilter === 'ALL' ||
      game.api === criteria.apiFilter;

    if (!matchesSearch || !matchesLauncher || !matchesApi) {
      return false;
    }

    if (criteria.dlss5ActiveOnly) {
      const status = deriveThreePartGameStatus(game);
      return status.hasFilesOnDisk;
    }
    return true;
  });

  const sorted = [...filtered];
  sorted.sort((a, b) => {
    switch (criteria.sortBy) {
      case 'title_desc':
        return b.title.localeCompare(a.title, undefined, { sensitivity: 'base' });
      case 'recent': {
        const cmp = (b.lastModified || '').localeCompare(a.lastModified || '');
        return cmp !== 0
          ? cmp
          : a.title.localeCompare(b.title, undefined, { sensitivity: 'base' });
      }
      case 'launcher': {
        const cmp = a.launcher.localeCompare(b.launcher, undefined, { sensitivity: 'base' });
        return cmp !== 0
          ? cmp
          : a.title.localeCompare(b.title, undefined, { sensitivity: 'base' });
      }
      case 'status': {
        const diff = statusSortRank(a) - statusSortRank(b);
        return diff !== 0
          ? diff
          : a.title.localeCompare(b.title, undefined, { sensitivity: 'base' });
      }
      case 'title_asc':
      default:
        return a.title.localeCompare(b.title, undefined, { sensitivity: 'base' });
    }
  });

  return sorted;
}
