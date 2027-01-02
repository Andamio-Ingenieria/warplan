[← Volver al README](../README.md)

# Releases y actualizaciones

## 1. Publicar un release multiplataforma (GitHub Actions)

El workflow [release.yml](../.github/workflows/release.yml) se dispara automáticamente al subir un tag con formato `vX.Y.Z`:

```sh
git tag v0.9.2
git push origin v0.9.2
```

El pipeline ejecuta automáticamente:

- Compilación y subida al Release de los instalables para:
  - **macOS (Universal)**
  - **Linux (`.deb` / `.AppImage` / `.rpm`)**
  - **Windows (`.msi` / `*-setup.exe`)**
- Generación y adjunto de firmas criptográficas `.sig` y del manifiesto **`latest.json`**.
- **Homebrew tap:** si el secret `HOMEBREW_TAP_TOKEN` está configurado, el job `update-homebrew` actualiza automáticamente el cask en [`Andamio-Ingenieria/homebrew-tap`](https://github.com/Andamio-Ingenieria/homebrew-tap).

---

## 2. Actualizaciones automáticas in-app (`tauri-plugin-updater`)

- Al abrir Warplan, la app consulta `latest.json` en GitHub Releases en segundo plano y valida la firma criptográfica **Minisign** (generada con `TAURI_SIGNING_PRIVATE_KEY` en GitHub Secrets).
- Si existe una versión nueva, muestra el botón **`vX.Y.Z disponible`** en la barra superior que descarga (con barra de progreso), instala y reinicia la aplicación sin perder `warplan.json`.

### Matriz de soporte por plataforma

| Plataforma | Auto-update in-app | Otros métodos |
| :--- | :--- | :--- |
| **macOS** | Sí | `brew upgrade --cask warplan` o `.dmg` manual |
| **Windows** | Sí (instalador NSIS `*-setup.exe`) | `.msi` manual |
| **Linux** | Sí (`.AppImage`) | `.deb` / `.rpm` manual |

---

## 3. Actualización manual

Descarga el nuevo instalable desde [GitHub Releases](https://github.com/Andamio-Ingenieria/warplan/releases/latest) (o ejecuta `make build` en local) y reemplaza la aplicación instalada.
