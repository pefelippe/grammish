"use client";

import { useSyncExternalStore } from "react";
import { prefersReducedMotion } from "./browser";

/** One step of a looping animation: show `frame` at `at` ms into the cycle. */
export interface Step<F> {
  at: number;
  frame: F;
}

/**
 * Plays a looping timeline while something is subscribed. The timers start
 * on subscribe and are all cleared on unsubscribe, so a remount (or React's
 * StrictMode double subscribe) never leaves two loops running. With reduced
 * motion, or on the server, the `still` frame is shown.
 */
export function createTimeline<F>(steps: Step<F>[], cycleMs: number, still: F) {
  let frame = still;
  return {
    get: () => frame,
    getServer: () => still,
    subscribe(onChange: () => void) {
      if (prefersReducedMotion()) return () => {};
      const timers: number[] = [];
      const show = (next: F) => {
        frame = next;
        onChange();
      };
      const cycle = () => {
        for (const s of steps) timers.push(window.setTimeout(() => show(s.frame), s.at));
        timers.push(window.setTimeout(cycle, cycleMs));
      };
      cycle();
      return () => {
        timers.forEach(clearTimeout);
        frame = still;
      };
    },
  };
}

export function useTimeline<F>(timeline: ReturnType<typeof createTimeline<F>>): F {
  return useSyncExternalStore(timeline.subscribe, timeline.get, timeline.getServer);
}
