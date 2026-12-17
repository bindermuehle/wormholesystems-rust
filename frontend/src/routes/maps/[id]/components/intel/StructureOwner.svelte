<script lang="ts">
	// Who owns a structure, with the alliance they are in and whether they are on the map.
	import type { Organization } from '$lib/api/types/Organization';
	import EveImage from '$lib/components/EveImage.svelte';
	import FriendlyMark from '$lib/components/FriendlyMark.svelte';

	let { owner, friendly }: { owner: Organization | null; friendly: boolean } = $props();
</script>

{#if owner}
	<p class="flex flex-wrap items-center gap-2" data-testid="structure-owned-by">
		<EveImage kind={owner.kind} id={owner.id} class="size-5 rounded" />
		<span>{owner.name} <span class="text-muted-foreground">[{owner.ticker}]</span></span>
		{#if friendly}<FriendlyMark />{/if}
		{#if owner.alliance_id !== null}
			<EveImage kind="alliance" id={owner.alliance_id} class="size-5 rounded" />
			<span class="text-muted-foreground">{owner.alliance}</span>
		{/if}
	</p>
{:else}
	<p class="text-muted-foreground/70">Unknown</p>
{/if}
