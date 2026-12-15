// Drawing a solar system from above: where each planet goes on the picture, and how big.

import type { Planet } from '$lib/api/types/Planet';

/** How far a planet is from its star, in AU. */
export function orbit(planet: Planet): number {
	return Math.hypot(planet.x, planet.y, planet.z);
}

/** The distance of the outermost planet, in AU: the system's radius. */
export function outerOrbit(planets: Planet[]): number {
	return Math.max(0, ...planets.map(orbit));
}

/**
 * An orbit as a share of the picture's radius. Systems have their inner planets at half an
 * AU and the outer ones at fifty, so to scale the inner half is a single dot. Unless that is
 * what was asked for, near orbits are drawn apart and far ones closer: the order and the
 * directions stay true, the distances do not.
 */
export function drawnOrbit(au: number, outer: number, toScale: boolean): number {
	if (outer <= 0) return 0;
	const share = au / outer;
	return toScale ? share : share ** 0.4;
}

/**
 * Where a planet goes, as shares of the picture's radius from its centre, seen from above
 * with north up, as the game's own map has it. Within a solar system `+x` is west, the
 * opposite of the star map's, and `+z` is north; on the page x grows to the right and y
 * downwards, so both turn around.
 */
export function drawnAt(planet: Planet, outer: number, toScale: boolean): { x: number; y: number } {
	// `y` points at the viewer and only counts towards the distance.
	const angle = Math.atan2(-planet.z, -planet.x);
	const r = drawnOrbit(orbit(planet), outer, toScale);
	return { x: r * Math.cos(angle), y: r * Math.sin(angle) };
}

/** A planet's drawn radius between 2.5 and 8: bigger ones bigger, nothing near to scale. */
export function drawnSize(radiusKm: number): number {
	return 2.5 + 5.5 * Math.sqrt(Math.min(1, radiusKm / 150_000));
}

const NUMERALS: [number, string][] = [
	[10, 'X'],
	[9, 'IX'],
	[5, 'V'],
	[4, 'IV'],
	[1, 'I'],
];

/** A planet's number the way the game writes it. */
export function numeral(value: number): string {
	let out = '';
	for (const [size, letters] of NUMERALS) {
		while (value >= size) {
			out += letters;
			value -= size;
		}
	}
	return out;
}

/** What each kind of planet is drawn in; the game's own colours, roughly. */
const KINDS: Record<string, string> = {
	Gas: 'text-amber-500',
	Barren: 'text-stone-400',
	Temperate: 'text-emerald-500',
	Lava: 'text-red-500',
	Storm: 'text-indigo-400',
	Ice: 'text-cyan-300',
	Oceanic: 'text-blue-500',
	Plasma: 'text-fuchsia-500',
};

export function planetColor(kind: string): string {
	return KINDS[kind] ?? 'text-muted-foreground';
}

const STARS: Record<string, string> = {
	O: 'text-sky-400',
	B: 'text-sky-300',
	A: 'text-sky-200',
	F: 'text-yellow-200',
	G: 'text-yellow-400',
	K: 'text-orange-400',
	M: 'text-red-400',
};

export function starColor(spectralClass: string): string {
	return STARS[spectralClass[0]] ?? 'text-yellow-400';
}
