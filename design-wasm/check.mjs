// Checks that the browser version makes exactly the same sounds as the app, and how fast.
// Usage: node design-wasm/check.mjs [file.wasm]

import { readFileSync } from 'node:fs';
import { crc32 } from 'node:zlib';

const root = new URL('../', import.meta.url);
const file =
	process.argv[2] ?? new URL('target/wasm32-unknown-unknown/release/klybbi_design.wasm', root);
const { version, checks } = JSON.parse(readFileSync(new URL('profile-spec/designs.json', root)));
const code = readFileSync(file);
const { exports } = (await WebAssembly.instantiate(code, {})).instance;

/** All sound files in a pack, one after the other. The files in it are not compressed. */
function sounds(pack) {
	const view = new DataView(pack.buffer, pack.byteOffset, pack.length);
	const found = [];
	for (let at = 0; view.getUint32(at, true) === 0x04034b50; ) {
		const size = view.getUint32(at + 18, true);
		const name = at + 30;
		const start = name + view.getUint16(at + 26, true) + view.getUint16(at + 28, true);
		if (pack.subarray(name, name + 7).toString() === 'sounds/') {
			found.push(pack.subarray(start, start + size));
		}
		at = start + size;
	}
	return Buffer.concat(found);
}

let failed = exports.version() !== version;
let slowest = 0;
for (const { values, sound } of checks) {
	const start = performance.now();
	const size = exports.make(version, ...values);
	slowest = Math.max(slowest, performance.now() - start);
	const pack = Buffer.from(exports.memory.buffer, exports.result(), size);
	const same = crc32(sounds(pack)) === sound;
	if (!same) console.error(`${values.join(' ')} sounds different from the app`);
	failed ||= !same;
}
for (const wrong of [
	[version + 1, 50, 50, 50, 50, 50, 50],
	[0, 50, 50, 50, 50, 50, 50],
	[version, 50, 50, 101, 50, 50, 50],
	[version, -1, 50, 50, 50, 50, 50]
]) {
	if (exports.make(...wrong) !== 0) {
		console.error(`${wrong.join(' ')} was accepted`);
		failed = true;
	}
}
if (failed) process.exit(1);
const size = Math.round(code.length / 1024);
console.log(`${checks.length} designs are the same as in the app. Slowest ${slowest.toFixed(1)} ms, ${size} KB.`);
