// What a tab does about a deploy that happened while it was open. Its own files are gone from
// the server by then, so whatever it has not loaded yet no longer will.

/** Text fields hold something once typed in; the rest of an input's kinds do not. */
const FIELDS = 'input:not([type]), input[type="text"], input[type="search"], input[type="number"]';

/** Whether a reload would take something away: a dialog, or text that is being written. */
export function isBusy(root: ParentNode): boolean {
	if (root.querySelector('[role="dialog"], [role="alertdialog"], textarea')) return true;
	return [...root.querySelectorAll<HTMLInputElement>(FIELDS)].some(
		(field) => !field.readOnly && field.value !== '',
	);
}

const KEY = 'reloaded-for-update';
/** Long enough that a server handing out a stale page does not have the tab reload forever. */
const NOT_AGAIN_MS = 10 * 60 * 1000;

/**
 * Reload without being asked, for a tab nobody is looking at. Only once the server can answer
 * for this page: the web server is back before the API is, and a reload then would leave an
 * error page behind. Returns false when it is not the moment.
 */
export async function reloadQuietly(): Promise<boolean> {
	const quiet = () => document.visibilityState === 'hidden' && !isBusy(document);
	const last = Number(sessionStorage.getItem(KEY) ?? 0);
	if (!quiet() || Date.now() - last < NOT_AGAIN_MS) return false;
	const answers = await fetch(location.href).then(
		(res) => res.ok,
		() => false,
	);
	if (!answers || !quiet()) return false;
	sessionStorage.setItem(KEY, String(Date.now()));
	location.reload();
	return true;
}

/** The commit this tab's files were built from. Blank when the build was not told. */
const COMMIT = __APP_COMMIT__;

/**
 * Hears from every response which commit the API was built from, and says once when that is
 * another one than the tab's. A sign of a deploy rather than proof: the API and the web
 * server restart at different moments.
 */
export function versionWatch(own: string) {
	let heard = own;
	let pending = false;
	let listener: (() => void) | null = null;
	return {
		note(version: string | null) {
			if (!own || !version || version === heard) return;
			heard = version;
			if (version === own) return;
			if (listener) listener();
			else pending = true;
		},
		/** Returns the way to stop listening. What was heard before is told right away. */
		onChange(tell: () => void): () => void {
			listener = tell;
			if (pending) tell();
			pending = false;
			return () => (listener = null);
		},
	};
}

export const apiVersion = versionWatch(COMMIT);
