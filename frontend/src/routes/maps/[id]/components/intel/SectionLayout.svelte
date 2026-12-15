<script lang="ts">
	// What every section of the intel dialog looks like: filters across the top, the list
	// under them, and what is picked in it on the right.
	import type { Snippet } from 'svelte';

	let {
		filters,
		list,
		detail,
		empty,
		scroller = $bindable(null),
	}: {
		filters: Snippet;
		list: Snippet;
		/** Left out while nothing is picked, for `empty` to say what picking does. */
		detail?: Snippet | null;
		empty: string;
		/** The element the list scrolls in. */
		scroller?: HTMLElement | null;
	} = $props();
</script>

<div class="grid min-h-0 grid-rows-[auto_minmax(0,1fr)]">
	<!-- Clear of the dialog's close button. -->
	<div class="flex flex-col gap-2 border-b border-border py-3 pr-12 pl-4">{@render filters()}</div>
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
