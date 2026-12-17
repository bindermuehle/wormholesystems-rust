<script lang="ts">
	// The picked system's details, changed over in one go. They come from several requests,
	// and drawing each as it answers makes the panel collapse and grow again on every pick, so
	// what was there stays until the next system's are in. Not for long: a slow answer is
	// waited for with the rest already showing.
	import { useQueryClient } from '@tanstack/svelte-query';
	import { untrack } from 'svelte';

	import { q } from '$lib/api/queries';
	import type { SystemSearchResult } from '$lib/api/types/SystemSearchResult';
	import { isWormholeClass } from '$lib/map/classes';
	import { whenReady } from '$lib/when-ready';
	import type { MapState } from '../../state/map-state.svelte';
	import SystemDetail from './SystemDetail.svelte';

	let { map, system }: { map: MapState; system: SystemSearchResult } = $props();

	const WAIT_MS = 500;
	const client = useQueryClient();
	let shown = $state.raw<SystemSearchResult | null>(null);

	$effect(() => {
		const next = system;
		if (untrack(() => shown?.id) === next.id) {
			shown = next;
			return;
		}
		const writes = untrack(() => map.canWrite);
		const requests: Promise<unknown>[] = [client.ensureQueryData(q.systemLayout(next.id))];
		if (writes) {
			requests.push(
				client.ensureQueryData(q.systemsIntel(map.mapId, [next.id])),
				client.ensureQueryData(q.structureIntel(map.mapId)),
				client.ensureQueryData(q.mapStructures(map.mapId)),
				client.ensureQueryData(q.myAssetStructures(map.mapId)),
				client.ensureQueryData(q.publicStructures(map.mapId)),
			);
		}
		if (isWormholeClass(next.wormhole_class_id)) {
			requests.push(client.ensureQueryData(q.threatAnalysis(next.id)));
		}
		if (next.effect_name !== null && next.wormhole_class_id !== null) {
			requests.push(
				client.ensureQueryData(q.effectModifiers(next.effect_name, next.wormhole_class_id)),
			);
		}
		// Whatever is cached counts as in, also when it is about to be read again.
		return whenReady(requests, WAIT_MS, () => (shown = next));
	});
</script>

{#if shown}
	<SystemDetail {map} system={shown} />
{/if}
