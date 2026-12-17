<script lang="ts">
	// Everything known about the system picked in an intel list: what it is, what this map has
	// written down about it, and who the killmails say is active there.
	import CrosshairIcon from '@lucide/svelte/icons/crosshair';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import { createQuery } from '@tanstack/svelte-query';

	import { q } from '$lib/api/queries';
	import type { SystemSearchResult } from '$lib/api/types/SystemSearchResult';
	import ClassBadge from '$lib/components/ClassBadge.svelte';
	import EffectModifiers from '$lib/components/EffectModifiers.svelte';
	import Hint from '$lib/components/Hint.svelte';
	import SovereigntyBadge from '$lib/components/SovereigntyBadge.svelte';
	import SystemLayout from '$lib/components/SystemLayout.svelte';
	import ThreatEntities from '$lib/components/ThreatEntities.svelte';
	import { Button } from '$lib/components/ui/button';
	import { effectTextColor, isWormholeClass } from '$lib/map/classes';
	import { formatKt } from '$lib/map/mass';
	import { solarSystemId } from '$lib/map/system';
	import type { MapState } from '../../state/map-state.svelte';
	import { systemStructures } from '../../state/system-structures.svelte';
	import KnownIntel from './KnownIntel.svelte';
	import StructuresHere from './StructuresHere.svelte';

	let { map, system }: { map: MapState; system: SystemSearchResult } = $props();

	const wormhole = $derived(isWormholeClass(system.wormhole_class_id));
	const placed = $derived(map.systems.all.some((s) => solarSystemId(s) === system.id));

	const modifiers = createQuery(() => ({
		...q.effectModifiers(system.effect_name ?? '', system.wormhole_class_id ?? 0),
		enabled: system.effect_name !== null && system.wormhole_class_id !== null,
	}));
	const threat = createQuery(() => ({ ...q.threatAnalysis(system.id), enabled: wormhole }));
	const layout = createQuery(() => q.systemLayout(system.id));
	const known = createQuery(() => ({
		...q.systemsIntel(map.mapId, [system.id]),
		enabled: map.canWrite,
	}));

	// svelte-ignore state_referenced_locally -- the map instance is stable for this mount.
	const structures = systemStructures(map);
	const here = $derived(structures.in(system.id));

	/** Turn the panels to the system, and get out of the way of them. */
	function show() {
		map.showSystem(system.id);
		map.intel.open = false;
	}
</script>

{#snippet heading(text: string)}
	<h3 class="text-[10px] font-medium tracking-wider text-muted-foreground uppercase">{text}</h3>
{/snippet}

<div class="flex flex-col gap-5" data-testid="intel-system-detail">
	<header class="flex flex-col gap-2">
		<div class="flex items-baseline gap-2">
			<ClassBadge classId={system.wormhole_class_id} security={system.security} class="text-sm" />
			<h2 class="truncate font-heading text-base font-semibold text-foreground">
				<!-- Plain while something is being written, which leaving would drop. -->
				{#if wormhole && map.intel.section === 'intel' && !map.intel.editing}
					<Hint text="Open in wormhole systems">
						{#snippet child({ props })}
							<button
								type="button"
								class="hover:underline"
								{...props}
								data-testid="intel-detail-name"
								onclick={() => map.intel.showSystem(system)}
							>
								{system.name}
							</button>
						{/snippet}
					</Hint>
				{:else}
					{system.name}
				{/if}
			</h2>
			{#if system.sovereignty}
				<span class="ml-auto self-center">
					<SovereigntyBadge sovereignty={system.sovereignty} />
				</span>
			{/if}
		</div>
		<p class="text-muted-foreground">{system.region}</p>
		<div class="flex gap-2">
			<Button variant="outline" size="sm" onclick={show} data-testid="intel-show">
				<CrosshairIcon />
				{placed ? 'Show on the map' : 'Open in the panels'}
			</Button>
			{#if map.canWrite && !placed}
				<Button
					variant="outline"
					size="sm"
					onclick={() => map.systems.add(system.id)}
					data-testid="intel-add"
				>
					<PlusIcon />
					Add to map
				</Button>
			{/if}
		</div>
	</header>

	{#if map.canWrite}
		<section class="flex flex-col gap-2">
			{@render heading('Our intel')}
			<!-- Not before it is read: an editor opened on nothing would save over something. -->
			{#if known.isSuccess}
				{#key system.id}
					<KnownIntel
						{map}
						solarSystemId={system.id}
						intel={known.data[0] ?? null}
						reading={known.isFetching}
					/>
				{/key}
			{:else}
				<!-- As high as the fields with nothing in them. -->
				<p class="min-h-44 text-muted-foreground">
					{known.isError ? 'Could not load the intel' : 'Loading…'}
				</p>
			{/if}
		</section>
	{/if}

	{#if here.length > 0}
		<section class="flex flex-col gap-1.5" data-testid="intel-detail-structures">
			{@render heading('Structures')}
			<StructuresHere {map} rows={here} />
		</section>
	{/if}

	{#if system.statics.length > 0}
		<section class="flex flex-col gap-1.5">
			{@render heading('Statics')}
			{#each system.statics as st (st.code)}
				<button
					type="button"
					class="flex items-center gap-2 rounded-sm text-left hover:underline"
					data-testid="intel-detail-static"
					onclick={() => map.intel.showType(st.code)}
				>
					<span class="font-mono">{st.code}</span>
					<ClassBadge classId={st.dest_class} security={null} />
					<span class="ml-auto text-muted-foreground tabular-nums">
						{st.total_mass === null ? '—' : `${formatKt(st.total_mass)} kt`}
						· {st.lifetime_hours === null ? '—' : `${st.lifetime_hours}h`}
					</span>
				</button>
			{/each}
		</section>
	{/if}

	{#if layout.data && layout.data.planets.length > 0}
		<section class="flex flex-col gap-1.5">
			{@render heading('Layout')}
			<SystemLayout layout={layout.data} />
		</section>
	{:else if layout.isPending}
		<section class="flex flex-col gap-1.5">
			{@render heading('Layout')}
			<p class="text-muted-foreground">Loading…</p>
			<div class="aspect-square rounded-sm border border-border bg-muted/30"></div>
		</section>
	{/if}

	{#if wormhole}
		<section class="flex flex-col gap-1.5">
			{@render heading('Active here')}
			{#if threat.data && threat.data.entities.length > 0}
				<ThreatEntities
					entities={threat.data.entities}
					solarSystemId={system.id}
					systemName={system.name}
				/>
			{:else}
				<p class="text-muted-foreground">
					{threat.isPending ? 'Loading…' : 'Nobody who kills there regularly.'}
				</p>
			{/if}
		</section>
	{/if}

	{#if system.effect_name}
		<section class="flex flex-col gap-1.5">
			{@render heading('Effect')}
			<p class={effectTextColor(system.effect_name)}>{system.effect_name}</p>
			<EffectModifiers modifiers={modifiers.data ?? []} loading={modifiers.isPending} />
		</section>
	{/if}
</div>
