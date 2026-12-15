import { describe, expect, it } from 'vitest';

import type { Planet } from '$lib/api/types/Planet';
import { drawnAt, drawnOrbit, drawnSize, numeral, orbit, outerOrbit } from './system-layout';

const planet = (x: number, y: number, z: number): Planet => ({
	id: 1,
	index: 1,
	name: 'Jita I',
	type_id: 13,
	kind: 'Gas',
	x,
	y,
	z,
	radius_km: 1,
	moons: 0,
});

describe('system layout', () => {
	it('measures orbits out of the plane as well', () => {
		expect(orbit(planet(3, 0, 4))).toBe(5);
		expect(orbit(planet(0, 2, 0))).toBe(2);
		expect(outerOrbit([planet(1, 0, 0), planet(0, 0, -7)])).toBe(7);
		expect(outerOrbit([])).toBe(0);
	});

	it('keeps the order of the orbits and the outermost at the edge, whatever the scale', () => {
		for (const toScale of [true, false]) {
			const drawn = [0.5, 1, 12, 47].map((au) => drawnOrbit(au, 47, toScale));
			expect(drawn).toEqual([...drawn].sort((a, b) => a - b));
			expect(drawn[3]).toBe(1);
		}
		expect(drawnOrbit(23.5, 47, true)).toBe(0.5);
		// Apart enough to tell from the star.
		expect(drawnOrbit(0.5, 47, false)).toBeGreaterThan(0.15);
		expect(drawnOrbit(0, 0, false)).toBe(0);
	});

	it('looks from above with north up: +z is north, and +x is west', () => {
		const north = drawnAt(planet(0, 0, 10), 10, true);
		expect(north.x).toBeCloseTo(0);
		expect(north.y).toBeCloseTo(-1);
		const west = drawnAt(planet(10, 0, 0), 10, true);
		expect(west.x).toBeCloseTo(-1);
		expect(west.y).toBeCloseTo(0);
	});

	it('draws a giant bigger, within bounds', () => {
		expect(drawnSize(2_000)).toBeLessThan(drawnSize(130_000));
		expect(drawnSize(1_000_000)).toBe(8);
	});

	it('numbers planets as the game does', () => {
		expect([1, 4, 9, 14, 26].map(numeral)).toEqual(['I', 'IV', 'IX', 'XIV', 'XXVI']);
	});
});
