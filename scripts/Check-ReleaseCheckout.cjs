'use strict';

const fs = require('node:fs');
const path = require('node:path');
const {execFileSync} = require('node:child_process');
const {checkReleaseDocs} = require('./Check-ReleaseDocs.cjs');
const {checkSources} = require('./Check-ReleasePrivacy.cjs');

function releaseCommit(root, version) {
  if (!/^\d+\.\d+\.\d+$/.test(version)) throw new Error('Invalid release version');
  const git = (...args) => execFileSync('git', ['--no-optional-locks', '-c', 'core.fsmonitor=false', ...args],
    {cwd: root, encoding: 'utf8', windowsHide: true, stdio: ['ignore', 'pipe', 'pipe']});
  if (path.relative(fs.realpathSync(root), fs.realpathSync(git('rev-parse', '--show-toplevel').trim()))) {
    throw new Error('Public packaging requires the root of the release Git checkout');
  }
  const commit = git('rev-parse', '--verify', 'HEAD^{commit}').trim();
  const tag = 'refs/tags/v' + version;
  let tagged;
  try { tagged = git('rev-parse', '--verify', tag + '^{commit}').trim(); } catch { /* missing tag */ }
  if (tagged !== commit) throw new Error('Public packaging requires HEAD at ' + tag);
  if (process.env.GITHUB_ACTIONS === 'true' &&
      (process.env.GITHUB_REF !== tag || process.env.GITHUB_SHA !== commit)) {
    throw new Error('The dispatched GitHub ref and commit must match the release tag');
  }
  if (git('status', '--porcelain=v1', '--untracked-files=all', '--ignore-submodules=none')) {
    throw new Error('Public packaging requires a clean release checkout (including untracked files)');
  }
  const tracked = new Set();
  for (const entry of git('ls-files', '-v', '-z').split('\0').filter(Boolean)) {
    if (!entry.startsWith('H ')) throw new Error('Public packaging requires a fully checked out index without hidden changes');
    tracked.add(entry.slice(2));
  }
  const inventory = JSON.parse(fs.readFileSync(path.join(root, 'scripts/release-source-inventory.json'), 'utf8').replace(/^\uFEFF/, ''));
  if (inventory.files.some(file => !tracked.has(file))) throw new Error('The release inventory contains a file outside the tagged commit');
  // GitHub's automatic source archives include every tracked file, including
  // the pinned Windows LAME binary omitted from the separate source ZIP.
  const reviewed = new Set([...inventory.files, 'tools/ffmpeg/lame.exe']);
  for (const file of tracked) {
    if (!reviewed.has(file)) throw new Error('Unreviewed tracked file in the GitHub tag archive');
  }
  checkSources(root, tracked);
  // These trees are copied recursively into binary packages. An ignored file
  // there would otherwise enter the release without appearing in git status.
  if (git('ls-files', '--others', '--ignored', '--exclude-standard', '-z', '--',
    'docs/images', 'docs/locales', 'docs/licenses', 'examples/extensions', 'extension/_locales',
    'extension/icons', 'tools/ffmpeg/source', 'tools/ffmpeg/licenses')) {
    throw new Error('Ignored files in a packaged source directory must be removed before a public build');
  }
  return commit;
}

if (require.main === module) {
  try {
    const root = path.resolve(process.argv[2] || path.join(__dirname, '..'));
    console.log(releaseCommit(root, process.argv[3] || checkReleaseDocs(root).version));
  } catch (error) { console.error(error.message); process.exitCode = 1; }
}
