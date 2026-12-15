<script lang="ts">
	// Someone else saved these notes while they were being edited here: take theirs, or
	// replace them.
	import { Button } from '$lib/components/ui/button';
	import type { NotesDraft } from '../../state/notes-draft.svelte';

	let {
		notes,
		reading,
	}: { notes: NotesDraft; /** Theirs are still being read. */ reading: boolean } = $props();
</script>

<div
	class="flex flex-wrap items-center gap-2 border-b border-amber-500/30 bg-amber-500/10 px-3 py-1.5 text-[11px]"
	role="alert"
	data-testid="notes-conflict"
>
	<span class="grow text-amber-700 dark:text-amber-200">
		Someone else edited these notes while you were.
	</span>
	<!-- Both act on their notes, so both wait until those have been read back. -->
	<Button
		variant="ghost"
		class="h-5 px-1.5 text-[10px]"
		disabled={reading}
		onclick={() => notes.start()}
	>
		Load theirs
	</Button>
	<Button
		variant="ghost"
		class="h-5 px-1.5 text-[10px] text-amber-400 hover:text-amber-400"
		disabled={reading}
		onclick={() => notes.overwrite()}
	>
		Overwrite
	</Button>
</div>
