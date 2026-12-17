<script lang="ts">
	// What every section of the intel dialog looks like: filters across the top, the list
	// under them, and what is picked in it on the right.
	import ArrowLeftIcon from '@lucide/svelte/icons/arrow-left';
	import Hint from '$lib/components/Hint.svelte';
	import type { Snippet } from 'svelte';

	import { SECTION_LABELS, type IntelBrowser } from '../../state/intel.svelte';

	let {
		intel,
		listKey,
		filters,
		list,
		detail,
		empty,
		scroller = $bindable(null),
	}: {
		intel: IntelBrowser;
		/** What the list is of: another one is read from its top. */
		listKey?: unknown;
		filters: Snippet;
		list: Snippet;
		/** Left out while nothing is picked, for `empty` to say what picking does. */
		detail?: Snippet | null;
		empty: string;
		/** The element the list scrolls in. */
		scroller?: HTMLElement | null;
	} = $props();

	let restored = false;
	$effect(() => {
		void listKey;
		const node = scroller;
		if (!node) return;
		if (restored) {
			node.scrollTop = 0;
			return;
		}
		// Just opened: where it was left when coming back to it. Otherwise it is at its top
		// already, or where the list itself scrolled to.
		restored = true;
		const top = intel.takeTop();
		if (top > 0) node.scrollTop = top;
	});
	$effect(() => {
		intel.scroller = scroller;
		return () => (intel.scroller = null);
	});
</script>

<div class="grid min-h-0 grid-rows-[auto_minmax(0,1fr)]">
	<!-- Clear of the dialog's close button. -->
	<div class="flex flex-col gap-2 border-b border-border py-3 pr-12 pl-4">
		{#if intel.cameFrom}
			{@const from = SECTION_LABELS[intel.cameFrom]}
			<Hint text="Alt+Left">
				{#snippet child({ props })}
					<button
						type="button"
						class="flex items-center gap-1.5 self-start rounded-sm text-muted-foreground hover:text-foreground disabled:pointer-events-none disabled:opacity-50"
						{...props}
						disabled={intel.editing}
						data-testid="intel-back"
						onclick={() => intel.back()}
					>
						<ArrowLeftIcon class="size-3.5" />
						{from}
					</button>
				{/snippet}
			</Hint>
		{/if}
		{@render filters()}
	</div>
	<div class="grid min-h-0 grid-cols-[minmax(0,1fr)_20rem]">
		<div class="min-h-0 overflow-y-auto" bind:this={scroller}>{@render list()}</div>
		<aside class="min-h-0 overflow-y-auto border-l border-border p-4" data-testid="intel-detail">
			{#if detail}
				{@render detail()}
			{:else}
				<p class="text-muted-foreground">{empty}</p>
			{/if}
		</aside>
	</div>
</div>
