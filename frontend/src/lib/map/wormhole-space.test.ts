import { describe, expect, it } from 'vitest';

import type { WormholeTypeInfo } from '$lib/api/types/WormholeTypeInfo';
import { emptyFilter, matchesType, systemQuery, toggled, type TypeFilter } from './wormhole-space';

describe('systemQuery', () => {
	it('asks for everything when nothing is set', () => {
		expect(systemQuery(emptyFilter())).toEqual({});
	});

	it('sends only what is set, with the drifter systems as their five classes', () => {
		expect(
			systemQuery({
				term: ' J12 ',
				classes: ['Drifter', 'C5'],
				statics: ['H296', '5'],
				effect: 'none',
				shattered: true,
				threat: 'high',
			}),
		).toEqual({
			q: 'J12',
			classes: '5,14,15,16,17,18',
			statics: '5,H296',
			effect: 'none',
			shattered: true,
			threat: 'high',
		});
	});
});

describe('toggled', () => {
	it('adds what is missing and drops what is there', () => {
		expect(toggled(['a'], 'b')).toEqual(['a', 'b']);
		expect(toggled(['a', 'b'], 'a')).toEqual(['b']);
	});
});

describe('matchesType', () => {
	const type = (over: Partial<WormholeTypeInfo>): WormholeTypeInfo => ({
		code: 'H296',
		dest_class: 5,
		source_classes: [4, 5],
		total_mass: 3_300_000_000,
		max_jump_mass: 2_000_000_000,
		mass_regen: 0,
		lifetime_hours: 24,
		signature_strength: null,
		static_systems: 1,
		...over,
	});
	const any: TypeFilter = { term: '', from: null, to: null, size: null };

	it('matches on code, both ends and ship size', () => {
		expect(matchesType(type({}), any)).toBe(true);
		expect(matchesType(type({}), { ...any, term: 'h29' })).toBe(true);
		expect(matchesType(type({}), { ...any, from: 4, to: 5, size: 'xl' })).toBe(true);
		expect(matchesType(type({}), { ...any, from: 1 })).toBe(false);
		expect(matchesType(type({}), { ...any, to: 6 })).toBe(false);
		expect(matchesType(type({}), { ...any, size: 'large' })).toBe(false);
	});

	it('finds a hole to all of known space under each of its classes, and a K162 under none', () => {
		expect(matchesType(type({ dest_class: 103 }), { ...any, to: 8 })).toBe(true);
		expect(matchesType(type({ dest_class: null }), { ...any, to: 8 })).toBe(false);
	});
});
