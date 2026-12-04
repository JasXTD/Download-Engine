'use strict';

const fs = require('node:fs');
const path = require('node:path');
const {createHash} = require('node:crypto');

async function verify(manifest, files, complete) {
  if (!manifest || files.length === 0) throw new Error('Usage: node Verify-Release.cjs [--complete] SHA256SUMS-VERSION DOWNLOADED_FILE [...]');
  const version = /^SHA256SUMS-(\d+\.\d+\.\d+)$/.exec(path.basename(manifest))?.[1];
  if (!version) throw new Error('Invalid release manifest filename');
  const info = fs.lstatSync(manifest);
  if (!info.isFile() || info.size === 0 || info.size > 64 * 1024) throw new Error('Invalid release checksum manifest');

  const entries = new Map();
  const lines = fs.readFileSync(manifest, 'utf8').replace(/\r?\n$/, '').split(/\r?\n/);
  for (const line of lines) {
    const entry = /^([a-f0-9]{64})  ([A-Za-z0-9][A-Za-z0-9.+_-]*)$/.exec(line);
    const listedVersion = entry?.[2].match(/-(\d+\.\d+\.\d+)(?:-|\.(?:zip|exe|tar\.gz)$)/)?.[1];
    if (!entry || listedVersion !== version || entries.has(entry[2])) {
      throw new Error('Invalid or duplicate release manifest entry');
    }
    entries.set(entry[2], entry[1]);
  }
  if (complete && new Set(files.map(file => path.basename(file))).size !== entries.size) {
    throw new Error('Release checksum manifest differs from the expected files');
  }
  for (const file of files) {
    const name = path.basename(file);
    if (!entries.has(name)) throw new Error('File missing from checksum manifest: ' + name);
    if (!fs.statSync(file).isFile()) throw new Error('Expected a regular download file: ' + name);
    const digest = createHash('sha256');
    for await (const chunk of fs.createReadStream(file)) digest.update(chunk);
    if (digest.digest('hex') !== entries.get(name)) throw new Error('Release checksum mismatch: ' + name);
  }
  console.log(`Verified ${files.length} SHA-256 checksum${files.length === 1 ? '' : 's'}.`);
}

const complete = process.argv[2] === '--complete';
const [manifest, ...files] = process.argv.slice(complete ? 3 : 2);
verify(manifest, files, complete).catch(error => { console.error(error.message); process.exitCode = 1; });
