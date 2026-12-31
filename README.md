<p align="center">
  <img src="app-icon.svg" alt="Warplan Logo" width="88" height="88" />
</p>

<h1 align="center">Warplan</h1>

<p align="center">
  <strong>Mapa de guerra táctico multiplataforma (macOS, Linux y Windows) para gestionar servidores locales, detectar puertos y exponer URLs <code>*.localhost</code>.</strong>
</p>

<p align="center">
  <img src="docs/preview.jpg" alt="Vista previa de Warplan" width="100%" />
</p>

---

## Características principales

- **Mapa de Guerra interactivo (`@xyflow/react`):**
  - Cada proyecto es una tarjeta táctica arrastrable con su nombre, ícono y badges de stack tecnológico (`Rails`, `Ruby`, `React`, `Vite`, `Next.js`, `Node.js`, `Django`, `Python`, `Rust`, `Go`, `Docker`, `Make`).
  - **Minimapa con identidad:** Muestra las iniciales y un color único por proyecto.
  - **Terrenos configurables y navegables:** Cambia entre **Grafito** (por defecto), **Isla**, **Desierto**, **Ciudad** e **Infierno**; el fondo se desplaza y escala junto con el pan y zoom del canvas.
- **Ejecución y control grupal (`portable-pty` + `xterm.js`):**
  - Inicia o detiene cualquier servidor (`make server`, `docker compose up`, `npm run dev`, `rails s`, etc.) con pseudo-terminal real y logs ANSI en tiempo real.
  - **Control en conjunto:** Conecta proyectos entre sí (por ejemplo, Frontend ↔ API) para iniciarlos o detenerlos en grupo; elimina cualquier conexión con un clic en el botón `×`.
  - **Detener sin perder datos:** los proyectos Docker Compose se detienen con `docker compose stop` (no `down`), así los contenedores y sus volúmenes se conservan.
  - **Apagar todo:** Botón nuclear en la barra superior con diálogo de confirmación para detener todos los servidores activos y sus contenedores.
- **Terminales extras interactivas por proyecto:**
  - Abre `n` pestañas `Shell` persistentes por proyecto (independientes del servidor y build) desde la tarjeta o el panel inferior redimensionable, con renombrado por doble clic.
  - **Editor de comandos multilínea (estilo Warp):** Permite editar libremente con mouse/teclado y pegar bloques multilínea antes de enviar (`Enter` envía, `Shift+Enter` inserta salto de línea), además de `Ctrl+C` (`^C`) para interrumpir procesos.
  - **Historial y autocompletado:** Combina el historial de la shell del sistema (`.zsh_history`, `.bash_history`, PowerShell) con historial propio por proyecto (`↑/↓` y búsqueda incremental `Ctrl+R`), ghost text inline y autocompletado con `Tab` para rutas en el `cwd` activo, scripts de `package.json`/`Makefile` y binarios en `$PATH`.
  - **Modo Directo (Raw PTY):** Alterna automáticamente al detectar aplicaciones de pantalla completa (`vim`, `htop`, `less`) o de forma manual desde el editor.
  - **Logs por contenedor:** en proyectos Docker Compose, cada servicio (`app`, `postgres`, `redis`...) tiene su propia pestaña con `docker compose logs -f` mientras el proyecto corre.
  - **Comando de inicio por terminal:** Cada pestaña puede guardar un comando (ej. `bundle exec sidekiq`, `yarn build --watch`) que se ejecuta al iniciar el proyecto y recibe `Ctrl+C` al detenerlo, para levantar el stack completo con un clic y con un log por proceso.
- **Radar de puertos y protección contra conflictos:**
  - Detecta puertos ocupados en tiempo real tanto por procesos locales (`sysinfo` + `netstat2`) como por Docker (`docker compose ps --format json`).
  - Al iniciar un proyecto, verifica si su puerto web está ocupado por **otro proyecto de Warplan** o por un **proceso/contenedor externo**, ofreciendo detenerlo o **levantar en el siguiente puerto libre** (ej. `:3000` → `:3001`) antes de arrancar.
  - **Puertos de Docker Compose sin tocar el repo:** si un puerto publicado (ej. Postgres `5432`) está ocupado por otro proyecto o proceso, Warplan lo remapea al siguiente libre con un override propio (`COMPOSE_FILE`) y exporta `PGPORT`/`REDIS_URL` para las apps que corren fuera de Docker.
  - Muestra la transición real de arranque (`Starting` → `Running`) con animación progresiva rojo → ámbar → verde hasta que el servidor responde.
- **Compatibilidad Windows + WSL:**
  - Reconoce carpetas dentro de WSL (`\\wsl.localhost\<distro>\...` y `\\wsl$\<distro>\...`) y ejecuta comandos y Docker Compose directamente vía `wsl.exe` usando el entorno Linux real (`npm`, `nvm`, `make`, `docker`).
  - **Abrir en VS Code (solo Windows):** Abre el proyecto vía Remote - WSL respetando sus settings (ej. colores de `.vscode/settings.json`). Los proyectos conectados se abren juntos en una sola ventana, usando el `.code-workspace` del grupo si existe.
- **URLs locales automáticas (`*.localhost`):**
  - Reverse proxy HTTP/WebSocket embebido en Rust (`127.0.0.1:8080`) con soporte IPv4 e IPv6 (`[::1]`) y WebSockets (HMR).

---

## Arquitectura

```text
Warplan/
├── Makefile                    # Comandos estándar (setup, server, build, testing, check, destroy)
├── package.json                # Dependencias frontend + CLI de Tauri
├── app-icon.svg                # Logo vectorial de Warplan
├── public/terrains/            # Mapas cenitales locales (island, desert, city, hell)
├── docs/preview.jpg            # Captura de vista previa
├── src/                        # Frontend React + TypeScript + Tailwind + React Flow + xterm.js
│   ├── App.tsx                 # Mapa principal, grupos conectados y estado en vivo
│   ├── components/
│   │   ├── ProjectNode.tsx     # Tarjeta táctica de proyecto
│   │   ├── TechIcon.tsx        # Íconos vectoriales por stack tecnológico
│   │   ├── DeletableEdge.tsx   # Conexión entre proyectos con botón de borrado directo
│   │   ├── LogsDrawer.tsx      # Panel inferior con Logs y pestañas Shell persistentes
│   │   ├── InteractiveTerminal.tsx # Terminal xterm.js interactiva con soporte Raw PTY
│   │   ├── CommandComposer.tsx # Editor multilínea con historial y autocompletado
│   │   ├── ProjectModal.tsx    # Modal nativo para crear/editar y autodetectar carpetas
│   │   ├── ActivePortsPanel.tsx # Panel flotante de puertos activos
│   │   ├── BuildConfirmModal.tsx # Confirmación antes de ejecutar build opcional
│   │   ├── PortConflictModal.tsx # Alerta de puerto ocupado (interno o externo)
│   │   └── StopAllModal.tsx    # Confirmación antes de apagar todos los servidores
│   └── utils/
│       ├── formatters.ts       # URLs, iniciales, colores, grafos y detección de conflictos
│       ├── terminalComposer.ts # Helpers de envío multilínea, ghost text y completado
│       └── terrains.ts         # Catálogo de terrenos configurables
└── src-tauri/                  # Backend nativo en Rust (Tauri v2)
    ├── Cargo.toml
    ├── tauri.conf.json
    └── src/
        ├── main.rs             # Punto de entrada binario
        ├── lib.rs              # Comandos IPC, tray icon y radar periódico de puertos
        ├── models.rs           # Estructuras de datos (ProjectConfig, WarplanStore, PortInfo)
        ├── storage.rs          # Persistencia local en warplan.json
        ├── detector.rs         # Detección automática de stack y comando sugerido (prioriza make server)
        ├── compose.rs          # Remapeo de puertos Docker Compose y servicios para logs por contenedor
        ├── process.rs          # Motor PTY multiplataforma, sonda Starting->Running y árbol de PIDs
        ├── terminals.rs        # Gestor de N sesiones PTY interactivas por proyecto
        ├── terminal_assist.rs  # Historial (SO + proyecto) y motor de autocompletado
        ├── ports.rs            # Radar de puertos locales, Docker Compose y ocupantes externos
        ├── proxy.rs            # Reverse proxy HTTP/WebSocket para *.localhost (IPv4 + IPv6)
        └── wsl.rs              # Soporte de rutas UNC y ejecución dentro de WSL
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
2. Inicia Warplan con hot-reload para frontend y compilación del backend Rust:
   ```sh
   make server
   ```
3. Otros comandos útiles del `Makefile`:
   - `make help` — Lista todos los comandos disponibles.
   - `make testing` — Ejecuta las pruebas unitarias de Rust y frontend (`ARGS="..."` para filtrar).
   - `make check` — Verifica tipos TypeScript (`tsc --noEmit`) y linter de Rust (`cargo clippy -- -D warnings`).
   - `make destroy` — Limpia `node_modules`, `dist` y `src-tauri/target`.

---

## Cómo generar el instalable

Para compilar la aplicación lista para instalar en tu sistema operativo:

```sh
make build
```

Los instalables se generan en `src-tauri/target/release/bundle/`:
- **macOS (recomendado con Homebrew — sin aviso de Gatekeeper):**
  ```sh
  brew install --cask andamio-ingenieria/tap/warplan
  ```
- **macOS (manual desde `.dmg`):** `bundle/dmg/Warplan_0.1.0_aarch64.dmg` (o `x64`) y `bundle/macos/Warplan.app`.
  - Ábrelo y arrastra **Warplan.app** a tu carpeta **Aplicaciones** (`/Applications`).
  - **Nota sobre macOS Gatekeeper:** Si descargas el `.dmg` desde GitHub Releases y macOS indica que la app *"está dañada"* (por no estar notarizada con cuenta Apple Developer), ejecuta una vez en Terminal tras copiarla a `/Applications`:
    ```sh
    xattr -cr /Applications/Warplan.app
    ```
- **Linux:** `bundle/deb/*.deb` y `bundle/appimage/*.AppImage`.
- **Windows:** `bundle/msi/*.msi` y `bundle/nsis/*-setup.exe`.

> Tu configuración de proyectos (`warplan.json`) se guarda en el directorio de configuración del usuario del sistema operativo (en macOS: `~/Library/Application Support/com.warplan.Warplan/warplan.json`), por lo que al reinstalar o actualizar la app no pierdes tus proyectos.

---

## Consideraciones para proyectos compatibles (Docker y puertos alternativos)

Cuando usas la opción **Levantar en `:3001`** (siguiente puerto libre), Warplan inyecta las variables de entorno `PORT`, `VITE_PORT` y `WEB_PORT` y adapta comandos locales comunes (`rails s`, `manage.py runserver`, `vite`), además de redirigir el proxy `*.localhost:8080` al nuevo puerto.

Si tu proyecto corre dentro de **Docker Compose** y tiene un puerto fijo del host en `docker-compose.yml` (por ejemplo `3000:3000`), Docker fallará al intentar reservar `:3000` aunque el servidor interno acepte otro puerto. Para que funcione sin cambiar el puerto interno de tu aplicación, parametriza el puerto del host usando `PORT` con valor por defecto:

```yaml
services:
  app:
    ports:
      - "${PORT:-3000}:3000"
```

- Al iniciar normalmente (`make server` o `docker compose up`), sigue usando `3000:3000`.
- Al usar **Levantar en `:3001`** desde Warplan, Docker mapea `3001:3000` automáticamente sin conflictos.

---

## Cómo funcionan los releases y actualizaciones

1. **Publicar un release multiplataforma (GitHub Actions):**
   - El workflow [release.yml](.github/workflows/release.yml) se dispara automáticamente al subir un tag `vX.Y.Z`:
     ```sh
     git tag v0.9.1
     git push origin v0.9.1
     ```
   - Compila y adjunta al Release los instalables para **macOS (Universal)**, **Linux (`.deb` / `.AppImage` / `.rpm`)** y **Windows (`.msi` / `.exe`)**, además de los archivos de firma `.sig` y **`latest.json`**.
   - Si el secret `HOMEBREW_TAP_TOKEN` está configurado, el job `update-homebrew` actualiza automáticamente el cask en [`Andamio-Ingenieria/homebrew-tap`](https://github.com/Andamio-Ingenieria/homebrew-tap).
2. **Actualizaciones automáticas in-app (`tauri-plugin-updater`):**
   - Al abrir Warplan, la app consulta en segundo plano `latest.json` en GitHub Releases y valida la firma criptográfica **Minisign** (`TAURI_SIGNING_PRIVATE_KEY` en GitHub Secrets).
   - Cuando hay una versión nueva, aparece un botón **`vX.Y.Z disponible`** en la barra superior que descarga (con progreso), instala y reinicia la aplicación sin perder tu configuración (`warplan.json`).
   - **Soporte por plataforma:**
     - **macOS:** compatible con auto-update in-app y vía Homebrew (`brew upgrade --cask warplan`).
     - **Windows:** compatible con auto-update in-app usando el instalador NSIS (`*-setup.exe`).
     - **Linux:** compatible con auto-update in-app usando `.AppImage` (quienes usen `.deb`/`.rpm` actualizan manualmente descargando el nuevo paquete).
3. **Actualización manual:**
   - Descarga el nuevo instalable desde la pestaña **Releases** en GitHub (o ejecuta `make build` en local) y reemplaza la app instalada.

---

## Licencia

[MIT](LICENSE)
