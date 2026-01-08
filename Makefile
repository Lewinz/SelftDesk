.PHONY: build build-client build-server run-client run-server app dmg clean

build:
	cargo build

build-client:
	cargo build --bin client

build-server:
	cargo build --bin server

run-client:
	cargo run --bin client

run-server:
	cargo run --bin server

app:
	scripts/build_macos_app.sh

dmg:
	scripts/build_macos_dmg.sh

clean:
	cargo clean
