import React from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import assert from 'node:assert/strict';
import test from 'node:test';
import { Dlss5StudioTab } from './Dlss5StudioTab';
import { createInitialAppState } from '../state/appStore';
import { RTX_GPU_DATABASE } from '../data/catalog';
import type { Dlss5InstallStatus } from '../types/domain';

function studio(status: Dlss5InstallStatus, trusted: boolean) {
  const state = createInitialAppState({ includeDemoGames: true });
  const game = state.games[0];
  game.dlss5 = { ...game.dlss5, installStatus: status, installed: status !== 'incomplete',
    originalStateBackedUp: trusted };
  const noop = () => {};
  return renderToStaticMarkup(<Dlss5StudioTab game={game} activeGpu={RTX_GPU_DATABASE[0]}
    dependencies={state.dependencies} dlssCatalog={state.dlssCatalog} controlHeightPx={42}
    gpuPresetOptionalEnabled={false} isDesktop onInstallDlss5={noop} onUninstallDlss5={noop}
    onLaunchGame={noop} onVerifyDiskStatus={noop} onUpdateDlss5={noop}
    onApplyGpuOptimal={noop} onSetGpuPresetOptional={noop} onInstallAllDependencies={noop}
    onForceDisableDriverAa={noop} onOpenDlssDownloads={noop} onUpdateGameDlssVersionsOnly={noop} />);
}

test('external and unverifiable stacks offer read-only actions even with stale backup flags', () => {
  for (const status of ['external_detected', 'recovery_blocked'] as const) {
    const html = studio(status, true);
    assert.match(html, /Launch Game/);
    assert.match(html, /Review external mods and backups/);
    for (const label of ['SR recipe', 'NR recipe', 'Detected stack', 'Planned stack', 'Disk status']) assert.ok(html.includes(label));
    assert.doesNotMatch(html,/Partial \/ Missing Runtime Files/);
    assert.doesNotMatch(html, /0\/0 cached/);
    assert.doesNotMatch(html, /Uninstall &amp; Restore|Re-Deploy Managed|Update DLSS DLLs Only|All 6 workflow stages verified|Use expert stack/);
  }
});

test('restore requires a verified record and remains available for a repairable managed installation', () => {
  for (const status of ['verified', 'incomplete'] as const) {
    assert.match(studio(status, true), /Uninstall &amp; Restore/);
    assert.doesNotMatch(studio(status, false), /Uninstall &amp; Restore/);
  }
});
