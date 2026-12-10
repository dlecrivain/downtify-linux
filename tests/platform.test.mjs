import assert from 'node:assert/strict';
import test from 'node:test';
import { mediaUrl } from '../src/platform.ts';

test('Linux media URLs keep the route segments and encoded query', () => {
  globalThis.window = { __TAURI_INTERNALS__: { convertFileSrc: (path, protocol) => `${protocol}://localhost/${encodeURIComponent(path)}` } };
  assert.equal(mediaUrl('playlist-cover?file=Rock%20%26%20Roll.jpg'), 'media://localhost/playlist-cover?file=Rock%20%26%20Roll.jpg');
});

test('Windows WebView2 media URLs preserve the custom protocol host', () => {
  globalThis.window = { __TAURI_INTERNALS__: { convertFileSrc: (path, protocol) => `http://${protocol}.localhost/${encodeURIComponent(path)}` } };
  assert.equal(mediaUrl('track/abc123'), 'http://media.localhost/track/abc123');
});
