import { describe, expect, it } from 'vitest';

import type { Sighting } from '$lib/api/types/Sighting';
import {
	canTakeLink,
	matchesStructure,
	missingFacts,
	parseStructureLink,
	structureName,
	structureStatus,
} from './structure-intel';

const now = new Date('2026-12-16T20:00:00Z');
const seen = (state: Sighting['state'], last_seen_at: string): Sighting => ({
	state,
	last_seen_at,
	missing_at: state === 'standing' ? null : '2026-12-16T19:30:00Z',
	characters: 1,
});
const label = (sighting: Sighting | null, gone_at: string | null = null, shared_by_me = false) =>
	structureStatus({ sighting, gone_at, shared_by_me }, now).label;

describe('structureStatus', () => {
	it('only vouches for a structure while the items in it are being read', () => {
		expect(label(seen('standing', '2026-12-16T19:10:00Z'))).toBe('Standing');
		expect(label(seen('standing', '2026-12-14T19:10:00Z'))).toBe('Last seen');
		expect(label(null)).toBe('Unconfirmed');
		expect(label(null, null, true)).toBe('Waiting');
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

describe('parseStructureLink', () => {
	it('reads the link out of a line of chat', () => {
		const line =
			'[19:28:46] A Pilot > <url=showinfo:35833//1056548451428>J120455 - Welcome to the Hoot</url>';
		expect(parseStructureLink(line)).toEqual({
			id: 1056548451428,
			typeId: 35833,
			name: 'J120455 - Welcome to the Hoot',
			system: 'J120455',
		});
	});

	it('reads one from a mail, past links to other things', () => {
		const text =
			'<a href="showinfo:5//30000142">Jita</a> <url=showinfo:1377//95465499>A Pilot</url> ' +
			'<a href="showinfo:35832//1035811287521">Home - sweet - home</a>';
		expect(parseStructureLink(text)).toMatchObject({ id: 1035811287521, system: 'Home' });
	});

	it('finds none in plain text or in a link to a station', () => {
		expect(parseStructureLink('J120455 - Welcome to the Hoot')).toBeNull();
		expect(parseStructureLink('<url=showinfo:1531//60003760>Jita IV</url>')).toBeNull();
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

describe('missingFacts', () => {
	it('lists what nobody has said yet', () => {
		expect(missingFacts({ name: null, system: null, type_id: 35833 })).toEqual(['name', 'system']);
		expect(missingFacts({ name: 'Home', system: {}, type_id: 35833 })).toEqual([]);
	});
});

describe('canTakeLink', () => {
	const link = { id: 1056548451428, typeId: 35833, name: 'J120455 - Hoot', system: 'J120455' };
	const entry = { structure_id: null, type_id: null, system: { name: 'J120455' } };

	it('takes one that says nothing else than the entry does', () => {
		expect(canTakeLink(entry, link)).toBe(true);
		expect(canTakeLink({ ...entry, type_id: 35833, system: null }, link)).toBe(true);
	});

	it('leaves one for another system, type or structure alone', () => {
		expect(canTakeLink({ ...entry, system: { name: 'J122515' } }, link)).toBe(false);
		expect(canTakeLink({ ...entry, type_id: 35832 }, link)).toBe(false);
		expect(canTakeLink({ ...entry, structure_id: 1 }, link)).toBe(false);
	});
});
