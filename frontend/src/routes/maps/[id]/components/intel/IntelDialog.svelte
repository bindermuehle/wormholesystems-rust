<script lang="ts">
	// Everything there is to look up, in one place: wormhole systems by what they are, what
	// this map has written down, and the wormhole types. Sections on the left, each a search
	// with its result beside it.
	import type { Component } from 'svelte';
	import NotebookTextIcon from '@lucide/svelte/icons/notebook-text';
	import OrbitIcon from '@lucide/svelte/icons/orbit';
	import TornadoIcon from '@lucide/svelte/icons/tornado';

	import * as Dialog from '$lib/components/ui/dialog';
	import { cn } from '$lib/utils';
	import type { IntelSection } from '../../state/intel.svelte';
	import type { MapState } from '../../state/map-state.svelte';
	import NotedSystems from './NotedSystems.svelte';
	import WormholeSystems from './WormholeSystems.svelte';
	import WormholeTypes from './WormholeTypes.svelte';

	let { map }: { map: MapState } = $props();

	const intel = $derived(map.intel);

	/** What is being written is only on this screen, so it takes the close button to drop it. */
	function keepOpen(ev: Event) {
		if (intel.editing) ev.preventDefault();
	}

	// The notes are the members', and so is the list they are in.
	const sections = $derived<{ id: IntelSection; label: string; icon: Component }[]>([
		{ id: 'systems', label: 'Wormhole systems', icon: OrbitIcon },
		...(map.canWrite ? [{ id: 'intel' as const, label: 'Our intel', icon: NotebookTextIcon }] : []),
		{ id: 'wormholes', label: 'Wormhole types', icon: TornadoIcon },
	]);
</script>

<Dialog.Root bind:open={intel.open}>
	<Dialog.Content
		class="h-[85vh] grid-cols-[11rem_minmax(0,1fr)] grid-rows-[minmax(0,1fr)] gap-0 overflow-hidden rounded-md p-0 sm:max-w-[min(80rem,calc(100%-3rem))]"
		data-testid="intel-dialog"
		onEscapeKeydown={keepOpen}
		onInteractOutside={keepOpen}
	>
		<nav class="flex flex-col gap-0.5 border-r border-border bg-muted/30 p-2" aria-label="Intel">
			<Dialog.Title class="px-2 pt-1.5 pb-3 font-heading text-base">Intel</Dialog.Title>
			<Dialog.Description class="sr-only">
				Look up wormhole systems, this map's notes and wormhole types.
			</Dialog.Description>
			{#each sections as { id, label, icon: Icon } (id)}
				<button
					type="button"
					class={cn(
						'flex items-center gap-2 rounded-sm px-2 py-1.5 text-left text-xs transition-colors',
						intel.section === id
							? 'bg-accent font-medium text-accent-foreground'
							: 'text-muted-foreground hover:bg-accent hover:text-foreground',
					)}
					aria-current={intel.section === id ? 'page' : undefined}
					data-testid="intel-section-{id}"
					onclick={() => (intel.section = id)}
				>
					<Icon class="size-3.5 shrink-0" />
					{label}
				</button>
			{/each}
		</nav>

		{#if intel.section === 'systems'}
			<WormholeSystems {map} />
		{:else if intel.section === 'intel'}
			<NotedSystems {map} />
		{:else}
			<WormholeTypes {map} />
		{/if}
	</Dialog.Content>
</Dialog.Root>
