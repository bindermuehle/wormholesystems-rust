<script lang="ts">
	// The organisations the threat analysis found active in a wormhole system, with their
	// kills there and where to read more on zKillboard.
	import GlobeIcon from '@lucide/svelte/icons/globe';
	import MapPinIcon from '@lucide/svelte/icons/map-pin';

	import type { ThreatEntity } from '$lib/api/types/ThreatEntity';
	import EveImage from '$lib/components/EveImage.svelte';
	import * as Tooltip from '$lib/components/ui/tooltip';

	let {
		entities,
		solarSystemId,
		systemName,
	}: { entities: ThreatEntity[]; solarSystemId: number; systemName: string } = $props();
</script>

<div class="flex flex-col gap-1.5">
	{#each entities as e (e.entity_type + e.id)}
		<div class="flex items-center gap-2">
			<EveImage
				kind={e.entity_type === 'alliance' ? 'alliance' : 'corporation'}
				id={e.id}
				class="size-6 rounded-sm"
			/>
			<span class="truncate">{e.name}</span>
			<span class="ml-auto shrink-0 text-muted-foreground">{e.kills} kills</span>
			<!-- Two zKillboard links that look alike, so each says which it is. -->
			<Tooltip.Root>
				<Tooltip.Trigger>
					{#snippet child({ props })}
						<a
							{...props}
							href="https://zkillboard.com/{e.entity_type}/{e.id}/"
							target="_blank"
							rel="noopener"
							aria-label="Everything they have killed, on zKillboard"
							class="flex text-muted-foreground hover:text-foreground"
						>
							<GlobeIcon class="size-3.5" />
						</a>
					{/snippet}
				</Tooltip.Trigger>
				<Tooltip.Content>Everything they have killed, anywhere</Tooltip.Content>
			</Tooltip.Root>
			<Tooltip.Root>
				<Tooltip.Trigger>
					{#snippet child({ props })}
						<a
							{...props}
							href="https://zkillboard.com/{e.entity_type}/{e.id}/system/{solarSystemId}/"
							target="_blank"
							rel="noopener"
							aria-label="What they have killed in this system, on zKillboard"
							class="flex text-muted-foreground hover:text-foreground"
						>
							<MapPinIcon class="size-3.5" />
						</a>
					{/snippet}
				</Tooltip.Trigger>
				<Tooltip.Content>What they have killed in {systemName}</Tooltip.Content>
			</Tooltip.Root>
		</div>
	{/each}
</div>
