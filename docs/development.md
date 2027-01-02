[← Volver al README](../README.md)

# Entorno de desarrollo

## 1. Requisitos comunes (todos los sistemas)

- **Node.js 20+** y **npm** (recomendado vía `nvm` o instalador oficial).
- **Rust y Cargo** (vía `rustup`):
  ```sh
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
  ```

## 2. Dependencias nativas por sistema operativo

- **macOS:**
  ```sh
  xcode-select --install
  ```
- **Linux (Debian/Ubuntu):**
  ```sh
  sudo apt update
  sudo apt install -y libwebkit2gtk-4.1-dev build-essential curl wget file \
    libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev
  ```
- **Windows:**
  - Microsoft C++ Build Tools (con carga de trabajo *Desktop development with C++*).
  - WebView2 Runtime (incluido por defecto en Windows 11).

---

## 3. Flujo de trabajo local

1. **Instalar dependencias** (Node + crates de Rust):
   ```sh
   make setup
   ```
2. **Iniciar en modo desarrollo** (hot-reload para frontend + compilación del backend Rust):
   ```sh
   make server
   ```

### Comandos útiles del `Makefile`

| Comando | Descripción |
| :--- | :--- |
| `make help` | Lista todos los comandos disponibles. |
| `make testing` | Ejecuta pruebas unitarias de Rust y frontend (`ARGS="..."` para filtrar). |
| `make check` | Verifica tipos TypeScript (`tsc --noEmit`) y linter de Rust (`cargo clippy -- -D warnings`). |
| `make build` | Compila la aplicación y genera el instalable nativo para tu SO. |
| `make destroy` | Limpia `node_modules`, `dist` y `src-tauri/target`. |

---

## 4. Compilar instalables en local

```sh
make build
```

Los artefactos generados quedan en `src-tauri/target/release/bundle/`:

- **macOS:** `bundle/dmg/Warplan_<version>_<arch>.dmg` y `bundle/macos/Warplan.app`.
- **Linux:** `bundle/deb/*.deb` y `bundle/appimage/*.AppImage`.
- **Windows:** `bundle/msi/*.msi` y `bundle/nsis/*-setup.exe`.

---

## 5. Contribuir

Consulta [CONTRIBUTING.md](../CONTRIBUTING.md) para el flujo de ramas, verificaciones obligatorias antes de abrir un PR y reglas del repositorio.
