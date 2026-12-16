import { describe, expect, it } from 'vitest';

import type { Sighting } from '$lib/api/types/Sighting';
import { matchesStructure, structureName, structureStatus } from './structure-intel';

const now = new Date('2026-12-16T20:00:00Z');
const seen = (state: Sighting['state'], last_seen_at: string): Sighting => ({
	state,
	last_seen_at,
	missing_at: state === 'standing' ? null : '2026-12-16T19:30:00Z',
	characters: 1,
});
const label = (sighting: Sighting | null, gone_at: string | null = null) =>
	structureStatus({ sighting, gone_at }, now).label;

describe('structureStatus', () => {
	it('only vouches for a structure while the items in it are being read', () => {
		expect(label(seen('standing', '2026-12-16T19:10:00Z'))).toBe('Standing');
		expect(label(seen('standing', '2026-12-14T19:10:00Z'))).toBe('Last seen');
		expect(label(null)).toBe('Unconfirmed');
	});

	it('tells a lost structure from items that were taken out', () => {
		const last = '2026-12-16T18:30:00Z';
		expect(label(seen('asset_safety', last))).toBe('Gone');
		expect(label(seen('vanished', last))).toBe('Items lost');
		expect(label(seen('moved', last))).toBe('Items taken out');
	});

	it('takes a member at their word over the items', () => {
		expect(label(seen('standing', '2026-12-16T19:10:00Z'), '2026-12-16T19:50:00Z')).toBe('Gone');
	});
});

describe('structureName', () => {
	it('prefers what members call it', () => {
		const facts = { name: 'J100001 - Evil Lair' };
		expect(structureName({ fields: { name: 'The bad one' }, facts })).toBe('The bad one');
		expect(structureName({ fields: { name: null }, facts })).toBe('J100001 - Evil Lair');
		expect(structureName({ facts: { name: null } })).toBeNull();
	});
});

describe('matchesStructure', () => {
	it('finds every word anywhere, in any order', () => {
		const said = ['Evil Lair', null, 'J100001', 'Fortizar'];
		expect(matchesStructure('fort evil', said)).toBe(true);
		expect(matchesStructure('fort nice', said)).toBe(false);
		expect(matchesStructure('', said)).toBe(true);
	});
});
