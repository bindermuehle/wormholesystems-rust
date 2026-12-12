// A system's callout: one short line on the node for what is true there right now. The
// server stops handing out one that has lapsed, but the map stays open across the hour, so
// the client reads the clock too.

import type { Callout } from '$lib/api/types/Callout';
import type { MapSystemView } from '$lib/api/types/MapSystemView';

/** The server's limit, so the field stops where the save would be refused. */
export const CALLOUT_MAX = 100;

/** How long a callout may stand. `null` stays until somebody clears it. */
export const CALLOUT_LIFETIMES = [
	{ value: '60', label: '1 hour', minutes: 60 },
	{ value: '240', label: '4 hours', minutes: 240 },
	{ value: '1440', label: '1 day', minutes: 1440 },
	{ value: 'none', label: 'Until cleared', minutes: null },
] as const;

/** What a new callout starts on: long enough for a fight, gone by the next evening. */
export const DEFAULT_LIFETIME = '240';

/** The callout a node shows at `now` (epoch ms): none on a ghost, none once it has lapsed. */
export function standingCallout(node: MapSystemView, now: number): Callout | null {
	if (node.kind !== 'system' || node.callout === null) return null;
	const { expires_at } = node.callout;
	if (expires_at !== null && new Date(expires_at).getTime() <= now) return null;
	return node.callout;
}

/** What is left until `expiresAt`, in the two largest units: `45m`, `3h 20m`, `2d 4h`. */
export function timeLeft(expiresAt: string, now: number): string {
	// Rounded down, so one set for an hour reads `1h` and not `1h 1m` on a clock a moment behind.
	const minutes = Math.max(1, Math.floor((new Date(expiresAt).getTime() - now) / 60_000));
	if (minutes < 60) return `${minutes}m`;
	const hours = Math.floor(minutes / 60);
	if (hours < 24) return minutes % 60 === 0 ? `${hours}h` : `${hours}h ${minutes % 60}m`;
	const days = Math.floor(hours / 24);
	return hours % 24 === 0 ? `${days}d` : `${days}d ${hours % 24}h`;
}
