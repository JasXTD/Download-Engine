'use strict';

// Offline checks shared by the release checkout, source staging and the upload tools.
// Never include matched text, absolute paths or tool diagnostics in a rejection.
const fs = require('node:fs');
const path = require('node:path');
const {execFileSync, spawn} = require('node:child_process');
const {once} = require('node:events');

// Only the specific examples in the guides and regression fixtures are public.
// Avoid exempting a username or skipping test and documentation directories.
const examples = new Set([
  'You/Downloads/Documents/Reports', 'Me/Downloads/Compressed',
  'Alice/SECRET.rs', 'Alice/Private report.pdf', 'Alice/private.zip', 'Public/notes.txt',
  'test', 'test/Fixtures café', 'me/Movie.MKV', 'someone/Downloads/Music/song.mp3',
  'someone/Downloads/photo.jpg', 'someone/Downloads/Pictures',
  'runner/work/project/src/main.rs:3', 'runner/work/project', 'runner',
]);
const profile = /(?:[a-z]:[\\/]+(?:users|documents and settings)|\/(?:mnt\/[a-z]\/users|users|home)|\\+users)[\\/]+/ig;
const worktree = /\b[a-z]:[\\/]+(?:repos|projects|workspace|work|dev|src|source|desktop|documents)[\\/]+[\w.-]/i;
// Also check member names. A valid checksum alone says nothing about a file
// accidentally bundled by a native packager or added after source staging.
const privateFile = /(?:^|[\\/])(?:\.env(?:\.|$)|\.git[\\/]|\.ssh[\\/]|\.npmrc$|\.netrc$|id_(?:rsa|dsa|ecdsa|ed25519)(?:\.|$)|(?:credentials|secrets)(?:\.|$))|\.(?:pem|p8|p12|key|jks|dpapi|kdbx|db|sqlite[0-9]*)(?:[-.]|$)/im;
// Only these source fixtures have public PFX identities. Release-Files.ps1
// separately pins their contents to the inventory's reviewed hashes.
function sensitiveName(name) {
  return privateFile.test(name) || (/\.pfx(?:$|\.)/i.test(name) &&
    !/^tests[\\/]fixtures[\\/]ftp[\\/](?:alternate|server)\.pfx$/.test(name));
}
// The app itself parses PEM markers. Require a header line or encoded key
// material so those parser constants in the binaries do not look like keys.
const key = /-----BEGIN (?:[A-Z0-9 ]{1,24} )?PRIVATE KEY(?: BLOCK)?-----(?=\s|\\n|$)|["']private_key["']\s*:\s*["']-----BEGIN /i;
const token = /(?:AKIA|ASIA)[A-Z0-9]{16}\b|(?:gh[pousr]_|github_pat_|\bnpm_|xox[baprs]-|\bsk-(?:proj-|svcacct-)?|[rs]k_live_)[a-z0-9_-]{20}|AIza[\w-]{35}/i;
// The Basic header is the public test-user / test-pass HTTP fixture.
const authorization = /\b(?:Bearer|Basic)[ \t]+(?!dGVzdC11c2VyOnRlc3QtcGFzcw==)[a-z0-9+/_~.=-]{22}/i;
const assignment = /\b(?:[\w-]{1,48}_)?(?:password|passwd|token|secret|api[_-]?key|client[_-]?secret|access[_-]?key|private[_-]?key)["']?[ \t]*[:=][ \t]*(?:["'](?!00000000-0000-4000-8000-0000000000\d\d\b)[a-z0-9+/_~.=-]{22}|[a-z0-9+/_~-]{30})/i;
const urlPassword = /\b(?:https?|ftps?|socks5h?):\/\/(?!user:password@|fixture:sample-pass@invalid\.example\/)[^\s/:@'"<>]{1,128}:[^\s/@'"<>]{8,}@/i;
const accessKey = /\b(?:api[_-]?key|client[_-]?secret|access[_-]?key|x-amz-signature|x-goog-signature)["']?[ \t]*[:=][ \t]*["']?(?!fixture-ad-token["'])[\w+/=-]{16}/i;

function localPath(text, partial) {
  if (/%(?:2f|5c)/i.test(text)) text = text.replace(/%3a/ig, ':').replace(/%(?:2f|5c)/ig, '/');
  if (worktree.test(text)) return true;
  for (const match of text.matchAll(profile)) {
    // Public HTTP routes may also have a users or home segment.
    if (match[0].startsWith('/') && /https?:\/\/[^\s"'<>\x00?#]*$/i.test(text.slice(Math.max(0, match.index - 512), match.index))) continue;
    const rest = text.slice(match.index + match[0].length, match.index + match[0].length + 160);
    if (partial && rest.length < 160) continue;
    // GitHub-hosted Mac binaries also embed Cargo registry locations and the
    // public checkout root (often concatenated directly with another string).
    if (rest.startsWith('runner/.cargo/registry/') ||
        rest.startsWith('runner/work/Download-Engine/Download-Engine')) continue;
    // Machine instructions can contain a path prefix followed by non-text bytes.
    if (/^[\w.-]*\uFFFD/.test(rest)) continue;
    const value = rest.split(/[\x00-\x1f"'<>#?`\uFFFD]/, 1)[0].replace(/\\+/g, '/');
    if (value && !examples.has(value.split(/\s+https?:\/\//, 1)[0])) return true;
  }
  return false;
}

function checkText(text, label, partial = false) {
  if (localPath(text, partial)) throw new Error('Local folder path in ' + label);
  if (key.test(text) || token.test(text) || authorization.test(text) || accessKey.test(text) ||
      assignment.test(text) || urlPassword.test(text)) {
    throw new Error('Sensitive credential content in ' + label);
  }
}

function checkBytes(bytes, label, partial = false) {
  const text = bytes.toString('utf8');
  checkText(text, label, partial);
  // Compiled Windows strings can be unaligned. Check both byte orders, even
  // with no BOM, without treating every byte of a binary as UTF-16.
  if (/(?:[\x20-\x7e]\0){4}/.test(text)) {
    checkText(text.replaceAll('\0', ''), label, partial);
  }
}

function checkSources(root, files) {
  const base = fs.realpathSync(root);
  for (const file of files) {
    if (sensitiveName(file)) throw new Error('Sensitive filename in release sources');
    checkText(file, 'a release filename');
    const full = path.resolve(base, file);
    if (!full.startsWith(base + path.sep) || fs.realpathSync(full) !== full) {
      throw new Error('Unsafe release source file');
    }
    const info = fs.lstatSync(full);
    if (!info.isFile()) throw new Error('Expected a regular release source file');
    const label = 'source file ' + file;
    if (info.size > 16 * 1024 * 1024 && !/\.(?:pfx|png|ico|zip|gz|crate)$/i.test(file)) {
      throw new Error('Source text exceeds the review limit in ' + label);
    }
    const bytes = fs.readFileSync(full);
    if (bytes.subarray(0, 16).toString('latin1') === 'SQLite format 3\0') {
      throw new Error('Sensitive database content in ' + label);
    }
    checkBytes(bytes, label);
  }
}

async function checkStream(stream, label) {
  let tail = Buffer.alloc(0);
  let size = 0;
  for await (const chunk of stream) {
    size += chunk.length;
    if (size > 1024 ** 3) throw new Error('Release privacy scan exceeded the size limit for ' + label);
    const bytes = Buffer.concat([tail, chunk]);
    checkBytes(bytes, label, true);
    // A path or credential can straddle any two output buffers.
    tail = bytes.subarray(-2048);
  }
  if (!size) throw new Error('Empty release input for ' + label);
  checkBytes(tail, label);
}

async function checkNames(stream, label) {
  const lines = require('node:readline').createInterface({input: stream, crlfDelay: Infinity});
  for await (const name of lines) {
    if (sensitiveName(name)) throw new Error('Sensitive filename in ' + label);
    checkText(name, label);
  }
}

async function checkAsset(file) {
  const label = 'release asset ' + path.basename(file);
  if (!fs.lstatSync(file).isFile()) throw new Error('Expected a regular release asset');
  if (file.endsWith('.exe')) return checkStream(fs.createReadStream(file), label);
  if (!/\.(zip|msix|tar\.gz)$/i.test(file)) throw new Error('Unsupported release asset');
  // Windows and macOS ship bsdtar for ZIP/MSIX. Linux builds emit tar.gz.
  // Stream to stdout only. Never unpack files, execute content or log stderr.
  const tar = process.platform === 'win32' ? path.join(process.env.SystemRoot, 'System32', 'tar.exe') : '/usr/bin/tar';
  for (const mode of ['-tf', '-xOf']) {
    const child = spawn(tar, [mode, path.resolve(file)], {windowsHide: true, stdio: ['ignore', 'pipe', 'ignore']});
    const inspect = mode === '-tf' ? checkNames : checkStream;
    try {
      const [[code]] = await Promise.all([once(child, 'close'), inspect(child.stdout, label)]);
      if (code !== 0) throw new Error('Cannot read archive ' + label);
    } finally {
      if (child.exitCode === null) child.kill();
    }
  }
}

async function main(args) {
  const root = path.resolve(__dirname, '..');
  if (!args.length) {
    const files = execFileSync('git', ['ls-files', '-z'], {cwd: root, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe']});
    const tracked = files.split('\0').filter(Boolean);
    if (!tracked.length) throw new Error('No tracked release files');
    checkSources(root, tracked);
    console.log('Release privacy check passed for ' + tracked.length + ' tracked files.');
  } else if (args[0] === '--inventory' && args.length === 2) {
    const inventory = JSON.parse(fs.readFileSync(path.join(args[1], 'scripts/release-source-inventory.json'), 'utf8').replace(/^\uFEFF/, ''));
    checkSources(args[1], inventory.files);
  } else if (args[0] === '--assets' && args.length > 1) {
    for (const file of args.slice(1)) await checkAsset(file);
  } else if (args[0] === '--notes' && args.length === 1) {
    await checkStream(process.stdin, 'draft release notes');
  } else {
    throw new Error('Invalid release privacy check arguments');
  }
}

module.exports = {checkSources, checkNames, checkStream, checkText};
if (require.main === module) {
  main(process.argv.slice(2)).catch(error => {
    console.error(error.code || error instanceof SyntaxError ? 'Release privacy check could not read input.' : error.message);
    process.exitCode = 1;
  });
}
