// The structures the map has written down, and which of the viewer's own items watch one.

import { ApiError, api } from '$lib/api/client';
import type { KnownStructure } from '$lib/api/types/KnownStructure';
import type { StructureFields } from '$lib/api/types/StructureFields';
import type { RunAction } from '$lib/map/actions';

export interface StructureIntelHost {
	mapId: number;
	run: RunAction;
	/** Read the lists back. */
	refetch(): Promise<unknown>;
}

/** How a save went. `conflict`: someone else saved first, and theirs is kept. */
export type StructureSave = 'saved' | 'conflict' | 'failed';

export class StructureIntelApi {
	constructor(private host: StructureIntelHost) {}

	/**
	 * Write one down, with EVE's id when a link gave it: then the map also hears of the
	 * viewer's items in it. Resolves to its id once the list has it, or `null` when that failed.
	 */
	add(fields: StructureFields, structureId: number | null): Promise<number | null> {
		return this.listed('addStructure', () =>
			api.addStructureIntel({
				map_id: this.host.mapId,
				fields,
				...(structureId !== null && { structure_id: structureId }),
			}),
		);
	}

	/** Tell the map about a structure the viewer has items in. Resolves like [`add`]. */
	share(structureId: number): Promise<number | null> {
		return this.listed('shareStructure', () =>
			api.shareAssetStructure(this.host.mapId, structureId),
		);
	}

	/** Write down one from EVE's public list. Says nothing of the viewer's items. Resolves like [`add`]. */
	addPublic(structureId: number): Promise<number | null> {
		return this.listed('addStructure', () => api.addPublicStructure(this.host.mapId, structureId));
	}

	unshare(structureId: number) {
		void this.host
			.run('unshareStructure', () => api.unshareAssetStructure(this.host.mapId, structureId))
			.then(() => this.host.refetch())
			.catch(() => {});
	}

	/**
	 * `expected` is the `updated_at` the editor opened on. One that is only shared gets its
	 * entry with this, and the viewer's items go unsaid unless a link was given.
	 */
	async save(
		{ id, structure_id }: Pick<KnownStructure, 'id' | 'structure_id'>,
		fields: StructureFields,
		expected: string,
		structureId: number | null,
	): Promise<StructureSave> {
		const outcome = await this.host
			.run('saveStructure', async (): Promise<StructureSave> => {
				try {
					if (id === null) {
						if (structure_id === null) return 'failed';
						if (structureId === null) {
							await api.writeSharedStructure(this.host.mapId, structure_id, fields);
						} else {
							await api.addStructureIntel({ map_id: this.host.mapId, fields, structure_id });
						}
						return 'saved';
					}
					await api.updateStructureIntel({
						map_id: this.host.mapId,
						id,
						fields,
						expected,
						...(structureId !== null && { structure_id: structureId }),
					});
					return 'saved';
				} catch (err) {
					if (err instanceof ApiError && err.status === 409) return 'conflict';
					throw err;
				}
			})
			.catch((): StructureSave => 'failed');
		if (outcome !== 'failed') await this.host.refetch();
		return outcome;
	}

	remove(id: number) {
		void this.host
			.run('removeStructure', () => api.removeStructureIntel({ map_id: this.host.mapId, id }))
			.then(() => this.host.refetch())
			.catch(() => {});
	}

	private async listed(
		action: 'addStructure' | 'shareStructure',
		write: () => Promise<number>,
	): Promise<number | null> {
		const id = await this.host.run(action, write).catch(() => null);
		if (id !== null) await this.host.refetch();
		return id;
	}
}
