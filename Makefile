LEANFRAN ?= leanfran
WASM_TARGET := target/wasm32-unknown-unknown/release/ritsuryo_wasm.wasm
WEB_DIST ?= dist

.PHONY: all
all: check

# Build the Lean package (proofs included) and regenerate crates/ritsuryo/src/generated/.
.PHONY: generate
generate:
	lake -d lean build --wfail
	$(LEANFRAN) generate --output text
	rustfmt --edition 2024 crates/ritsuryo/src/generated/mod.rs

.PHONY: check-generated
check-generated: generate
	git diff --exit-code -- crates/ritsuryo/src/generated
	test -z "$$(git ls-files --others --exclude-standard -- crates/ritsuryo/src/generated)"

.PHONY: fmt-check
fmt-check:
	nix fmt -- --ci

.PHONY: check-versions
check-versions:
	./scripts/check-versions.sh

.PHONY: lint
lint:
	cargo clippy --workspace --all-targets -- -D warnings
	cargo clippy -p ritsuryo-wasm --target wasm32-unknown-unknown -- -D warnings

.PHONY: prove
prove:
	lake -d lean build --wfail
	leankeel --output text source check-source --config leankeel.toml --paths lean/RitsuryoRs lean/RitsuryoRs.lean

.PHONY: test
test:
	cargo test --workspace

.PHONY: wasm
wasm:
	cargo build -p ritsuryo-wasm --target wasm32-unknown-unknown --release
	wasm-bindgen --target web --out-dir web/pkg --no-typescript $(WASM_TARGET)
	wasm-opt -Oz --enable-bulk-memory --enable-nontrapping-float-to-int -o web/pkg/ritsuryo_wasm_bg.wasm.tmp web/pkg/ritsuryo_wasm_bg.wasm
	mv web/pkg/ritsuryo_wasm_bg.wasm.tmp web/pkg/ritsuryo_wasm_bg.wasm

.PHONY: test-wasm
test-wasm: wasm
	node web/test.mjs

.PHONY: test-cli-parity
test-cli-parity: prove wasm
	lake -d lean/.lake/packages/ritsuryo build ritsuryo
	REQUIRE_CLI=1 RITSURYO_CLI=lean/.lake/packages/ritsuryo/.lake/build/bin/ritsuryo node web/test.mjs

.PHONY: web-dist
web-dist: wasm
	mkdir -p $(WEB_DIST)/pkg
	cp web/index.html web/app.js web/form-logic.js web/style.css $(WEB_DIST)/
	cp web/pkg/ritsuryo_wasm.js web/pkg/ritsuryo_wasm_bg.wasm $(WEB_DIST)/pkg/

.PHONY: audit
audit:
	lake -d audit build --wfail
	leankeel --output text source check-source --config leankeel.toml --paths audit/Audit

.PHONY: check
check: fmt-check check-versions prove lint test test-wasm
