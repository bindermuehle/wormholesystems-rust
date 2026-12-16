// What the intel dialog says about a structure the map has written down: what to call it and
// how sure we are it still stands. Pure, and `now` is an argument, so the tests agree.

import type { KnownStructure } from '$lib/api/types/KnownStructure';
import type { Sighting } from '$lib/api/types/Sighting';
import type { StructureFacts } from '$lib/api/types/StructureFacts';
import type { StructureFields } from '$lib/api/types/StructureFields';

/** The structures worth writing down, as the form lists them. */
export const STRUCTURE_TYPES: { id: number; name: string }[] = [
	{ id: 35832, name: 'Astrahus' },
	{ id: 35833, name: 'Fortizar' },
	{ id: 35834, name: 'Keepstar' },
	{ id: 35825, name: 'Raitaru' },
	{ id: 35826, name: 'Azbel' },
	{ id: 35827, name: 'Sotiyo' },
	{ id: 35835, name: 'Athanor' },
	{ id: 35836, name: 'Tatara' },
	{ id: 81826, name: 'Metenox Moon Drill' },
	{ id: 35841, name: 'Ansiblex Jump Bridge' },
	{ id: 35840, name: 'Pharolux Cyno Beacon' },
	{ id: 37534, name: 'Tenebrex Cyno Jammer' },
	{ id: 81080, name: 'Orbital Skyhook' },
	{ id: 85230, name: 'Mercenary Den' },
	{ id: 2233, name: 'Customs Office' },
	{ id: 12235, name: 'Amarr Control Tower' },
	{ id: 16213, name: 'Caldari Control Tower' },
	{ id: 12236, name: 'Gallente Control Tower' },
	{ id: 16214, name: 'Minmatar Control Tower' },
];

/** A structure as a link in EVE's chat names it. */
export interface StructureLink {
	id: number;
	typeId: number;
	name: string;
	/** The system its name begins with, as EVE makes every structure's name. */
	system: string | null;
}

/** Ids from here on are things players put into space. Stations are far below. */
const FIRST_SPAWNED = 1_000_000_000_000;

/**
 * The first structure linked in text copied from EVE. A line of chat has it as
 * `<url=showinfo:35833//1056548451428>J120455 - Home</url>`, mails and bios as an `<a href>`.
 */
export function parseStructureLink(text: string): StructureLink | null {
	const links = text.matchAll(/<(?:url=|a href=")showinfo:(\d+)\/\/(\d+)"?>([^<]*)</gi);
	for (const [, typeId, id, label] of links) {
		if (Number(id) < FIRST_SPAWNED) continue;
		const name = label.trim();
		const dash = name.indexOf(' - ');
		return {
			id: Number(id),
			typeId: Number(typeId),
			name,
			system: dash > 0 ? name.slice(0, dash) : null,
		};
	}
	return null;
}

export interface StructureStatus {
	/** For the list. */
	label: string;
	tone: 'good' | 'warn' | 'bad' | 'muted';
	/** When it was found to be so. */
	at: string | null;
	/** What it rests on, for the panel. */
	why: string;
}

/**
 * How long a sighting holds. Items are read hourly, so one older than this means nobody reads
 * them any more: the permission is gone, or EVE has been down.
 */
const FRESH_MS = 3 * 60 * 60 * 1000;

/** What items left in a structure say about it. */
export function sightingStatus(sighting: Sighting, now: Date): StructureStatus {
	switch (sighting.state) {
		case 'standing': {
			const fresh = now.getTime() - new Date(sighting.last_seen_at).getTime() < FRESH_MS;
			return fresh
				? {
						label: 'Standing',
						tone: 'good',
						at: sighting.last_seen_at,
						why: 'Items left in it are still there.',
					}
				: {
						label: 'Last seen',
						tone: 'muted',
						at: sighting.last_seen_at,
						why: 'It was there when the items in it were last read, which has stopped.',
					};
		}
		case 'asset_safety':
			return {
				label: 'Gone',
				tone: 'bad',
				at: sighting.missing_at,
				why: 'The items in it went to asset safety: it was destroyed or unanchored.',
			};
		case 'vanished':
			return {
				label: 'Items lost',
				tone: 'warn',
				at: sighting.missing_at,
				why:
					'The items in it no longer exist. In wormhole space that is how a destroyed ' +
					'structure looks, but so does a ship that undocked and was lost.',
			};
		case 'moved':
			return {
				label: 'Items taken out',
				tone: 'muted',
				at: sighting.missing_at,
				why: 'The items in it were moved elsewhere, so nothing vouches for it any more.',
			};
	}
}

export function structureStatus(
	structure: Pick<KnownStructure, 'gone_at' | 'sighting' | 'shared_by_me'>,
	now: Date,
): StructureStatus {
	if (structure.gone_at !== null) {
		return {
			label: 'Gone',
			tone: 'bad',
			at: structure.gone_at,
			why: 'Marked as gone by a member.',
		};
	}
	if (structure.sighting) return sightingStatus(structure.sighting, now);
	if (structure.shared_by_me) {
		return {
			label: 'Waiting',
			tone: 'muted',
			at: null,
			why:
				'None of your items have been seen in it yet. Leave one there and it shows up ' +
				'within about an hour, if your character has granted Assets.',
		};
	}
	return {
		label: 'Unconfirmed',
		tone: 'muted',
		at: null,
		why: 'Nobody who has items in it shares them with this map.',
	};
}

export const TONE_CLASS: Record<StructureStatus['tone'], string> = {
	good: 'text-emerald-600 dark:text-emerald-400',
	warn: 'text-amber-600 dark:text-amber-400',
	bad: 'text-red-600 dark:text-red-400',
	muted: 'text-muted-foreground',
};

/** What members called it, else what EVE does. `null` when nobody knows. */
export function structureName(structure: {
	fields?: Pick<StructureFields, 'name'>;
	facts: Pick<StructureFacts, 'name'>;
}): string | null {
	return structure.fields?.name ?? structure.facts.name;
}

/** What nobody has said about a structure yet, all of which its link from EVE does. */
export function missingFacts(structure: {
	name: string | null;
	system: unknown;
	type_id: number | null;
}): string[] {
	return [
		structure.name === null && 'name',
		structure.system === null && 'system',
		structure.type_id === null && 'type',
	].filter((what) => what !== false);
}

/**
 * Whether a link can be for an entry written down by hand, which has no id to tell by: nothing
 * it says is at odds with the link.
 */
export function canTakeLink(
	structure: {
		structure_id: number | null;
		type_id: number | null;
		system: { name: string } | null;
	},
	link: StructureLink,
): boolean {
	return (
		structure.structure_id === null &&
		(structure.type_id === null || structure.type_id === link.typeId) &&
		(structure.system === null ||
			link.system === null ||
			structure.system.name.toLowerCase() === link.system.toLowerCase())
	);
}

/** Whether every word of the search is somewhere in what is known about a structure. */
export function matchesStructure(term: string, said: (string | null | undefined)[]): boolean {
	const text = said.join(' ').toLowerCase();
	return term
		.toLowerCase()
		.split(/\s+/)
		.every((word) => text.includes(word));
}
