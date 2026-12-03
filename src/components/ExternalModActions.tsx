import React, { useState } from 'react';
import type { GameProfile } from '../types/domain';
import { changeExternalMods, previewExternalMods, type ExternalPreview } from '../utils/desktopBridge';

export function ExternalModActions({ game, refresh }: { game: GameProfile; refresh?: () => void }) {
  const [preview, setPreview] = useState<ExternalPreview>();
  const [selected, setSelected] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState('');
  const [error, setError] = useState('');
  const button = 'rounded-lg border px-3 py-2 text-xs font-semibold disabled:opacity-50';
  async function run(action?: 'remove' | 'replace' | 'undo' | 'addon') {
    setBusy(true);
    setError('');
    setMessage('');
    try {
      if (action && preview) {
        const items = preview.items.filter(item => selected.includes(item.path));
        setMessage(await changeExternalMods(game, action, items));
        refresh?.();
      }
      const next = await previewExternalMods(game);
      setPreview(next);
      setSelected(next.items.filter(item => !item.change.startsWith("Review candidate")).map(item => item.path));
    } catch (e) {
      setError(String(e));
    } finally { setBusy(false); }
  }
  return <section className="space-y-2 border-t pt-3 text-xs" aria-label="External mod management">
    <button className={button} disabled={busy} onClick={() => void run()}>Review external mods and backups</button>
    {busy && <p role="status">Checking files…</p>}
    {message && <p role="status">{message}</p>}
    {error && <p role="alert">{error}</p>}
    {preview && <div className="space-y-2">
      {preview.backup ? <>
        <p className="break-all">External backup: {preview.backup}</p>
        {preview.undoAvailable
          ? <button className={button} disabled={busy} onClick={() => void run('undo')}>Restore external backup</button>
          : <p>Restore the managed installation first to free the original paths.</p>}
      </> : <>
        {preview.items.length > 0 ? <>
          <p>Only checked changes will be applied. Remove saves the selected mod files and settings in a reversible backup. Replace also installs the compatible recipe. Restoring factory game files requires original backups.</p>
          {preview.items.map(item => <label key={item.path} className="flex gap-2 items-start break-all">
            <input type="checkbox" disabled={busy} checked={selected.includes(item.path)}
              onChange={e => setSelected(list => e.target.checked ? [...list, item.path] : list.filter(p => p !== item.path))}/>
            {item.path} · {item.change} <code>{item.sha256}</code>
          </label>)}
          <div className="flex gap-2 flex-wrap">
            {preview.items.some(i => /^(renodx(-dlss5)?\.addon64|dlss5-feed\.addon32)$/.test(i.path)) &&
              <button className={button} disabled={busy || selected.length !== 1 || !/^(renodx(-dlss5)?\.addon64|dlss5-feed\.addon32)$/.test(selected[0])} onClick={() => void run('addon')}>Replace selected add-on only (keeps settings)</button>}
            {preview.legacy ? <p>Older inventory found. Remove or restore selected mod files while keeping the original backup records.</p> : <button className={button} disabled={busy || !selected.length} onClick={() => void run('replace')}>Back up and replace selected</button>}
            <button className={button} disabled={busy || !selected.length} onClick={() => void run('remove')}>Back up and remove selected</button>
          </div>
        </> : <p>No verified external files available for selection. Review unrecognized files with their original installer.</p>}
        {preview.retained.length > 0 && <div><strong>Kept in place</strong><ul>{preview.retained.map(item => <li className="break-all" key={item}>{item}</li>)}</ul></div>}
      </>}
    </div>}
  </section>;
}
