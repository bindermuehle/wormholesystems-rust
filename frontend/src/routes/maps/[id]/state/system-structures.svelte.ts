// The structures known in each system, for the intel lists: from every list there is, the same
// ones the structures card has for the selected system. Call it while a component is made.

import { createQuery } from '@tanstack/svelte-query';

import { q } from '$lib/api/queries';
import type { StructureRow } from '$lib/map/structure-intel';
import { rowsBySystem } from '$lib/map/structure-rows';
import { isGone } from '$lib/map/structures';
import { ticking } from '$lib/now.svelte';
import type { MapState } from './map-state.svelte';

export interface SystemStructures {
	/** Everything known there, also what is gone. */
	in(systemId: number): StructureRow[];
	/** How many are there, as far as anybody knows. */
	count(systemId: number): number;
}

export function systemStructures(map: MapState): SystemStructures {
	const clock = ticking(30_000);
	// They are for members, like the notes.
	const enabled = $derived(map.canWrite);
	const known = createQuery(() => ({ ...q.structureIntel(map.mapId), enabled }));
	const shared = createQuery(() => ({ ...q.mapStructures(map.mapId), enabled }));
	const mine = createQuery(() => ({ ...q.myAssetStructures(map.mapId), enabled }));
	const open = createQuery(() => ({ ...q.publicStructures(map.mapId), enabled }));

	const systems = $derived(
		enabled
			? rowsBySystem(
					{
						known: known.data ?? [],
						shared: (shared.data?.structures ?? []).filter((s) => !isGone(s, clock.current)),
						mine: mine.data?.structures ?? [],
						open: open.data ?? null,
					},
					clock.current,
				)
			: new Map<number, StructureRow[]>(),
	);
	const rows = (systemId: number) => systems.get(systemId) ?? [];
	return {
		in: rows,
		count: (systemId) => rows(systemId).filter((row) => row.status.tone !== 'bad').length,
	};
}
