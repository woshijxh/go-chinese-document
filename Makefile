.PHONY: data converter-test test build check link pack marketplace-pack clean

data:
	cd tools/builddocs && go run . -source ../../third_party/go-docs-zh -frameworks ../../frameworks/zh -out ../../src/data/docs.rs

converter-test:
	cd tools/builddocs && go test ./...

test: data converter-test
	cargo test

build:
	openidea-plugin build

check:
	openidea-plugin check

link:
	openidea-plugin link

pack: build
	openidea-plugin pack

marketplace-pack:
	cargo run --release --manifest-path tools/marketplace/Cargo.toml -- pack --dir . --key woshijxh.key --publisher woshijxh

clean:
	rm -rf dist target src/data/docs.rs
