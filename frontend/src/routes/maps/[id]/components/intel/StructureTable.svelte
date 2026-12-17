<script lang="ts">
	// The structures of one list, a line each, with the columns that list has something for.
	import CheckIcon from '@lucide/svelte/icons/check';
	import type { Snippet } from 'svelte';

	import ClassBadge from '$lib/components/ClassBadge.svelte';
	import EveImage from '$lib/components/EveImage.svelte';
	import FriendlyMark from '$lib/components/FriendlyMark.svelte';
	import Hint from '$lib/components/Hint.svelte';
	import LoadMore from '$lib/components/LoadMore.svelte';
	import SortHeader from '$lib/components/SortHeader.svelte';
	import { timeAgoShort } from '$lib/format';
	import {
		shortName,
		sourceLabels,
		STRUCTURE_COLUMNS,
		STRUCTURE_ORDER,
		TONE_CLASS,
		VIEW_COLUMNS,
		type StructureColumn,
		type StructureRow,
	} from '$lib/map/structure-intel';
	import { sortedBy, sortState } from '$lib/sort-state.svelte';
	import { cn } from '$lib/utils';
	import type { MapState } from '../../state/map-state.svelte';
	import IntelRowMenu from './IntelRowMenu.svelte';

	let {
		map,
		view,
		rows,
		isPicked,
		onpick,
		now,
		scroller,
		empty,
	}: {
		map: MapState;
		view: keyof typeof VIEW_COLUMNS;
		rows: StructureRow[];
		isPicked: (pick: StructureRow['pick']) => boolean;
		onpick: (pick: StructureRow['pick']) => void;
		now: Date;
		/** The element the table scrolls in. */
		scroller: HTMLElement | null;
		/** Shown when there are no rows. */
		empty: Snippet;
	} = $props();

	const COLUMNS: Record<StructureColumn, { label: string; width: string; hint?: string }> = {
		name: { label: 'Name', width: 'minmax(0,1.6fr)' },
		type: { label: 'Type', width: '6.5rem' },
		class: { label: 'Class', width: '3rem' },
		system: { label: 'System', width: '5rem' },
		region: { label: 'Region', width: '7rem' },
		owner: { label: 'Owner', width: 'minmax(0,1fr)' },
		status: { label: 'Status', width: '5.5rem' },
		seen: { label: 'Seen', width: '2.75rem', hint: 'When the status was last confirmed' },
		source: {
			label: 'Source',
			width: '6.5rem',
			hint: 'Where this map knows it from. Point at one to see how that works.',
		},
		characters: { label: 'Items of', width: '6.5rem' },
		map: { label: 'Added', width: '3.75rem', hint: 'Already on this map' },
	};

	const columns = $derived<readonly StructureColumn[]>(VIEW_COLUMNS[view]);
	const template = $derived(columns.map((column) => COLUMNS[column].width).join(' '));
	const sort = sortState('intel-structures-sort', STRUCTURE_COLUMNS, {
		column: 'name',
		direction: 'asc',
	});
	// Another list may not have the column this one was sorted by.
	const by = $derived(
		columns.includes(sort.current.column)
			? sort.current
			: { column: 'name' as const, direction: 'asc' as const },
	);
	const sorted = $derived(sortedBy(rows, by, STRUCTURE_ORDER, STRUCTURE_ORDER.name));

	// Every row brings a menu and hints, so the hundreds of public ones are drawn as they are
	// scrolled to.
	const PAGE = 100;
	let shown = $state(PAGE);
	const pages = $derived({
		hasNextPage: shown < sorted.length,
		isFetching: false,
		isFetchingNextPage: false,
		isFetchNextPageError: false,
		fetchNextPage: async () => void (shown += PAGE),
	});

	const ROW = 'grid items-center gap-x-2.5 px-2 py-1';
</script>

{#if rows.length > 0}
	<div
		class={cn(
			ROW,
			'sticky top-0 z-10 border-b border-border/50 bg-popover px-4 py-2 text-[10px] font-medium tracking-wider text-muted-foreground uppercase [&_button]:uppercase',
		)}
		style:grid-template-columns={template}
		data-testid="structures-columns"
	>
		{#each columns as column (column)}
			{@const { label, hint } = COLUMNS[column]}
			<Hint text={hint} focusable={false}>
				{#snippet child({ props })}
					<span class={cn('flex', column === 'seen' && 'justify-end')} {...props}>
						<SortHeader {column} sort={by} onsort={sort.toggle} testid="structures-sort-{column}">
							{label}
						</SortHeader>
					</span>
				{/snippet}
			</Hint>
		{/each}
	</div>
{/if}
<div class="flex flex-col p-2" data-testid="structures-list">
	{#each sorted.slice(0, shown) as row (`${row.pick.kind}${row.pick.id}`)}
		{@const picked = isPicked(row.pick)}
		<button
			type="button"
			class={cn('rounded-sm text-left hover:bg-muted/50', picked && 'bg-accent hover:bg-accent')}
			aria-pressed={picked}
			data-testid="structures-row"
			onclick={() => onpick(row.pick)}
		>
			{#if row.system}
				<IntelRowMenu {map} system={row.system}>{@render line(row)}</IntelRowMenu>
			{:else}
				{@render line(row)}
			{/if}
		</button>
	{:else}
		<p class="p-4 text-center text-muted-foreground">{@render empty()}</p>
	{/each}
	<LoadMore query={pages} root={scroller} />
</div>

{#snippet line(row: StructureRow)}
	<div class={ROW} style:grid-template-columns={template}>
		{#each columns as column (column)}
			{@render cell(row, column)}
		{/each}
	</div>
{/snippet}

{#snippet cell(row: StructureRow, column: StructureColumn)}
	{#if column === 'name'}
		{#if row.name}
			{@const short = shortName(row.name, row.system?.name)}
			<Hint text={row.name} clippedOnly focusable={false}>
				{#snippet child({ props })}
					<span class="truncate text-foreground" {...props}>
						{short}
					</span>
				{/snippet}
			</Hint>
		{:else}
			<Hint text="Paste its link from EVE to name it" focusable={false}>
				{#snippet child({ props })}
					<span class="truncate text-muted-foreground/70" {...props}> Unnamed </span>
				{/snippet}
			</Hint>
		{/if}
	{:else if column === 'type'}
		<span class="flex min-w-0 items-center gap-1.5 text-muted-foreground">
			<!-- A box of its own: an image that fails to load collapses. -->
			<span class="flex size-5 shrink-0">
				{#if row.typeId}<EveImage kind="type" id={row.typeId} class="size-5 rounded" />{/if}
			</span>
			<Hint text={row.typeName} clippedOnly focusable={false}>
				{#snippet child({ props })}
					<span class="truncate" {...props}>{row.typeName ?? ''}</span>
				{/snippet}
			</Hint>
		</span>
	{:else if column === 'class'}
		<span>
			{#if row.system}
				<ClassBadge classId={row.system.wormhole_class_id} security={row.system.security} />
			{/if}
		</span>
	{:else if column === 'system'}
		{#if row.system}
			<span class="truncate text-foreground">{row.system.name}</span>
		{:else}
			<span class="text-muted-foreground/70">Unknown</span>
		{/if}
	{:else if column === 'region'}
		<span class="truncate text-muted-foreground">{row.system?.region ?? ''}</span>
	{:else if column === 'owner'}
		<span class="flex min-w-0 items-center gap-1.5 text-muted-foreground">
			{#if row.friendly}<FriendlyMark />{/if}
			<Hint text={row.owner} clippedOnly focusable={false}>
				{#snippet child({ props })}
					<span class="truncate" {...props}>{row.owner ?? ''}</span>
				{/snippet}
			</Hint>
		</span>
	{:else if column === 'status'}
		<Hint text={row.status.why} focusable={false}>
			{#snippet child({ props })}
				<span
					class={cn('truncate', TONE_CLASS[row.status.tone])}
					{...props}
					data-testid="structures-status"
				>
					{row.status.label}
				</span>
			{/snippet}
		</Hint>
	{:else if column === 'seen'}
		<span class="text-right font-mono text-[10px] text-muted-foreground tabular-nums">
			{row.status.at ? timeAgoShort(row.status.at, now) : ''}
		</span>
	{:else if column === 'source'}
		<Hint text={row.sources.map((source) => source.says).join(' ')} focusable={false}>
			{#snippet child({ props })}
				<span class="truncate text-muted-foreground" data-testid="structures-source" {...props}>
					{sourceLabels(row)}
				</span>
			{/snippet}
		</Hint>
	{:else if column === 'characters'}
		<Hint text={row.characters} clippedOnly focusable={false}>
			{#snippet child({ props })}
				<span class="truncate text-muted-foreground" {...props}>{row.characters}</span>
			{/snippet}
		</Hint>
	{:else}
		<span class="flex text-muted-foreground">
			{#if row.onMap}<CheckIcon class="size-3.5" aria-label="On this map" />{/if}
		</span>
	{/if}
{/snippet}
