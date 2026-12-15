<script lang="ts">
	// Writing a system's callout: the one line the node shows everyone, and how long it
	// stands. Saving over one that is there replaces it, under the name of whoever saves.
	import * as Dialog from '$lib/components/ui/dialog';
	import { standingCallout } from '$lib/map/callout';
	import type { MapState } from '../../state/map-state.svelte';
	import CalloutForm from './CalloutForm.svelte';

	let { map }: { map: MapState } = $props();

	const system = $derived(
		map.calloutFor === null ? null : (map.systems.byId.get(map.calloutFor) ?? null),
	);
	const mapped = $derived(system?.kind === 'system' ? system : null);

	function close() {
		map.calloutFor = null;
	}
</script>

<Dialog.Root
	bind:open={() => map.calloutFor !== null && mapped !== null, (open) => !open && close()}
>
	<Dialog.Content class="sm:max-w-md" data-testid="callout-dialog">
		<Dialog.Header>
			<Dialog.Title>
				Callout on {mapped?.alias ? `${mapped.alias} (${mapped.name})` : (mapped?.name ?? '')}
			</Dialog.Title>
			<Dialog.Description>
				One line on the node for everyone on the map: what is true there right now. The notes are
				for what stays true.
			</Dialog.Description>
		</Dialog.Header>

		{#if mapped}
			<CalloutForm
				current={standingCallout(mapped, Date.now())}
				onsave={(text, minutes) => map.systems.setCallout(mapped.id, text, minutes)}
				onclose={close}
			/>
		{/if}
	</Dialog.Content>
</Dialog.Root>
