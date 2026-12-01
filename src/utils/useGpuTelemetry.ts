import { useEffect, useState } from 'react';
import type { GpuTelemetrySample, RtxGpuSpec } from '../types/domain';

function formatElapsedLabel(secondsAgo: number): string {
  if (secondsAgo <= 0) return 'Now';
  return `-${secondsAgo}s`;
}

function createInitialSamples(
  gpu: RtxGpuSpec,
  activeNeuralCount: number,
): GpuTelemetrySample[] {
  const count = 24;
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
    const rawVram = gpu.vramGb * 0.52 + neuralVramBoost + wave * 0.85;
    const vramUsedGb = Number(Math.min(gpu.vramGb - 0.5, Math.max(3.6, rawVram)).toFixed(1));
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
      powerW,
      frameTimeMs,
    };
  });
}

export function useGpuTelemetry(
  activeGpu: RtxGpuSpec,
  activeNeuralCount: number,
  polling: boolean,
): GpuTelemetrySample[] {
  const [samples, setSamples] = useState<GpuTelemetrySample[]>(() =>
    createInitialSamples(activeGpu, activeNeuralCount),
  );

  // Reset baseline smoothly when GPU series switches
  useEffect(() => {
    setSamples(createInitialSamples(activeGpu, activeNeuralCount));
  }, [activeGpu.id, activeNeuralCount]);

  useEffect(() => {
    if (!polling) return;
    let tick = 0;
    const timer = window.setInterval(() => {
      tick += 1;
      setSamples((prev) => {
        const t = Date.now() / 1100 + tick * 0.35;
        const wave = Math.sin(t) * 0.5 + 0.5;
        const secondary = Math.cos(t * 0.65) * 0.5 + 0.5;
        const neuralVramBoost = activeNeuralCount > 0 ? 1.4 : 0;

        const coreClockMhz = Math.round(activeGpu.boostClockMhz - 40 + wave * 60);
        const memoryClockMhz = Math.round(activeGpu.memoryClockMhz - 70 + secondary * 110);
        const tempC = Math.round(59 + wave * 8 + (activeNeuralCount > 0 ? 3 : 0));
        const hotspotTempC = tempC + 9 + Math.round(secondary * 3);
        const rawVram = activeGpu.vramGb * 0.52 + neuralVramBoost + wave * 0.9;
        const vramUsedGb = Number(
          Math.min(activeGpu.vramGb - 0.5, Math.max(3.6, rawVram)).toFixed(1),
        );
        const gpuUtilPct = Math.round(82 + wave * 14);
        const powerW = Math.round(activeGpu.tdpWatts * (0.75 + wave * 0.16));
        const frameTimeMs = Number((6.5 + (1 - wave) * 1.5).toFixed(2));

        const shifted = prev.slice(1).map((item, idx, arr) => {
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
            coreClockMhz,
            memoryClockMhz,
            tempC,
            hotspotTempC,
            vramUsedGb,
            gpuUtilPct,
            powerW,
            frameTimeMs,
          },
        ];
      });
    }, 1500);

    return () => window.clearInterval(timer);
  }, [polling, activeGpu, activeNeuralCount]);

  return samples;
}
