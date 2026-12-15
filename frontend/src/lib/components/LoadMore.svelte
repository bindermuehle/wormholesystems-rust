<script lang="ts">
	// The end of a list that is read a page at a time: asks for the next page shortly before
	// it scrolls into view, and is a button for when that failed.
	import { cn } from '$lib/utils';

	let {
		query,
		root,
		class: className,
		testid = 'load-more',
	}: {
		query: {
			hasNextPage: boolean;
			isFetching: boolean;
			isFetchingNextPage: boolean;
			isFetchNextPageError: boolean;
			fetchNextPage: () => Promise<unknown>;
		};
		/** The element that scrolls. */
		root: HTMLElement | null;
		class?: string;
		testid?: string;
	} = $props();

	function load() {
		if (query.hasNextPage && !query.isFetching) void query.fetchNextPage();
	}

	function watch(node: HTMLElement) {
		const observer = new IntersectionObserver(
			(entries) => {
				// After a failure the button is there to press, rather than asking in a loop.
				if (query.isFetchNextPageError) return;
				if (entries.some((entry) => entry.isIntersecting)) load();
			},
			{ root, rootMargin: '200px' },
		);
		observer.observe(node);
		return () => observer.disconnect();
	}
</script>

{#if query.hasNextPage}
	<!-- Keyed so an end still in view once a read finishes asks for the next page. -->
	{#key query.isFetching}
		<button
			type="button"
			class={cn(
				'w-full py-2 text-center text-xs text-muted-foreground hover:text-foreground',
				className,
			)}
			data-testid={testid}
			onclick={load}
			{@attach watch}
		>
			{query.isFetchingNextPage ? 'Loading…' : 'Load more'}
		</button>
	{/key}
{/if}
