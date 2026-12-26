# CI execution time

One documented opportunity in `ci.yml` job `check`. The Nix store and Lake caches exclude Cargo's host test artifacts. On this VM the locked offline test command takes 27.037324 s with an empty target and a median 1.636325 s over nine warm runs. The observed difference is **25.401 s per unchanged test build**. This is gross local execution time. Runner queueing, archive transfer, cache extraction and overlap with other Make targets are outside the measurement. Net job savings remain unknown.

Evaluate a separate check-job cache for Cargo registry data and target/debug keyed by runner OS and architecture, flake.lock, Cargo.lock, manifests and crate inputs. Keep target/lint separate. Measure restore and save costs against the parallel job critical path before adopting. See baseline.json for raw measurements.

Both CI jobs have 30 minute limits, PR cancellation and Nix caches. Make uses four jobs. The second Lake invocation checks incremental state before regeneration. The web job alone runs the WASM test and Crane separates dependency builds. No forced single-job builds or explicit cargo install steps appear.

All release and Pages jobs have timeouts and dispatch-only triggers. Their Nix jobs lack explicit store caches. No timing evidence supports changing trusted release or deployment jobs. No workflow or action lock edits.
