# Maintained scope after Native-only cleanup

On 2026-11-09 the user additionally requested the narrow
[large-history project recovery fix](project-recovery-large-history.md).
The retirement and installation evidence below describes the preceding cleanup.

The user narrowed this fork on 2026-11-08 to three maintained additions:

1. Native same-account connection-setup retry, with the fixed three-attempt,
   200/400 ms, shared-deadline and no-post-send-replay contract.
2. Native OpenAI Credits admission, per-account permissions, quota evidence and
   final-identity send guards. This remains distinct from upstream API-key budgets.
3. Build tooling: local personal App builds by default (updated 2026-11-09),
   with optional manual standard-hosted cloud builds, platform selection,
   verified publication and rolling development downloads.

## Retired additions

- The Go engine, executable discovery/selector, bundled binary, Go toolchain jobs
  and Go-only verifier. The original reference implementation and earlier audit
  records remain in Git history.
- Local provider metadata discovery/cache, manual reasoning/context policies,
  fixed legacy model bindings and the extra atomic account/profile publication
  implementation. Upstream provider/account/catalog behavior is used directly.
- The additional Chat Lite/discovery advertisement, validation wrappers and
  related local extensions. Upstream supports ordinary third-party function,
  custom and namespace tool calls and has its own discovery conversion. A
  difference in advertised catalog flags alone does not prove ordinary tool
  calling is unsupported, so it is not a reason to keep an unverified patch.
- Local Auto Reset settings, worker, durable-barrier compatibility and migration
  code. Upstream Reset automation and its current settings/journal remain.
- Runtime tolerance of Go's exactly empty reasoning `encrypted_content` marker,
  after the existing local histories have been repaired once.

Go was originally the location of the Credits/retry implementations and an early
fallback during Native compatibility work. Those protections and tested provider
tool loops had already moved to Native in October. Its continued presence in the
previous integration followed the older maintenance rule, which the user has now
explicitly superseded.

## Private state cleanup boundaries

Only obsolete fork-owned fields/directories are removed. Account inventory,
credentials, upstream model lists, current Reset rules/journal, and Native
identity/continuation databases are preserved. In particular, a directory named
`codex_provider_gateway_sidecars` may contain active Native identity data and
must not be deleted wholesale.

The one-time history repair targets only reasoning items with an exactly empty
`encrypted_content` string. Nonempty ciphertext, whitespace strings, null,
messages, tool data, item IDs, timestamps and project assignments remain intact.
JSONL line byte lengths/offsets are retained, compressed rollouts use their
standard zstd representation, and publication respects Codex's thread writer
coordination locks. No whole-history backup or permanent repair service is added.
Private scans, tools and any migration report stay outside the public repository.

## Validation status

Source cleanup and the one-time private history/settings cleanup are complete.
The Native retry and Credits harnesses passed in standard GitHub-hosted run
[42499629901](https://github.com/lixinmo/Cockpit-Tools/actions/runs/42499629901).
Its Native integration run passed 2,757 tests, with 13 ignored, and exposed two
test-fixture issues: an uninitialized Credits migration flag in a persisted
snapshot, and a 25 ms image-header budget racing SQLite preparation. Those test
fixtures have been corrected without changing the production paths.

Both affected tests passed locally on 2026-11-09 (2 passed, 0 failed), using
synthetic fixtures and an isolated data directory. The frontend build and 42
local/build-workflow tests also passed.

The final Intel App was built locally from
`0939f36e82d191a801a991f55909617c0fc17c01`, installed and successfully launched:

- Version: `1.3.80`; one thin `x86_64` Mach-O executable; ad-hoc signature verified.
- No Go API executable in the App. The CLIProxyAPI license remains a legal resource.
- Main executable SHA-256:
  `dcedaba0e37bcee530e5fe141e14be272693728a051b7fad01f967d99dd71964`.
- Local account inventory/current selections, credential storage key, API keys,
  member selection and Credits policy passed before/after integrity checks.
- Retired cache/configuration fields remained absent after startup.
- Cold local test compilation took 21m 19s (the two tests ran in 0.10s);
  the optimized App build took 27m 34s. Local builds avoid cloud dispatch and
  publication overhead, but clearing build caches still makes subsequent builds
  cold; this run is not evidence that local compilation is inherently faster.

No live third-party inference request was sent as part of this verification.
No App from the failed cloud run was published. Real account data and the private
repair tooling are never part of the public build inputs. Build/install/cleanup
follow the current policy in [cloud-builds.md](../cloud-builds.md).

After successful installation and startup checks, project `target`,
`node_modules`, `dist`, build scratch, the previous App, 32 obsolete cloud
diagnostics and the private one-time repair workspace were removed (about
3.78 GiB). Source/Git history/remotes, all runtime data, shared toolchains and the
current installed App remain. No permanent history-repair tool or duplicate App
was retained.

## Upstream v1.3.81 integration (2026-11-12)

Merged upstream `7ca7f0db` in `eed11d12`. The upstream recovery order and manual
launch handling were adopted. The local large-history recovery, setup-only
retry and Credits admission remain required. The retry review found one
production setup-retry entry point. Subscription refresh now invalidates the
stored quota when it reconciles the workspace identity.

On App source `a3a6d60e`, 2,082 frontend tests, 18 Native setup-retry cases,
29 Credits cases and 41 isolated project-recovery cases passed. The isolated
recovery suite skipped its opt-in real-profile preview. The upstream notice
was tested with simulated newer releases. The current upstream and built App
both report `1.3.81`.

The local build verified a thin `x86_64` App with an ad-hoc signature and no Go
API executable. Its updater embeds the fork endpoints and its release notice
queries the upstream repository. Project build intermediates were cleaned.
The verified App is in `.local-app-output/` and awaits installation.

## Upstream v1.3.84 integration (2026-11-14)

Merged upstream `0c96cf74`, including the v1.3.82–v1.3.84 releases. The merge
uses upstream's large-state recovery, project-only repair, SSH/sidebar state
handling and transport liveness checks. The fork retains the deadline-bounded
scan for histories over 2,048 threads, the setup-only retry contract and the
Credits admission checks for the final credential identity. Both API Service
error surfaces use the upstream formatter, and the official release notice
uses the upstream release URL helper.

Local checks passed for the production frontend build, 2,267 frontend tests,
18 locale files, 130 build and publication tests, 18 Native setup-retry cases,
four isolated HTTP/2 liveness cases, 29 Credits policy cases and 66 isolated
project-recovery cases. The opt-in real-profile recovery preview was excluded.
The final Intel Rust test binary passed 106 Native integration regressions and
61 project-recovery and workspace-identity regressions in two filtered runs.
Credits admission uses the final subscription identity, including when the
routing and policy reads straddle an account update. Grok and API-key provider
credentials remain outside the subscription quota policy. This synchronization
validated source and tests; it did not bundle or install an App.

## Local Intel v1.3.84 installation (2026-11-15)

Built source `c2692ac92f1529d81100ef3daea8b2bb1a6eb2f2` with
`npm run build:app:local`. The optimized Rust build took 39m 33s. Version
1.3.84 contains one thin `x86_64` Mach-O executable, passes strict ad-hoc
signature verification, and contains no Go API executable. The main executable
SHA-256 was identical in the verified bundle and the installed App:
`974c857d838abe868c77565babee9efac0c39ed37ba3f3a16f911b64583099df`.

The replacement launched from `/Applications/Cockpit Tools.app` and rendered
the dashboard and its navigation controls. Before/after checks matched the
Codex account inventory and current selection, API Service credentials and
pool, port and enabled state, and Credits settings. The new SQLite account
index matched the previous JSON index.

After bundle verification the builder removed `target/`, `node_modules/`,
`dist/`, and the build scratch directory. These held at least 2.46 GiB before
packaging. After startup validation the old v1.3.81 App, the duplicate staged
App, and the generated Tauri schemas were removed, totaling about 284 MiB.

## Upstream v1.4.0 integration (2026-11-15)

Merged upstream `795e91f5`. The merge adopts the upstream project recovery
readers and targeted commit-time revalidation. The fork keeps the launch and
repair deadlines, SQLite interruption, and rollback path required by its project
recovery contract. The earlier fork-specific uncapped thread reader and
whole-history commit scan are superseded.

Upstream owns reset-card timing, including its new preference to wait for
usage Credits to run out. The fork still checks regular quota for the actual
subscription credential before dispatch. WebSocket history preloads and the
final generating request use that check while retaining the upstream replay
rules. The setup-only connection retry still wraps the same Native HTTP client.

The merge also uses upstream's Codex API Service, Cursor and MiniMax frontend
test fixtures in place of the equivalent v1.3.84 merge fixes.

On the Intel Mac, the production frontend build, 2,283 frontend tests, 130
build and publication tests, the locale check, and the Chromium platform sort
smoke test passed. Two runs of the App's Rust test binary passed 280 distinct
cases. They include Credits denial between WebSocket preload segments on both
new and reused sockets, DNS and IPv6 settings, launch-time recovery, and reset
card timing. The standalone retry, Credits and recovery suites passed 18, 29
and 65 tests respectively. The opt-in real-profile preview was excluded. This
merge validated source and tests. The installed App remains at v1.3.84.

## Local Intel v1.4.0 installation and Cloud diagnosis (2026-11-15)

Built source `08c88f6f7003b24c792a16cf841d6d1c7ae43a91` with
`npm run build:app:local`. Optimized Rust compilation took 50m 58s. The App
reports v1.4.0 and contains one thin `x86_64` Mach-O executable with a verified
ad-hoc signature and no Go API executable. The build and installed executables
have the same SHA-256:
`b755ac271d3f590c71b780cb9a8e47e866c93353e3a161bda78816487c95f077`.

The installed v1.4.0 process started from `/Applications/Cockpit Tools.app`.
The active Codex account index, selected account, API Service credentials and
pool, port and enabled state, Credits settings, and existing configuration keys
matched the pre-install checks. After the display was unlocked, the frontend
reported `react_mounted` and macOS exposed the WebView and its navigation
controls in the installed App window. The builder removed `target/`,
`node_modules/`, `dist/`, and its scratch after bundle verification. After the
startup check, the previous v1.3.84 bundle, the duplicate App, and generated
Tauri schemas were removed, totaling about 299 MiB.

The [previous Intel Cloud Build](https://github.com/lixinmo/Cockpit-Tools/actions/runs/43693997617/job/132751194305#step:12:7171)
used v1.3.84 and failed in Native gateway regressions before packaging. Four
tests expected outdated route-selection counts while the upstream request
counts remained within their budgets. The v1.4.0 fixtures check same-account
reselection and preserve the request-count and replay checks. All four passed
both alone and in a local run of the cloud workflow's Native filters.

With the same filters, the local Debug binary passed 3,014 cases, ignored 14
opt-in cases, and hit one timeout on the 65 MiB continuity `prepare` fixture.
The timeout reproduced individually. The prior cloud run passed that unchanged
fixture with release-profile dependencies. The workflow retains its normal
regression gate and the existing production operation deadline.

## Upstream v1.4.2 integration (2026-11-22)

The upstream baseline is `ccac8637`, following v1.4.1 and v1.4.2. The
fork uses upstream's cached system TLS roots, named account pools, minimum
remaining quota, model and price updates, and manual reset-card redemption.
The setup-only retry now attaches to the upstream TLS client. The fork also
shares one configured-member lookup between routing and Credits. A positive
quota refresh still respects the upstream pool's minimum remaining quota.
Immediately before sending, the Credits check uses the selected credential.

The upstream Responses/search routing regression exposed a second sort that
could promote a backup OAuth account ahead of a healthy regular relay. The
protocol sort now uses the upstream account tier as its first key. The same
upstream fixture exercises the regular account, fallback, and return to the
regular account for both operations.

Local project recovery uses upstream's checks for ungrouped local chats.
Those chat IDs also participate in the saved-ID lookup when the full scan
runs out of time. Account switches reuse upstream's SSH identity helpers to
carry the selected host's reconnect preference into the next launch.

Formal releases use upstream's shared frontend build, Windows ARM64 installer
and standalone Linux CLI packaging. The fork keeps the same-commit release
gate and manually triggered personal cloud builds. Windows ARM64 is available
individually and in `all`. The release cache warm-up also requires a manual
run. The App checks the fork for updates and can show a separate notice for a
newer official version.

On the Intel Mac, all 2,369 frontend tests and 128 build and publication tests
passed. Locale checks and the Chromium keyboard, drag-and-drop and sidebar
smoke test passed. The isolated suites passed 18 connection retry, 30 Credits,
66 project recovery and 13 Python repair cases. The optional real-profile
preview was excluded. The App's release-profile Rust test binary passed 286
selected cases on the final routing source. Two opt-in cases were skipped.

`npm run build:app:local` built v1.4.2 from
`2e19ac3d61dfd729bb0bd87ad2b27585fd8820f1`. The bundle in
`.local-app-output/Cockpit Tools.app` is 154 MiB and contains one thin
`x86_64` Mach-O executable. Its ad-hoc signature passed strict verification.
The executable SHA-256 is
`c2b73b1d686915fb222e36c673cba1959ff6dc9ff86d86ad6ac68c2115befebd`.
The builder removed the project compilation directory (at least 3.8 GiB),
frontend dependencies (225 MiB), frontend output (18 MiB), and build scratch.
The installed App remains v1.4.0. Installation and launch were outside this run.

## Upstream v1.5.1 integration (2026-11-26)

The upstream baseline is `20dce1be`, including v1.5.0 and v1.5.1. Two fixes
from the previous integration are now provided by upstream:

- Native automatic Responses and search routes honor preferred, regular and
  backup membership before protocol preference. The fork's extra tier sort
  from `2e19ac3d` was removed.
- Account switches and startup use upstream's SSH auto-connect preferences,
  including the newer Desktop SQLite store. The fork-specific calls used to
  reconnect these paths in v1.4.2 have been retired. The fork still applies
  its project-recovery deadline and rollback checks to the SQLite work.

The fork keeps the saved-thread-ID lookup after a full project scan times out,
the three-attempt same-account HTTP connection-setup retry and subscription
Credits admission for the actual credential. The upstream network-error
budget governs request recovery after a failure reaches the gateway. Credits
and import previews share upstream quota fetching and identity checks.

Personal builds still produce the Intel App locally. Manual Linux cloud builds
pick up the upstream protocol-parity check and AppImage Wayland packaging fix.
The upstream build guard checks that the production frontend assets exist.

The Intel release-profile App test binary passed 380 selected Native cases;
three opt-in cases were skipped. These covered the upstream regular/backup
routing fixture, Credits, network recovery, checkpoint replay,
new provider paths and all 23 Rust regressions in the 22-item protocol audit.
The standalone retry, Credits and project recovery suites passed 18, 30 and 70
cases respectively. The real-profile recovery preview was excluded. The 13
Python repair cases and six upstream frontend packaging guard cases passed.

Across the frontend run and focused rechecks, all 2,438 frontend cases passed.
Two key-vault UI tests needed the real Gemini model predicate after upstream
added the Gemini CLI action. The settings-page fixture also uses the upstream
components with a CommonJS stylesheet hook on Node 20. All 129 build and
publication tests passed across the initial run and a separate recheck of the
publication fixtures that timed out under concurrent compilation. Locale
validation and the unmodified Chromium sidebar/drag-and-drop smoke test passed.

In the upstream database-slimming fixture, both supposedly recent turns had a
creation time of 100 seconds after the Unix epoch. The seven-day retention
rule correctly removed them. Only the fixture timestamps were changed. In an
isolated build using the production migration module, SQLite initialization
and App dependencies, the original fixture reproduced the failure and all ten
maintenance tests passed with the correction. Production retention and App
inputs were unchanged by this fixture repair.

`npm run build:app:local` produced the 162 MiB bundle at
`.local-app-output/Cockpit Tools.app` using the production source in
`22e2153209dd089d283bf66dbea9706813d10d13`. The package reports v1.5.1
and contains one x86_64 executable, with a verified ad-hoc signature and no
Go executable. The main executable SHA-256 is
`d0be58d72714d01d26a40175f295a0b9deaad188c68e3e73c49f1a025f8ca360`.
The build verified the embedded frontend and cleaned its intermediate files
(target reached 4.1 GiB, npm dependencies 226 MiB and frontend output 19 MiB).
The installed App was still v1.4.2 after verification. This build was staged
without installing or launching it.

## Upstream v1.5.3 integration (2026-11-29)

The source baseline is upstream main at `0bf3578b`, 29 commits after the
v1.5.1 baseline. It includes the v1.5.2 and v1.5.3 releases and subsequent
main-branch changes. Both the latest published release and the upstream
package version are v1.5.3. The v1.5.4 tag points to an earlier ancestor of
the published v1.5.3 release.

The upstream key-vault UI tests now supply the Gemini model predicate. The
upstream archive-migration test uses fresh timestamps for recent fixture
rows. Both files are used verbatim, retiring the two v1.5.1 fixture fixes.
The API Service view includes upstream's connection-test dialog and the
fork's OpenAI Credits controls. Linked WorkBuddy credit balances use upstream
display and refresh; OpenAI subscription spending is still checked against
the actual credential on the outgoing request.

The upstream large-upload progress timer remains in use. Its HTTP/2
refusal handling introduced an explicit replay path beyond reqwest's normal
policy. For protected ChatGPT HTTP requests the adapter now checks the same
client/request predicate as reqwest and sends the tracked body once. Other
hosts retain upstream recovery. In loopback tests, both a refused stream and
a GOAWAY caused exactly one protected POST. The 18 setup-only tests and all
11 upload/timer tests passed locally.

The fork retains its bounded project scan and saved-ID fallback. For the new
Desktop SQLite recovery path, it validates the planned project settings at
commit, records only project changes for rollback, and keeps account-private
settings out of JSON repair backups. The upstream idle probe also treats a
terminal system error as idle; busy and unknown activity still defer switching.
The upstream owner-partition merge still shares local workspace state. On the
new switch path the fork preserves each destination's cloud and nonlocal
project references instead of copying them across accounts. Pending deletions
from either settings store continue to protect their projects, including
when the SQLite store contains only a deletion record.

The compact-request account-fallback fixture overflowed the default libtest
thread stack in the same low-optimization App-crate profile used by manual
Cloud Build. It also failed alone. Moving HTTP handler selection outside
the asynchronous wrapper lets the upstream execution scope heap-pin the
chosen handler directly. The unmodified test passed on the default stack;
routing policy, retry budgets, timeouts and thread stack settings were kept.

The release-dependencies App test binary passed 637 distinct targeted cases
on the default test-thread stack across the run and two isolated rechecks of
the 24 MiB real-time upload case. That case hit its 1.5-second opening budget
under concurrent compilation; both runs with compilation suspended passed
with the original budget and payload. Five opt-in cases were skipped. All 23
protocol regressions from the 22-item manifest passed. The isolated recovery
harness passed 77 cases, excluding the live-profile preview; upstream's
unmodified recovery implementation failed the five added boundary fixtures.
The Credits harness passed 30 cases; Python repair tests passed 13. Also
passed: 2,510 frontend cases, 24 builder and workflow tests, locale validation
and the isolated Chromium platform sorting smoke test.

The Intel App was built locally from `40760570721ab4702d56543624806ee9bcab5f46`.
The installed bundle reports v1.5.3, has one thin x86_64 executable, passes
strict ad-hoc signature verification, and contains the 21 configured bundle
resources. Its main executable SHA-256 is
`3358d98689bc3ce1aa587280e7a76fa734dd094f5616c1a58edbb0c713f14a08`.
It launched from Applications and rendered its dashboard and navigation.
Before/after checks matched existing account identities, selections, API
settings and preferences, and found no missing thread IDs or session files.

After launch verification the previous v1.5.1 bundle and duplicate v1.5.3
bundle (328 MiB together) were removed. Project Rust intermediates reached
4.0 GiB, npm dependencies 225 MiB and frontend output 19 MiB before cleanup;
the project's generated schemas and build scratch were also removed.

## Upstream v1.5.5 integration (2026-11-30)

Upstream main advanced 13 commits from `0bf3578b` to `205cd698`, including
release `v1.5.5` at `247e22e0`. Merge `d866ed8d` uses upstream's per-member
speed, separate five-hour and weekly quota reserves, and soft-cooldown routing.
The fork filters the candidate pool for subscription Credits and checks the
actual credential again before sending. The upstream quota functions also
decide which window's reserve applies to a refreshed account.

Protected ChatGPT HTTP requests now use their existing setup budget once
before normal account failover. Other HTTP clients use upstream's extended
recovery for confirmed-unsent requests. The integration also keeps upstream's
stream recovery after a control frame. The local-project recovery code was
unchanged. Three test files with indentation-only differences now use the
upstream versions. The manual Linux build includes upstream's Gemini
thought-signature check.

With upstream HTTP dispatch, the compact-request account-fallback test
overflowed the default test-thread stack. With the fork's existing dispatch
fix, the same test passed. The final local run passed 18 setup-retry tests,
31 offline Credits tests and 7 targeted gateway tests. These included three
setup attempts on one selected account, extended recovery on an unprotected
client, credential identity, quota refresh and pool-member speed.

The local builder packaged and verified v1.5.5 for Intel macOS. After the
bundle swap, the installed copy passed strict ad-hoc signature verification
and contained one x86_64 executable. Its SHA-256 is
`e9b8f1eac047021fe2b5fa97fe44e21c415701b62cdf8f8bb909620fe70cb42f`.
macOS reported a new, fully launched process from Applications with one
visible window. The previous 166 MiB v1.5.3 bundle was then removed.
Rust output was observed at 3.8 GiB, npm dependencies at 226 MiB and frontend
output at 19 MiB. The project build directories, generated Tauri schemas,
scratch and duplicate bundles were gone after installation.

## Upstream v1.5.9 integration (2026-12-06)

Upstream main advanced 184 commits from `205cd698` to `90423caf` through
releases v1.5.6–v1.5.9. Merge `c8b16d1d` uses the upstream field-level
configuration migration for old official members. Existing Credits settings
survive the migration. The disabled official-authorization path now skips its
Credits preflight. The active send path checks the actual credential.

Upstream sends requests of at least 20 MiB through its single-dispatch upload
path. Protected ChatGPT HTTP requests now use that same implementation below
the threshold. The fork retains its setup-only retries, HTTP dispatch stack
fix and large-history project recovery. Obsolete fixtures and their Node
loader were removed with the corresponding upstream tests. Local and manual
cloud builds use the upstream Rust CLI packaging entry. The Linux cloud job
runs the current upstream checks in place of the retired parity script.

Local checks passed for the retry contract (18), offline Credits policy (26)
and five Native integration cases covering identity/dispatch, migration,
upload replay and compact fallback. A synthetic A→B→A project switch passed
with 3,500 history entries and both state files over 2 MB.

A desktop restart interrupted release optimization. Packaging resumed with
the existing frontend and Cargo output. The installed bundle contains the
App and the upstream CLI, both v1.5.9 and thin x86_64. Strict ad-hoc signature
verification passed. macOS reported a new process launched from Applications
with a visible window. The main executable SHA-256 is
`672515a893f8c87bd7a2cf9c7cd9917fd7e8ffd2f42910be03acd239d3d2682b`.

After launch, the previous 168 MiB v1.5.5 App was removed. Rust intermediates
were observed at 4.6 GiB, npm dependencies at 225 MiB and frontend output at
20 MiB. The project build directories, generated schemas and scratch were
removed. The installed v1.5.9 bundle occupies 204 MiB.
