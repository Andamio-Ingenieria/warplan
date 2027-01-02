<p align="center">
  <img src="app-icon.svg" alt="Warplan Logo" width="88" height="88" />
</p>

<h1 align="center">Warplan</h1>

<p align="center">
  <strong>Mapa de guerra táctico multiplataforma (macOS, Linux y Windows) para gestionar servidores locales, detectar puertos y exponer URLs <code>*.localhost</code>.</strong>
</p>

<p align="center">
  <a href="https://github.com/Andamio-Ingenieria/warplan/releases/latest">
    <img src="https://img.shields.io/github/v/release/Andamio-Ingenieria/warplan?style=flat-square" alt="Último Release" />
  </a>
  <a href="LICENSE">
    <img src="https://img.shields.io/github/license/Andamio-Ingenieria/warplan?style=flat-square" alt="Licencia MIT" />
  </a>
  <img src="https://img.shields.io/badge/plataformas-macOS%20%7C%20Linux%20%7C%20Windows-blue?style=flat-square" alt="Plataformas" />
</p>

<p align="center">
  <img src="docs/preview.jpg" alt="Vista previa de Warplan" width="100%" />
</p>

---

## ¿Qué hace Warplan?

- **Mapa interactivo de proyectos:** organiza tus repos como tarjetas tácticas con autodetección de stack, minimapa con iniciales y terrenos navegables.
- **Ejecución y control grupal:** levanta y detiene servidores (`make server`, `docker compose up`, `npm run dev`, etc.) individualmente o en grupo mediante conexiones entre tarjetas.
- **Terminales interactivas por proyecto:** abre múltiples pestañas `Shell` con editor multilínea, historial + autocompletado, logs por contenedor y comandos de inicio automático.
- **Radar de puertos y resolución de conflictos:** detecta puertos ocupados (locales y Docker) y permite detener al ocupante o levantar en el siguiente puerto libre sin tocar el repo.
- **Proxy local `*.localhost`:** reverse proxy HTTP/WebSocket embebido en Rust (`127.0.0.1:8080`, IPv4 + IPv6) para acceder a cada app por nombre.
- **Multiplataforma + Windows/WSL:** ejecuta proyectos y Docker Compose dentro de WSL y abre grupos en VS Code Remote - WSL.

---

## Instalación rápida

- **macOS (Homebrew — recomendado):**
  ```sh
  brew install --cask andamio-ingenieria/tap/warplan
  ```
- **macOS (`.dmg`), Windows (`.exe` / `.msi`) y Linux (`.AppImage` / `.deb` / `.rpm`):** descarga el instalable desde [GitHub Releases](https://github.com/Andamio-Ingenieria/warplan/releases/latest) y sigue la [Guía de instalación y primeros pasos](docs/quickstart.md).

---

## Documentación

| Guía | Descripción |
| :--- | :--- |
| [Instalación y primeros pasos](docs/quickstart.md) | Instalación por sistema operativo, primeros pasos, ubicación de configuración, actualizaciones y troubleshooting. |
| [Funcionalidades](docs/features.md) | Mapa de guerra, control grupal, terminales interactivas, radar de puertos y proxy `*.localhost`. |
| [Docker Compose y Windows/WSL](docs/docker-and-wsl.md) | Parametrización de puertos en Docker, remapeo automático y ejecución de proyectos en WSL / VS Code. |
| [Entorno de desarrollo](docs/development.md) | Prerrequisitos por SO, flujo local (`make`), pruebas y compilación de instalables. |
| [Arquitectura](docs/architecture.md) | Estructura de directorios y responsabilidad de módulos en React/TypeScript y Rust (Tauri v2). |
| [Releases y actualizaciones](docs/releases.md) | Pipeline de publicación multiplataforma, firma Minisign, auto-updater y Homebrew tap. |
| [Cómo contribuir](CONTRIBUTING.md) | Flujo de ramas, verificaciones locales y reglas del repositorio. |

---

## Licencia

[MIT](LICENSE)
