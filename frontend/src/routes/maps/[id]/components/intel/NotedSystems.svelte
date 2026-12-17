<script lang="ts">
	// What this map has written down about systems: notes, occupiers, callouts and statuses,
	// whether or not the system is still drawn. Latest change first.
	import { createInfiniteQuery, keepPreviousData } from '@tanstack/svelte-query';

	import { q } from '$lib/api/queries';
	import type { IntelKind } from '$lib/api/types/IntelKind';
	import ClassBadge from '$lib/components/ClassBadge.svelte';
	import Hint from '$lib/components/Hint.svelte';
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
	import { systemStructures } from '../../state/system-structures.svelte';
	import IntelRowMenu from './IntelRowMenu.svelte';
	import PickedSystem from './PickedSystem.svelte';
	import SectionLayout from './SectionLayout.svelte';
	import StructureCount from './StructureCount.svelte';

	let { map }: { map: MapState } = $props();

	const KINDS: { value: IntelKind | 'all'; label: string }[] = [
		{ value: 'all', label: 'Everything' },
		{ value: 'notes', label: 'Notes' },
		{ value: 'occupier', label: 'Occupier' },
		{ value: 'callout', label: 'Callout' },
		{ value: 'status', label: 'Status' },
	];

	const intel = $derived(map.intel);
	const kind = $derived(intel.notes.kind);
	const settled = debounced(() => intel.notes.term.trim(), 150);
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

	// svelte-ignore state_referenced_locally -- the map instance is stable for this mount.
	const structures = systemStructures(map);
	let scroller = $state<HTMLElement | null>(null);
</script>

<SectionLayout
	{intel}
	listKey={`${kind} ${settled.current}`}
	bind:scroller
	{filters}
	{list}
	detail={intel.noted ? detail : null}
	empty="Pick a system to read its notes."
/>

{#snippet filters()}
	<div class="flex flex-wrap items-center gap-2">
		<Input
			bind:value={intel.notes.term}
			class="w-72"
			placeholder="System, alias, occupier, callout or notes"
			aria-label="Search our intel"
			data-testid="intel-term"
		/>
		<ToggleGroup.Root
			type="single"
			variant="outline"
			bind:value={() => kind, (value) => value && (intel.notes.kind = value)}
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
					intel.noted?.id === row.system.id && 'bg-accent hover:bg-accent',
				)}
				aria-pressed={intel.noted?.id === row.system.id}
				data-testid="intel-noted-system"
				onclick={() => (intel.noted = row.system)}
				onkeydown={(ev) => {
					if (ev.target !== ev.currentTarget || (ev.key !== 'Enter' && ev.key !== ' ')) return;
					ev.preventDefault();
					intel.noted = row.system;
				}}
			>
				<IntelRowMenu
					{map}
					system={row.system}
					class="px-2 py-1.5 grid grid-cols-[1rem_2rem_6rem_0.875rem_minmax(0,10rem)_minmax(0,1fr)_2.5rem] items-center gap-x-3"
				>
					<StatusIcon
						class="size-3.5"
						style="color: {statusColor(row.status)}"
						aria-label={row.status}
					/>
					<ClassBadge classId={row.system.wormhole_class_id} security={row.system.security} />
					{#if isWormholeClass(row.system.wormhole_class_id)}
						<Hint text="Open in wormhole systems">
							{#snippet child({ props })}
								<button
									type="button"
									class="max-w-full justify-self-start truncate text-foreground hover:underline"
									{...props}
									data-testid="intel-noted-name"
									onclick={(ev) => {
										ev.stopPropagation();
										intel.showSystem(row.system);
									}}
								>
									{row.system.name}
								</button>
							{/snippet}
						</Hint>
					{:else}
						<span class="truncate text-foreground">{row.system.name}</span>
					{/if}
					<StructureCount count={structures.count(row.system.id)} />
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
	{#if intel.noted}
		<PickedSystem {map} system={intel.noted} />
	{/if}
{/snippet}
