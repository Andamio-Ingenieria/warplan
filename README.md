# Warplan

**Warplan** es una aplicación de escritorio multiplataforma (macOS, Linux y Windows) construida con **Tauri v2 (Rust + React/TypeScript)** para gestionar proyectos locales sobre un **Mapa de Guerra táctico**:

- Visualiza cada proyecto como un nodo en un canvas interactivo (`@xyflow/react`) con su nombre, stack tecnológico detectado automáticamente, puertos en uso y estado en vivo.
- Ejecuta y detiene cualquier servidor local (`make server`, `docker compose up`, `npm run dev`, `rails s`, etc.) con pseudo-terminal real (`portable-pty`) y logs en vivo (`xterm.js`).
- Detecta automáticamente puertos ocupados tanto por procesos locales (`sysinfo` + `netstat2`) como por servicios de Docker (`docker compose ps`), alertando conflictos entre proyectos.
- Expone URLs locales tipo `http://<slug>.localhost:8080` mediante un reverse proxy HTTP/WebSocket embebido en Rust.

---

## Arquitectura

```text
Warplan/
├── Makefile                 # Comandos estándar (setup, server, build, testing, check, destroy)
├── package.json             # Dependencias frontend + CLI de Tauri
├── src/                     # Frontend React + TypeScript + Tailwind + React Flow + xterm.js
└── src-tauri/               # Backend nativo en Rust
    ├── Cargo.toml
    ├── tauri.conf.json
    └── src/
        ├── main.rs          # Punto de entrada binario
        ├── lib.rs           # Comandos IPC, estado global, tray y ciclo de vida
        ├── models.rs        # Estructuras de datos (ProjectConfig, ProjectRuntime, PortInfo)
        ├── storage.rs       # Persistencia local en warplan.json
        ├── detector.rs      # Detección automática de stack y comando sugerido
        ├── process.rs       # Motor PTY multiplataforma y árbol de procesos
        ├── ports.rs         # Radar de puertos locales y Docker Compose
        └── proxy.rs         # Reverse proxy HTTP/WebSocket para *.localhost
```

---

## Instalación de herramientas de desarrollo

### 1. Requisitos comunes (todos los sistemas)
- **Node.js 20+** y **npm** (recomendado vía `nvm` o instalador oficial).
- **Rust y Cargo** (vía `rustup`):
  ```sh
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
  ```

### 2. Dependencias nativas por sistema operativo

- **macOS:**
  - Xcode Command Line Tools:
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

## Cómo iniciar en local (modo desarrollo)

1. Instala las dependencias del proyecto (Node + crates de Rust):
   ```sh
   make setup
   ```
2. Inicia Warplan con hot-reload para frontend y compilación automática del backend Rust:
   ```sh
   make server
   ```
3. Otros comandos útiles del `Makefile`:
   - `make help` — Lista todos los comandos disponibles.
   - `make testing` — Ejecuta las pruebas unitarias de Rust y frontend (`ARGS="..."` para filtrar).
   - `make check` — Verifica tipos TypeScript (`tsc --noEmit`) y linter de Rust (`cargo clippy`).
   - `make destroy` — Limpia `node_modules`, `dist` y `src-tauri/target`.

---

## Cómo generar el instalable

Para compilar la aplicación lista para instalar en tu sistema operativo:

```sh
make build
```

Los instalables se generan en `src-tauri/target/release/bundle/`:
- **macOS:** `bundle/dmg/Warplan_0.1.0_aarch64.dmg` (o `x64`) y `bundle/macos/Warplan.app`.
  - Ábrelo y arrastra **Warplan.app** a tu carpeta **Aplicaciones** (`/Applications`).
- **Linux:** `bundle/deb/*.deb` y `bundle/appimage/*.AppImage`.
- **Windows:** `bundle/msi/*.msi` y `bundle/nsis/*-setup.exe`.

> Tu configuración de proyectos (`warplan.json`) se guarda en el directorio de configuración del usuario del sistema operativo, por lo que al reinstalar o actualizar la app no pierdes tus proyectos.

---

## Cómo funcionan las actualizaciones

1. **Actualización manual (uso personal / local):**
   - Cuando hagas mejoras al código, ejecuta `make build` y reemplaza la app instalada (por ejemplo, `Warplan.app` en `/Applications`).
2. **Actualizaciones automáticas in-app (cuando publiques releases en GitHub):**
   - Tauri soporta `tauri-plugin-updater` junto con GitHub Releases y firma criptográfica (`TAURI_SIGNING_PRIVATE_KEY`).
   - Al publicar un tag `vX.Y.Z`, un workflow de GitHub Actions compila los binarios de macOS, Linux y Windows y genera `latest.json`.
   - Al abrir Warplan, la app consulta `latest.json`, verifica la firma, descarga la nueva versión y reinicia automáticamente.
