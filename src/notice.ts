/** Show a line of text in the message at the top of the window (App listens). */
export const notify = (text: string) => window.dispatchEvent(new CustomEvent("downtify-notice", { detail: text }));
