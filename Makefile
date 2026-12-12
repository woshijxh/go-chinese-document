.PHONY: data converter-test test build check link pack clean

data:
	cd tools/builddocs && go run . -source ../../third_party/go-docs-zh -out ../../src/data/docs.rs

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

clean:
	rm -rf dist target src/data/docs.rs
