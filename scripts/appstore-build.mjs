import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync, mkdtempSync, mkdirSync, readdirSync, lstatSync, realpathSync, rmSync, existsSync, renameSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve, relative, isAbsolute } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { checkCodexRelease } from './codex-release.mjs';
import { codexV8Environment } from './codex-v8.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
export const TEAM = 'XUTMJDN8V6';
export const BUNDLE = 'com.ousialabs.ousia';
export const MIN_MACOS = '13.3';
export const TARGET_ARCHITECTURES = {
  'aarch64-apple-darwin': 'arm64',
  'x86_64-apple-darwin': 'x86_64',
};
export const UNIVERSAL_TARGET = 'universal-apple-darwin';
export const UNIVERSAL_ARCHITECTURES = ['arm64', 'x86_64'];
export const UNIVERSAL_INPUT_TARGETS = ['aarch64-apple-darwin', 'x86_64-apple-darwin'];
const DEFAULT_TARGET = 'aarch64-apple-darwin';

export function options(args) {
  const result = { target: DEFAULT_TARGET, mode: 'distribution', preflight: false, appleValidate: false };
  const accepted = ['profile', 'build-number', 'identity', 'installer-identity', 'target', 'mode', 'compliance',
    'api-key', 'api-issuer', 'api-key-file'];
  for (let i = 0; i < args.length; i++) {
    if (args[i] === '--preflight') { result.preflight = true; continue; }
    if (args[i] === '--apple-validate') { result.appleValidate = true; continue; }
    const key = args[i].replace(/^--/, '');
    if (!args[i].startsWith('--') || !accepted.includes(key) || !args[i + 1] || args[i + 1].startsWith('--')) {
      throw new Error(`Unknown or incomplete argument: ${args[i]}`);
    }
    result[key] = args[++i];
  }
  for (const key of ['profile', 'build-number']) if (!result[key]) throw new Error(`Required: --${key}`);
  if (!/^[1-9]\d{0,8}$/.test(result['build-number'])) throw new Error('Build number must be a positive integer (up to nine digits).');
  if (!Object.hasOwn(TARGET_ARCHITECTURES, result.target) && result.target !== UNIVERSAL_TARGET) {
    throw new Error('Target must be aarch64-apple-darwin, x86_64-apple-darwin, or universal-apple-darwin.');
  }
  if (!['distribution', 'development'].includes(result.mode)) throw new Error('Mode must be distribution or development.');
  result.identity ||= result.mode === 'distribution' ? `Apple Distribution: ROBIN SRIRAL (${TEAM})` : '';
  result['installer-identity'] ||= `3rd Party Mac Developer Installer: ROBIN SRIRAL (${TEAM})`;
  if (!result.identity) throw new Error('Development mode requires --identity with an Apple Development identity.');
  if (!result.identity.startsWith(result.mode === 'distribution' ? 'Apple Distribution:' : 'Apple Development:')
    || !result.identity.endsWith(`(${TEAM})`)) throw new Error('Application identity must match the signing mode and team.');
  if (!result['installer-identity'].startsWith('3rd Party Mac Developer Installer:')
    || !result['installer-identity'].endsWith(`(${TEAM})`)) throw new Error('Installer identity must match the App Store team.');
  if (result.appleValidate) {
    if (result.target !== UNIVERSAL_TARGET || result.mode !== 'distribution') {
      throw new Error('Apple validation is only available for a universal distribution build.');
    }
    for (const key of ['api-key', 'api-issuer', 'api-key-file']) {
      if (!result[key]) throw new Error(`Apple validation requires --${key}.`);
    }
    if (!/^[A-Z0-9]{10}$/.test(result['api-key'])) throw new Error('App Store Connect API key ID is invalid.');
    if (!/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i.test(result['api-issuer'])) {
      throw new Error('App Store Connect API issuer ID is invalid.');
    }
  }
  return result;
}

export function cleanEnvironment(source, emptyEnvDir) {
  if (Object.keys(source).some((key) => key.startsWith('VITE_'))) throw new Error('Unset VITE_* variables before the App Store build.');
  const env = {};
  for (const key of ['PATH', 'HOME', 'USER', 'LOGNAME', 'TMPDIR', 'DEVELOPER_DIR']) {
    if (source[key]) env[key] = source[key];
  }
  return { ...env, LANG: 'en_US.UTF-8', LC_ALL: 'en_US.UTF-8',
    MACOSX_DEPLOYMENT_TARGET: MIN_MACOS, OUSIA_APPSTORE_ENV_DIR: emptyEnvDir,
    CARGO_TARGET_DIR: join(root, 'src-tauri/target/appstore') };
}

export function run(command, args, { env, cwd = root, input, inherit = false } = {}) {
  const result = spawnSync(command, args, { cwd, env, input, encoding: 'utf8',
    maxBuffer: 32 * 1024 * 1024, stdio: inherit ? 'inherit' : 'pipe' });
  if (result.error || result.status !== 0) throw new Error(`${command} failed: ${result.error?.message || result.stderr || result.signal || result.status}`);
  return result.stdout || '';
}

export function validateProfile(profile, identityHash, mode, now = Date.now()) {
  if (!profile.team.includes(TEAM)) throw new Error('Provisioning profile team mismatch.');
  if (!profile.platform.includes('OSX')) throw new Error('A macOS provisioning profile is required.');
  if (!Number.isFinite(Date.parse(profile.expires)) || Date.parse(profile.expires) <= now) throw new Error('Provisioning profile has expired.');
  const ent = profile.entitlements;
  const appId = ent['com.apple.application-identifier'];
  if (appId !== `${TEAM}.${BUNDLE}` || ent['com.apple.developer.team-identifier'] !== TEAM) throw new Error('Provisioning profile application/team identifiers do not match Ousia.');
  if (!profile.certificates.includes(identityHash.toUpperCase())) throw new Error('Selected signing identity is not allowed by the profile.');
  const development = ent['get-task-allow'] === true || ent['com.apple.security.get-task-allow'] === true;
  if (profile.allDevices || (mode === 'distribution' && (development || profile.devices.length))
    || (mode === 'development' && (!development || !profile.devices.length))) throw new Error('Provisioning profile is not valid for the requested distribution/development mode.');
  return appId;
}

export function entitlements(profile) {
  const appId = profile.entitlements['com.apple.application-identifier'];
  const groups = profile.entitlements['keychain-access-groups'] ?? [];
  const prefix = `${TEAM}.`;
  if (!groups.some((group) => group === appId || group === `${prefix}*`)) throw new Error('Profile does not authorize the application Keychain group.');
  return {
    'com.apple.security.app-sandbox': true,
    'com.apple.security.network.client': true,
    'com.apple.security.network.server': true,
    'com.apple.security.files.user-selected.read-write': true,
    'com.apple.application-identifier': appId,
    'com.apple.developer.team-identifier': TEAM,
    'keychain-access-groups': [appId],
  };
}

export const HELPER_ENTITLEMENTS = {
  'com.apple.security.app-sandbox': true,
  'com.apple.security.inherit': true,
};

export function signingPlan(libraries, app, identity, mainEntitlements, helpers = [], helperEntitlements) {
  if (helpers.length && !helperEntitlements) throw new Error('Helper entitlements are required.');
  return [
    ...libraries.map((path) => ['--force', '--sign', identity, path]),
    ...helpers.map((path) => ['--force', '--sign', identity, '--entitlements', helperEntitlements, path]),
    ['--force', '--sign', identity, '--entitlements', mainEntitlements, app],
  ];
}

export function validateHelpers(helpers, app) {
  const expected = join(app, 'Contents/MacOS/codex-code-mode-host');
  if (helpers.length !== 1 || helpers[0] !== expected) {
    throw new Error('The bundle must contain exactly the upstream Code Mode helper beside Ousia.');
  }
}

export function validateCodex(expectedListing, actualRevision, status) {
  const expected = expectedListing.match(/^160000 commit ([0-9a-f]{40})\tcodex$/)?.[1];
  if (!expected) throw new Error('The repository does not pin codex as a gitlink.');
  if (actualRevision.trim() !== expected) throw new Error(`Codex checkout differs from pinned revision ${expected}.`);
  if (status.trim()) throw new Error('Codex checkout must be clean.');
  return expected;
}

export function validateSourceState(status, requireClean) {
  const entries = status.split('\n').filter(Boolean);
  if (requireClean && entries.length) {
    throw new Error('Apple validation requires a clean repository. Commit or remove every tracked and untracked change first.');
  }
  return entries;
}

export function validateIcns(data) {
  const buffer = Buffer.isBuffer(data) ? data : Buffer.from(data);
  if (buffer.length < 8 || buffer.toString('ascii', 0, 4) !== 'icns') {
    throw new Error('macOS app icon is not a valid ICNS file.');
  }
  const totalLength = buffer.readUInt32BE(4);
  if (totalLength !== buffer.length) throw new Error('macOS app icon has an invalid ICNS length.');
  const representations = [];
  let offset = 8;
  while (offset < totalLength) {
    if (offset + 8 > totalLength) throw new Error('macOS app icon has a truncated ICNS entry.');
    const type = buffer.toString('ascii', offset, offset + 4);
    const length = buffer.readUInt32BE(offset + 4);
    if (length < 8 || offset + length > totalLength) {
      throw new Error(`macOS app icon has an invalid ${type || 'unknown'} ICNS entry.`);
    }
    representations.push(type);
    offset += length;
  }
  if (!representations.includes('ic10')) {
    throw new Error('macOS app icon must contain a 512 pt @2x (1024 x 1024) ICNS representation.');
  }
  return representations;
}

function externalFile(path) {
  const actual = realpathSync(resolve(path));
  const rel = relative(root, actual);
  if (!rel.startsWith('..') && !isAbsolute(rel)) throw new Error('Signing inputs must be outside the repository.');
  return actual;
}

export function stageProfile(source, stage) {
  // Copy only the signed bytes. Tauri also copies download attributes from its input.
  const path = join(stage, 'embedded.provisionprofile');
  writeFileSync(path, readFileSync(source), { flag: 'wx', mode: 0o644 });
  return path;
}

export function assertNoQuarantine(app, env) {
  const entry = run('xattr', ['-r', app], { env }).split('\n')
    .find((line) => line.endsWith(': com.apple.quarantine'));
  if (entry) throw new Error(`App Store packaging blocked by quarantine attribute: ${entry}`);
}

function files(directory) {
  return readdirSync(directory).flatMap((name) => {
    const path = join(directory, name);
    const stat = lstatSync(path);
    if (stat.isSymbolicLink()) return [];
    return stat.isDirectory() ? files(path) : [path];
  });
}

function strictFiles(directory, rootDirectory = directory) {
  return readdirSync(directory).flatMap((name) => {
    const path = join(directory, name);
    const stat = lstatSync(path);
    if (stat.isSymbolicLink()) {
      throw new Error(`Universal bundle contains a symbolic link: ${relative(rootDirectory, path)}`);
    }
    return stat.isDirectory() ? strictFiles(path, rootDirectory) : [path];
  });
}

function sha256(path) {
  return createHash('sha256').update(readFileSync(path)).digest('hex');
}

export function compareBundleInventories(armEntries, intelEntries) {
  const map = (entries, name) => {
    const result = new Map();
    for (const entry of entries) {
      if (result.has(entry.path)) throw new Error(`Duplicate ${name} bundle entry: ${entry.path}`);
      result.set(entry.path, entry);
    }
    return result;
  };
  const arm = map(armEntries, 'ARM64');
  const intel = map(intelEntries, 'Intel');
  const all = [...new Set([...arm.keys(), ...intel.keys()])].sort();
  const mergedNative = [];
  for (const path of all) {
    const left = arm.get(path);
    const right = intel.get(path);
    if (!left || !right) {
      throw new Error(`Architecture bundles differ at ${path}: ${left ? 'ARM64 only' : 'Intel only'}`);
    }
    if (left.native !== right.native) throw new Error(`Bundle entry type differs between architectures: ${path}`);
    if (left.native) {
      mergedNative.push(path);
    } else if (left.sha256 !== right.sha256) {
      throw new Error(`Non-native bundle resource differs between architectures: ${path}`);
    }
  }
  return { mergedNative };
}

function removeBundleSignature(app) {
  rmSync(join(app, 'Contents/_CodeSignature'), { recursive: true, force: true });
}

function bundleInventory(app, env, strict = false) {
  const inventory = (strict ? strictFiles(app) : files(app))
    .filter((path) => !relative(app, path).startsWith(`Contents/_CodeSignature/`));
  return inventory.map((path) => ({
    absolutePath: path,
    path: relative(app, path),
    native: run('file', ['-b', path], { env }).includes('Mach-O'),
    sha256: sha256(path),
  }));
}

function writePlist(path, value, env) {
  writeFileSync(path, JSON.stringify(value), { mode: 0o600 });
  run('plutil', ['-convert', 'xml1', path], { env });
}

export function findIdentity(output, name) {
  const line = output.split('\n').find((line) => line.includes(`"${name}"`));
  const hash = line?.match(/\b[A-Fa-f0-9]{40}\b/)?.[0];
  if (!hash) throw new Error(`No valid identity with a private key: ${name}`);
  return hash;
}

export function deploymentVersion(loads, path) {
  const deployment = loads.match(/cmd LC_BUILD_VERSION[\s\S]*?minos (\S+)/)?.[1]
    ?? loads.match(/cmd LC_VERSION_MIN_MACOSX[\s\S]*?version (\S+)/)?.[1];
  const parts = deployment?.split('.').map(Number);
  const maximum = MIN_MACOS.split('.').map(Number);
  const newer = parts && parts.some((part, index) => {
    const expected = maximum[index] ?? 0;
    if (part === expected) return false;
    return parts.slice(0, index).every((value, prior) => value === (maximum[prior] ?? 0)) && part > expected;
  });
  if (!parts || parts.some((part) => !Number.isFinite(part)) || newer) {
    throw new Error(`Runtime requires newer than macOS ${MIN_MACOS} or has no deployment target: ${path}: ${deployment ?? 'unknown'}`);
  }
  return deployment;
}

export function expectedMachOArchitecture(target) {
  const architecture = TARGET_ARCHITECTURES[target];
  if (!architecture) throw new Error(`Unsupported App Store target: ${target}`);
  return architecture;
}

export function expectedMachOArchitectures(target) {
  if (target === UNIVERSAL_TARGET) return [...UNIVERSAL_ARCHITECTURES];
  return [expectedMachOArchitecture(target)];
}

export function requireInstalledRustTarget(output, target) {
  const installed = output.split('\n').map((line) => line.trim()).filter(Boolean);
  if (!installed.includes(target)) {
    throw new Error(`Rust target ${target} is not installed. Run: rustup target add ${target}`);
  }
  return target;
}

export function rustHost(output) {
  const host = output.split('\n').find((line) => line.startsWith('host: '))?.slice(6).trim();
  if (!host) throw new Error('Could not determine the Rust host target.');
  return host;
}

export function validateMachOArchitecture(archs, expectedArchitecture, path) {
  if (archs !== expectedArchitecture) {
    throw new Error(`Expected ${expectedArchitecture} only: ${path}: ${archs}`);
  }
  return archs;
}

export function validateMachOArchitectures(archs, expectedArchitectures, path) {
  const actual = [...new Set(archs.trim().split(/\s+/).filter(Boolean))].sort();
  const expected = [...new Set(expectedArchitectures)].sort();
  if (JSON.stringify(actual) !== JSON.stringify(expected)) {
    throw new Error(`Expected Mach-O architectures ${expected.join(' and ')}: ${path}: ${actual.join(' ') || 'none'}`);
  }
  return actual;
}

export function artifactDirectory(rootDirectory, mode, target, buildNumber) {
  expectedMachOArchitectures(target);
  return join(rootDirectory, `${mode}-${target}-${buildNumber}`);
}

export function inspectMachO(path, env, expectedArchitecture) {
  const archs = run('lipo', ['-archs', path], { env }).trim();
  validateMachOArchitecture(archs, expectedArchitecture, path);
  const loads = run('otool', ['-l', path], { env });
  const deployment = deploymentVersion(loads, path);
  const dependencies = run('otool', ['-L', path], { env }).split('\n').slice(1)
    .map((line) => line.trim().split(' (')[0]).filter(Boolean);
  for (const dependency of dependencies) {
    if (!['/System/Library/', '/usr/lib/', '@rpath/', '@loader_path/', '@executable_path/'].some((prefix) => dependency.startsWith(prefix))) {
      throw new Error(`External library reference in ${path}: ${dependency}`);
    }
  }
  const rpaths = [...loads.matchAll(/cmd LC_RPATH\s+cmdsize \d+\s+path (.+?) \(offset/g)].map((match) => match[1]);
  if (rpaths.some((path) => !path.startsWith('@loader_path') && !path.startsWith('@executable_path'))) throw new Error(`External rpath in ${path}`);
  return { file: path, archs, deployment, dependencies, rpaths };
}

export function inspectUniversalMachO(path, env, expectedArchitectures = UNIVERSAL_ARCHITECTURES) {
  const archs = validateMachOArchitectures(run('lipo', ['-archs', path], { env }), expectedArchitectures, path);
  const sliceRoot = mkdtempSync(join(tmpdir(), 'ousia-macho-slices-'));
  try {
    const slices = {};
    for (const architecture of archs) {
      const slice = join(sliceRoot, architecture);
      run('lipo', [path, '-thin', architecture, '-output', slice], { env });
      const inspected = inspectMachO(slice, env, architecture);
      slices[architecture] = {
        deployment: inspected.deployment,
        dependencies: inspected.dependencies,
        rpaths: inspected.rpaths,
      };
    }
    return { file: path, archs, slices };
  } finally {
    rmSync(sliceRoot, { recursive: true, force: true });
  }
}

function mergeUniversalBundles(armApp, intelApp, outputApp, env) {
  const armInventory = bundleInventory(armApp, env, true);
  const intelInventory = bundleInventory(intelApp, env, true);
  const comparison = compareBundleInventories(armInventory, intelInventory);
  run('ditto', [armApp, outputApp], { env });
  removeBundleSignature(outputApp);
  for (const path of comparison.mergedNative) {
    const output = join(outputApp, path);
    const merged = `${output}.universal`;
    run('lipo', ['-create', join(armApp, path), join(intelApp, path), '-output', merged], { env });
    renameSync(merged, output);
    validateMachOArchitectures(run('lipo', ['-archs', output], { env }), UNIVERSAL_ARCHITECTURES, output);
  }
  return comparison;
}

export function verifyLoadPaths(entries, app, mainExecutable) {
  const executables = entries.filter((entry) => !entry.file.endsWith('.dylib'));
  const expand = (value, loader, executable) => value
    .replace(/^@loader_path(?=\/|$)/, dirname(loader))
    .replace(/^@executable_path(?=\/|$)/, dirname(executable));
  for (const entry of entries) {
    const contexts = entry.file.endsWith('.dylib') ? executables : [entry];
    for (const dependency of entry.dependencies) {
      if (dependency.startsWith('/System/Library/') || dependency.startsWith('/usr/lib/')) continue;
      const candidates = contexts.flatMap((executable) => {
        const paths = [...entry.rpaths.map((rpath) => expand(rpath, entry.file, executable.file)),
          ...executable.rpaths.map((rpath) => expand(rpath, executable.file, executable.file))];
        return dependency.startsWith('@rpath/')
          ? paths.map((path) => join(path, dependency.slice(7)))
          : [expand(dependency, entry.file, executable.file || mainExecutable)];
      });
      if (!candidates.some((path) => {
        if (!existsSync(path)) return false;
        const rel = relative(realpathSync(app), realpathSync(path));
        return rel !== '..' && !rel.startsWith(`../`) && !isAbsolute(rel);
      })) throw new Error(`Unresolved or escaping bundle dependency: ${entry.file}: ${dependency}`);
    }
  }
}

function configuredBundle(opt, profilePath, infoPlist) {
  const config = JSON.parse(readFileSync(join(root, 'src-tauri/tauri.appstore.conf.json'), 'utf8'));
  config.bundle.macOS = { ...config.bundle.macOS, bundleVersion: opt['build-number'],
    infoPlist, files: { 'embedded.provisionprofile': profilePath } };
  return config;
}

async function buildArchitectureApp(target, stage, env, config) {
  env = { ...env, ...codexV8Environment(root, target) };
  const cli = join(root, 'node_modules/@tauri-apps/cli/tauri.js');
  // Tauri signs the app before the Intel helper. Sign inside out after assembly.
  run(process.execPath, [cli, 'build', '--target', target, '--bundles', 'app', '--no-sign',
    '--config', JSON.stringify(config), '--', '--locked', '--no-default-features'], { env, inherit: true });
  const builtApp = join(env.CARGO_TARGET_DIR, target, 'release/bundle/macos/Ousia.app');
  const destination = join(stage, 'architecture-inputs', target, 'Ousia.app');
  mkdirSync(dirname(destination), { recursive: true });
  run('ditto', [builtApp, destination], { env });
  return destination;
}

function assertBundleMetadata(app, opt, profilePath, env) {
  const inventory = files(app);
  if (inventory.some((path) => /(?:\.p8|\.p12|auth\.json|\.env(?:\..*)?)$/.test(path))) {
    throw new Error('Unexpected credential/environment artifact in bundle.');
  }
  const info = JSON.parse(run('plutil', ['-convert', 'json', '-o', '-', join(app, 'Contents/Info.plist')], { env }));
  const mainExecutable = join(app, 'Contents/MacOS', info.CFBundleExecutable);
  if (info.CFBundleIdentifier !== BUNDLE || info.CFBundleVersion !== opt['build-number']
    || info.LSMinimumSystemVersion !== MIN_MACOS || !existsSync(mainExecutable)) {
    throw new Error('Bundled application metadata does not match the release configuration.');
  }
  if (!readFileSync(join(app, 'Contents/embedded.provisionprofile')).equals(readFileSync(profilePath))) {
    throw new Error('Embedded profile differs from validated profile.');
  }
  const iconName = info.CFBundleIconFile?.endsWith('.icns')
    ? info.CFBundleIconFile
    : `${info.CFBundleIconFile || 'icon'}.icns`;
  validateIcns(readFileSync(join(app, 'Contents/Resources', iconName)));
  return { inventory, info, mainExecutable };
}

function nativeBundleParts(app, metadata, env, strict = false) {
  const inventory = bundleInventory(app, env, strict);
  const binaries = inventory.filter((entry) => entry.native).map((entry) => entry.absolutePath);
  if (!binaries.includes(metadata.mainExecutable)) throw new Error('The main executable is not a Mach-O file.');
  const libraries = binaries.filter((path) => path.endsWith('.dylib'));
  const helpers = binaries.filter((path) => !libraries.includes(path) && path !== metadata.mainExecutable);
  validateHelpers(helpers, app);
  return { binaries, libraries, helpers };
}

function inspectSingleBundle(app, opt, profilePath, env) {
  const metadata = assertBundleMetadata(app, opt, profilePath, env);
  const parts = nativeBundleParts(app, metadata, env);
  const expectedArchitecture = expectedMachOArchitecture(opt.target);
  const inspected = parts.binaries.map((path) => inspectMachO(path, env, expectedArchitecture));
  verifyLoadPaths(inspected, app, metadata.mainExecutable);
  return { ...metadata, ...parts, inspected };
}

function inspectUniversalBundle(app, opt, profilePath, env) {
  const metadata = assertBundleMetadata(app, opt, profilePath, env);
  const parts = nativeBundleParts(app, metadata, env, true);
  const inspected = parts.binaries.map((path) => {
    const relativePath = relative(app, path);
    return { ...inspectUniversalMachO(path, env), relativePath };
  });
  for (const architecture of UNIVERSAL_ARCHITECTURES) {
    const sliceEntries = inspected.filter((entry) => entry.slices[architecture]).map((entry) => ({
      file: entry.file,
      dependencies: entry.slices[architecture].dependencies,
      rpaths: entry.slices[architecture].rpaths,
    }));
    verifyLoadPaths(sliceEntries, app, metadata.mainExecutable);
  }
  return { ...metadata, ...parts, inspected };
}

function signAndVerifyBundle(bundle, app, identity, mainEntitlements, mainPlist, env) {
  const helperPlist = join(dirname(mainPlist), 'helper-entitlements.plist');
  writeFileSync(helperPlist, JSON.stringify(HELPER_ENTITLEMENTS));
  run('plutil', ['-convert', 'xml1', helperPlist], { env });
  for (const command of signingPlan(bundle.libraries, app, identity, mainPlist, bundle.helpers, helperPlist)) {
    run('codesign', command, { env });
  }
  for (const path of [...bundle.binaries, app]) run('codesign', ['--verify', '--strict', '--verbose=2', path], { env });
  for (const path of [...bundle.binaries, app]) {
    const signature = spawnSync('codesign', ['-dv', '--verbose=4', path], { env, encoding: 'utf8' });
    if (signature.status !== 0 || !signature.stderr.split('\n').includes(`TeamIdentifier=${TEAM}`)) {
      throw new Error(`Incorrect signature team: ${path}`);
    }
  }
  for (const [path, expected] of [[app, mainEntitlements], ...bundle.helpers.map((path) => [path, HELPER_ENTITLEMENTS])]) {
    const xml = run('codesign', ['-d', '--entitlements', ':-', path], { env });
    const actual = JSON.parse(run('plutil', ['-convert', 'json', '-o', '-', '--', '-'], { env, input: xml }));
    if (JSON.stringify(Object.entries(actual).sort()) !== JSON.stringify(Object.entries(expected).sort())) {
      throw new Error(`Entitlements differ after signing: ${path}`);
    }
  }
}

function validatePackageWithApple(pkg, opt, keySource, stage, env) {
  const privateKeys = join(stage, 'private_keys');
  mkdirSync(privateKeys, { recursive: true });
  const keyDestination = join(privateKeys, `AuthKey_${opt['api-key']}.p8`);
  writeFileSync(keyDestination, readFileSync(keySource), { mode: 0o600 });
  run('xcrun', ['altool', '--validate-app', '-f', pkg, '-t', 'macos', '--apiKey', opt['api-key'],
    '--apiIssuer', opt['api-issuer'], '--output-format', 'json'], { env, cwd: stage, inherit: true });
  rmSync(keyDestination, { force: true });
  return 'passed';
}

export async function build(args) {
  const opt = options(args);
  if (process.platform !== 'darwin') throw new Error('App Store signing requires macOS.');
  const stage = mkdtempSync(join(tmpdir(), 'ousia-appstore-'));
  let partialOut;
  let host;
  try {
    const envDir = join(stage, 'env');
    mkdirSync(envDir);
    const env = cleanEnvironment(process.env, envDir);
    const buildTargets = opt.target === UNIVERSAL_TARGET ? UNIVERSAL_INPUT_TARGETS : [opt.target];
    const installedTargets = run('rustup', ['target', 'list', '--installed'], { env });
    for (const target of buildTargets) requireInstalledRustTarget(installedTargets, target);
    host = rustHost(run('rustc', ['-vV'], { env }));
    const profilePath = externalFile(opt.profile);
    const stagedProfile = stageProfile(profilePath, stage);
    const apiKeyPath = opt.appleValidate ? externalFile(opt['api-key-file']) : undefined;
    if (apiKeyPath && !readFileSync(apiKeyPath, 'utf8').includes('-----BEGIN PRIVATE KEY-----')) {
      throw new Error('App Store Connect API key file is not a PKCS#8 private key.');
    }
    const decoded = run('security', ['cms', '-D', '-i', stagedProfile], { env });
    const profile = JSON.parse(run('python3', [join(root, 'scripts/appstore-profile.py')], { env, input: decoded }));
    const identities = run('security', ['find-identity', '-v'], { env });
    const identityHash = findIdentity(identities, opt.identity);
    validateProfile(profile, identityHash, opt.mode);
    if (opt.mode === 'distribution') findIdentity(identities, opt['installer-identity']);
    const mainEntitlements = entitlements(profile);
    checkCodexRelease(root);
    const codexRevision = validateCodex(
      run('git', ['ls-tree', 'HEAD', '--', 'codex'], { env }).trim(),
      run('git', ['-C', 'codex', 'rev-parse', 'HEAD'], { env }),
      run('git', ['-C', 'codex', 'status', '--porcelain'], { env }),
    );
    const sourceStatus = validateSourceState(run('git', ['status', '--porcelain'], { env }), opt.appleValidate);
    const iconRepresentations = validateIcns(readFileSync(join(root, 'src-tauri/icons/icon.icns')));
    const report = { mode: opt.mode, target: opt.target, architectures: expectedMachOArchitectures(opt.target),
      buildTargets, buildHost: host,
      team: TEAM, bundle: BUNDLE,
      buildNumber: opt['build-number'], profile: { name: profile.name, uuid: profile.uuid, expires: profile.expires },
      identity: opt.identity,
      sourceRevision: run('git', ['rev-parse', 'HEAD'], { env }).trim(),
      sourceStatus,
      codexRevision,
      lockSha256: sha256(join(root, 'src-tauri/Cargo.lock')),
      iconRepresentations,
      entitlements: mainEntitlements, sandboxExecution: 'not tested', appleValidation: 'not requested' };
    if (opt.preflight) { console.log(JSON.stringify(report, null, 2)); return; }
    if (!opt.compliance) throw new Error('Supply --compliance with an externally reviewed encryption determination JSON; no exemption is assumed.');
    const compliance = JSON.parse(readFileSync(externalFile(opt.compliance), 'utf8'));
    if (typeof compliance.usesNonExemptEncryption !== 'boolean' || !compliance.rationale?.trim()) throw new Error('Compliance input needs usesNonExemptEncryption (boolean) and a reviewed rationale.');
    const out = artifactDirectory(join(root, 'release-artifacts'), opt.mode, opt.target, opt['build-number']);
    if (existsSync(out)) throw new Error(`Output already exists; choose a new build number: ${out}`);
    partialOut = join(stage, 'release-output');
    const mainPlist = join(stage, 'main.plist');
    const infoPlist = join(stage, 'info.plist');
    writePlist(mainPlist, mainEntitlements, env);
    writePlist(infoPlist, { ITSAppUsesNonExemptEncryption: compliance.usesNonExemptEncryption,
      ...(compliance.documentationCode ? { ITSEncryptionExportComplianceCode: compliance.documentationCode } : {}) }, env);
    const config = configuredBundle(opt, stagedProfile, infoPlist);
    mkdirSync(partialOut, { recursive: true });
    const app = join(partialOut, 'Ousia.app');
    let bundle;
    if (opt.target === UNIVERSAL_TARGET) {
      const armApp = await buildArchitectureApp(UNIVERSAL_INPUT_TARGETS[0], stage, env, config);
      const intelApp = await buildArchitectureApp(UNIVERSAL_INPUT_TARGETS[1], stage, env, config);
      const comparison = mergeUniversalBundles(armApp, intelApp, app, env);
      bundle = inspectUniversalBundle(app, opt, profilePath, env);
      report.universalAssembly = comparison;
    } else {
      const builtApp = await buildArchitectureApp(opt.target, stage, env, config);
      run('ditto', [builtApp, app], { env });
      removeBundleSignature(app);
      bundle = inspectSingleBundle(app, opt, profilePath, env);
    }
    signAndVerifyBundle(bundle, app, opt.identity, mainEntitlements, mainPlist, env);
    assertNoQuarantine(app, env);
    let pkg;
    if (opt.mode === 'distribution') {
      pkg = join(partialOut, 'Ousia.pkg');
      run('xcrun', ['productbuild', '--sign', opt['installer-identity'], '--component', app, '/Applications', pkg], { env, inherit: true });
      report.packageSignature = run('pkgutil', ['--check-signature', pkg], { env });
    }
    if (opt.appleValidate) report.appleValidation = validatePackageWithApple(pkg, opt, apiKeyPath, stage, env);
    report.version = JSON.parse(readFileSync(join(root, 'src-tauri/tauri.conf.json'))).version;
    report.compliance = compliance;
    report.binaries = bundle.inspected.map((entry) => ({ ...entry, file: relative(app, entry.file),
      relativePath: undefined, sha256: sha256(entry.file) }));
    writeFileSync(join(partialOut, 'verification.json'), JSON.stringify(report, null, 2));
    mkdirSync(dirname(out), { recursive: true });
    renameSync(partialOut, out);
    partialOut = undefined;
    console.log(`Artifacts: ${out}\nSignatures checked. Apple validation: ${report.appleValidation}. Sandbox execution remains pending.`);
  } finally {
    rmSync(stage, { recursive: true, force: true });
    if (partialOut) rmSync(partialOut, { recursive: true, force: true });
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  build(process.argv.slice(2)).catch((error) => { console.error(error.message); process.exitCode = 1; });
}
