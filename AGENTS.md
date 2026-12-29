# Guía para agentes (Warplan)

Este repositorio es público. Todo cambio debe respetar estas reglas:

## Privacidad y nombres genéricos
- **No incluir rutas personales** en código, tests, placeholders, comentarios ni docs (ej. `/Users/<nombre>`, `/home/<usuario>`, `C:\Users\<nombre>`).
- **No referenciar proyectos privados, clientes ni herramientas internas** (ej. nombres de clientes, launchers internos o marcas como `// ponytail:`).
- **Usar siempre nombres y rutas genéricas** en ejemplos y fixtures: `/Users/dev/projects/mi-proyecto`, `/home/dev/app`, `C:\Users\dev\app`, `mi-app`.
- **No versionar secretos**, archivos `.env`, credenciales ni artefactos autogenerados (`src-tauri/gen/schemas/`, `src-tauri/target/`, `dist/`).

## Convenciones y seguridad
- Comentarios en código en **español**.
- Mantener la política CSP restrictiva en `src-tauri/tauri.conf.json`.
- Escapar HTML en respuestas del reverse proxy (`src-tauri/src/proxy.rs`) y escapar argumentos interpolados en shell con `shell_single_quote`.

## Verificación mínima
```bash
npm run typecheck
npm test
npm run build
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```
