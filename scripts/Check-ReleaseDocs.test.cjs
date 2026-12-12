'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { spawnSync } = require('node:child_process');
const { checkReleaseDocs } = require('./Check-ReleaseDocs.cjs');
const root = path.resolve(__dirname, '..');
const originals = Object.fromEntries(['Cargo.toml', 'README.md', 'docs/index.html']
  .map(file => [file, fs.readFileSync(path.join(root, file), 'utf8')]));
// Exercise the normal publishing path even on a Store-only release branch.
const checkout = checkReleaseDocs(root);
const version = checkout.githubVersion;
originals['Cargo.toml'] = originals['Cargo.toml']
  .replace(/^\[package\.metadata\.store-release\]\r?\n[^\[]*/m, '')
  .replace(/^version = "[^"]+"/m, 'version = "' + version + '"');
const oldVersion = '0.0.0';

function fixture(changes, action) {
  const parent = fs.realpathSync(os.tmpdir());
  const folder = fs.mkdtempSync(path.join(parent, 'de-release-docs-'));
  try {
    fs.mkdirSync(path.join(folder, 'docs'));
    for (const [file, source] of Object.entries(originals)) {
      fs.writeFileSync(path.join(folder, file), changes[file] ?? source);
    }
    return action(folder);
  } finally {
    assert.equal(path.dirname(folder), parent);
    assert.ok(path.basename(folder).startsWith('de-release-docs-'));
    fs.rmSync(folder, { recursive: true });
  }
}

function rejects(file, change, expected) {
  const content = change(originals[file]);
  assert.notEqual(content, originals[file], 'Mutation must change the fixture');
  fixture({ [file]: content }, folder => assert.throws(() => checkReleaseDocs(folder), expected));
}

test('a Store patch keeps all public links checked against its declared GitHub release', () => {
  const [major, minor, patch] = version.split('.');
  const next = [major, minor, Number(patch) + 1].join('.');
  const cargo = originals['Cargo.toml'].replace(/^version = "[^"]+"/m, 'version = "' + next + '"')
    + '\n[package.metadata.store-release]\npackage-version = "' + next + '"\ngithub-version = "' + version + '"\n';
  fixture({ 'Cargo.toml': cargo }, folder => {
    assert.equal(checkReleaseDocs(folder).version, next);
    assert.equal(checkReleaseDocs(folder).githubVersion, version);
  });
  for (const invalid of [cargo.replace('package-version = "' + next, 'package-version = "9.9.9'),
    cargo.replace('github-version = "' + version, 'github-version = "' + next)]) {
    fixture({ 'Cargo.toml': invalid }, folder => assert.throws(() => checkReleaseDocs(folder), /Invalid Store-only/));
  }
  fixture({ 'Cargo.toml': cargo, 'README.md': originals['README.md'].replace('[Download ' + version + ']', '[Download ' + next + ']') },
    folder => assert.throws(() => checkReleaseDocs(folder), /Download label/));
});

test('current release documents pass without changing their bytes', () => {
  fixture({}, folder => {
    const result = checkReleaseDocs(folder);
    assert.equal(result.version, version);
    assert.equal(result.linkedAssets + result.pendingAssets, 10);
    for (const [file, source] of Object.entries(originals)) {
      assert.equal(fs.readFileSync(path.join(folder, file), 'utf8'), source);
    }
  });
});

test('README current download label, tag and presence are checked independently', () => {
  rejects('README.md', s => s.replace(`[Download ${version}]`, `[Download ${oldVersion}]`), /README.md: Download label/);
  rejects('README.md', s => s.replace(`/tag/v${version}`, `/tag/v${oldVersion}`), /README.md:.*release link/);
  rejects('README.md', s => s.replace(`[Download ${version}]`, '[Get the app]'), /expected one current Download/);
  rejects('README.md', s => s.replace(`**New in ${version}`, `**New in ${oldVersion}`), /current-release highlights/);
  rejects('README.md', s => s.replace('<!-- current-release:start -->', ''), /marked current-release section/);
});

test('every marked current website label rejects a stale version', async t => {
  const labels = [...originals['docs/index.html'].matchAll(/<([a-z][a-z0-9]*)\b[^>]*\sdata-release-version(?=\s|>)[^>]*>([\s\S]*?)<\/\1\s*>/gi)];
  assert.ok(labels.length > 0);
  for (const [i, match] of labels.entries()) {
    await t.test(`label ${i + 1}`, () => {
      const replacement = match[0].replaceAll(version, oldVersion);
      rejects('docs/index.html', s => s.slice(0, match.index) + replacement + s.slice(match.index + match[0].length), /current release label/);
    });
  }
  rejects('docs/index.html', s => s.replaceAll(' data-release-version', ''), /missing data-release-version/);
});

test('all available asset links reject stale tags, stale filenames and missing downloads', async t => {
  const urls = [...new Set(originals['docs/index.html'].match(/https:\/\/github\.com\/JasXTD\/Download-Engine\/releases\/download\/[^"<>]+/g))];
  assert.equal(urls.length, checkReleaseDocs(root).linkedAssets);
  for (const url of urls) {
    await t.test(url.slice(url.lastIndexOf('/') + 1), () => {
      rejects('docs/index.html', s => s.replaceAll(url, url.replace(`/v${version}/`, `/v${oldVersion}/`)), /invalid release asset/);
      const split = url.lastIndexOf('/') + 1;
      rejects('docs/index.html', s => s.replaceAll(url, url.slice(0, split) + url.slice(split).replace(version, oldVersion)), /invalid release asset/);
      rejects('docs/index.html', s => s.replaceAll(url, '#download'), /missing release download/);
    });
  }
});

test('a pending Mac architecture must point to this release and cannot hide a missing link for another platform', () => {
  const site = originals['docs/index.html'];
  const basename = `DownloadEngine-${version}-macos-arm64`;
  const link = `https://github.com/JasXTD/Download-Engine/releases/tag/v${version}`;
  const pending = `<a data-pending-release="${version}/macos-arm64" href="${link}">`;
  const anchor = (site.match(/<a\b[^>]+>/g) || []).find(a => a.includes(basename) || a.includes('data-pending-release=') && a.includes('/macos-arm64'));
  assert.ok(anchor);
  const html = site.replace(anchor, pending);
  fixture({'docs/index.html': html}, folder => assert.ok(checkReleaseDocs(folder).pendingAssets >= 1));
  for (const substitute of [pending.replace(link, '#'), pending.replace('data-pending-release=', 'data-other='), pending.replace('/macos-arm64"', '/linux-x64"'), pending.replace(version + '/macos-arm64', oldVersion + '/macos-arm64')]) {
    fixture({'docs/index.html': html.replace(pending, substitute)}, folder => assert.throws(() => checkReleaseDocs(folder), /pending Mac|missing release download/));
  }
});

test('Mac preview downloads require a visible label and a single status per architecture', () => {
  const site = originals['docs/index.html'];
  const open = (site.match(/<a\b[^>]*>[\s\S]*?<\/a>/g) || []).find(a => a.includes('macos-arm64'));
  assert.ok(open);
  const base = `https://github.com/JasXTD/Download-Engine/releases/download/v${version}/DownloadEngine-${version}-macos-arm64`;
  const preview = `<a href="${base}-preview.zip">Apple Silicon preview</a>`;
  const html = site.replace(open, preview);
  fixture({'docs/index.html': html}, dir => checkReleaseDocs(dir));
  fixture({'docs/index.html': html.replace('>Apple Silicon preview<', '>Apple Silicon<')},
    dir => assert.throws(() => checkReleaseDocs(dir), /label a Mac preview/));
  fixture({'docs/index.html': html.replace(preview, preview + `<a href="${base}.zip">Apple Silicon</a>`)},
    dir => assert.throws(() => checkReleaseDocs(dir), /conflicting Mac download status/));
  const pending = `<a data-pending-release="${version}/macos-arm64" href="https://github.com/JasXTD/Download-Engine/releases/tag/v${version}">Release details</a>`;
  fixture({'docs/index.html': html.replace(preview, preview + pending)},
    dir => assert.throws(() => checkReleaseDocs(dir), /conflicting Mac download status/));
});

test('metadata must have valid JSON and the current version and download URL', () => {
  rejects('docs/index.html', s => s.replace(`"softwareVersion": "${version}"`, `"softwareVersion": "${oldVersion}"`), /softwareVersion/);
  rejects('docs/index.html', s => s.replace(`"downloadUrl": "https://github.com/JasXTD/Download-Engine/releases/tag/v${version}"`, '"downloadUrl": "https://example.invalid/"'), /structured downloadUrl/);
  rejects('docs/index.html', s => s.replace('"softwareVersion":', '"softwareVersion"!'), /invalid JSON-LD/);
  rejects('docs/index.html', s => s.replace('"@type": "SoftwareApplication"', '"@type": "Thing"'), /expected one SoftwareApplication/);
});

test('unknown assets and old README release assets are rejected', () => {
  rejects('docs/index.html', s => s.replace(`SHA256SUMS-${version}`, `SHA256SUMS-${version}.zip`), /invalid release asset/);
  rejects('README.md', s => `${s}\n[Old installer](https://github.com/JasXTD/Download-Engine/releases/download/v${oldVersion}/DownloadEngine-${oldVersion}-UnsignedSetup.exe)\n`, /README.md: invalid release asset/);
});

test('historical feature versions remain allowed', () => {
  fixture({
    'README.md': originals['README.md'] + '\nAdded in 1.2.3: a historical feature.\n',
    'docs/index.html': originals['docs/index.html'].replace('</main>', '<p>Added in 1.2.3: a historical feature.</p></main>'),
  }, folder => assert.equal(checkReleaseDocs(folder).version, version));
});

test('a future Cargo bump fails until current docs and filenames change together', () => {
  const next = '99.98.97';
  rejects('Cargo.toml', s => s.replace(`version = "${version}"`, `version = "${next}"`), /Release documentation check failed/);
  fixture(Object.fromEntries(Object.entries(originals).map(([file, source]) => [file, source.replaceAll(version, next)])), folder => {
    assert.equal(checkReleaseDocs(folder).version, next);
  });
});

test('the CLI works from another directory and fails on stale or missing files', () => {
  fixture({}, folder => {
    const run = () => spawnSync(process.execPath, [path.join(__dirname, 'Check-ReleaseDocs.cjs'), folder], { cwd: os.tmpdir(), encoding: 'utf8', windowsHide: true });
    assert.equal(run().status, 0);
    fs.writeFileSync(path.join(folder, 'README.md'), originals['README.md'].replace(`[Download ${version}]`, `[Download ${oldVersion}]`));
    assert.equal(run().status, 1);
    fs.unlinkSync(path.join(folder, 'docs/index.html'));
    const missing = run();
    assert.equal(missing.status, 1);
    assert.match(missing.stderr, /ENOENT/);
  });
});
