import { describe, expect, it } from 'vitest';

import type { MapConnection } from '$lib/api/types/MapConnection';
import type { MapSystemView } from '$lib/api/types/MapSystemView';
import type { Signature } from '$lib/api/types/Signature';
import type { MappedSystem } from '$lib/map/system';
import { offersReturn, openHoles } from './open-holes';

const system = (id: number, name: string, alias: string | null = null) =>
	({ kind: 'system', id, solar_system_id: id * 100, name, alias }) as MappedSystem;
const ghost = (id: number) => ({ kind: 'ghost', id, alias: null }) as MapSystemView;
const conn = (id: number, from: number, to: number, kind = 'wormhole') =>
	({ id, from_system: from, to_system: to, kind }) as MapConnection;
const sig = (solarSystemId: number, connectionId: number | null, group = 'wormhole') =>
	({ solar_system_id: solarSystemId, connection_id: connectionId, group }) as Signature;

describe('openHoles', () => {
	const here = system(1, 'J155207');
	const nodes: MapSystemView[] = [
		here,
		system(2, 'J121215', '1b'),
		system(3, 'Jita'),
		system(4, 'Amarr', '1a'),
		ghost(5),
	];
	const byId = new Map(nodes.map((n) => [n.id, n]));
	const connections = [
		conn(10, 2, 1),
		conn(11, 1, 3, 'stargate'),
		conn(12, 1, 4),
		conn(13, 1, 5),
		conn(14, 2, 4),
	];
	const ids = (sigs: Signature[]) =>
		openHoles(here, connections, byId, sigs).map((h) => h.connection.id);

	it('lists the wormholes to mapped systems from either end, by alias', () => {
		expect(ids([])).toEqual([12, 10]);
	});

	it('leaves out a hole a signature here already is', () => {
		expect(ids([sig(100, 10), sig(100, null)])).toEqual([12]);
	});

	it('keeps a hole only the far side has a signature for', () => {
		expect(ids([sig(200, 10)])).toEqual([12, 10]);
	});

	it('tells two holes to the same system apart by the signature at the other end', () => {
		const twice = [conn(20, 2, 1), conn(21, 1, 2)];
		const there = [
			{ ...sig(200, 21), signature_id: 'BBB-222' },
			{ ...sig(200, 20), signature_id: 'AAA-111' },
		];
		const holes = openHoles(here, twice, byId, there);
		expect(holes.map((h) => [h.connection.id, h.farSignature?.signature_id])).toEqual([
			[20, 'AAA-111'],
			[21, 'BBB-222'],
		]);
		expect(openHoles(here, twice, byId, [])[0].farSignature).toBeNull();
	});

	const offers = (sigs: Signature[]) =>
		offersReturn(here, {
			connections,
			connectionById: new Map(connections.map((c) => [c.id, c])),
			systemById: byId,
			sigs,
		});

	it('has a return button only while a signature here could take an open hole', () => {
		expect(offers([])).toBe(false);
		expect(offers([sig(100, null, 'data')])).toBe(false);
		expect(offers([sig(100, null, 'unknown')])).toBe(true);
		// Drawn as an unmapped hole, it is still nobody's.
		expect(offers([sig(100, 13)])).toBe(true);
		// Every hole taken: nothing left to offer the loose one.
		expect(offers([sig(100, 10), sig(100, 12), sig(100, null)])).toBe(false);
	});
});
