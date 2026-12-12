'use strict';

// Offline release preflight shared by Windows packaging, Unix packaging and CI.
const fs = require('node:fs');
const path = require('node:path');

const releaseBase = 'https://github.com/JasXTD/Download-Engine/releases/';
const semver = /(?<![\d.])\d+\.\d+\.\d+(?!\d|\.\d)/g;

function checkReleaseDocs(root) {
  const read = file => fs.readFileSync(path.join(root, file), 'utf8');
  const manifest = read('Cargo.toml');
  const cargo = manifest.match(/^\[package\]\r?\n([\s\S]*?)(?=^\[|(?![\s\S]))/m)?.[1];
  const packageVersion = cargo?.match(/^version\s*=\s*"(\d+\.\d+\.\d+)"\s*$/m)?.[1];
  if (!packageVersion) throw new Error('Cargo.toml: expected a numeric package release version');
  let version = packageVersion;
  const storeRelease = manifest.match(/^\[package\.metadata\.store-release\]\r?\n([\s\S]*?)(?=^\[|(?![\s\S]))/m);
  if (storeRelease) {
    const field = key => storeRelease[1].match(new RegExp('^' + key + ' = "(\\d+\\.\\d+\\.\\d+)"$', 'm'))?.[1];
    const published = field('github-version');
    const [major, minor, patch] = packageVersion.split('.');
    const prior = published?.split('.');
    if (field('package-version') !== packageVersion || !prior || prior[0] !== major ||
        prior[1] !== minor || Number(prior[2]) >= Number(patch)) {
      throw new Error('Invalid Store-only patch or GitHub download version in Cargo.toml');
    }
    version = published;
  }
  const readme = read('README.md');
  const html = read('docs/index.html');
  const errors = [];
  const expect = (condition, message) => { if (!condition) errors.push(message); };
  const releaseUrl = `${releaseBase}tag/v${version}`;
  const readmeDownloads = [...readme.matchAll(/\[Download (\d[^\]]*)\]\(([^)]+)\)/g)];
  expect(readmeDownloads.length === 1, 'README.md: expected one current Download version link');
  for (const [, label, url] of readmeDownloads) {
    expect(label === version && url === releaseUrl, `README.md: Download label and release link must use ${version}`);
  }
  const readmeHighlights = [...readme.matchAll(/<!-- current-release:start -->([\s\S]*?)<!-- current-release:end -->/g)];
  expect(readmeHighlights.length === 1, 'README.md: expected one marked current-release section');
  for (const [, content] of readmeHighlights) {
    const versions = content.match(semver) || [];
    expect(versions.length > 0 && versions.every(value => value === version),
      `README.md: current-release highlights must use ${version}`);
  }

  // Mark only current-release copy, so historical feature versions remain valid.
  const labels = [...html.matchAll(/<([a-z][a-z0-9]*)\b[^>]*\sdata-release-version(?=\s|>)[^>]*>([\s\S]*?)<\/\1\s*>/gi)];
  expect(labels.length > 0, 'docs/index.html: missing data-release-version labels');
  for (const [, , content] of labels) {
    const text = content.replace(/<[^>]*>/g, '').trim();
    const versions = text.match(semver) || [];
    expect(versions.length === 1 && versions[0] === version,
      `docs/index.html: current release label must use ${version}: ${text}`);
  }

  const blocks = [...html.matchAll(/<script\b[^>]*\btype\s*=\s*["']application\/ld\+json["'][^>]*>([\s\S]*?)<\/script\s*>/gi)];
  let applications = 0;
  for (const [, content] of blocks) {
    let data;
    try { data = JSON.parse(content); } catch { errors.push('docs/index.html: invalid JSON-LD'); continue; }
    if (data['@type'] !== 'SoftwareApplication') continue;
    applications++;
    expect(data.softwareVersion === version, `docs/index.html: softwareVersion must be ${version}`);
    expect(data.downloadUrl === releaseUrl, `docs/index.html: structured downloadUrl must use ${version}`);
  }
  expect(applications === 1, 'docs/index.html: expected one SoftwareApplication record');

  const macPackages = ['macos-arm64', 'macos-x64'].map(platform => {
    const base = `DownloadEngine-${version}-${platform}`;
    return [base + '.zip', base + '-preview.zip'];
  });
  const assets = [
    [`DownloadEngine-${version}-UnsignedSetup.exe`, `DownloadEngine-${version}-Setup.exe`],
    [`DownloadEngine-${version}-Unsigned-windows-x64.zip`, `DownloadEngine-${version}-windows-x64.zip`],
    ...macPackages,
    [`DownloadEngine-${version}-linux-x64.tar.gz`],
    ...['chrome', 'edge', 'firefox'].map(browser => [`download-engine-${browser}-${version}.zip`]),
    [`DownloadEngine-${version}-Source.zip`], [`SHA256SUMS-${version}`],
  ];
  const allowedAssets = new Set(assets.flat());
  const linkedAssets = new Set();
  const pendingAssets = new Set();
  for (const [anchor, pending] of html.matchAll(/<a\b[^>]*\sdata-pending-release="([^"]+)"[^>]*>/g)) {
    const platform = pending.split('/')[1];
    const name = `DownloadEngine-${version}-${platform}.zip`;
    expect(pending === `${version}/${platform}` &&
      ['macos-arm64', 'macos-x64'].includes(platform) && !pendingAssets.has(name) &&
      anchor.match(/\shref="([^"]+)"/)?.[1] === releaseUrl,
    'docs/index.html: a pending Mac download must link to the current release notes');
    pendingAssets.add(name);
  }
  for (const [file, content] of [['README.md', readme], ['docs/index.html', html]]) {
    for (const [url] of content.matchAll(/https:\/\/github\.com\/JasXTD\/Download-Engine\/releases\/[^\s<>"')]+/g)) {
      if (url === `${releaseBase}latest`) continue;
      if (url.startsWith(`${releaseBase}tag/`)) {
        expect(url === releaseUrl, `${file}: stale release link: ${url}`);
      } else if (url.startsWith(`${releaseBase}download/`)) {
        const prefix = `${releaseBase}download/v${version}/`;
        const asset = url.slice(prefix.length);
        expect(url.startsWith(prefix) && allowedAssets.has(asset), `${file}: invalid release asset: ${url}`);
        if (file === 'docs/index.html' && url.startsWith(prefix)) linkedAssets.add(asset);
      } else {
        errors.push(`${file}: unexpected release URL: ${url}`);
      }
    }
  }
  for (const choices of assets) {
    expect(choices.some(name => linkedAssets.has(name) || pendingAssets.has(name)), `docs/index.html: missing release download: ${choices[0]}`);
  }
  for (const name of pendingAssets) expect(!linkedAssets.has(name), `docs/index.html: both pending and available: ${name}`);
  for (const [stable, preview] of macPackages) {
    if (linkedAssets.has(preview)) {
      expect(!linkedAssets.has(stable) && !pendingAssets.has(stable),
        `docs/index.html: conflicting Mac download status: ${preview}`);
    }
  }
  for (const [, href, label] of html.matchAll(/<a\b[^>]*\shref="([^"]+-preview\.zip)"[^>]*>([\s\S]*?)<\/a>/gi)) {
    if (href.startsWith(releaseBase + 'download/')) {
      expect(/\bpreview\b/i.test(label.replace(/<[^>]*>/g, '')), 'docs/index.html: label a Mac preview download as a preview');
    }
  }
  if (errors.length) throw new Error(`Release documentation check failed:\n- ${errors.join('\n- ')}`);
  return { version: packageVersion, githubVersion: version, currentLabels: labels.length, linkedAssets: linkedAssets.size, pendingAssets: pendingAssets.size };
}

module.exports = { checkReleaseDocs };
if (require.main === module) {
  try {
    if (process.argv.length > 3) throw new Error('Usage: node scripts/Check-ReleaseDocs.cjs [ROOT]');
    console.log(JSON.stringify(checkReleaseDocs(path.resolve(process.argv[2] || path.join(__dirname, '..')))));
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
