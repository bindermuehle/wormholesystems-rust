/**
 * Call `show` once every request has an answer, a failed one included, or after `ms` when
 * that takes longer. Once at most, and not at all after the returned function is called.
 */
export function whenReady(requests: Promise<unknown>[], ms: number, show: () => void): () => void {
	let waiting = true;
	const done = () => {
		if (!waiting) return;
		stop();
		show();
	};
	const timer = setTimeout(done, ms);
	function stop() {
		waiting = false;
		clearTimeout(timer);
	}
	void Promise.allSettled(requests).then(done);
	return stop;
}
