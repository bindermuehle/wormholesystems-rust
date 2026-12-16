<script lang="ts">
	// Whether a structure still stands, since when, and what that rests on.
	import type { Sighting } from '$lib/api/types/Sighting';
	import { timeAgo } from '$lib/format';
	import { TONE_CLASS, type StructureStatus } from '$lib/map/structure-intel';

	let { status, sighting, now }: { status: StructureStatus; sighting: Sighting | null; now: Date } =
		$props();
</script>

<section class="flex flex-col gap-1" data-testid="structure-standing">
	<p>
		<span class={TONE_CLASS[status.tone]}>{status.label}</span>
		{#if status.at}
			<span class="text-muted-foreground">{timeAgo(status.at, now)}</span>
		{/if}
	</p>
	<p class="text-muted-foreground">{status.why}</p>
	{#if sighting}
		<p class="text-[10px] text-muted-foreground">
			{#if sighting.missing_at}Items last seen in it {timeAgo(sighting.last_seen_at, now)}.{/if}
			Known through {sighting.characters}
			{sighting.characters === 1 ? 'character' : 'characters'}.
		</p>
	{/if}
</section>
