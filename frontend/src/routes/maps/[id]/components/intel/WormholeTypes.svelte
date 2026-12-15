<script lang="ts">
	// Every wormhole type: where it spawns, where it leads, what fits through and for how
	// long. A hundred rows, so the filtering and sorting happen here.
	import { createQuery } from '@tanstack/svelte-query';

	import { q } from '$lib/api/queries';
	import type { WormholeTypeInfo } from '$lib/api/types/WormholeTypeInfo';
	import ClassBadge from '$lib/components/ClassBadge.svelte';
	import SortHeader from '$lib/components/SortHeader.svelte';
	import { Button } from '$lib/components/ui/button';
	import { Input } from '$lib/components/ui/input';
	import * as Select from '$lib/components/ui/select';
	import { Toggle } from '$lib/components/ui/toggle';
	import { classMeta } from '$lib/map/classes';
	import { SIZE_OPTIONS } from '$lib/map/connection-status';
	import { formatKt, jumpMassLetter } from '$lib/map/mass';
	import { matchesType, TYPE_COLUMNS, TYPE_ORDER } from '$lib/map/wormhole-space';
	import { sortedBy, sortState } from '$lib/sort-state.svelte';
	import { cn } from '$lib/utils';
	import type { MapState } from '../../state/map-state.svelte';
	import SectionLayout from './SectionLayout.svelte';

	let { map }: { map: MapState } = $props();

	const intel = $derived(map.intel);
	const filter = $derived(intel.types);
	const typesQuery = createQuery(() => q.wormholeTypes());
	const types = $derived(typesQuery.data ?? []);
	const sort = sortState('intel-types-sort', TYPE_COLUMNS, { column: 'code', direction: 'asc' });
	const rows = $derived(
		sortedBy(
			types.filter((t) => matchesType(t, filter)),
			sort.current,
			TYPE_ORDER,
			TYPE_ORDER.code,
		),
	);
	const picked = $derived(types.find((t) => t.code === intel.code) ?? null);

	// Opened on a type from elsewhere, the row may be anywhere in the list.
	function reveal(node: HTMLElement) {
		if (node.ariaPressed === 'true') node.scrollIntoView({ block: 'nearest' });
	}

	const byWeight = (a: number, b: number) =>
		classMeta(a, null).sortWeight - classMeta(b, null).sortWeight;
	const sources = $derived([...new Set(types.flatMap((t) => t.source_classes))].sort(byWeight));
	const destinations = $derived(
		// Above 100 are groups of classes, found under each class in them.
		[...new Set(types.flatMap((t) => t.dest_class ?? []))].filter((c) => c < 100).sort(byWeight),
	);

	const GRID =
		'grid grid-cols-[4rem_minmax(0,1fr)_3rem_6rem_6rem_4rem_4.5rem] items-center gap-x-4';
	const kt = (kg: number | null) => (kg === null ? '—' : `${formatKt(kg)} kt`);
</script>

<SectionLayout
	{intel}
	{filters}
	{list}
	detail={picked ? detail : null}
	empty="Pick a wormhole to see its limits and which systems have it as a static."
/>

{#snippet classSelect(
	label: string,
	testid: string,
	classes: number[],
	value: number | null,
	onpick: (value: number | null) => void,
)}
	<Select.Root
		type="single"
		bind:value={() => (value === null ? '' : String(value)), (v) => onpick(v ? Number(v) : null)}
	>
		<Select.Trigger class="w-36" aria-label={label} data-testid={testid}>
			<span>
				{label}
				{#if value === null}anything{:else}<ClassBadge classId={value} security={null} />{/if}
			</span>
		</Select.Trigger>
		<Select.Content>
			<Select.Item value="" label="Anything">Anything</Select.Item>
			{#each classes as id (id)}
				<Select.Item value={String(id)} label={classMeta(id, null).short}>
					<ClassBadge classId={id} security={null} />
				</Select.Item>
			{/each}
		</Select.Content>
	</Select.Root>
{/snippet}

{#snippet filters()}
	<div class="flex flex-wrap items-center gap-2">
		<Input
			bind:value={intel.types.term}
			class="w-40 uppercase placeholder:normal-case"
			placeholder="Code, e.g. H296"
			aria-label="Wormhole code"
			data-testid="intel-type-term"
		/>
		{@render classSelect('Found in', 'intel-type-from', sources, filter.from, (v) => {
			intel.types.from = v;
		})}
		{@render classSelect('Leads to', 'intel-type-to', destinations, filter.to, (v) => {
			intel.types.to = v;
		})}
		<div class="flex items-center gap-1" role="group" aria-label="Ship size">
			{#each SIZE_OPTIONS as size (size.value)}
				<Toggle
					variant="outline"
					pressed={filter.size === size.value}
					onPressedChange={(on) => (intel.types.size = on ? size.value : null)}
					aria-label={size.label}
					data-testid="intel-type-size-{size.value}"
				>
					{size.letter}
				</Toggle>
			{/each}
		</div>
		<span class="ml-auto text-muted-foreground tabular-nums">
			{rows.length}
			{rows.length === 1 ? 'type' : 'types'}
		</span>
	</div>
{/snippet}

{#snippet list()}
	<div
		class={cn(
			GRID,
			'sticky top-0 z-10 border-b border-border/50 bg-popover px-4 py-2 text-[10px] font-medium tracking-wider text-muted-foreground uppercase [&_button]:uppercase',
		)}
	>
		<SortHeader column="code" sort={sort.current} onsort={sort.toggle}>Code</SortHeader>
		<span>Found in</span>
		<SortHeader column="to" sort={sort.current} onsort={sort.toggle}>To</SortHeader>
		{@render number('jump', 'Jump')}
		{@render number('total', 'Total')}
		{@render number('life', 'Life')}
		{@render number('statics', 'Static in')}
	</div>
	<div class="flex flex-col p-2" data-testid="intel-types">
		{#each rows as type (type.code)}
			<button
				type="button"
				class={cn(
					GRID,
					'rounded-sm px-2 py-1.5 text-left hover:bg-muted/50',
					intel.code === type.code && 'bg-accent hover:bg-accent',
				)}
				aria-pressed={intel.code === type.code}
				data-testid="intel-type"
				onclick={() => (intel.code = type.code)}
				{@attach reveal}
			>
				<span class="font-mono text-foreground">{type.code}</span>
				{@render spawns(type)}
				<ClassBadge classId={type.dest_class} security={null} />
				<span class="text-right tabular-nums">{kt(type.max_jump_mass)}</span>
				<span class="text-right tabular-nums">{kt(type.total_mass)}</span>
				<span class="text-right tabular-nums">
					{type.lifetime_hours === null ? '—' : `${type.lifetime_hours}h`}
				</span>
				<span class="text-right text-muted-foreground tabular-nums">
					{type.static_systems || ''}
				</span>
			</button>
		{:else}
			<p class="p-4 text-center text-muted-foreground">
				{#if typesQuery.isPending}
					Loading…
				{:else if typesQuery.isError}
					Could not load the wormhole types
				{:else}
					No wormhole is like that
				{/if}
			</p>
		{/each}
	</div>
{/snippet}

{#snippet number(column: (typeof TYPE_COLUMNS)[number], label: string)}
	<SortHeader
		{column}
		sort={sort.current}
		onsort={sort.toggle}
		class="justify-end"
		testid="intel-type-sort-{column}"
	>
		{label}
	</SortHeader>
{/snippet}

{#snippet spawns(type: WormholeTypeInfo)}
	<span class="flex flex-wrap gap-x-1.5">
		{#each type.source_classes as id (id)}
			<ClassBadge classId={id} security={null} />
		{:else}
			<span class="text-muted-foreground">—</span>
		{/each}
	</span>
{/snippet}

{#snippet fact(label: string, value: string)}
	<div class="flex justify-between gap-4">
		<span class="text-muted-foreground">{label}</span>
		<span class="tabular-nums">{value}</span>
	</div>
{/snippet}

{#snippet detail()}
	{#if picked}
		<div class="flex flex-col gap-4" data-testid="intel-type-detail">
			<h2 class="flex items-baseline gap-2 font-mono text-base font-semibold text-foreground">
				{picked.code}
				<span class="text-muted-foreground">→</span>
				<ClassBadge classId={picked.dest_class} security={null} />
			</h2>
			{#if picked.code === 'K162'}
				<p class="text-muted-foreground">
					The far end of every other wormhole. What fits through and for how long is up to the type
					on the other side.
				</p>
			{:else}
				<div class="flex flex-col gap-1.5">
					<div class="flex justify-between gap-4">
						<span class="text-muted-foreground">Found in</span>
						{@render spawns(picked)}
					</div>
					{@render fact('Ship size', jumpMassLetter(picked.max_jump_mass))}
					{@render fact('Mass per jump', kt(picked.max_jump_mass))}
					{@render fact('Total mass', kt(picked.total_mass))}
					{#if picked.mass_regen}
						{@render fact('Mass regained', kt(picked.mass_regen))}
					{/if}
					{@render fact(
						'Lifetime',
						picked.lifetime_hours === null ? '—' : `${picked.lifetime_hours}h`,
					)}
					{@render fact(
						'Signature strength',
						picked.signature_strength === null ? 'unknown' : `${picked.signature_strength}%`,
					)}
				</div>
				{#if picked.static_systems > 0}
					<Button
						variant="outline"
						size="sm"
						class="self-start"
						data-testid="intel-type-systems"
						onclick={() => intel.showSystemsWith(picked.code)}
					>
						Static in {picked.static_systems.toLocaleString('en-US')}
						{picked.static_systems === 1 ? 'system' : 'systems'}
					</Button>
				{:else}
					<p class="text-muted-foreground">Never a static; it only wanders.</p>
				{/if}
			{/if}
		</div>
	{/if}
{/snippet}
