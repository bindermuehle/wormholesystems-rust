import { describe, expect, it } from 'vitest';

import type { SystemSearchResult } from '$lib/api/types/SystemSearchResult';
import { IntelBrowser } from './intel.svelte';

const system = (id: number, name: string) => ({ id, name }) as SystemSearchResult;

describe('IntelBrowser', () => {
	it('goes back one link at a time, to each place as it was', () => {
		const intel = new IntelBrowser();
		intel.systems.term = 'before';
		intel.start('intel');
		intel.notes.term = 'farm';
		intel.notes.kind = 'notes';
		intel.noted = system(1, 'J1');
		intel.scroller = { scrollTop: 240 } as HTMLElement;

		intel.showSystem(system(1, 'J1'));
		intel.systems.term = 'changed since';
		intel.showType('H296');
		intel.showSystemsWith('H296');
		expect(intel.systems.statics).toEqual(['H296']);

		intel.back();
		expect([intel.section, intel.code]).toEqual(['wormholes', 'H296']);
		intel.back();
		expect([intel.section, intel.systems.term, intel.system?.id]).toEqual([
			'systems',
			'changed since',
			1,
		]);
		expect(intel.cameFrom).toBe('intel');
		intel.back();
		expect(intel.section).toBe('intel');
		expect(intel.notes).toEqual({ term: 'farm', kind: 'notes' });
		expect(intel.noted?.id).toBe(1);
		// The search the link replaced is there again too.
		expect(intel.systems.term).toBe('before');
		expect(intel.takeTop()).toBe(240);
		expect(intel.takeTop()).toBe(0);
		expect(intel.cameFrom).toBeNull();
	});

	it('starts a section over, and forgets the way there', () => {
		const intel = new IntelBrowser();
		intel.start('intel');
		intel.notes.term = 'farm';
		intel.showSystem(system(1, 'J1'));
		intel.start('intel');
		expect(intel.notes.term).toBe('');
		expect(intel.cameFrom).toBeNull();
	});
});
