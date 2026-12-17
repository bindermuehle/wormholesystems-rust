<script lang="ts">
	// One page of the wormhole systems list, with what the map knows about each system on it.
	// A component per page so that each reads its own intel: `createQueries` over the pages
	// throws when a search leaves fewer of them, and the list never updates again.
	import SkullIcon from '@lucide/svelte/icons/skull';
	import Hint from '$lib/components/Hint.svelte';
	import { createQuery } from '@tanstack/svelte-query';

	import { q } from '$lib/api/queries';
	import type { WormholeSystem } from '$lib/api/types/WormholeSystem';
	import { STATUS_ICONS, statusColor, statusLabel } from '$lib/map/status';
	import { solarSystemId } from '$lib/map/system';
	import { markdownText } from '$lib/markdown';
	import { cn } from '$lib/utils';
	import { SYSTEM_ROW } from '../pickers/columns';
	import SystemRow from '../pickers/SystemRow.svelte';
	import type { MapState } from '../../state/map-state.svelte';
	import type { SystemStructures } from '../../state/system-structures.svelte';
	import IntelRowMenu from './IntelRowMenu.svelte';
	import StructureCount from './StructureCount.svelte';

	let {
		map,
		rows,
		structures,
	}: { map: MapState; rows: WormholeSystem[]; structures: SystemStructures } = $props();

	const intel = $derived(map.intel);
	const known = createQuery(() => ({
		...q.systemsIntel(
			map.mapId,
			rows.map((row) => row.system.id),
		),
		enabled: map.canWrite && rows.length > 0,
	}));
	const aliasOf = $derived(
		new Map(map.systems.all.map((node) => [solarSystemId(node), node.alias])),
	);
	const intelOf = $derived(new Map((known.data ?? []).map((row) => [row.system.id, row])));
</script>

{#each rows as row (row.system.id)}
	<!-- Not a button element: the statics in the row are buttons of their own. -->
	<div
		role="button"
		tabindex="0"
		class={cn(
			SYSTEM_ROW,
			'cursor-pointer rounded-sm text-left hover:bg-muted/50',
			intel.system?.id === row.system.id && 'bg-accent hover:bg-accent',
		)}
		aria-pressed={intel.system?.id === row.system.id}
		data-testid="intel-system"
		onclick={() => (intel.system = row.system)}
		onkeydown={(ev) => {
			if (ev.target !== ev.currentTarget || (ev.key !== 'Enter' && ev.key !== ' ')) return;
			ev.preventDefault();
			intel.system = row.system;
		}}
	>
		<IntelRowMenu {map} system={row.system} class={cn(SYSTEM_ROW, 'gap-x-4 px-2 py-1.5')}>
			<SystemRow system={row.system} />
			{@render figure('planets', String(row.planets || ''))}
			{@render figure('moons', String(row.moons || ''))}
			{@render figure('diameter', row.diameter_au === null ? '' : row.diameter_au.toFixed(0))}
			{#if map.canWrite}
				{@const written = intelOf.get(row.system.id)}
				{@const alias = aliasOf.get(row.system.id)}
				<StructureCount count={structures.count(row.system.id)} />
				<span class="flex min-w-0 items-center gap-2" data-testid="intel-system-known">
					{#if written && written.status !== 'unknown'}
						{@const StatusIcon = STATUS_ICONS[written.status]}
						<StatusIcon
							class="size-3.5 shrink-0"
							style="color: {statusColor(written.status)}"
							aria-label={statusLabel(written.status)}
						/>
					{/if}
					{#if alias}
						<Hint text="Alias on this tab" focusable={false}>
							{#snippet child({ props })}
								<span
									class="max-w-[40%] shrink-0 truncate rounded-sm border border-border px-1 text-[10px]"
									{...props}
									data-testid="intel-system-alias"
								>
									{alias}
								</span>
							{/snippet}
						</Hint>
					{/if}
					{#if written}
						{#if written.occupying_group}
							<span class="max-w-[45%] shrink-0 truncate">{written.occupying_group}</span>
						{/if}
						<span class="truncate text-muted-foreground">
							{written.callout?.text ?? markdownText(written.notes ?? '')}
						</span>
					{/if}
				</span>
			{/if}
			<span class="flex w-4 justify-end">
				{#if row.threat_level !== 'unknown'}
					<SkullIcon
						class={cn(
							'size-3.5',
							row.threat_level === 'critical' ? 'text-red-600' : 'text-orange-500',
						)}
						aria-label="{row.threat_level} threat"
					/>
				{/if}
			</span>
		</IntelRowMenu>
	</div>
{/each}

{#snippet figure(name: string, value: string)}
	<span
		class="text-right text-[11px] text-muted-foreground tabular-nums"
		data-testid="intel-system-{name}"
	>
		{value}
	</span>
{/snippet}
