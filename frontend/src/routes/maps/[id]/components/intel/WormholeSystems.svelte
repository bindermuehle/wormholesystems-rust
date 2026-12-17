<script lang="ts">
	// Wormhole systems by what they are. The server filters: there are some 2,600 of them and
	// only the pages scrolled to are ever here.
	import EarthIcon from '@lucide/svelte/icons/earth';
	import MoonIcon from '@lucide/svelte/icons/moon';
	import XIcon from '@lucide/svelte/icons/x';
	import { createInfiniteQuery, keepPreviousData } from '@tanstack/svelte-query';

	import { q } from '$lib/api/queries';
	import ClassBadge from '$lib/components/ClassBadge.svelte';
	import Hint from '$lib/components/Hint.svelte';
	import LoadMore from '$lib/components/LoadMore.svelte';
	import { Button } from '$lib/components/ui/button';
	import { Input } from '$lib/components/ui/input';
	import * as Select from '$lib/components/ui/select';
	import { Toggle } from '$lib/components/ui/toggle';
	import { debounced } from '$lib/debounced.svelte';
	import {
		EFFECTS,
		emptyFilter,
		STATIC_CLASSES,
		SYSTEM_CLASSES,
		systemQuery,
		toggled,
	} from '$lib/map/wormhole-space';
	import { cn } from '$lib/utils';
	import { SYSTEM_LIST_INTEL, SYSTEM_LIST_LAYOUT, SYSTEM_ROW } from '../pickers/columns';
	import type { MapState } from '../../state/map-state.svelte';
	import { systemStructures } from '../../state/system-structures.svelte';
	import PickedSystem from './PickedSystem.svelte';
	import SectionLayout from './SectionLayout.svelte';
	import WormholeSystemRows from './WormholeSystemRows.svelte';

	let { map }: { map: MapState } = $props();

	const intel = $derived(map.intel);
	const filter = $derived(intel.systems);
	const term = debounced(() => intel.systems.term, 150);
	const query = $derived.by(() => {
		const asked = systemQuery({ ...filter, term: term.current });
		// The map only matters to a search, which then finds its aliases and occupiers too.
		return asked.q !== undefined && map.canWrite ? { ...asked, map_id: map.mapId } : asked;
	});
	const filtering = $derived(Object.keys(systemQuery(filter)).length > 0);

	const results = createInfiniteQuery(() => ({
		...q.wormholeSystems(query),
		placeholderData: keepPreviousData,
	}));
	const pages = $derived(results.data?.pages ?? []);
	const total = $derived(pages.at(-1)?.total ?? null);

	// svelte-ignore state_referenced_locally -- the map instance is stable for this mount.
	const structures = systemStructures(map);
	let scroller = $state<HTMLElement | null>(null);

	/** Statics asked for by code, which have no button of their own. */
	const codes = $derived(filter.statics.filter((s) => !/^\d+$/.test(s)));
	const THREATS = { '': 'Any threat', high: 'High or worse', critical: 'Critical' } as const;
	const effectLabel = $derived(
		filter.effect === '' ? 'Any effect' : filter.effect === 'none' ? 'No effect' : filter.effect,
	);
</script>

<SectionLayout
	{intel}
	listKey={query}
	bind:scroller
	{filters}
	{list}
	detail={intel.system ? detail : null}
	empty="Pick a system to see its statics, effect, who is active there and what you know about it."
/>

{#snippet filters()}
	<div class="flex flex-wrap items-center gap-2">
		<Input
			bind:value={intel.systems.term}
			class="w-52"
			placeholder={map.canWrite ? 'System, alias or occupier' : 'System, e.g. J122515'}
			aria-label="Search wormhole systems"
			data-testid="intel-system-term"
		/>
		<Select.Root type="single" bind:value={intel.systems.effect}>
			<Select.Trigger class="w-40" aria-label="Effect" data-testid="intel-effect">
				{effectLabel}
			</Select.Trigger>
			<Select.Content>
				<Select.Item value="" label="Any effect">Any effect</Select.Item>
				<Select.Item value="none" label="No effect">No effect</Select.Item>
				{#each EFFECTS as effect (effect)}
					<Select.Item value={effect} label={effect}>{effect}</Select.Item>
				{/each}
			</Select.Content>
		</Select.Root>
		<Select.Root type="single" bind:value={intel.systems.threat}>
			<Select.Trigger class="w-32" aria-label="Threat" data-testid="intel-threat">
				{THREATS[filter.threat]}
			</Select.Trigger>
			<Select.Content>
				{#each Object.entries(THREATS) as [value, label] (value)}
					<Select.Item {value} {label}>{label}</Select.Item>
				{/each}
			</Select.Content>
		</Select.Root>
		<Toggle variant="outline" bind:pressed={intel.systems.shattered} data-testid="intel-shattered">
			Shattered
		</Toggle>
		<span class="ml-auto text-muted-foreground tabular-nums" data-testid="intel-total">
			{#if total !== null}{total.toLocaleString('en-US')} {total === 1 ? 'system' : 'systems'}{/if}
		</span>
		{#if filtering}
			<Button
				variant="ghost"
				size="sm"
				data-testid="intel-reset"
				onclick={() => (intel.systems = emptyFilter())}
			>
				Reset
			</Button>
		{/if}
	</div>
	<div class="flex flex-wrap items-center gap-x-5 gap-y-2">
		<div class="flex items-center gap-1" role="group" aria-label="Class">
			<span class="mr-1 text-muted-foreground">Class</span>
			{#each SYSTEM_CLASSES as { label, title } (label)}
				<Hint text={title}>
					{#snippet child({ props })}
						<Toggle
							{...props}
							variant="outline"
							size="sm"
							pressed={filter.classes.includes(label)}
							onPressedChange={() => (intel.systems.classes = toggled(filter.classes, label))}
							data-testid="intel-class-{label}"
						>
							{label}
						</Toggle>
					{/snippet}
				</Hint>
			{/each}
		</div>
		<div class="flex items-center gap-1" role="group" aria-label="Statics">
			<Hint text="A system has to have every static you pick">
				{#snippet child({ props })}
					<span class="mr-1 text-muted-foreground" {...props}>Statics to</span>
				{/snippet}
			</Hint>
			{#each STATIC_CLASSES as id (id)}
				{@const value = String(id)}
				<Toggle
					variant="outline"
					size="sm"
					pressed={filter.statics.includes(value)}
					onPressedChange={() => (intel.systems.statics = toggled(filter.statics, value))}
					data-testid="intel-static-{id}"
				>
					<ClassBadge classId={id} security={null} />
				</Toggle>
			{/each}
			{#each codes as code (code)}
				<Toggle
					variant="outline"
					size="sm"
					class="font-mono"
					pressed
					onPressedChange={() => (intel.systems.statics = toggled(filter.statics, code))}
					aria-label="Stop asking for {code}"
					data-testid="intel-static-code"
				>
					{code}
					<XIcon />
				</Toggle>
			{/each}
		</div>
	</div>
{/snippet}

{#snippet list()}
	<div
		class={cn(map.canWrite ? SYSTEM_LIST_INTEL : SYSTEM_LIST_LAYOUT, 'px-2 pb-2')}
		data-testid="intel-systems"
	>
		<div
			class={cn(
				SYSTEM_ROW,
				'sticky top-0 z-10 gap-x-4 bg-popover px-2 py-2 text-[10px] text-muted-foreground',
			)}
		>
			<span></span>
			<span>System</span>
			<span>Region</span>
			<span class="text-right">Statics</span>
			{@render symbol('Planets', EarthIcon)}
			{@render symbol('Moons', MoonIcon)}
			<Hint text="Diameter: from one side of the outermost orbit to the other">
				{#snippet child({ props })}
					<span class="text-right" {...props}>AU</span>
				{/snippet}
			</Hint>
			{#if map.canWrite}
				<span></span>
				<span>Our intel</span>
			{/if}
			<span class="w-4"></span>
		</div>
		{#each pages as page, i (i)}
			<WormholeSystemRows {map} rows={page.systems} {structures} />
		{/each}
		{#if total === null || total === 0}
			<p class="col-span-full p-4 text-center text-muted-foreground">
				{#if results.isPending}
					Loading…
				{:else if results.isError}
					Could not load the systems
				{:else}
					No system is like that
				{/if}
			</p>
		{/if}
		<LoadMore query={results} root={scroller} class="col-span-full" />
	</div>
{/snippet}

{#snippet symbol(label: string, Icon: typeof MoonIcon)}
	<Hint text={label} label>
		{#snippet child({ props })}
			<span class="flex justify-end" {...props}><Icon class="size-3" /></span>
		{/snippet}
	</Hint>
{/snippet}

{#snippet detail()}
	{#if intel.system}
		<PickedSystem {map} system={intel.system} />
	{/if}
{/snippet}
