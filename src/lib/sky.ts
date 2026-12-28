// The sky behind the app: colours, sun, moon and stars for every minute of the day.

import { mix } from "./canvas";

const RAD = Math.PI / 180;
/** Germany lies around 51° north; the time zone gives the longitude well enough. */
const LATITUDE = 51;

export interface SunTimes {
  /** Hours of the local clock, e.g. 7.5 = 07:30. */
  rise: number;
  set: number;
}

/** Sunrise and sunset by date and clock (summer time included); right to a few minutes. */
export function sunTimes(date: Date, offsetMin = -date.getTimezoneOffset(), standardMin = standardOffset(date.getFullYear())): SunTimes {
  const day = Math.floor((Date.UTC(date.getFullYear(), date.getMonth(), date.getDate()) - Date.UTC(date.getFullYear(), 0, 0)) / 86_400_000);
  const declination = -23.44 * Math.cos(((360 / 365) * (day + 10)) * RAD);
  const b = ((360 / 365) * (day - 81)) * RAD;
  /** Minutes by which the sun runs ahead of the clock. */
  const equation = 9.87 * Math.sin(2 * b) - 7.53 * Math.cos(b) - 1.5 * Math.sin(b);
  const cos = (Math.sin(-0.83 * RAD) - Math.sin(LATITUDE * RAD) * Math.sin(declination * RAD)) / (Math.cos(LATITUDE * RAD) * Math.cos(declination * RAD));
  const half = Math.acos(Math.max(-1, Math.min(1, cos))) / RAD / 15;
  const noon = 12 + (offsetMin - standardMin) / 60 - equation / 60;
  return { rise: noon - half, set: noon + half };
}

/** Offset without summer time. */
function standardOffset(year: number): number {
  return Math.min(-new Date(year, 0, 1).getTimezoneOffset(), -new Date(year, 6, 1).getTimezoneOffset());
}

export interface Sky {
  top: string;
  middle: string;
  bottom: string;
  /** 0 = none, 1 = clear night. */
  stars: number;
  /** Way over the sky from left (0) to right (1), or null while it is not up. */
  sun: number | null;
  moon: number | null;
  /** 0–1: how red the horizon is. */
  glow: number;
}

type Colours = [string, string, string];
interface Palette {
  night: Colours;
  dawn: Colours;
  day: Colours;
  dusk: Colours;
}
// Quiet colours: white text and grey cards lie on top of them.
const DARK: Palette = {
  night: ["#090b18", "#0e1124", "#151831"],
  dawn: ["#151a35", "#33274a", "#6b3b46"],
  day: ["#10253c", "#163350", "#1f4560"],
  dusk: ["#141631", "#38234a", "#743a38"],
};
const LIGHT: Palette = {
  night: ["#c3c8e2", "#d0d4ea", "#dfe1f1"],
  dawn: ["#cfd9f2", "#efdcea", "#fbdccb"],
  day: ["#c6e0f7", "#dcecfa", "#eff6fc"],
  dusk: ["#cfcfee", "#f0d5e3", "#fbd3bd"],
};

/** Half the length of dawn and dusk in hours. */
const TWILIGHT = 0.9;

const blend = (a: Colours, b: Colours, t: number): Colours => [mix(a[0], b[0], t), mix(a[1], b[1], t), mix(a[2], b[2], t)];
const smooth = (t: number) => t * t * (3 - 2 * t);

export function skyAt(hour: number, sun: SunTimes, light = false): Sky {
  const p = light ? LIGHT : DARK;
  /** -1 = twilight begins, 0 = sun on the horizon, 1 = over. */
  const near = (at: number) => (hour - at) / TWILIGHT;
  const up = near(sun.rise);
  const down = near(sun.set);
  let c: Colours;
  let stars = 0;
  let glow = 0;
  if (Math.abs(up) < 1) {
    c = up < 0 ? blend(p.night, p.dawn, smooth(up + 1)) : blend(p.dawn, p.day, smooth(up));
    stars = Math.max(0, -up);
    glow = 1 - Math.abs(up);
  } else if (Math.abs(down) < 1) {
    c = down < 0 ? blend(p.day, p.dusk, smooth(down + 1)) : blend(p.dusk, p.night, smooth(down));
    stars = Math.max(0, down);
    glow = 1 - Math.abs(down);
  } else if (up >= 1 && down <= -1) {
    c = p.day;
  } else {
    c = p.night;
    stars = 1;
  }
  const isUp = hour > sun.rise - 0.4 && hour < sun.set + 0.4;
  const night = 24 - (sun.set - sun.rise);
  const since = (hour - sun.set + 24) % 24;
  return {
    top: c[0],
    middle: c[1],
    bottom: c[2],
    stars,
    glow,
    sun: isUp ? (hour - sun.rise) / (sun.set - sun.rise) : null,
    moon: since < night ? since / night : null,
  };
}

/** Phase of the moon: 0 = new, 0.5 = full. */
export function moonPhase(date: Date): number {
  const days = (date.getTime() - Date.UTC(2000, 0, 6, 18, 14)) / 86_400_000;
  return (((days / 29.530588853) % 1) + 1) % 1;
}

export const hourOf = (d: Date) => d.getHours() + d.getMinutes() / 60 + d.getSeconds() / 3600;
