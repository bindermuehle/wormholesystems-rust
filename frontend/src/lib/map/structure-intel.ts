// What the intel dialog says about a structure the map has written down: what to call it and
// how sure we are it is still alive. Pure, and `now` is an argument, so the tests agree.

import type { KnownStructure } from '$lib/api/types/KnownStructure';
import type { PublicListing } from '$lib/api/types/PublicListing';
import type { Sighting } from '$lib/api/types/Sighting';
import type { StructureFacts } from '$lib/api/types/StructureFacts';
import type { StructureFields } from '$lib/api/types/StructureFields';
import type { SystemSearchResult } from '$lib/api/types/SystemSearchResult';
import { classMeta } from './classes';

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
						label: 'Alive',
						tone: 'good',
						at: sighting.last_seen_at,
						why: "An item left in it is still on its owner's asset list, which is read once an hour.",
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
				why: 'The items in it were moved elsewhere, so nothing says whether it is alive any more.',
			};
	}
}

/** ESI's list of public structures can be this old when it is read. */
const LIST_AGE_MS = 60 * 60 * 1000;

/** What EVE's list of public structures says, if it says more than the items do. */
function listingStatus(
	listing: PublicListing,
	sighting: Sighting | null,
	now: Date,
): StructureStatus | null {
	const at = listing.listed_at;
	if (!listing.listed) {
		if (sighting) return null;
		return {
			label: 'Unlisted',
			tone: 'warn',
			at,
			why:
				"It was on EVE's list of public structures until then. Either it is gone, or its " +
				'owner closed it to the public.',
		};
	}
	if (now.getTime() - new Date(at).getTime() >= FRESH_MS) {
		if (sighting) return null;
		return {
			label: 'Last seen',
			tone: 'muted',
			at,
			why: "It was on EVE's list of public structures when that was last read, which has stopped.",
		};
	}
	// Items that went missing after the list was made are the later news.
	const missing = sighting?.missing_at;
	if (missing && new Date(missing).getTime() > new Date(at).getTime() - LIST_AGE_MS) return null;
	return {
		label: 'Alive',
		tone: 'good',
		at,
		why: "It is on EVE's list of public structures.",
	};
}

export function structureStatus(
	structure: Pick<KnownStructure, 'gone_at' | 'sighting' | 'shared_by_me' | 'listing'>,
	now: Date,
): StructureStatus {
	const { sighting, listing } = structure;
	if (structure.gone_at !== null) {
		return {
			label: 'Gone',
			tone: 'bad',
			at: structure.gone_at,
			why: 'Marked as gone by a member.',
		};
	}
	const seen = sighting && sightingStatus(sighting, now);
	if (seen?.tone === 'good') return seen;
	const listed = listing && listingStatus(listing, sighting, now);
	if (listed) return listed;
	if (seen) return seen;
	if (structure.shared_by_me) {
		return {
			label: 'Waiting',
			tone: 'muted',
			at: null,
			why:
				'None of your items have been seen in it yet. Once you leave one there, it takes up ' +
				'to about an hour to notice.',
		};
	}
	return {
		label: 'Unconfirmed',
		tone: 'muted',
		at: null,
		why:
			'Nothing tells us whether it is still there. An item left in it would, and nobody who ' +
			'shares with this map has one there.',
	};
}

/** Where the map has something about a structure from, and how that works. */
export interface StructureSource {
	/** For the list. */
	label: 'Items' | 'Public list' | 'Docking' | 'Corporation' | 'Members';
	says: string;
	/** When it last said so. */
	at: string | null;
}

export const CORPORATION_SOURCE: StructureSource = {
	label: 'Corporation',
	says:
		'A member of the owning corporation shares its structures with this map, and EVE is ' +
		'asked about them once an hour.',
	at: null,
};

const list = (words: string[]) => new Intl.ListFormat('en', { type: 'conjunction' }).format(words);

/** Everything the map goes by, what says it is alive first. */
export function structureSources(structure: KnownStructure): StructureSource[] {
	const { sighting, listing, facts, fields } = structure;
	const sources: StructureSource[] = [];
	if (sighting) {
		const pilots =
			sighting.characters === 1 ? 'One character' : `${sighting.characters} characters`;
		sources.push({
			label: 'Items',
			says:
				`${pilots} of members left items in it. EVE is asked for their asset lists once an ` +
				'hour, and items stay on them for as long as the structure exists.',
			at: sighting.last_seen_at,
		});
	}
	if (listing) {
		sources.push({
			label: 'Public list',
			says:
				'EVE publishes a list of the structures anyone may dock at, which is read once an ' +
				'hour. One that is destroyed, unanchored or closed to the public drops off it.',
			at: listing.listed_at,
		});
	}
	if (facts.name !== null && !facts.public) {
		sources.push({
			label: 'Docking',
			says:
				'A member may dock there, or could when EVE was asked, so it told their character ' +
				'the name, system, type and owner.',
			at: facts.read_at,
		});
	}
	const written = [
		fields.name !== null && 'name',
		fields.solar_system_id !== null && 'system',
		fields.type_id !== null && 'type',
		fields.owner !== null && 'owner',
	].filter((what) => what !== false);
	if (written.length > 0 || sources.length === 0) {
		sources.push({
			label: 'Members',
			says:
				written.length > 0
					? `Members wrote down the ${list(written)}. Nothing in EVE confirms that.`
					: 'A member added it. EVE does not tell any of them more about it.',
			at: structure.updated_at,
		});
	}
	return sources;
}

/** A structure's name without the system EVE begins it with, for next to that system. */
export function shortName(name: string, system: string | null | undefined): string {
	const rest = system && name.startsWith(`${system} - `) ? name.slice(system.length + 3) : name;
	return rest.trim() || name;
}

/** One line of the structures table, whichever list it is from. */
export interface StructureRow {
	pick: { kind: 'known' | 'shared' | 'corporation' | 'mine' | 'public'; id: number };
	typeId: number | null;
	typeName: string | null;
	name: string | null;
	system: SystemSearchResult | null;
	owner: string | null;
	friendly: boolean;
	status: StructureStatus;
	sources: StructureSource[];
	/** The viewer's characters with items there. */
	characters: string;
	/** The map has written it down. */
	onMap: boolean;
	/** Searched as well, though the row does not show it. */
	more: string;
}

export const STRUCTURE_COLUMNS = [
	'name',
	'type',
	'class',
	'system',
	'region',
	'owner',
	'status',
	'seen',
	'source',
	'characters',
	'map',
] as const;
export type StructureColumn = (typeof STRUCTURE_COLUMNS)[number];

/** The columns of each list, in order. */
export const VIEW_COLUMNS = {
	map: ['name', 'type', 'class', 'system', 'owner', 'status', 'seen', 'source'],
	mine: ['name', 'type', 'class', 'system', 'owner', 'status', 'seen', 'characters'],
	public: ['name', 'type', 'class', 'system', 'region', 'owner', 'map'],
} as const satisfies Record<string, readonly StructureColumn[]>;

const TONES: StructureStatus['tone'][] = ['good', 'warn', 'bad', 'muted'];

/** Blank ones go last. */
const byText =
	(of: (row: StructureRow) => string | null | undefined) => (a: StructureRow, b: StructureRow) => {
		const [x, y] = [of(a) || null, of(b) || null];
		if (x === null || y === null) return Number(x === null) - Number(y === null);
		return x.localeCompare(y, 'en', { numeric: true, sensitivity: 'base' });
	};

const classWeight = ({ system }: StructureRow) =>
	system ? classMeta(system.wormhole_class_id, system.security).sortWeight : Infinity;

const shownName = (row: StructureRow) => row.name && shortName(row.name, row.system?.name);

export const sourceLabels = (row: Pick<StructureRow, 'sources'>) =>
	row.sources.map((source) => source.label).join(', ');

export const STRUCTURE_ORDER: Record<
	StructureColumn,
	(a: StructureRow, b: StructureRow) => number
> = {
	name: byText(shownName),
	type: byText((row) => row.typeName),
	class: (a, b) => {
		const [x, y] = [classWeight(a), classWeight(b)];
		return x === y ? 0 : x - y;
	},
	system: byText((row) => row.system?.name),
	region: byText((row) => row.system?.region),
	owner: byText((row) => row.owner),
	status: (a, b) =>
		TONES.indexOf(a.status.tone) - TONES.indexOf(b.status.tone) ||
		a.status.label.localeCompare(b.status.label),
	// The latest first.
	seen: (a, b) => (b.status.at ?? '').localeCompare(a.status.at ?? ''),
	source: byText(sourceLabels),
	characters: byText((row) => row.characters),
	map: (a, b) => Number(b.onMap) - Number(a.onMap),
};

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
