import type { LyricLine, LyricWord } from "./types";

/**
 * Finds the active lyric line index for `posMs` via binary search.
 * Returns -1 before the first timestamped cue begins.
 */
export function findActiveLineIndex(lines: LyricLine[], posMs: number): number {
  if (lines.length === 0) return -1;
  let lo = 0;
  let hi = lines.length - 1;
  let ans = -1;
  while (lo <= hi) {
    const mid = (lo + hi) >> 1;
    if (lines[mid].startMs <= posMs) {
      ans = mid;
      lo = mid + 1;
    } else {
      hi = mid - 1;
    }
  }
  return ans;
}

/**
 * Returns smoothed 0..1 progress across an individual word at `posMs`.
 */
export function wordSweepProgress(word: LyricWord, posMs: number): number {
  if (posMs <= word.startMs) return 0;
  if (posMs >= word.endMs) return 1;
  const span = Math.max(40, word.endMs - word.startMs);
  return (posMs - word.startMs) / span;
}

export function clamp(val: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, val));
}
