<script lang="ts">
	// How to get a structure's link out of EVE. It names the structure to anyone, where ESI
	// only does for pilots who may dock there.
	import type { Snippet } from 'svelte';

	import { browser } from '$app/environment';

	/** `children` says what the link is good for here. */
	let { children }: { children: Snippet } = $props();

	const PASTE = browser && /mac/i.test(navigator.userAgent) ? 'Cmd+V' : 'Ctrl+V';
</script>

<section
	class="flex flex-col gap-2 rounded-sm border border-border bg-muted/40 px-3 py-2.5"
	data-testid="structure-link-hint"
>
	<p>{@render children()}</p>
	<ol class="flex list-decimal flex-col gap-1 pl-4 text-muted-foreground">
		<li>In EVE, drag the structure into a chat window and send it.</li>
		<li>Copy that line from the chat.</li>
		<li>
			Come back here and press
			<kbd class="rounded-sm border border-border bg-background px-1 font-mono text-[10px]"
				>{PASTE}</kbd
			>.
		</li>
	</ol>
</section>
