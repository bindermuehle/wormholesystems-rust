<script lang="ts">
	// What this map has written down about systems: notes, occupiers, callouts and statuses,
	// whether or not the system is still drawn. Latest change first.
	import { createInfiniteQuery, keepPreviousData } from '@tanstack/svelte-query';

	import { q } from '$lib/api/queries';
	import type { IntelKind } from '$lib/api/types/IntelKind';
	import ClassBadge from '$lib/components/ClassBadge.svelte';
	import LoadMore from '$lib/components/LoadMore.svelte';
	import { Input } from '$lib/components/ui/input';
	import * as ToggleGroup from '$lib/components/ui/toggle-group';
	import { debounced } from '$lib/debounced.svelte';
	import { timeAgoShort } from '$lib/format';
	import { isWormholeClass } from '$lib/map/classes';
	import { STATUS_ICONS, statusColor } from '$lib/map/status';
	import { tickingMs } from '$lib/now.svelte';
	import { markdownText } from '$lib/markdown';
	import { cn } from '$lib/utils';
	import type { MapState } from '../../state/map-state.svelte';
	import IntelRowMenu from './IntelRowMenu.svelte';
	import SectionLayout from './SectionLayout.svelte';
	import SystemDetail from './SystemDetail.svelte';

	let { map }: { map: MapState } = $props();

	const KINDS: { value: IntelKind | 'all'; label: string }[] = [
		{ value: 'all', label: 'Everything' },
		{ value: 'notes', label: 'Notes' },
		{ value: 'occupier', label: 'Occupier' },
		{ value: 'callout', label: 'Callout' },
		{ value: 'status', label: 'Status' },
	];

	let term = $state('');
	let kind = $state<IntelKind | 'all'>('all');
	const settled = debounced(() => term.trim(), 150);
	const filtering = $derived(settled.current !== '' || kind !== 'all');
	const clock = tickingMs(30_000);

	const results = createInfiniteQuery(() => ({
		...q.mapIntel(map.mapId, {
			...(settled.current !== '' && { q: settled.current }),
			...(kind !== 'all' && { kind }),
		}),
		placeholderData: keepPreviousData,
	}));
	const pages = $derived(results.data?.pages ?? []);
	// Intel changed between two page reads moves to the top and pushes a row onto the next
	// page as well, and the list is keyed by system.
	const rows = $derived([
		...new Map(pages.flatMap((page) => page.systems).map((row) => [row.system.id, row])).values(),
	]);
	const total = $derived(pages.at(-1)?.total ?? null);

	let scroller = $state<HTMLElement | null>(null);
	$effect(() => {
		void [settled.current, kind];
		scroller?.scrollTo({ top: 0 });
	});
</script>

<SectionLayout
	bind:scroller
	{filters}
	{list}
	detail={map.intel.noted ? detail : null}
	empty="Pick a system to read its notes."
/>

{#snippet filters()}
	<div class="flex flex-wrap items-center gap-2">
		<Input
			bind:value={term}
			class="w-72"
			placeholder="System, alias, occupier, callout or notes"
			aria-label="Search our intel"
			data-testid="intel-term"
		/>
		<ToggleGroup.Root
			type="single"
			variant="outline"
			bind:value={() => kind, (value) => value && (kind = value)}
			aria-label="Kind of intel"
			data-testid="intel-kind"
		>
			{#each KINDS as { value, label } (value)}
				<ToggleGroup.Item {value} class="px-3 text-xs">{label}</ToggleGroup.Item>
			{/each}
		</ToggleGroup.Root>
		<span class="ml-auto text-muted-foreground tabular-nums">
			{#if total !== null}{total.toLocaleString('en-US')} {total === 1 ? 'system' : 'systems'}{/if}
		</span>
	</div>
{/snippet}

{#snippet list()}
	<div class="flex flex-col p-2" data-testid="intel-noted">
		{#each rows as row (row.system.id)}
			{@const StatusIcon = STATUS_ICONS[row.status]}
			<!-- Not a button element: the name in the row is a button of its own. -->
			<div
				role="button"
				tabindex="0"
				class={cn(
					'cursor-pointer rounded-sm text-left hover:bg-muted/50',
					map.intel.noted?.id === row.system.id && 'bg-accent hover:bg-accent',
				)}
				aria-pressed={map.intel.noted?.id === row.system.id}
				data-testid="intel-noted-system"
				onclick={() => (map.intel.noted = row.system)}
				onkeydown={(ev) => {
					if (ev.target !== ev.currentTarget || (ev.key !== 'Enter' && ev.key !== ' ')) return;
					ev.preventDefault();
					map.intel.noted = row.system;
				}}
			>
				<IntelRowMenu
					{map}
					system={row.system}
					class="px-2 py-1.5 grid grid-cols-[1rem_2rem_6rem_minmax(0,10rem)_minmax(0,1fr)_2.5rem] items-center gap-x-3"
				>
					<StatusIcon
						class="size-3.5"
						style="color: {statusColor(row.status)}"
						aria-label={row.status}
					/>
					<ClassBadge classId={row.system.wormhole_class_id} security={row.system.security} />
					{#if isWormholeClass(row.system.wormhole_class_id)}
						<button
							type="button"
							class="max-w-full justify-self-start truncate text-foreground hover:underline"
							title="Open in wormhole systems"
							data-testid="intel-noted-name"
							onclick={(ev) => {
								ev.stopPropagation();
								map.intel.showSystem(row.system);
							}}
						>
							{row.system.name}
						</button>
					{:else}
						<span class="truncate text-foreground">{row.system.name}</span>
					{/if}
					<span class="truncate">{row.occupying_group ?? row.alias ?? ''}</span>
					<span class="truncate text-muted-foreground">
						{row.callout?.text ?? markdownText(row.notes ?? '')}
					</span>
					<span class="text-right font-mono text-[10px] text-muted-foreground tabular-nums">
						{timeAgoShort(row.updated_at, new Date(clock.current))}
					</span>
				</IntelRowMenu>
			</div>
		{:else}
			<p class="p-4 text-center text-muted-foreground">
				{#if results.isPending}
					Loading…
				{:else if results.isError}
					Could not load the intel
				{:else if filtering}
					Nothing written down matches
				{:else}
					Nothing written down yet. Notes, occupiers, callouts and statuses end up here, also after
					the system has left the map.
				{/if}
			</p>
		{/each}
		<LoadMore query={results} root={scroller} />
	</div>
{/snippet}

{#snippet detail()}
	{#if map.intel.noted}
		<SystemDetail {map} system={map.intel.noted} />
	{/if}
{/snippet}
