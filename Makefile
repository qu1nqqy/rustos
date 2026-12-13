# Команды rustos. `make` или `make help` — список.

KERNEL   := rustos
TARGET   := x86-rustos
QEMU     ?= qemu-system-x86_64
QEMU_ARGS ?=
SERIAL_ARGS := -serial mon:stdio

DEBUG_IMG   := target/$(TARGET)/debug/bootimage-$(KERNEL).bin
RELEASE_IMG := target/$(TARGET)/release/bootimage-$(KERNEL).bin

.DEFAULT_GOAL := help
.PHONY: help build release run run-release test fmt lint check clean loc

help: ## показать этот список
	@grep -E '^[a-z-]+:.*## ' $(MAKEFILE_LIST) | awk 'BEGIN {FS = ":.*## "} {printf "  \033[36m%-12s\033[0m %s\n", $$1, $$2}'

# --- Каждый день -------------------------------------------------------------

build: ## собрать образ (debug)
	cargo bootimage

release: ## собрать образ (release)
	cargo bootimage --release

run: build ## собрать и запустить в QEMU (выход: Ctrl+A X)
	$(QEMU) -drive format=raw,file=$(DEBUG_IMG) $(SERIAL_ARGS) $(QEMU_ARGS)

run-release: release ## то же с release-образом
	$(QEMU) -drive format=raw,file=$(RELEASE_IMG) $(SERIAL_ARGS) $(QEMU_ARGS)

test: ## все тесты, каждый образ запускается в QEMU
	cargo test

fmt: ## отформатировать код
	cargo fmt

lint: ## clippy для ядра и тестов, предупреждения - ошибки
	cargo clippy --all-targets -- -D warnings

loc: ## показать непустые строки Rust по подсистемам и тестам
	@set -e; counts=$$(find src tests -type f -name '*.rs' -exec awk -f tools/loc.awk {} +); \
	printf '%s\n' "$$counts" | awk -F '\t' 'NF == 2 { lines[$$1] += $$2; files[$$1]++; total += $$2; all_files++ } \
	    END { n = split("kernel,userland,entry,unit tests,integration tests", groups, ","); \
	          printf "%-20s %8s %8s\n", "group", "files", "lines"; \
	          for (i = 1; i <= n; i++) { g = groups[i]; printf "%-20s %8d %8d\n", g, files[g], lines[g] } \
	          printf "%-20s %8d %8d\n", "total", all_files, total }'

# --- Перед коммитом ----------------------------------------------------------

check: ## формат, clippy и тесты разом
	cargo fmt --check
	cargo clippy --all-targets -- -D warnings
	cargo test

clean: ## удалить всё собранное
	cargo clean
