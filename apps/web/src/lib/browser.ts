"use client";

import { useSyncExternalStore } from "react";

// Browser state read through useSyncExternalStore: the browser is the store,
// React subscribes to it. Each hook has a server snapshot, so the first
// client render matches the server HTML and there are no hydration warnings.

const noop = () => () => {};

/** True once the page has scrolled past `threshold` pixels. */
export function useScrolledPast(threshold: number): boolean {
  return useSyncExternalStore(
    (onChange) => {
      window.addEventListener("scroll", onChange, { passive: true });
      return () => window.removeEventListener("scroll", onChange);
    },
    () => window.scrollY > threshold,
    () => false,
  );
}

/** The visitor's system, from the user agent. "" on the server. */
export type Platform = "windows" | "mac" | "linux" | "mobile" | "";

function detectPlatform(): Platform {
  const ua = navigator.userAgent;
  if (/Android|iPhone|iPad|iPod|Mobile/i.test(ua)) return "mobile";
  if (/Windows/i.test(ua)) return "windows";
  if (/Macintosh|Mac OS X/i.test(ua)) return "mac";
  if (/Linux|CrOS/i.test(ua)) return "linux";
  return "";
}

export function usePlatform(): Platform {
  return useSyncExternalStore(noop, detectPlatform, () => "");
}

/**
 * The id of the section in view: the last one that crossed the upper third
 * of the screen, or "" while `topId` (the hero) is in view.
 */
export function useActiveSection(ids: readonly string[], topId: string): string {
  // One store per id list; the list is a module constant, so this is stable.
  return useSyncExternalStore(sectionStore(ids, topId).subscribe, sectionStore(ids, topId).get, () => "");
}

const sectionStores = new Map<string, { subscribe: (cb: () => void) => () => void; get: () => string }>();

function sectionStore(ids: readonly string[], topId: string) {
  const key = `${topId}|${ids.join(",")}`;
  let store = sectionStores.get(key);
  if (!store) {
    let active = "";
    store = {
      get: () => active,
      subscribe(onChange) {
        const set = (id: string) => {
          if (id === active) return;
          active = id;
          onChange();
        };
        const sections = new IntersectionObserver(
          (entries) => entries.forEach((e) => e.isIntersecting && set(e.target.id)),
          { rootMargin: "-30% 0px -60% 0px" },
        );
        ids.forEach((id) => {
          const el = document.getElementById(id);
          if (el) sections.observe(el);
        });
        const top = new IntersectionObserver(([e]) => e.isIntersecting && set(""), { rootMargin: "0px 0px -70% 0px" });
        const hero = document.getElementById(topId);
        if (hero) top.observe(hero);
        return () => {
          sections.disconnect();
          top.disconnect();
        };
      },
    };
    sectionStores.set(key, store);
  }
  return store;
}

/** True when the visitor asked for reduced motion. */
export function prefersReducedMotion(): boolean {
  return window.matchMedia("(prefers-reduced-motion: reduce)").matches;
}
