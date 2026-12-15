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
	import SovereigntyBadge from '$lib/components/SovereigntyBadge.svelte';
	import ThreatEntities from '$lib/components/ThreatEntities.svelte';
	import { Button } from '$lib/components/ui/button';
	import { timeAgo } from '$lib/format';
	import { effectTextColor, isWormholeClass } from '$lib/map/classes';
	import { formatKt } from '$lib/map/mass';
	import { STATUS_ICONS, statusColor, statusLabel } from '$lib/map/status';
	import { solarSystemId } from '$lib/map/system';
	import { renderMarkdown } from '$lib/markdown';
	import { tickingMs } from '$lib/now.svelte';
	import type { MapState } from '../../state/map-state.svelte';

	let { map, system }: { map: MapState; system: SystemSearchResult } = $props();

	const wormhole = $derived(isWormholeClass(system.wormhole_class_id));
	const placed = $derived(map.systems.all.some((s) => solarSystemId(s) === system.id));

	const modifiers = createQuery(() => ({
		...q.effectModifiers(system.effect_name ?? '', system.wormhole_class_id ?? 0),
		enabled: system.effect_name !== null && system.wormhole_class_id !== null,
	}));
	const threat = createQuery(() => ({ ...q.threatAnalysis(system.id), enabled: wormhole }));
	const known = createQuery(() => ({
		...q.systemsIntel(map.mapId, [system.id]),
		enabled: map.canWrite,
	}));
	const intel = $derived(known.data?.[0] ?? null);

	const clock = tickingMs(30_000);
	const now = $derived(new Date(clock.current));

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
			<h2 class="truncate font-heading text-base font-semibold text-foreground">{system.name}</h2>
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

	{#if intel}
		{@const StatusIcon = STATUS_ICONS[intel.status]}
		<section class="flex flex-col gap-2" data-testid="intel-known">
			{@render heading('Our intel')}
			{#if intel.status !== 'unknown'}
				<p class="flex items-center gap-1.5" style:color={statusColor(intel.status)}>
					<StatusIcon class="size-3.5" />
					{statusLabel(intel.status)}
				</p>
			{/if}
			{#if intel.occupying_group}
				<p>
					<span class="text-muted-foreground">Occupied by</span>
					{intel.occupying_group}
				</p>
			{/if}
			{#if intel.callout}
				<p>
					{intel.callout.text}
					<span class="text-muted-foreground">
						{intel.callout.set_by ?? ''}
						{timeAgo(intel.callout.set_at, now)}
					</span>
				</p>
			{/if}
			{#if intel.notes}
				<!-- Anyone with write access to the map writes these, so they are sanitized before
				     they reach `{@html}`. -->
				<div
					class="prose prose-sm dark:prose-invert max-w-none text-xs break-words"
					data-testid="intel-notes"
				>
					{@html renderMarkdown(intel.notes, { breaks: true })}
				</div>
				{#if intel.notes_edited}
					<p class="text-[10px] text-muted-foreground">
						{intel.notes_edited.by ?? 'Edited'}
						{timeAgo(intel.notes_edited.at, now)}
					</p>
				{/if}
			{/if}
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
