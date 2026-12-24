LEANFRAN ?= leanfran
WASM_TARGET ?= target/wasm32-unknown-unknown/release/ritsuryo_wasm.wasm
WASM_BINDGEN_DIR := target/wasm-bindgen
WASM_PKG := web/pkg/ritsuryo_wasm.js web/pkg/ritsuryo_wasm.d.ts web/pkg/ritsuryo_wasm_bg.wasm
WEB_DIST ?= dist
LEANKEEL_CHECK := leankeel --output text source check-source --config leankeel.toml --paths
AUDIT_KEEL := $(patsubst audit/Audit/%.lean,audit-keel/%,$(wildcard audit/Audit/*.lean))

# Run independent targets in parallel; `make -j<n>` overrides the number of jobs.
JOBS ?= 4
ifeq (,$(filter -j%,$(MAKEFLAGS)))
MAKEFLAGS += --jobs=$(JOBS)
endif
MAKEFLAGS += --output-sync=target

.PHONY: all
all: check

.PHONY: FORCE
FORCE:

# Build the Lean package, proofs included.
.PHONY: lean-build
lean-build:
	lake -d lean build --wfail

# Regenerate crates/ritsuryo/src/generated/ from the Lean package.
.PHONY: generate
generate: lean-build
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
lint: lint-host lint-wasm

# Lints use their own target directory, so they do not wait for the lock of `cargo test`.
.PHONY: lint-host
lint-host:
	cargo clippy --target-dir target/lint --workspace --all-targets -- -D warnings

.PHONY: lint-wasm
lint-wasm:
	cargo clippy --target-dir target/lint -p ritsuryo-wasm --target wasm32-unknown-unknown -- -D warnings

.PHONY: prove
prove: lean-build
	$(LEANKEEL_CHECK) lean/RitsuryoRs lean/RitsuryoRs.lean

.PHONY: test
test:
	cargo test --workspace

# Fails when the holiday table ends before next year.
.PHONY: check-holiday-range
check-holiday-range: export CURRENT_YEAR ?= $(shell TZ=Asia/Tokyo date +%Y)
check-holiday-range:
	cargo test -p ritsuryo --test public_api -- --ignored holiday_table_covers_next_year

# Cargo decides whether the module is up to date and keeps its modification time if it is.
$(WASM_TARGET): FORCE
	cargo build -p ritsuryo-wasm --target wasm32-unknown-unknown --release

$(WASM_PKG) &: $(WASM_TARGET) $(firstword $(MAKEFILE_LIST)) $(wildcard flake.lock)
	wasm-bindgen --target web --out-dir $(WASM_BINDGEN_DIR) --out-name ritsuryo_wasm $(WASM_TARGET)
	mkdir -p web/pkg
	wasm-opt -Oz --enable-bulk-memory --enable-nontrapping-float-to-int -o $(WASM_BINDGEN_DIR)/optimized.wasm $(WASM_BINDGEN_DIR)/ritsuryo_wasm_bg.wasm
	cp $(WASM_BINDGEN_DIR)/ritsuryo_wasm.js $(WASM_BINDGEN_DIR)/ritsuryo_wasm.d.ts web/pkg/
	cp $(WASM_BINDGEN_DIR)/optimized.wasm web/pkg/ritsuryo_wasm_bg.wasm

.PHONY: wasm
wasm: $(WASM_PKG)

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
	cp web/index.html web/app.js web/form-logic.js web/worker.js web/style.css $(WEB_DIST)/
	cp $(WASM_PKG) $(WEB_DIST)/pkg/

# The audit shares lean/.lake/packages, so it builds after the Lean package.
.PHONY: audit-build
audit-build: lean-build
	lake -d audit build --wfail

.PHONY: $(AUDIT_KEEL)
$(AUDIT_KEEL): audit-keel/%: audit-build
	$(LEANKEEL_CHECK) audit/Audit/$*.lean

.PHONY: audit
audit: audit-build $(AUDIT_KEEL)

.PHONY: check
check: fmt-check check-versions prove lint test test-wasm
