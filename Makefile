PROJECT ?= warplan

.PHONY: help setup server build testing test check clean destroy

help:
	@echo "Comandos disponibles para el entorno local ($(PROJECT)):"
	@echo "  setup     Verifica dependencias (Node, Rust) e instala paquetes"
	@echo "  server    Inicia Warplan en modo desarrollo con hot-reload"
	@echo "  build     Genera el instalable nativo de producción (.app / .dmg / .deb / .msi)"
	@echo "  testing   Ejecuta la suite de tests (admite ARGS='nombre_test')"
	@echo "  test      Alias de testing"
	@echo "  check     Ejecuta verificación de tipos TypeScript y linter Rust (clippy)"
	@echo "  destroy   Limpia dependencias y artefactos compilados (node_modules, target, dist)"

setup:
	@echo ""
	@echo "Verificando herramientas del sistema..."
	@command -v node >/dev/null 2>&1 || { echo "Error: Node.js no está instalado."; exit 1; }
	@command -v cargo >/dev/null 2>&1 || [ -x "$$HOME/.cargo/bin/cargo" ] || { echo "Error: Rust/Cargo no está instalado. Ejecuta: curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh"; exit 1; }
	@echo "Instalando dependencias de frontend (npm)..."
	npm install
	@echo "Descargando crates de Rust (cargo fetch)..."
	PATH="$$HOME/.cargo/bin:$$PATH" cargo fetch --manifest-path src-tauri/Cargo.toml
	@echo ""
	@echo "Configuración completa. Ejecuta 'make server' para iniciar Warplan."

server:
	@echo "Levantando Warplan en modo desarrollo..."
	PATH="$$HOME/.cargo/bin:$$PATH" npm run tauri dev

build:
	@echo "Compilando instalable de producción de Warplan..."
	PATH="$$HOME/.cargo/bin:$$PATH" npm run tauri build
	@echo ""
	@echo "Instalables generados en src-tauri/target/release/bundle/"

testing:
	@echo "Ejecutando tests de backend (Rust)..."
ifdef ARGS
	PATH="$$HOME/.cargo/bin:$$PATH" cargo test --manifest-path src-tauri/Cargo.toml $(ARGS)
else
	PATH="$$HOME/.cargo/bin:$$PATH" cargo test --manifest-path src-tauri/Cargo.toml
endif
	@echo "Ejecutando tests de frontend (Vitest)..."
ifdef ARGS
	npm run test -- $(ARGS)
else
	npm run test
endif

test: testing

check:
	@echo "Verificando tipos TypeScript..."
	npm run typecheck
	@echo "Verificando Rust (cargo clippy)..."
	PATH="$$HOME/.cargo/bin:$$PATH" cargo clippy --manifest-path src-tauri/Cargo.toml -- -D warnings

destroy:
	@echo "Limpiando artefactos locales de compilación..."
	rm -rf node_modules dist src-tauri/target
