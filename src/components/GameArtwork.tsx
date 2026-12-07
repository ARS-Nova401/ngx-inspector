import React, { useEffect, useState } from 'react';
import { convertFileSrc } from '@tauri-apps/api/core';
import type { GameProfile } from '../types/domain';
import { isDesktopRuntime } from '../utils/desktopBridge';

interface GameArtworkProps {
  game: GameProfile;
  className?: string;
  showTitleOverlay?: boolean;
}

export const GameArtwork: React.FC<GameArtworkProps> = ({
  game,
  className = '',
  showTitleOverlay = false,
}) => {
  const steamHeaderUrl = game.steamAppId
    ? `https://shared.cloudflare.steamstatic.com/store_item_assets/steam/apps/${game.steamAppId}/header.jpg`
    : undefined;

  const rawCustomUrl = game.customArtworkUrl?.trim();
  const resolvedCustomUrl =
    rawCustomUrl && rawCustomUrl.startsWith('ngx-artwork://') && isDesktopRuntime()
      ? convertFileSrc(rawCustomUrl.slice('ngx-artwork://'.length).replace(/^\/+/, ''), 'ngx-artwork')
      : rawCustomUrl;

  const targetSrc = resolvedCustomUrl || steamHeaderUrl;
  const [imgFailed, setImgFailed] = useState(false);

  useEffect(() => {
    setImgFailed(false);
  }, [targetSrc]);

  const palette =
    Array.isArray(game.artworkPalette) && game.artworkPalette.length === 3
      ? game.artworkPalette
      : (['#0f172a', '#1e293b', '#65a30d'] as const);
  const [bgStart, bgMid, accentColor] = palette;

  return (
    <div
      className={`relative overflow-hidden select-none bg-slate-900 ${className}`}
      style={{
        backgroundImage: `linear-gradient(135deg, ${bgStart} 0%, ${bgMid} 68%, ${accentColor}33 100%)`,
      }}
    >
      {/* Bespoke geometric SVG backdrop — visible immediately and serves as resilient zero-broken-image fallback */}
      <svg
        viewBox="0 0 460 215"
        aria-hidden="true"
        className="absolute inset-0 w-full h-full object-cover opacity-55"
        preserveAspectRatio="xMidYMid slice"
      >
        <defs>
          <linearGradient id={`grad-${game.id}`} x1="0%" y1="0%" x2="100%" y2="100%">
            <stop offset="0%" stopColor={accentColor} stopOpacity="0.32" />
            <stop offset="100%" stopColor={bgStart} stopOpacity="0.05" />
          </linearGradient>
        </defs>
        <circle cx="380" cy="40" r="110" fill={`url(#grad-${game.id})`} />
        <path
          d="M0 175 L140 95 L255 150 L390 60 L460 110 L460 215 L0 215 Z"
          fill={accentColor}
          fillOpacity="0.14"
        />
        <g stroke={accentColor} strokeOpacity="0.24" strokeWidth="1">
          <line x1="28" y1="0" x2="28" y2="215" />
          <line x1="0" y1="175" x2="460" y2="175" />
        </g>
      </svg>

      {targetSrc && !imgFailed ? (
        <img
          src={targetSrc}
          alt={`${game.title} cover artwork`}
          referrerPolicy="no-referrer"
          loading="lazy"
          onError={() => setImgFailed(true)}
          className="relative z-10 w-full h-full object-cover transition-transform duration-200 group-hover:scale-[1.02]"
        />
      ) : (
        <div className="relative z-10 w-full h-full flex flex-col justify-between p-4">
          <div className="text-[11px] font-mono tracking-tight text-slate-300/80">
            {game.launcher} · {game.api}
          </div>
          <div>
            <div className="font-display text-base font-bold text-white leading-snug line-clamp-2">
              {game.title}
            </div>
            <div className="text-xs font-mono text-slate-300/75 mt-0.5 truncate">
              {game.executable}
            </div>
          </div>
        </div>
      )}

      {showTitleOverlay && targetSrc && !imgFailed && (
        <div className="absolute inset-x-0 bottom-0 z-20 bg-gradient-to-t from-black/85 via-black/45 to-transparent p-3.5">
          <div className="font-display text-sm font-bold text-white truncate">
            {game.title}
          </div>
        </div>
      )}
    </div>
  );
};
