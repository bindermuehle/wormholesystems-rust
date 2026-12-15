<script lang="ts">
	// A solar system from above: the star, the planets on their orbits, and each planet's
	// distance, size and moons in the list under it. Pointing at one finds it in the other.
	import MoonIcon from '@lucide/svelte/icons/moon';
	import * as v from 'valibot';

	import type { SystemLayout } from '$lib/api/types/SystemLayout';
	import Hint from '$lib/components/Hint.svelte';
	import { Toggle } from '$lib/components/ui/toggle';
	import {
		drawnAt,
		drawnOrbit,
		drawnSize,
		numeral,
		orbit,
		outerOrbit,
		planetColor,
		starColor,
	} from '$lib/map/system-layout';
	import { readStored, writeStored } from '$lib/storage';
	import { cn } from '$lib/utils';

	let { layout }: { layout: SystemLayout } = $props();

	// The picture's own units; the planets on the edge need room for themselves.
	const SIZE = 280;
	const MID = SIZE / 2;
	const REACH = MID - 12;

	// Remembered, as somebody who wants true distances wants them for the next system too.
	const SCALE_KEY = 'system-layout-to-scale';
	let toScale = $state(readStored(SCALE_KEY, v.boolean(), false));
	let pointed = $state<number | null>(null);

	const planets = $derived(layout.planets);
	const outer = $derived(outerOrbit(planets));
	const moons = $derived(planets.reduce((sum, planet) => sum + planet.moons, 0));
	const drawn = $derived(
		planets.map((planet) => {
			const at = drawnAt(planet, outer, toScale);
			return {
				planet,
				x: MID + at.x * REACH,
				y: MID + at.y * REACH,
				orbit: drawnOrbit(orbit(planet), outer, toScale) * REACH,
				size: drawnSize(planet.radius_km),
			};
		}),
	);

	const whole = new Intl.NumberFormat('en-US', { maximumFractionDigits: 0 });
	const au = (value: number) => (value < 10 ? value.toFixed(2) : value.toFixed(1));
	const count = (n: number, one: string) => `${n} ${n === 1 ? one : `${one}s`}`;
</script>

<div class="flex flex-col gap-2" data-testid="system-layout">
	<p class="text-muted-foreground" data-testid="layout-summary">
		{count(planets.length, 'planet')}, {count(moons, 'moon')}{layout.asteroid_belts > 0
			? `, ${count(layout.asteroid_belts, 'belt')}`
			: ''}. {au(outer * 2)} AU across{layout.star ? `, ${layout.star.spectral_class} star` : ''}.
	</p>

	<div class="relative rounded-sm border border-border/50 bg-muted/20">
		<!-- The list below says all of this in words. -->
		<svg viewBox="0 0 {SIZE} {SIZE}" class="block w-full" aria-hidden="true">
			{#each drawn as { planet, orbit } (planet.id)}
				<circle
					cx={MID}
					cy={MID}
					r={orbit}
					fill="none"
					class={cn(
						'transition-[r,stroke]',
						pointed === planet.id ? 'stroke-foreground/60' : 'stroke-foreground/10',
					)}
				/>
			{/each}
			<circle
				cx={MID}
				cy={MID}
				r={toScale ? 3 : 7}
				class={cn('fill-current', starColor(layout.star?.spectral_class ?? ''))}
			/>
			{#each drawn as { planet, x, y, size } (planet.id)}
				{@const on = pointed === planet.id}
				<g
					role="presentation"
					onpointerenter={() => (pointed = planet.id)}
					onpointerleave={() => (pointed = null)}
				>
					<circle
						cx={x}
						cy={y}
						r={size}
						class={cn(
							'fill-current stroke-background transition-[cx,cy]',
							planetColor(planet.kind),
							on && 'stroke-foreground',
						)}
					/>
					<!-- Small ones are hard to hit. -->
					<circle cx={x} cy={y} r={Math.max(size, 8)} fill="transparent" />
					{#if on}
						<!-- On the side that has room for it. -->
						<text
							x={x < MID ? x + size + 4 : x - size - 4}
							y={y + 3.5}
							text-anchor={x < MID ? 'start' : 'end'}
							class="pointer-events-none fill-foreground stroke-background stroke-3 text-[10px] font-medium [paint-order:stroke]"
						>
							{numeral(planet.index)}
						</text>
					{/if}
				</g>
			{/each}
		</svg>
		<Hint text="Off, near orbits are drawn further apart so they can be told from each other">
			{#snippet child({ props })}
				<Toggle
					{...props}
					variant="outline"
					size="sm"
					class="absolute right-1.5 bottom-1.5 bg-background"
					bind:pressed={
						() => toScale,
						(on) => {
							toScale = on;
							writeStored(SCALE_KEY, on);
						}
					}
					data-testid="layout-scale"
				>
					To scale
				</Toggle>
			{/snippet}
		</Hint>
	</div>

	<div
		class="grid grid-cols-[auto_minmax(0,1fr)_auto_auto_auto] gap-x-3 text-[11px] tabular-nums"
		role="table"
		aria-label="Planets"
	>
		<div
			class="col-span-full grid grid-cols-subgrid items-center px-1 pb-1 text-[10px] text-muted-foreground"
			role="row"
		>
			<span role="columnheader">#</span>
			<span role="columnheader">Planet</span>
			<span role="columnheader" class="text-right">AU</span>
			<span role="columnheader" class="text-right">Diameter</span>
			<span role="columnheader" class="flex justify-end" aria-label="Moons">
				<MoonIcon class="size-3" />
			</span>
		</div>
		{#each planets as planet (planet.id)}
			<div
				class={cn(
					'col-span-full grid grid-cols-subgrid items-center rounded-sm px-1 py-0.5',
					pointed === planet.id && 'bg-muted',
				)}
				role="row"
				tabindex="-1"
				data-testid="layout-planet"
				onpointerenter={() => (pointed = planet.id)}
				onpointerleave={() => (pointed = null)}
			>
				<span role="cell" class="text-muted-foreground">{numeral(planet.index)}</span>
				<span role="cell" class="flex min-w-0 items-center gap-1.5">
					<span class={cn('size-2 shrink-0 rounded-full bg-current', planetColor(planet.kind))}
					></span>
					<span class="truncate">{planet.kind}</span>
				</span>
				<span role="cell" class="text-right">{au(orbit(planet))}</span>
				<span role="cell" class="text-right">{whole.format(planet.radius_km * 2)} km</span>
				<span role="cell" class="text-right text-muted-foreground">{planet.moons || ''}</span>
			</div>
		{/each}
	</div>
</div>
