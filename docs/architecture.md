[← Volver al README](../README.md)

# Arquitectura

Warplan es una aplicación de escritorio construida con **Tauri v2**: frontend en **React + TypeScript + Tailwind CSS + React Flow + xterm.js** y backend nativo en **Rust**.

```text
Warplan/
├── Makefile                        # Comandos estándar (setup, server, build, testing, check, destroy)
├── package.json                    # Dependencias frontend + CLI de Tauri
├── app-icon.svg                    # Logo vectorial de Warplan
├── public/terrains/                # Mapas cenitales locales (island, desert, city, hell)
├── docs/                           # Documentación y captura de vista previa
├── src/                            # Frontend React + TypeScript
│   ├── App.tsx                     # Mapa principal, grupos conectados y estado en vivo
│   ├── types.ts                    # Tipos compartidos entre frontend e IPC
│   ├── components/
│   │   ├── ProjectNode.tsx         # Tarjeta táctica de proyecto
│   │   ├── TechIcon.tsx            # Íconos vectoriales por stack tecnológico
│   │   ├── DeletableEdge.tsx       # Conexión entre proyectos con botón de borrado directo
│   │   ├── LogsDrawer.tsx          # Panel inferior con Logs y pestañas Shell persistentes
│   │   ├── InteractiveTerminal.tsx # Terminal xterm.js interactiva con soporte Raw PTY
│   │   ├── CommandComposer.tsx     # Editor multilínea con historial y autocompletado
│   │   ├── ProjectModal.tsx        # Modal nativo para crear/editar y autodetectar carpetas
│   │   ├── ActivePortsPanel.tsx    # Panel flotante de puertos activos
│   │   ├── BuildConfirmModal.tsx   # Confirmación antes de ejecutar build opcional
│   │   ├── PortConflictModal.tsx   # Alerta de puerto ocupado (interno o externo)
│   │   ├── StopAllModal.tsx        # Confirmación antes de apagar todos los servidores
│   │   └── UpdateButton.tsx        # Indicador y flujo de descarga de actualizaciones in-app
│   └── utils/
│       ├── formatters.ts           # URLs, iniciales, colores, grafos y detección de conflictos
│       ├── terminalComposer.ts     # Helpers de envío multilínea, ghost text y completado
│       └── terrains.ts             # Catálogo de terrenos configurables
└── src-tauri/                      # Backend nativo en Rust (Tauri v2)
    ├── Cargo.toml
    ├── tauri.conf.json
    └── src/
        ├── main.rs                 # Punto de entrada binario
        ├── lib.rs                  # Comandos IPC, tray icon y radar periódico de puertos
        ├── models.rs               # Estructuras de datos (ProjectConfig, WarplanStore, PortInfo)
        ├── storage.rs              # Persistencia local en warplan.json
        ├── detector.rs             # Detección automática de stack y comando sugerido (prioriza make server)
        ├── compose.rs              # Remapeo de puertos Docker Compose y servicios para logs por contenedor
        ├── process.rs              # Motor PTY multiplataforma, sonda Starting->Running y árbol de PIDs
        ├── terminals.rs            # Gestor de N sesiones PTY interactivas por proyecto
        ├── terminal_assist.rs      # Historial (SO + proyecto) y motor de autocompletado
        ├── ports.rs                # Radar de puertos locales, Docker Compose y ocupantes externos
        ├── proxy.rs                # Reverse proxy HTTP/WebSocket para *.localhost (IPv4 + IPv6)
        └── wsl.rs                  # Soporte de rutas UNC y ejecución dentro de WSL
```
