import React from 'react';
import { BUILD_INFO } from '../data/buildInfo';
import type { MainNavTab } from '../types/domain';

interface TopBarProps {
  activeNav: MainNavTab;
  isScanning?: boolean;
  onSelectNav: (nav: MainNavTab) => void;
  onScanGames: () => void;
}

export const TopBar: React.FC<TopBarProps> = ({
  activeNav,
  isScanning = false,
  onSelectNav,
  onScanGames,
}) => {
  const navItems: { id: MainNavTab; label: string; shortLabel: string }[] = [
    { id: 'library', label: 'Library', shortLabel: 'Library' },
    { id: 'presets', label: 'Online Presets', shortLabel: 'Presets' },
    { id: 'monitor', label: 'GPU Monitor', shortLabel: 'Monitor' },
    { id: 'settings', label: 'Settings', shortLabel: 'Settings' },
  ];

  return (
    <header className="flex items-center justify-between gap-2 sm:gap-8 px-3 sm:px-6 py-3 border-b border-slate-200/80 dark:border-slate-800/90 aero-glass sticky top-0 z-30">
      {/* Zone 1: Brand icon + wordmark */}
      <a
        href="#library"
        onClick={(e) => {
          e.preventDefault();
          onSelectNav('library');
        }}
        className="inline-flex items-center gap-2.5 font-display text-base sm:text-lg font-bold tracking-tight text-slate-900 dark:text-slate-100 whitespace-nowrap shrink-0 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-lime-600"
      >
        <img
          src="/app-icon.png"
          alt=""
          aria-hidden="true"
          width={24}
          height={24}
          className="w-6 h-6 rounded-md shrink-0"
        />
        <span>{BUILD_INFO.appName}</span>
      </a>

      {/* Zone 2: 4 concise single-line navigation links */}
      <nav aria-label="Primary navigation" className="flex items-center gap-3 sm:gap-6 text-xs sm:text-sm font-medium">
        {navItems.map((item) => {
          const isActive = activeNav === item.id;
          return (
            <button
              key={item.id}
              type="button"
              onClick={() => onSelectNav(item.id)}
              aria-current={isActive ? 'page' : undefined}
              className={`min-h-[40px] inline-flex items-center transition-colors whitespace-nowrap shrink-0 border-b-2 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-lime-600 cursor-pointer ${
                isActive
                  ? 'border-lime-600 dark:border-lime-500 text-slate-900 dark:text-white font-semibold'
                  : 'border-transparent text-slate-600 dark:text-slate-400 hover:text-slate-900 dark:hover:text-slate-200'
              }`}
            >
              <span className="sm:hidden">{item.shortLabel}</span>
              <span className="hidden sm:inline">{item.label}</span>
            </button>
          );
        })}
      </nav>

      {/* Zone 3: 1 primary action */}
      <div className="flex items-center shrink-0">
        <button
          type="button"
          disabled={isScanning}
          onClick={onScanGames}
          className="px-3 sm:px-4 py-2 min-h-[40px] text-xs font-semibold rounded-lg bg-lime-700 hover:bg-lime-800 dark:bg-lime-600 dark:hover:bg-lime-500 disabled:opacity-60 text-white dark:text-slate-950 transition-colors whitespace-nowrap shrink-0 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-lime-600 cursor-pointer"
        >
          {isScanning ? 'Scanning...' : 'Scan Games'}
        </button>
      </div>
    </header>
  );
};
