<script lang="ts">
	// Where the map has something about a structure from, and how each of those works.
	import { timeAgo } from '$lib/format';
	import type { StructureSource } from '$lib/map/structure-intel';

	let { sources, now }: { sources: StructureSource[]; now: Date } = $props();
</script>

<section class="flex flex-col gap-2" data-testid="structure-sources">
	<h3 class="text-muted-foreground">How we know</h3>
	<dl class="flex flex-col gap-2">
		{#each sources as source (source.label)}
			<div class="flex flex-col gap-0.5">
				<dt class="flex items-baseline justify-between gap-2">
					{source.label}
					{#if source.at}
						<span class="text-[10px] text-muted-foreground">{timeAgo(source.at, now)}</span>
					{/if}
				</dt>
				<dd class="text-muted-foreground">{source.says}</dd>
			</div>
		{/each}
	</dl>
</section>
