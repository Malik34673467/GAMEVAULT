// How the phones are connected, measured every two seconds while the page is open.

import { useEffect, useState } from "react";
import type { RemoteLink } from "../types/api";
import { api } from "./api";

export interface LinkState extends RemoteLink {
  /** Bytes per second: to the phone / from the phone. */
  down: number;
  up: number;
}

/** Speeds from two measurements. A new connection starts at zero again. */
export function speeds(prev: RemoteLink | undefined, now: RemoteLink, ms: number): { down: number; up: number } {
  if (!prev || ms <= 0 || now.sent < prev.sent || now.received < prev.received) return { down: 0, up: 0 };
  const per = (a: number, b: number) => Math.round(((b - a) * 1000) / ms);
  return { down: per(prev.sent, now.sent), up: per(prev.received, now.received) };
}

export function useRemoteLinks(active: boolean): Record<string, LinkState> {
  const [links, setLinks] = useState<Record<string, LinkState>>({});
  useEffect(() => {
    if (!active) {
      setLinks({});
      return;
    }
    let alive = true;
    let last = new Map<string, RemoteLink>();
    let at = 0;
    const load = () => {
      if (document.hidden) return;
      api
        .remoteLinks()
        .then((list) => {
          if (!alive) return;
          const now = performance.now();
          setLinks(Object.fromEntries(list.map((l) => [l.deviceId, { ...l, ...speeds(last.get(l.deviceId), l, now - at) }])));
          last = new Map(list.map((l) => [l.deviceId, l]));
          at = now;
        })
        .catch(() => undefined);
    };
    load();
    // The first answer has no delay yet: ask again soon.
    const soon = setTimeout(load, 500);
    const id = setInterval(load, 2000);
    return () => {
      alive = false;
      clearTimeout(soon);
      clearInterval(id);
    };
  }, [active]);
  return links;
}
