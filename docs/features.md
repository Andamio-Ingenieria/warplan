[← Volver al README](../README.md)

# Funcionalidades

## Mapa de Guerra interactivo

Construido con `@xyflow/react`:

- **Tarjetas tácticas:** cada proyecto es un nodo arrastrable con su nombre, ícono y badges de stack tecnológico detectado (`Rails`, `Ruby`, `React`, `Vite`, `Next.js`, `Node.js`, `Django`, `Python`, `Rust`, `Go`, `Docker`, `Make`).
- **Minimapa con identidad:** muestra las iniciales y un color único por proyecto para navegar rápido en mapas grandes.
- **Terrenos configurables y navegables:** alterna entre **Grafito** (por defecto), **Isla**, **Desierto**, **Ciudad** e **Infierno**; el fondo se desplaza y escala junto con el pan y zoom del canvas.

---

## Ejecución y control grupal

Construido con `portable-pty` y `xterm.js`:

- **Pseudo-terminal real:** inicia o detiene cualquier servidor (`make server`, `docker compose up`, `npm run dev`, `rails s`, etc.) con logs ANSI en tiempo real.
- **Control en conjunto:** conecta proyectos entre sí (por ejemplo, Frontend ↔ API) para iniciarlos o detenerlos en grupo; elimina cualquier conexión con un clic en el botón `×`.
- **Detener sin perder datos:** los proyectos Docker Compose se detienen con `docker compose stop` (no `down`), conservando contenedores y volúmenes.
- **Apagar todo:** botón nuclear en la barra superior con diálogo de confirmación para detener todos los servidores activos y sus contenedores.
- **Build opcional:** permite configurar un comando de build por proyecto con confirmación previa antes de ejecutarlo.

---

## Terminales extras interactivas por proyecto

- **Pestañas persistentes:** abre `n` pestañas `Shell` independientes del servidor y build desde la tarjeta o el panel inferior redimensionable, con renombrado por doble clic.
- **Editor de comandos multilínea (estilo Warp):** edita libremente con mouse/teclado y pega bloques multilínea antes de enviar (`Enter` envía, `Shift+Enter` inserta salto de línea), además de `Ctrl+C` (`^C`) para interrumpir procesos.
- **Historial y autocompletado:**
  - Combina el historial de la shell del sistema (`.zsh_history`, `.bash_history`, PowerShell) con historial propio por proyecto (`↑/↓` y búsqueda incremental `Ctrl+R`).
  - Ghost text inline y autocompletado con `Tab` para rutas en el `cwd` activo, scripts de `package.json`/`Makefile` y binarios en `$PATH`.
- **Modo Directo (Raw PTY):** alterna automáticamente al detectar aplicaciones de pantalla completa (`vim`, `htop`, `less`) o de forma manual desde el editor.
- **Logs por contenedor:** en proyectos Docker Compose, cada servicio (`app`, `postgres`, `redis`, etc.) tiene su propia pestaña con `docker compose logs -f` mientras el proyecto corre.
- **Comando de inicio por terminal:** cada pestaña puede guardar un comando (ej. `bundle exec sidekiq`, `yarn build --watch`) que se ejecuta al iniciar el proyecto y recibe `Ctrl+C` al detenerlo, levantando todo el stack con un clic y un log por proceso.

---

## Radar de puertos y protección contra conflictos

- **Detección en tiempo real:** escanea puertos ocupados tanto por procesos locales (`sysinfo` + `netstat2`) como por Docker (`docker compose ps --format json`), visibles en el panel flotante de puertos activos.
- **Resolución antes de arrancar:** al iniciar un proyecto, verifica si su puerto web está ocupado por otro proyecto de Warplan o por un proceso/contenedor externo, ofreciendo detenerlo o **levantar en el siguiente puerto libre** (ej. `:3000` → `:3001`).
- **Remapeo automático en Docker Compose:** si un puerto publicado de un servicio auxiliar (ej. Postgres `5432`) está ocupado, Warplan lo remapea al siguiente libre sin modificar el repositorio. Ver [Docker Compose y Windows/WSL](docker-and-wsl.md).
- **Sonda de arranque real:** muestra la transición `Starting` → `Running` con animación progresiva rojo → ámbar → verde hasta que el servidor responde.

---

## URLs locales automáticas (`*.localhost`)

- Reverse proxy HTTP/WebSocket embebido en Rust (`127.0.0.1:8080` por defecto).
- Soporte **IPv4 e IPv6 (`[::1]`)** para upstreams locales.
- Soporte completo para **WebSockets** (Hot Module Replacement / HMR).
- Si un proyecto arranca en un puerto alternativo (`:3001`), el proxy redirige `*.localhost:8080` automáticamente al nuevo puerto.
