default:
    @just --list

build-wasm:
    wasm-pack build crates/engine-wasm --target web --out-dir ../../apps/web/src/wasm-pkg

build-wasm-dev:
    wasm-pack build crates/engine-wasm --dev --target web --out-dir ../../apps/web/src/wasm-pkg

dev: build-wasm-dev
    npm --workspace=apps/web run dev

build: build-wasm
    npm --workspace=apps/web run build

test:
    cargo test --workspace

clean:
    cargo clean
    rm -rf apps/web/src/wasm-pkg apps/web/dist
