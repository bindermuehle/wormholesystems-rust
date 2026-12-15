// The intel dialog's filters over wormhole space: which systems to ask the server for, and
// which wormhole types to show.

import type { ThreatFilter } from '$lib/api/types/ThreatFilter';
import type { WormholeSize } from '$lib/api/types/WormholeSize';
import type { WormholeSystemQuery } from '$lib/api/types/WormholeSystemQuery';
import type { WormholeTypeInfo } from '$lib/api/types/WormholeTypeInfo';
import { destClassMeta, destIncludes } from '$lib/map/classes';
import { sizeForJumpMass } from '$lib/map/mass';

/** What the Systems section is looking for. */
export interface SystemFilter {
	term: string;
	/** Labels from [`SYSTEM_CLASSES`]. */
	classes: string[];
	/** Statics the system has all of: a class id as text, or a wormhole code. */
	statics: string[];
	/** An effect's name, `none`, or empty for any. */
	effect: string;
	shattered: boolean;
	threat: ThreatFilter | '';
}

export function emptyFilter(): SystemFilter {
	return { term: '', classes: [], statics: [], effect: '', shattered: false, threat: '' };
}

/** The classes to pick from. The five drifter systems are one choice, being one each. */
export const SYSTEM_CLASSES: { label: string; ids: number[]; title?: string }[] = [
	...[1, 2, 3, 4, 5, 6].map((id) => ({ label: `C${id}`, ids: [id] })),
	{ label: 'C13', ids: [13], title: 'Small ship holes' },
	{ label: 'Thera', ids: [12] },
	{ label: 'Drifter', ids: [14, 15, 16, 17, 18] },
];

/** Where a static can lead, which is C1 to C6 and known space. */
export const STATIC_CLASSES = [1, 2, 3, 4, 5, 6, 7, 8, 9];

export const EFFECTS = [
	'Black Hole',
	'Cataclysmic Variable',
	'Magnetar',
	'Pulsar',
	'Red Giant',
	'Wolf-Rayet Star',
];

/** The filter as the server takes it, with only what is set. */
export function systemQuery(filter: SystemFilter): WormholeSystemQuery {
	const term = filter.term.trim();
	const classes = SYSTEM_CLASSES.filter((c) => filter.classes.includes(c.label)).flatMap(
		(c) => c.ids,
	);
	return {
		...(term && { q: term }),
		...(classes.length > 0 && { classes: classes.join(',') }),
		...(filter.statics.length > 0 && { statics: [...filter.statics].sort().join(',') }),
		...(filter.effect && { effect: filter.effect }),
		...(filter.shattered && { shattered: true }),
		...(filter.threat && { threat: filter.threat }),
	};
}

export function toggled<T>(list: T[], value: T): T[] {
	return list.includes(value) ? list.filter((v) => v !== value) : [...list, value];
}

/** What the Wormhole types section is looking for; empty matches everything. */
export interface TypeFilter {
	term: string;
	/** A class the hole spawns in. */
	from: number | null;
	/** A class the hole leads to. */
	to: number | null;
	size: WormholeSize | null;
}

export function matchesType(type: WormholeTypeInfo, filter: TypeFilter): boolean {
	const term = filter.term.trim().toUpperCase();
	return (
		(term === '' || type.code.includes(term)) &&
		(filter.from === null || type.source_classes.includes(filter.from)) &&
		(filter.to === null ||
			(type.dest_class !== null && destIncludes(type.dest_class, filter.to))) &&
		(filter.size === null || sizeForJumpMass(type.max_jump_mass) === filter.size)
	);
}

export const TYPE_COLUMNS = ['code', 'to', 'jump', 'total', 'life', 'statics'] as const;

const byNumber = (a: number | null, b: number | null) => (a ?? -1) - (b ?? -1);

/** How each column of the types table orders; code breaks the ties. */
export const TYPE_ORDER: Record<
	(typeof TYPE_COLUMNS)[number],
	(a: WormholeTypeInfo, b: WormholeTypeInfo) => number
> = {
	code: (a, b) => a.code.localeCompare(b.code),
	to: (a, b) => destClassMeta(a.dest_class).sortWeight - destClassMeta(b.dest_class).sortWeight,
	jump: (a, b) => byNumber(a.max_jump_mass, b.max_jump_mass),
	total: (a, b) => byNumber(a.total_mass, b.total_mass),
	life: (a, b) => byNumber(a.lifetime_hours, b.lifetime_hours),
	statics: (a, b) => a.static_systems - b.static_systems,
};
