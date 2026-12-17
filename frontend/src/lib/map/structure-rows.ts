// The lists a structure can be on, as lines of one table: what the map wrote down, what its
// members' corporations own, where the viewer has items, and what EVE tells everybody.

import type { AssetStructure } from '$lib/api/types/AssetStructure';
import type { KnownStructure } from '$lib/api/types/KnownStructure';
import type { MapStructure } from '$lib/api/types/MapStructure';
import type { PublicStructure } from '$lib/api/types/PublicStructure';
import type { PublicStructures } from '$lib/api/types/PublicStructures';
import {
	CORPORATION_SOURCE,
	structureName,
	structureSources,
	structureStatus,
	type StructureRow,
} from './structure-intel';
import { toSearchResult } from './system';

/** How one on the map's list is picked: by its entry, or by EVE's id while it has none. */
export const knownPick = (s: KnownStructure): StructureRow['pick'] =>
	s.id === null ? { kind: 'shared', id: s.structure_id ?? 0 } : { kind: 'known', id: s.id };

export function knownRow(s: KnownStructure, now: Date): StructureRow {
	return {
		pick: knownPick(s),
		typeId: s.type_id,
		typeName: s.type_name,
		name: structureName(s),
		system: s.system,
		owner: s.owner?.name ?? null,
		friendly: s.friendly,
		status: structureStatus(s, now),
		sources: structureSources(s),
		characters: '',
		onMap: true,
		more: [s.owner?.ticker, s.owner?.alliance, s.fields.notes].filter(Boolean).join(' '),
	};
}

export function corporationRow(s: MapStructure): StructureRow {
	return {
		pick: { kind: 'corporation', id: s.structure_id },
		typeId: s.type_id ?? null,
		typeName: s.type_name ?? null,
		name: s.name ?? null,
		system:
			s.solar_system_id === undefined
				? null
				: toSearchResult({
						id: s.solar_system_id,
						name: s.system_name ?? '',
						security: s.security ?? 0,
						region: s.region ?? '',
						region_id: s.region_id ?? 0,
						constellation_id: s.constellation_id ?? 0,
						wormhole_class_id: s.wormhole_class_id ?? null,
					}),
		owner: s.corporation_name ?? null,
		friendly: true,
		status: {
			label: 'Ours',
			tone: 'good',
			at: s.updated_at,
			why: "It is a member's own corporation's.",
		},
		sources: [CORPORATION_SOURCE],
		characters: '',
		onMap: true,
		more: '',
	};
}

export function myRow(s: AssetStructure, now: Date): StructureRow {
	return {
		pick: { kind: 'mine', id: s.structure_id },
		typeId: s.type_id,
		typeName: s.type_name,
		name: s.name,
		system: s.system,
		owner: s.owner,
		friendly: false,
		status: structureStatus({ ...s, gone_at: null, shared_by_me: true }, now),
		sources: [],
		characters: s.characters.join(', '),
		onMap: s.shared,
		more: String(s.structure_id),
	};
}

export function publicRow(s: PublicStructure, listedAt: string | null): StructureRow {
	return {
		pick: { kind: 'public', id: s.structure_id },
		typeId: s.type_id,
		typeName: s.type_name,
		name: s.name,
		system: s.system,
		owner: s.owner?.name ?? null,
		friendly: s.friendly,
		status: {
			label: 'Alive',
			tone: 'good',
			at: listedAt,
			why: "It is on EVE's list of public structures.",
		},
		sources: [],
		characters: '',
		onMap: s.map_structure_id !== null,
		more: [s.owner?.ticker, s.owner?.alliance].filter(Boolean).join(' '),
	};
}

/** What members' corporations own, less what the map has written down as well. */
export function corporationRows(shared: MapStructure[], known: KnownStructure[]): StructureRow[] {
	const written = new Set(known.map((s) => s.structure_id));
	return shared.filter((s) => !written.has(s.structure_id)).map(corporationRow);
}

/**
 * Every structure known in one system, once each: as the map has it, and after those the ones
 * it has not been told about.
 */
export function rowsInSystem(
	systemId: number,
	lists: {
		known: KnownStructure[];
		shared: MapStructure[];
		mine: AssetStructure[];
		open: PublicStructures | null;
	},
	now: Date,
): StructureRow[] {
	const listed = new Set([...lists.known, ...lists.shared].flatMap((s) => s.structure_id ?? []));
	const mine = lists.mine.filter((s) => !listed.has(s.structure_id));
	for (const s of mine) listed.add(s.structure_id);
	const open = (lists.open?.structures ?? []).filter((s) => !listed.has(s.structure_id));
	const rows = [
		...lists.known.map((s) => knownRow(s, now)),
		...corporationRows(lists.shared, lists.known),
		...mine.map((s) => myRow(s, now)),
		...open.map((s) => publicRow(s, lists.open?.listed_at ?? null)),
	];
	return rows.filter((row) => row.system?.id === systemId);
}
