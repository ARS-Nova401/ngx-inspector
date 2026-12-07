import { useEffect, useRef, useState } from 'react';
import type { GpuTelemetrySample, RtxGpuSpec } from '../types/domain';
import {
  desktopPollGpuTelemetry,
  isDesktopRuntime,
  type LiveGpuTelemetry,
} from './desktopBridge';

function formatElapsedLabel(secondsAgo: number): string {
  if (secondsAgo <= 0) return 'Now';
  return `-${secondsAgo}s`;
}

function createInitialSamples(
  gpu: RtxGpuSpec,
  activeNeuralCount: number,
  vramCapGb?: number,
): GpuTelemetrySample[] {
  const count = 24;
  const totalVram = vramCapGb && vramCapGb > 0 ? vramCapGb : gpu.vramGb;
  const neuralVramBoost = activeNeuralCount > 0 ? 1.4 : 0;
  return Array.from({ length: count }, (_, idx) => {
    const secondsAgo = Math.round((count - 1 - idx) * 1.5);
    const phase = idx * 0.48;
    const wave = Math.sin(phase) * 0.5 + 0.5;
    const secondary = Math.cos(phase * 0.7) * 0.5 + 0.5;

    const coreClockMhz = Math.round(gpu.boostClockMhz - 45 + wave * 60);
    const memoryClockMhz = Math.round(gpu.memoryClockMhz - 80 + secondary * 120);
    const tempC = Math.round(59 + wave * 8 + (activeNeuralCount > 0 ? 3 : 0));
    const hotspotTempC = tempC + 9 + (idx % 3);
    const rawVram = totalVram * 0.52 + neuralVramBoost + wave * 0.85;
    const vramUsedGb = Number(Math.min(totalVram - 0.5, Math.max(3.6, rawVram)).toFixed(1));
    const gpuUtilPct = Math.round(81 + wave * 15);
    const powerW = Math.round(gpu.tdpWatts * (0.74 + wave * 0.16));
    const frameTimeMs = Number((6.6 + (1 - wave) * 1.6).toFixed(2));

    return {
      timestampLabel: formatElapsedLabel(secondsAgo),
      elapsedSec: -secondsAgo,
      coreClockMhz,
      memoryClockMhz,
      tempC,
      hotspotTempC,
      vramUsedGb,
      gpuUtilPct,
      memUtilPct: Math.round(32 + secondary * 18),
      powerW,
      powerLimitW: gpu.tdpWatts,
      pstate: 'P0',
      frameTimeMs,
    };
  });
}

function pushSample(
  prev: GpuTelemetrySample[],
  nextPoint: Omit<GpuTelemetrySample, 'timestampLabel' | 'elapsedSec'>,
): GpuTelemetrySample[] {
  const base = prev.length >= 24 ? prev.slice(prev.length - 23) : prev;
  const shifted = base.map((item, idx, arr) => {
    const secsAgo = Math.round((arr.length - idx) * 1.5);
    return {
      ...item,
      timestampLabel: formatElapsedLabel(secsAgo),
      elapsedSec: -secsAgo,
    };
  });

  return [
    ...shifted,
    {
      timestampLabel: 'Now',
      elapsedSec: 0,
      ...nextPoint,
    },
  ];
}

export interface GpuTelemetryHookOptions {
  gpuIndex?: number;
  enabled?: boolean;
}

export interface GpuTelemetryHookResult {
  samples: GpuTelemetrySample[];
  liveHardware: LiveGpuTelemetry | null;
}

export function useGpuTelemetry(
  activeGpu: RtxGpuSpec,
  activeNeuralCount: number,
  polling: boolean,
  effectiveVramGb?: number,
  onHardwareDetected?: (hw: LiveGpuTelemetry) => void,
  options?: GpuTelemetryHookOptions,
): GpuTelemetryHookResult {
  const desktop = isDesktopRuntime();
  const enabled = options?.enabled ?? true;
  const gpuIndex = options?.gpuIndex;
  const totalVram = effectiveVramGb && effectiveVramGb > 0 ? effectiveVramGb : activeGpu.vramGb;
  const [liveHardware, setLiveHardware] = useState<LiveGpuTelemetry | null>(null);
  const [samples, setSamples] = useState<GpuTelemetrySample[]>(() =>
    desktop ? [] : createInitialSamples(activeGpu, activeNeuralCount, totalVram),
  );
  const inFlightRef = useRef(false);
  const onDetectedRef = useRef(onHardwareDetected);
  onDetectedRef.current = onHardwareDetected;

  // Reset desktop history when switching physical GPU index; reset preview baseline on series change
  useEffect(() => {
    if (desktop) {
      setSamples([]);
      setLiveHardware(null);
    } else {
      setSamples(createInitialSamples(activeGpu, activeNeuralCount, totalVram));
    }
  }, [desktop, gpuIndex, activeGpu.id, activeNeuralCount, totalVram]);

  useEffect(() => {
    if (!polling || !enabled) return;
    let cancelled = false;
    let tick = 0;

    const sampleOnce = async () => {
      if (inFlightRef.current) return;
      inFlightRef.current = true;
      try {
        if (desktop) {
          try {
            const hw = await desktopPollGpuTelemetry(gpuIndex);
            if (cancelled || !hw) return;
            setLiveHardware(hw);
            if (hw.available) {
              onDetectedRef.current?.(hw);
              setSamples((prev) =>
                pushSample(prev, {
                  coreClockMhz: Math.round(hw.coreClockMhz),
                  memoryClockMhz: Math.round(hw.memoryClockMhz),
                  tempC: Math.round(hw.tempC),
                  hotspotTempC:
                    typeof hw.hotspotTempC === 'number' && Number.isFinite(hw.hotspotTempC)
                      ? Math.round(hw.hotspotTempC)
                      : null,
                  vramUsedGb: Number(hw.vramUsedGb.toFixed(2)),
                  gpuUtilPct: Math.round(hw.gpuUtilPct),
                  memUtilPct:
                    typeof hw.memUtilPct === 'number' && Number.isFinite(hw.memUtilPct)
                      ? Math.round(hw.memUtilPct)
                      : null,
                  powerW: Math.round(hw.powerW),
                  powerLimitW:
                    typeof hw.powerLimitW === 'number' && Number.isFinite(hw.powerLimitW)
                      ? Math.round(hw.powerLimitW)
                      : null,
                  pstate: hw.pstate ?? null,
                  frameTimeMs: null,
                }),
              );
            }
          } catch {
            // Do not synthesize fake GPU waveforms in desktop builds if telemetry IPC fails
          }
          return;
        }

        tick += 1;
        setSamples((prev) => {
          const seed =
            prev.length > 0 ? prev : createInitialSamples(activeGpu, activeNeuralCount, totalVram);
          const t = Date.now() / 1100 + tick * 0.35;
          const wave = Math.sin(t) * 0.5 + 0.5;
          const secondary = Math.cos(t * 0.65) * 0.5 + 0.5;
          const neuralVramBoost = activeNeuralCount > 0 ? 1.4 : 0;

          const coreClockMhz = Math.round(activeGpu.boostClockMhz - 40 + wave * 60);
          const memoryClockMhz = Math.round(activeGpu.memoryClockMhz - 70 + secondary * 110);
          const tempC = Math.round(59 + wave * 8 + (activeNeuralCount > 0 ? 3 : 0));
          const hotspotTempC = tempC + 9 + Math.round(secondary * 3);
          const rawVram = totalVram * 0.52 + neuralVramBoost + wave * 0.9;
          const vramUsedGb = Number(
            Math.min(totalVram - 0.5, Math.max(3.6, rawVram)).toFixed(1),
          );
          const gpuUtilPct = Math.round(82 + wave * 14);
          const powerW = Math.round(activeGpu.tdpWatts * (0.75 + wave * 0.16));
          const frameTimeMs = Number((6.5 + (1 - wave) * 1.5).toFixed(2));

          return pushSample(seed, {
            coreClockMhz,
            memoryClockMhz,
            tempC,
            hotspotTempC,
            vramUsedGb,
            gpuUtilPct,
            memUtilPct: Math.round(34 + secondary * 18),
            powerW,
            powerLimitW: activeGpu.tdpWatts,
            pstate: 'P0',
            frameTimeMs,
          });
        });
      } finally {
        inFlightRef.current = false;
      }
    };

    void sampleOnce();
    const timer = window.setInterval(() => {
      void sampleOnce();
    }, 1500);

    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [desktop, polling, enabled, gpuIndex, activeGpu, activeNeuralCount, totalVram]);

  return { samples, liveHardware };
}
