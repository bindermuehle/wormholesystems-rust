// The structures the map has written down, and which of the viewer's own items vouch for one.

import { ApiError, api } from '$lib/api/client';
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

	/** Write one down. Resolves to its id once the list has it, or `null` when that failed. */
	add(fields: StructureFields): Promise<number | null> {
		return this.listed('addStructure', () =>
			api.addStructureIntel({ map_id: this.host.mapId, fields }),
		);
	}

	/** Tell the map about a structure the viewer has items in. Resolves like [`add`]. */
	share(structureId: number): Promise<number | null> {
		return this.listed('shareStructure', () =>
			api.shareAssetStructure(this.host.mapId, structureId),
		);
	}

	unshare(structureId: number) {
		void this.host
			.run('unshareStructure', () => api.unshareAssetStructure(this.host.mapId, structureId))
			.then(() => this.host.refetch())
			.catch(() => {});
	}

	/** `expected` is the `updated_at` the editor opened on. */
	async save(id: number, fields: StructureFields, expected: string): Promise<StructureSave> {
		const outcome = await this.host
			.run('saveStructure', async (): Promise<StructureSave> => {
				try {
					await api.updateStructureIntel({ map_id: this.host.mapId, id, fields, expected });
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
