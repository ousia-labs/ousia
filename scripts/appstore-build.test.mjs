import assert from 'node:assert/strict';
import { test } from 'node:test';
import { mkdtempSync, mkdirSync, writeFileSync, rmSync, readFileSync, symlinkSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { TEAM, BUNDLE, MIN_MACOS, options, cleanEnvironment, validateProfile, entitlements,
  signingPlan, validateHelpers, HELPER_ENTITLEMENTS, findIdentity, deploymentVersion, verifyLoadPaths, validateCodex, run,
  expectedMachOArchitecture, requireInstalledRustTarget, rustHost,
  validateMachOArchitecture, artifactDirectory, expectedMachOArchitectures,
  validateMachOArchitectures, compareBundleInventories, stageProfile, assertNoQuarantine,
  validateSourceState, validateIcns, UNIVERSAL_TARGET } from './appstore-build.mjs';

const hash = 'A'.repeat(40);
const args = ['--profile', '/external/profile', '--build-number', '1'];
const profile = () => ({ team: [TEAM], platform: ['OSX'], expires: '2099-01-01T00:00:00Z',
  devices: [], allDevices: false, certificates: [hash], entitlements: {
    'com.apple.application-identifier': `${TEAM}.${BUNDLE}`,
    'com.apple.developer.team-identifier': TEAM,
    'keychain-access-groups': [`${TEAM}.*`],
  } });

test('explicit release inputs and supported architecture targets', () => {
  assert.equal(options(args).mode, 'distribution');
  assert.equal(options([...args, '--target', 'x86_64-apple-darwin']).target, 'x86_64-apple-darwin');
  assert.equal(options([...args, '--target', UNIVERSAL_TARGET]).target, UNIVERSAL_TARGET);
  for (const extra of [['--build-number', '0'], ['--build-number', '1.2'], ['--target', 'x86_64-unknown-linux-gnu'],
    ['--mode', 'development'],
    ['--identity', 'Developer ID Application: Someone'], ['--unknown']]) {
    assert.throws(() => options([...args, ...extra]));
  }
  assert.throws(() => options([]), /Required/);
  assert.equal(options([...args, '--mode', 'development', '--identity', `Apple Development: Test (${TEAM})`]).mode, 'development');
});

test('Apple validation is explicit and requires external API credentials', () => {
  const validation = [...args, '--target', UNIVERSAL_TARGET, '--apple-validate',
    '--api-key', 'L7K28GVGR7', '--api-issuer', '3eb9c297-cce8-4c54-8ddd-8b214cce3104',
    '--api-key-file', '/external/AuthKey_L7K28GVGR7.p8'];
  assert.equal(options(validation).appleValidate, true);
  assert.throws(() => options([...args, '--apple-validate']), /universal distribution/);
  assert.throws(() => options([...args, '--target', UNIVERSAL_TARGET, '--apple-validate']), /api-key/);
  assert.throws(() => options([...validation.slice(0, -6), '--api-key', 'short',
    '--api-issuer', validation.at(-3), '--api-key-file', validation.at(-1)]), /key ID/);
});

test('build target maps to one Mach-O architecture and requires its Rust target', () => {
  assert.equal(expectedMachOArchitecture('aarch64-apple-darwin'), 'arm64');
  assert.equal(expectedMachOArchitecture('x86_64-apple-darwin'), 'x86_64');
  assert.throws(() => expectedMachOArchitecture('universal-apple-darwin'), /Unsupported/);
  assert.deepEqual(expectedMachOArchitectures(UNIVERSAL_TARGET), ['arm64', 'x86_64']);
  assert.equal(
    requireInstalledRustTarget('aarch64-apple-darwin\nx86_64-apple-darwin\n', 'x86_64-apple-darwin'),
    'x86_64-apple-darwin',
  );
  assert.throws(
    () => requireInstalledRustTarget('aarch64-apple-darwin\n', 'x86_64-apple-darwin'),
    /rustup target add x86_64-apple-darwin/,
  );
  assert.equal(rustHost('rustc 1.0\nhost: aarch64-apple-darwin\n'), 'aarch64-apple-darwin');
  assert.throws(() => rustHost('rustc 1.0\n'), /determine/);
  assert.equal(validateMachOArchitecture('x86_64', 'x86_64', 'helper'), 'x86_64');
  assert.throws(() => validateMachOArchitecture('arm64 x86_64', 'x86_64', 'helper'), /x86_64 only/);
  assert.throws(() => validateMachOArchitecture('arm64', 'x86_64', 'helper'), /x86_64 only/);
  assert.deepEqual(validateMachOArchitectures('x86_64 arm64', ['arm64', 'x86_64'], 'app'), ['arm64', 'x86_64']);
  assert.throws(() => validateMachOArchitectures('arm64', ['arm64', 'x86_64'], 'app'), /x86_64/);
  assert.equal(
    artifactDirectory('/artifacts', 'distribution', 'x86_64-apple-darwin', '2'),
    '/artifacts/distribution-x86_64-apple-darwin-2',
  );
  assert.equal(
    artifactDirectory('/artifacts', 'distribution', UNIVERSAL_TARGET, '3'),
    '/artifacts/distribution-universal-apple-darwin-3',
  );
});

test('universal bundles require matching resources and merge every native binary', () => {
  const resource = { path: 'Contents/Resources/icon.icns', native: false, sha256: 'same' };
  const binary = { path: 'Contents/MacOS/ousia', native: true, sha256: 'arm' };
  assert.deepEqual(compareBundleInventories([resource, binary], [resource, { ...binary, sha256: 'intel' }]), { mergedNative: [binary.path] });
  assert.throws(() => compareBundleInventories([resource, binary], [resource]), /differ/);
  assert.throws(() => compareBundleInventories([resource], [{ ...resource, sha256: 'different' }]), /differs/);
});

test('build environment strips secrets and development overrides', () => {
  const env = cleanEnvironment({ PATH: '/bin', HOME: '/home', OPENAI_API_KEY: 'secret',
    OUSIA_TEST_OVERRIDE: '/dev/model', RUSTFLAGS: 'unsafe', APPLE_API_KEY: 'secret' }, '/empty');
  assert.equal(env.HOME, '/home');
  assert.equal(env.OUSIA_APPSTORE_ENV_DIR, '/empty');
  for (const name of ['OPENAI_API_KEY', 'OUSIA_TEST_OVERRIDE', 'RUSTFLAGS', 'APPLE_API_KEY']) assert.equal(env[name], undefined);
  assert.throws(() => cleanEnvironment({ VITE_SECRET: 'secret' }, '/empty'), /VITE/);
});

test('profile must authorize the exact app, team, certificate and signing mode', () => {
  assert.equal(validateProfile(profile(), hash, 'distribution'), `${TEAM}.${BUNDLE}`);
  for (const change of [
    (p) => p.team = ['OTHER'], (p) => p.platform = ['iOS'],
    (p) => p.expires = '2000-01-01', (p) => p.certificates = [],
    (p) => p.entitlements['com.apple.application-identifier'] = `${TEAM}.*`,
    (p) => p.entitlements['com.apple.developer.team-identifier'] = 'OTHER',
    (p) => p.allDevices = true, (p) => p.devices = ['device'],
    (p) => p.entitlements['get-task-allow'] = true,
  ]) {
    const invalid = profile(); change(invalid);
    assert.throws(() => validateProfile(invalid, hash, 'distribution'));
  }
  assert.throws(() => validateProfile(profile(), hash, 'development'));
  const dev = profile(); dev.devices = ['device']; dev.entitlements['get-task-allow'] = true;
  assert.equal(validateProfile(dev, hash, 'development'), `${TEAM}.${BUNDLE}`);
});

test('staging preserves profile bytes and leaves download metadata on the original', {
  skip: process.platform !== 'darwin',
}, () => {
  const dir = mkdtempSync(join(tmpdir(), 'ousia-profile-test-'));
  try {
    const source = join(dir, 'download.provisionprofile');
    const app = join(dir, 'Ousia.app');
    const contents = join(app, 'Contents');
    mkdirSync(contents, { recursive: true });
    writeFileSync(source, Buffer.from([0, 255, 13, 10]));
    const mark = (path) => run('xattr', ['-w', 'com.apple.quarantine', '0081;65000000;test;', path]);
    mark(source);
    const staged = stageProfile(source, contents);
    assert.deepEqual(readFileSync(staged), readFileSync(source));
    assert.match(run('xattr', [source]), /com\.apple\.quarantine/);
    assertNoQuarantine(app);
    mark(staged);
    assert.throws(() => assertNoQuarantine(app), /embedded\.provisionprofile: com\.apple\.quarantine/);
  } finally { rmSync(dir, { recursive: true, force: true }); }
});

test('functional entitlements stay bounded and Keychain group is authorized', () => {
  const ent = entitlements(profile());
  assert.equal(ent['com.apple.security.app-sandbox'], true);
  assert.equal(ent['com.apple.security.network.server'], true);
  assert.deepEqual(ent['keychain-access-groups'], [`${TEAM}.${BUNDLE}`]);
  assert.equal(Object.keys(ent).length, 7);
  const bad = profile(); bad.entitlements['keychain-access-groups'] = ['OTHER.*'];
  assert.throws(() => entitlements(bad), /Keychain/);
});

test('identities require a valid private-key identity listing', () => {
  assert.equal(findIdentity(`  1) ${hash} "Apple Distribution: Example"`, 'Apple Distribution: Example'), hash);
  assert.throws(() => findIdentity('0 valid identities found', 'Example'), /private key/);
});

test('sign libraries, the sandbox-inheriting helper, then the app without recursive signing', () => {
  const helper = 'Ousia.app/Contents/MacOS/codex-code-mode-host';
  validateHelpers([helper], 'Ousia.app');
  assert.throws(() => validateHelpers([], 'Ousia.app'), /exactly/);
  assert.throws(() => validateHelpers([helper, 'unknown'], 'Ousia.app'), /exactly/);
  assert.deepEqual(HELPER_ENTITLEMENTS, { 'com.apple.security.app-sandbox': true, 'com.apple.security.inherit': true });
  const plan = signingPlan(['lib.dylib'], 'Ousia.app', 'identity', 'main.plist', [helper], 'helper.plist');
  assert.deepEqual(plan.map((command) => command.at(-1)), ['lib.dylib', helper, 'Ousia.app']);
  assert.equal(plan[0].includes('--entitlements'), false);
  assert.equal(plan[1].includes('helper.plist'), true);
  assert.equal(plan[2].includes('main.plist'), true);
  assert.equal(plan.flat().includes('--deep'), false);
});

test('deployment targets reject newer runtime even when app plist says 13', () => {
  assert.equal(deploymentVersion('cmd LC_BUILD_VERSION\n minos 13.0\n sdk 26.5', 'helper'), '13.0');
  assert.equal(deploymentVersion('cmd LC_BUILD_VERSION\n minos 13.3\n sdk 26.5', 'helper'), '13.3');
  assert.equal(deploymentVersion('cmd LC_BUILD_VERSION\n minos 13.0.1\n sdk 26.5', 'helper'), '13.0.1');
  assert.equal(deploymentVersion('cmd LC_VERSION_MIN_MACOSX\n version 12.0', 'helper'), '12.0');
  for (const target of ['13.4', '14.0', '13.3.1']) assert.throws(() => deploymentVersion(`cmd LC_BUILD_VERSION\n minos ${target}`, 'helper'));
  assert.throws(() => deploymentVersion('cmd LC_ID_DYLIB\n version 13.0', 'helper'));
});

test('bundle-relative dependencies resolve and cannot escape through symlinks', () => {
  const dir = mkdtempSync(join(tmpdir(), 'ousia-path-test-'));
  try {
    const app = join(dir, 'Ousia.app'); mkdirSync(app);
    const main = join(app, 'ousia'); writeFileSync(main, '');
    const lib = join(app, 'lib.dylib'); writeFileSync(lib, '');
    const entries = [{ file: main, dependencies: ['@rpath/lib.dylib'], rpaths: ['@loader_path'] }];
    verifyLoadPaths(entries, app, main);
    rmSync(lib); assert.throws(() => verifyLoadPaths(entries, app, main), /Unresolved/);
    const outside = join(dir, 'external.dylib'); writeFileSync(outside, ''); symlinkSync(outside, lib);
    assert.throws(() => verifyLoadPaths(entries, app, main), /escaping/);
  } finally { rmSync(dir, { recursive: true, force: true }); }
});

test('failed subprocess is never reported as successful', () => {
  assert.throws(() => run(process.execPath, ['-e', 'process.exit(7)']), /failed/);
  assert.throws(() => run('/no-such-ousia-tool', []), /failed/);
});

test('App Store overlay leaves the normal build separate', () => {
  const base = JSON.parse(readFileSync(new URL('../src-tauri/tauri.conf.json', import.meta.url)));
  const store = JSON.parse(readFileSync(new URL('../src-tauri/tauri.appstore.conf.json', import.meta.url)));
  assert.deepEqual(store.build.features, ['app-store']);
  assert.deepEqual(store.bundle.targets, ['app']);
  assert.equal(store.mainBinaryName, 'ousia');
  assert.equal(store.bundle.macOS.minimumSystemVersion, MIN_MACOS);
  assert.equal(base.build.features?.includes('app-store') ?? false, false);
  const cargo = readFileSync(new URL('../src-tauri/Cargo.toml', import.meta.url), 'utf8');
  const script = readFileSync(new URL('./appstore-build.mjs', import.meta.url), 'utf8');
  assert.equal((cargo.match(/^\[\[bin\]\]/gm) ?? []).length, 2);
  assert.match(cargo, /name = "ousia"\npath = "src\/main.rs"/);
  assert.match(script, /'--no-default-features'/);
  assert.match(script, /'--bundles', 'app', '--no-sign'/);
  assert.match(script, /run\('ditto', \[builtApp, destination\]/);
  assert.match(script, /partialOut = join\(stage, 'release-output'\)/);
  assert.match(script, /run\('lipo', \['-create'/);
  assert.ok(script.indexOf('const comparison = mergeUniversalBundles(')
    < script.lastIndexOf('signAndVerifyBundle(bundle,'));
});

test('Codex checkout must match the pinned gitlink and be clean', () => {
  const revision = '3c837e568c24e4281bba4abdf3bc3c398f3fff13';
  const listing = `160000 commit ${revision}\tcodex`;
  assert.equal(validateCodex(listing, `${revision}\n`, ''), revision);
  assert.throws(() => validateCodex(listing, 'a'.repeat(40), ''), /differs/);
  assert.throws(() => validateCodex(listing, revision, ' M file'), /clean/);
  assert.throws(() => validateCodex('', revision, ''), /gitlink/);
});

test('Apple validation requires a clean source tree while diagnostics record changes', () => {
  assert.deepEqual(validateSourceState('', true), []);
  assert.deepEqual(validateSourceState(' M script.mjs\n?? slice.md\n', false), [' M script.mjs', '?? slice.md']);
  assert.throws(() => validateSourceState(' M script.mjs\n', true), /clean repository/);
});

test('macOS icon requires a complete 512 pt @2x ICNS representation', () => {
  const icon = (...types) => {
    const entries = types.map((type) => {
      const entry = Buffer.alloc(8);
      entry.write(type, 0, 4, 'ascii');
      entry.writeUInt32BE(8, 4);
      return entry;
    });
    const header = Buffer.alloc(8);
    header.write('icns', 0, 4, 'ascii');
    header.writeUInt32BE(8 + entries.reduce((total, entry) => total + entry.length, 0), 4);
    return Buffer.concat([header, ...entries]);
  };
  assert.deepEqual(validateIcns(icon('ic09', 'ic10')), ['ic09', 'ic10']);
  assert.throws(() => validateIcns(icon('ic09')), /512 pt @2x/);
  assert.throws(() => validateIcns(Buffer.from('not an icon')), /valid ICNS/);
  const truncated = icon('ic10'); truncated.writeUInt32BE(20, 12);
  assert.throws(() => validateIcns(truncated), /invalid ic10/);
});

test('profile parser reads plist data without exporting certificate material', () => {
  const xml = '<?xml version="1.0"?><plist version="1.0"><dict><key>ExpirationDate</key><date>2099-01-01T00:00:00Z</date><key>DeveloperCertificates</key><array><data>dGVzdA==</data></array></dict></plist>';
  const parsed = JSON.parse(run('python3', ['scripts/appstore-profile.py'], { input: xml }));
  assert.equal(parsed.expires, '2099-01-01T00:00:00Z');
  assert.equal(parsed.certificates[0], 'A94A8FE5CCB19BA61C4C0873D391E987982FBBD3');
});
