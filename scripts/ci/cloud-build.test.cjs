const assert = require('node:assert/strict');
const { spawnSync } = require('node:child_process');
const path = require('node:path');
const fs = require('node:fs');
const os = require('node:os');
const crypto = require('node:crypto');
const test = require('node:test');
const { buildPlan, platforms, tauriArgs, nativeRegressionArgs, nativeProbeExecutable, releaseDirectory } = require('./cloud-build.cjs');
const { verifyBuild } = require('./cloud-publish.cjs');

test('personal commands build locally and cloud dispatch remains an explicit alternative', () => {
  const root = path.resolve(__dirname, '../..');
  const scripts = JSON.parse(fs.readFileSync(path.join(root, 'package.json'), 'utf8')).scripts;
  assert.equal(scripts['build:app'], 'node scripts/build-local-app.cjs');
  assert.equal(scripts['build:app:local'], scripts['build:app']);
  assert.equal(scripts['build:app:cloud'], 'node scripts/build-cloud.cjs');
  const launcher = path.join(root, 'scripts/build-cloud.cjs');
  const help = spawnSync(process.execPath, [launcher, '--help'], { encoding: 'utf8' });
  assert.equal(help.status, 0, help.stderr);
  assert.match(help.stdout, /npm run build:app:cloud --/);
  assert.match(help.stdout, /Pushes and pull requests do not start Cloud Build automatically/);
  assert.doesNotMatch(help.stdout, /build:app:local command dispatches|push to main already starts/);
  const dryRun = spawnSync(process.execPath, [launcher, '--dry-run', '--repo', 'example/cockpit', '--platform', 'macos-x86_64'], { encoding: 'utf8' });
  assert.equal(dryRun.status, 0, dryRun.stderr);
  const plan = JSON.parse(dryRun.stdout);
  assert.equal(plan.localCompilation, false);
  assert.deepEqual(plan.command, ['gh', 'workflow', 'run', 'build-matrix.yml', '--repo', 'example/cockpit', '--ref', 'main', '-f', 'platform=macos-x86_64']);
});

test('full Cloud Build is manual while formal signed releases keep their tag trigger', () => {
  const root = path.resolve(__dirname, '../..');
  const workflow = fs.readFileSync(path.join(root, '.github/workflows/build-matrix.yml'), 'utf8');
  const events = workflow.slice(workflow.indexOf('on:\n'), workflow.indexOf('\npermissions:'));
  assert.deepEqual([...events.matchAll(/^  ([a-z_]+):$/gm)].map(match => match[1]), ['workflow_dispatch']);
  const warm = fs.readFileSync(path.join(root, '.github/workflows/warm-macos-release-cache.yml'), 'utf8');
  const warmEvents = warm.slice(warm.indexOf('on:\n'), warm.indexOf('\nconcurrency:'));
  assert.deepEqual([...warmEvents.matchAll(/^  ([a-z_]+):$/gm)].map(match => match[1]), ['workflow_dispatch']);
  const release = fs.readFileSync(path.join(root, '.github/workflows/release.yml'), 'utf8');
  assert.match(release, /on:\s+push:\s+tags:\s+- "v\*"/);
  assert.match(release, /TAURI_SIGNING_PRIVATE_KEY/);
});

test('default selects only this Mac architecture on its native standard runner', () => {
  const plan = buildPlan();
  assert.equal(plan.universal, false);
  assert.deepEqual(plan.matrix.include.map(p => [p.target, p.runner, p.native_mac]), [['x86_64-apple-darwin', 'macos-15-intel', '1']]);
});

test('each platform can be selected independently and all retains every architecture', () => {
  for (const platform of platforms) assert.deepEqual(buildPlan(platform.label).matrix.include, [platform]);
  assert.deepEqual(buildPlan('all').matrix.include, platforms);
  assert.equal(buildPlan('all').universal, true);
  assert.throws(() => buildPlan('self-hosted'), /Unsupported platform/);
});

test('Universal selects exactly the two thin inputs for the merge job', () => {
  const plan = buildPlan('macos-universal');
  assert.equal(plan.universal, true);
  assert.deepEqual(plan.matrix.include.map(p => p.target).sort(), ['aarch64-apple-darwin', 'x86_64-apple-darwin']);
});

test('cloud builds share formal release Cargo output layouts', () => {
  for (const platform of platforms) {
    const args = tauriArgs('build', platform.target, 'example.json');
    assert.equal(args[0], path.resolve(__dirname, '../tauri.cjs'));
    if (platform.native_mac === '1' || platform.target.endsWith('-windows-msvc')) {
      assert.equal(args[args.indexOf('--target') + 1], platform.target);
      assert.ok(releaseDirectory(platform.target).endsWith(path.join('target', platform.target, 'release')));
    } else {
      assert.ok(!args.includes('--target'));
      assert.ok(releaseDirectory(platform.target).endsWith(path.join('target', 'release')));
    }
    if (platform.target.endsWith('-windows-msvc')) {
      assert.equal(args[args.indexOf('--bundles') + 1], platform.label === 'windows-aarch64' ? 'nsis' : 'msi,nsis');
    }
    assert.deepEqual(args.slice(-2), ['--', '--locked']);
  }
});

test('the cloud command refuses accidental local compilation', () => {
  for (const mode of ['build', 'native-regressions', 'package-native-probe', 'build-native-probe']) {
    const result = spawnSync(process.execPath, [path.join(__dirname, 'cloud-build.cjs'), mode], { encoding: 'utf8', env: { ...process.env, GITHUB_ACTIONS: 'false' } });
    assert.equal(result.status, 1);
    assert.match(result.stderr, /GitHub Actions only/);
  }
});

test('standalone Native acceptance cannot produce an untested application release', () => {
  for (const platform of ['macos-x86_64', 'macos-aarch64']) {
    assert.equal(buildPlan(platform, true).matrix.include.length, 1);
  }
  for (const platform of ['all', 'macos-universal', 'windows', 'linux-x86_64']) {
    assert.throws(() => buildPlan(platform, true), /one thin macOS/);
  }
  const workflow = fs.readFileSync(path.join(__dirname, '../../.github/workflows/build-matrix.yml'), 'utf8');
  for (const title of ['Build selected application', 'Archive application and write provenance']) {
    assert.ok(workflow.includes(`- name: ${title}\n        if: inputs.native_probe_only != true`));
  }
  assert.match(workflow.slice(workflow.indexOf('  publish-development:')), /inputs\.native_probe_only != true/);
  assert.match(workflow, /group: cloud-build-.*inputs\.native_probe_only/);
  const release = fs.readFileSync(path.join(__dirname, '../../.github/workflows/release.yml'), 'utf8');
  for (const step of ['Build selected application', 'Archive application and write provenance']) {
    assert.ok(release.includes(`.name == "${step}" and .conclusion == "success"`));
  }
  assert.ok(workflow.indexOf('run: node scripts/ci/cloud-build.cjs build-native-probe') < workflow.indexOf('name: native-gateway-probe-${{ matrix.label }}'));
});

test('native probe packaging selects Cargo evidence instead of cached executable names', () => {
  const artifact = executable => JSON.stringify({ reason: 'compiler-artifact', target: { name: 'antigravity_cockpit_tools_lib' }, profile: { test: true }, executable });
  const dependency = JSON.stringify({ reason: 'compiler-artifact', target: { name: 'serde' }, profile: { test: false }, executable: '/not-a-test' });
  assert.equal(nativeProbeExecutable(`${dependency}\n${artifact('/current/test')}\n`), '/current/test');
  assert.throws(() => nativeProbeExecutable(dependency), /exactly one/);
  assert.throws(() => nativeProbeExecutable(`${artifact('/old/test')}\n${artifact('/new/test')}`), /exactly one/);
});

test('cloud compilation state survives failed validation without publishing failed builds', () => {
  const workflow = fs.readFileSync(path.join(__dirname, '../../.github/workflows/build-matrix.yml'), 'utf8');
  const build = workflow.slice(workflow.indexOf('  build:\n'), workflow.indexOf('  prune-compilation-state:\n'));
  assert.ok(build.indexOf('name: Host build cache') < build.indexOf('name: Restore cloud compilation state'));
  assert.ok(build.indexOf('name: Restore cloud compilation state') < build.indexOf('name: Build selected application'));
  assert.ok(build.indexOf('name: Measure cloud compilation state') > build.indexOf('name: cockpit-tools-${{ matrix.label }}'));
  assert.ok(build.indexOf('name: Save cloud compilation state') > build.indexOf('name: Measure cloud compilation state'));
  for (const name of ['Measure cloud compilation state', 'Save cloud compilation state']) {
    const step = build.slice(build.indexOf(`- name: ${name}`)).split('\n      - ')[0];
    assert.match(step, /if: always\(\) && !cancelled\(\)/);
  }
  const archiveStep = build.slice(build.indexOf('- name: Archive application and write provenance')).split('\n      - ')[0];
  assert.doesNotMatch(archiveStep, /always\(\)/);
  for (const name of ['Build selected application', 'Native gateway capability, chat bridge and Credits regressions',
    'Package optional local Native acceptance driver', 'Build and validate standalone Native acceptance driver']) {
    const step = build.slice(build.indexOf(`- name: ${name}`)).split('\n      - ')[0];
    assert.match(step, /CARGO_INCREMENTAL:.*compilation-state\.outputs\.enabled.*'1'.*'0'/);
  }
  assert.match(workflow, /CARGO_PROFILE_RELEASE_CODEGEN_UNITS: '16'/);
  assert.doesNotMatch(build, /actions: write|local-app\.toml/);
  const prune = workflow.slice(workflow.indexOf('  prune-compilation-state:\n'), workflow.indexOf('  universal:\n'));
  assert.match(prune, /always\(\) && !cancelled\(\) && needs\.plan\.result == 'success'/);
  assert.match(prune, /github\.event_name == 'workflow_dispatch'/);
  assert.match(prune, /startsWith\(github\.ref, 'refs\/heads\/'\)/);
  assert.match(prune, /actions: write/);
  const release = fs.readFileSync(path.join(__dirname, '../../.github/workflows/release.yml'), 'utf8');
  assert.doesNotMatch(release, /cloud-build-state-cache|CARGO_INCREMENTAL: ['"]?1|local-app\.toml/);
});

test('native gateway regressions reuse the thin application target and isolate synthetic fixtures', () => {
  for (const platform of platforms.filter(p => p.native_mac === '1')) {
    const args = nativeRegressionArgs(platform.target);
    assert.deepEqual(args.slice(0, 8), [
      'test', '--locked', '--release', '--target', platform.target,
      '-p', 'cockpit-tools', '--lib',
    ]);
    assert.deepEqual(args.slice(8, 11), [
      '--config', 'profile.release.package.cockpit-tools.opt-level=0', '--',
    ]);
    assert.ok(!tauriArgs('build', platform.target, 'example.json').some(arg => arg.includes('opt-level')));
    assert.ok(args.includes('--test-threads=1'));
    assert.ok(!args.includes('--ignored') && !args.includes('--include-ignored'));
    for (const name of ['codex_native_api', 'codex_local_access', 'codex_account',
      'codex_reset_automation', 'codex_session_visibility', 'codex_local_project_recovery', 'codex_history_projection_repair',
      'codex_instance', 'codex_quota', 'codex_protocol']) {
      assert.ok(args.includes(`modules::${name}::`), `Missing ${name} coverage`);
    }
  }
  assert.throws(() => nativeRegressionArgs('universal-apple-darwin'), /thin macOS/);
  assert.throws(() => nativeRegressionArgs('x86_64-unknown-linux-gnu'), /thin macOS/);
});

test('native gateway regressions precede app optimization and gate packaging', () => {
  const workflow = fs.readFileSync(path.join(__dirname, '../../.github/workflows/build-matrix.yml'), 'utf8');
  const build = workflow.indexOf('run: node scripts/ci/cloud-build.cjs build');
  const regressions = workflow.indexOf('run: node scripts/ci/cloud-build.cjs native-regressions');
  const universal = workflow.indexOf('run: node scripts/ci/cloud-build.cjs stage-universal');
  const archive = workflow.indexOf('run: node scripts/ci/cloud-build.cjs package');
  assert.ok(regressions >= 0 && build > regressions && universal > build && archive > build);
  const step = workflow.slice(workflow.lastIndexOf('      - name:', regressions), regressions);
  assert.match(step, /if: runner\.os == 'macOS'/);
  assert.match(step, /CLOUD_BUILD_TARGET: \$\{\{ matrix\.target \}\}/);
  assert.doesNotMatch(workflow, /setup-go|COCKPIT_SKIP_CLIPROXY_BUILD/);
  assert.match(step, /inputs\.native_probe != true/);
  const probeStart = workflow.indexOf('      - name: Package optional local Native acceptance driver');
  const probeEnd = workflow.indexOf('      - name:', probeStart + 10);
  assert.match(workflow.slice(probeStart, probeEnd), /run: node scripts\/ci\/cloud-build\.cjs build-native-probe/);
});

test('publication rejects wrong provenance, tampered assets and unlisted files', () => {
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), 'cockpit-cloud-publish-'));
  try {
    const expected = { repository: 'example/cockpit-tools', commit: 'a'.repeat(40), target: 'x86_64-apple-darwin' };
    fs.writeFileSync(path.join(directory, 'provenance.json'), JSON.stringify(expected));
    fs.writeFileSync(path.join(directory, 'example.app.tar.gz'), 'synthetic archive');
    const manifest = ['provenance.json', 'example.app.tar.gz'].map(name => `${crypto.createHash('sha256').update(fs.readFileSync(path.join(directory, name))).digest('hex')}  ${name}\n`).join('');
    fs.writeFileSync(path.join(directory, 'SHA256SUMS.txt'), manifest);
    assert.equal(verifyBuild(directory, expected).names.length, 3);
    assert.throws(() => verifyBuild(directory, { ...expected, commit: 'b'.repeat(40) }), /identity mismatch/);
    fs.writeFileSync(path.join(directory, 'unlisted.txt'), 'not covered');
    assert.throws(() => verifyBuild(directory, expected), /coverage is incomplete/);
    fs.unlinkSync(path.join(directory, 'unlisted.txt'));
    fs.appendFileSync(path.join(directory, 'example.app.tar.gz'), 'tampered');
    assert.throws(() => verifyBuild(directory, expected), /Checksum mismatch/);
  } finally { fs.rmSync(directory, { recursive: true, force: true }); }
});
