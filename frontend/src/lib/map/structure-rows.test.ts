import { describe, expect, it } from 'vitest';

import type { AssetStructure } from '$lib/api/types/AssetStructure';
import type { KnownStructure } from '$lib/api/types/KnownStructure';
import type { MapStructure } from '$lib/api/types/MapStructure';
import type { PublicStructures } from '$lib/api/types/PublicStructures';
import { rowsBySystem, rowsInSystem } from './structure-rows';

const now = new Date('2026-12-16T20:00:00Z');
const HERE = 31001882;
const system = { id: HERE, name: 'J122515' };

describe('rowsInSystem', () => {
	it('has every structure once, as whoever knows most has it', () => {
		const known = (id: number | null, structure_id: number | null, where = system) => ({
			id,
			structure_id,
			system: where,
			owner: null,
			sighting: null,
			listing: null,
			gone_at: null,
			fields: { name: 'Written', owner: null },
			facts: { name: null },
		});
		const lists = {
			known: [
				known(1, 100),
				known(2, null),
				known(3, 101, { id: 30000142, name: 'Jita' }),
				known(null, 500),
			],
			shared: [
				{ structure_id: 100, solar_system_id: HERE },
				{ structure_id: 200, solar_system_id: HERE },
			],
			mine: [100, 200, 300, 500].map((structure_id) => ({
				structure_id,
				system,
				sighting: { state: 'standing', last_seen_at: now.toISOString(), missing_at: null },
				characters: [],
			})),
			open: {
				listed_at: now.toISOString(),
				structures: [100, 300, 400].map((structure_id) => ({ structure_id, system })),
			},
		};
		const every = {
			known: lists.known as unknown as KnownStructure[],
			shared: lists.shared as unknown as MapStructure[],
			mine: lists.mine as unknown as AssetStructure[],
			open: lists.open as unknown as PublicStructures,
		};
		const rows = rowsInSystem(HERE, every, now);
		expect(rows.map((r) => [r.pick.kind, r.pick.id])).toEqual([
			['known', 1],
			['known', 2],
			['shared', 500],
			['corporation', 200],
			['mine', 300],
			['public', 400],
		]);
		const systems = rowsBySystem(every, now);
		expect(systems.get(HERE)).toEqual(rows);
		expect(systems.get(30000142)?.map((r) => r.pick.id)).toEqual([3]);
	});
});
