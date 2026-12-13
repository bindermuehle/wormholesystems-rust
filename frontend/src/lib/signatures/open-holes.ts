// The holes of a system that no signature there has been named for yet. After a jump that
// is the one just flown: drawn from the far side, with nothing scanned on this one.

import type { MapConnection } from '$lib/api/types/MapConnection';
import type { MapSystemView } from '$lib/api/types/MapSystemView';
import type { Signature } from '$lib/api/types/Signature';
import type { MappedSystem } from '$lib/map/system';
import { canBeConnection } from './compatibility';

export interface OpenHole {
	connection: MapConnection;
	/** The system at the other end. */
	far: MappedSystem;
	/**
	 * The signature scanned for it at the other end, if any. Two holes can join the same
	 * two systems, and this is what tells them apart.
	 */
	farSignature: Signature | null;
}

/**
 * The wormhole connections of `system` that lead to a mapped system and that none of its
 * signatures is linked to, by the far system's alias and then its name.
 */
export function openHoles(
	system: MappedSystem,
	connections: MapConnection[],
	systemById: ReadonlyMap<number, MapSystemView>,
	sigs: Signature[],
): OpenHole[] {
	const claimed = new Set(
		sigs.filter((s) => s.solar_system_id === system.solar_system_id).map((s) => s.connection_id),
	);
	const holes: OpenHole[] = [];
	for (const connection of connections) {
		if (connection.kind !== 'wormhole' || claimed.has(connection.id)) continue;
		const here = connection.from_system === system.id;
		if (!here && connection.to_system !== system.id) continue;
		const far = systemById.get(here ? connection.to_system : connection.from_system);
		// Nobody knows where an unmapped hole leads, and it is drawn for a signature anyway.
		if (far?.kind !== 'system') continue;
		const farSignature =
			sigs.find(
				(s) => s.connection_id === connection.id && s.solar_system_id === far.solar_system_id,
			) ?? null;
		holes.push({ connection, far, farSignature });
	}
	const label = (hole: OpenHole) => hole.far.alias ?? hole.far.name;
	const scanned = (hole: OpenHole) => hole.farSignature?.signature_id ?? '';
	return holes.sort(
		(a, b) => label(a).localeCompare(label(b)) || scanned(a).localeCompare(scanned(b)),
	);
}

/**
 * Whether a signature could still be named as one of those holes: a wormhole or an
 * unclassified one that is linked to nothing, or only drawn as an unmapped hole, which is
 * still nobody's.
 */
export function isLoose(
	sig: Signature,
	system: MappedSystem,
	connectionById: ReadonlyMap<number, MapConnection>,
	systemById: ReadonlyMap<number, MapSystemView>,
): boolean {
	if (!canBeConnection(sig)) return false;
	if (sig.connection_id === null) return true;
	const connection = connectionById.get(sig.connection_id);
	if (!connection) return false;
	const far = connection.from_system === system.id ? connection.to_system : connection.from_system;
	return systemById.get(far)?.kind === 'ghost';
}

/** What the rows and the header need to agree on which action buttons the list has. */
export interface ReturnContext {
	connections: MapConnection[];
	connectionById: ReadonlyMap<number, MapConnection>;
	systemById: ReadonlyMap<number, MapSystemView>;
	sigs: Signature[];
}

/**
 * Whether any signature of `system` is offered a hole, so the list has a return button to
 * make room for.
 */
export function offersReturn(system: MappedSystem, ctx: ReturnContext): boolean {
	if (openHoles(system, ctx.connections, ctx.systemById, ctx.sigs).length === 0) return false;
	return ctx.sigs.some(
		(s) =>
			s.solar_system_id === system.solar_system_id &&
			isLoose(s, system, ctx.connectionById, ctx.systemById),
	);
}
