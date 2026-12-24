# Cómo contribuir a Warplan

Gracias por tu interés en contribuir.

## Flujo de trabajo

1. Haz un fork del repositorio (si no eres mantenedor).
2. Crea una rama descriptiva desde `main` (ej. `feat/mi-mejora` o `fix/mi-correccion`).
3. Realiza tus cambios con diffs acotados y agrega pruebas cuando corresponda.
4. Verifica localmente antes de abrir el PR:
   ```bash
   npm run typecheck
   npm test
   cargo test --manifest-path src-tauri/Cargo.toml
   ```
5. Abre un Pull Request hacia `main` completando el template.

## Reglas del repositorio

- No se permiten pushes directos a `main`. Todo cambio entra por PR.
- Todo PR requiere aprobación de un mantenedor (`CODEOWNERS`) y checks de CI en verde.
- Los releases (`tags v*`) son generados únicamente por mantenedores mediante GitHub Actions.
- Las contribuciones externas pueden requerir aprobación manual de mantenedores antes de ejecutar los workflows de CI.
