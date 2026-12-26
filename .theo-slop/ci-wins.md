# CI execution time

## One opportunity in ci.yml, check job

The Nix and Lake caches omit the Cargo target directories. For identical Rust inputs, consider restoring the host test artifacts in target/debug and measure the cost of the transfer. Key on runner OS and architecture, rustc -vV, Cargo.lock, workspace manifests, flake.lock, Rust sources, tests, snapshots and the crate README included by rustdoc. Keep target/lint separate. Use the existing versioned cache action if a trial demonstrates a net benefit.

In this VM, cargo test --workspace --locked with a prefetched registry takes 16.124147 s with an empty target and a median 1.351421 s over nine warm runs. The observed difference is **14.772726 execution seconds** per full local hit before cache overhead. The integration harness itself takes 0.04 to 0.05 s. A restore taking 14.77 s would consume essentially the entire advantage. Measure upload and restore costs and overlap with parallel Lean work before adopting this change. No hosted job or queue time enters these figures.

## Workflow coverage

- ci.yml cancels superseded PRs and caps both jobs at 30 minutes. The web job uses Nix with Crane dependency artifacts and runs the Node tests once. Host and Wasm lint target different platforms. The second make invocation requires a completed Lean build and rewrites generated sources after compilation. Lake can reuse its existing outputs.
- deploy-pages.yml runs manually with a serialized Pages group and 30/10 minute limits. The build has no explicit Nix cache.
- release.yml runs manually with a release group and 45/10/30/10 minute limits. The check and publish runners lack explicit Nix and Cargo caches. Keep package verification and the authenticated publish isolated. No measured transfer benefit for either manual workflow.
- No explicit single-job cap or cargo install step appears. The dev shell supplies pinned tools via Nix. All uses entries reference release tags. No workflow or action lock edits.

CI_WINS: 1 (documented only)
WORKFLOW_ACTIONS_LOCK_NEEDED: no
