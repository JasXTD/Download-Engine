'use strict';

const assert = require('node:assert/strict');
const {test} = require('node:test');
const {Readable} = require('node:stream');
const {spawnSync} = require('node:child_process');
const {checkNames, checkStream, checkText} = require('./Check-ReleasePrivacy.cjs');

const profile = 'private-fixture';
const windows = ['D:', 'Users', profile, 'Desktop', 'project'].join('\\');
const unix = ['','home', profile, 'checkout'].join('/');
const secret = 'Q7z'.repeat(12);
const label = 'source file tests/example.rs';

test('profile paths are blocked in Rust, JSON, file URLs and Unix text', () => {
  for (const sample of [
    'let root = r"' + windows + '";', JSON.stringify({folder: windows}),
    '\\\\?\\' + windows, 'file:///' + windows.replaceAll('\\', '/'),
    encodeURIComponent(windows), encodeURIComponent(unix),
    unix, unix.replace('home', 'Users'), '/mnt/d/' + windows.slice(3).replaceAll('\\', '/'),
    unix.replace(profile, '匿名'), 'D:' + '/workspace/project/src',
  ]) {
    assert.throws(() => checkText(sample, label), {message: 'Local folder path in ' + label});
  }
});

test('public examples do not exempt another path in the same file or profile', () => {
  const example = ['C:', 'Users', 'Alice', 'SECRET.rs'].join('/');
  checkText(example + '\n' + 'C:\\Test\\Download Engine\\extensions\\chrome', label);
  checkText('https://example.org/users/reader $HOME/downloads %USERPROFILE%\\Downloads', label);
  assert.throws(() => checkText(example + '\n' + windows, label), /Local folder path/);
  assert.throws(() => checkText(example.replace('SECRET.rs', 'Desktop/file'), label), /Local folder path/);
});

test('credential families are rejected without echoing values', () => {
  for (const sample of [
    '-----BEGIN ' + 'OPENSSH PRIVATE KEY-----\n' + secret, 'AKIA' + 'Z'.repeat(16),
    'ghp_' + secret, 'github_pat_' + secret, 'sk-proj-' + secret, 'xoxb-' + secret,
    'AIza' + secret, 'npm_' + secret, 'Authorization: Bearer ' + secret,
    'API_KEY=' + secret.slice(0, 16), 'https://example.org/?X-Amz-Signature=' + secret,
    JSON.stringify({api_key: secret}), 'DEPLOY_TOKEN=' + secret, 'https://name:' + secret + '@example.invalid/',
  ]) {
    assert.throws(() => checkText(sample, label), {message: 'Sensitive credential content in ' + label});
  }
  checkText('api_key = process.env.DOWNLOAD_ENGINE_EXAMPLE_API_KEY', label);
});

test('a path or key may cross chunks, including unaligned Windows wide strings', async () => {
  for (const text of [windows, unix, 'ghp_' + secret]) {
    for (const encoding of ['utf8', 'utf16le']) {
      const bytes = Buffer.concat([Buffer.from([0xff]), Buffer.from(text, encoding)]);
      const input = Readable.from([bytes.subarray(0, 4), bytes.subarray(4, 11), bytes.subarray(11)]);
      await assert.rejects(checkStream(input, label), /Local folder path|Sensitive credential content/);
    }
  }
});

test('archive listings reject sensitive filenames without displaying the name', async () => {
  for (const name of ['.env.local', 'private.p8', 'history.sqlite3-wal', '.npmrc', 'signing.pfx', 'id_ed25519']) {
    const input = Readable.from([Buffer.from('bundle/' + name.slice(0, 3)), Buffer.from(name.slice(3) + '\n')]);
    await assert.rejects(checkNames(input, 'package'), {message: 'Sensitive filename in package'});
  }
});

test('draft scan returns a redacted diagnostic and fails closed on missing input', () => {
  const scan = input => spawnSync(process.execPath, [require.resolve('./Check-ReleasePrivacy.cjs'), '--notes'],
    {input, encoding: 'utf8', windowsHide: true});
  assert.equal(scan('Ordinary release notes').status, 0);
  for (const input of [windows, 'ghp_' + secret, '']) {
    const result = scan(input);
    assert.equal(result.status, 1);
    assert.equal(result.stdout, '');
    assert.match(result.stderr, /draft release notes/);
    assert.ok(!result.stderr.includes(profile) && !result.stderr.includes(secret));
  }
});
