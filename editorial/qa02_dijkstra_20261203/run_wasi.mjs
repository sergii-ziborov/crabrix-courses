// Run one wasm32-wasip1 module under Node's node:wasi (preview1) with stdout and
// stderr passed through, no preopened directories and an empty environment.
// Exit status: the module's proc_exit code, 0 when _start returns, 134 on a trap
// (a Rust panic aborts with `unreachable` on this target).
import { readFile } from 'node:fs/promises';
import process from 'node:process';
import { WASI } from 'node:wasi';

const path = process.argv[2];
const wasi = new WASI({ version: 'preview1', args: ['lab.wasm'], env: {}, returnOnExit: true });
const module = await WebAssembly.compile(await readFile(path));
const instance = await WebAssembly.instantiate(module, wasi.getImportObject());
let code;
try {
  code = wasi.start(instance);
} catch (error) {
  process.stderr.write(`wasm trap: ${error && error.message ? error.message : error}\n`);
  code = 134;
}
process.exitCode = code;
