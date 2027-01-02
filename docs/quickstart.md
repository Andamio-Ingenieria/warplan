[← Volver al README](../README.md)

# Instalación y primeros pasos

## Instalación por sistema operativo

### macOS

- **Homebrew (recomendado — sin aviso de Gatekeeper):**
  ```sh
  brew install --cask andamio-ingenieria/tap/warplan
  ```
- **Instalador manual (`.dmg`):**
  1. Descarga el archivo `.dmg` desde [GitHub Releases](https://github.com/Andamio-Ingenieria/warplan/releases/latest).
  2. Ábrelo y arrastra **Warplan.app** a `/Applications`.
  3. Si macOS indica que la aplicación *"está dañada"* (por no estar notarizada con cuenta Apple Developer), ejecuta una vez en Terminal:
     ```sh
     xattr -cr /Applications/Warplan.app
     ```

### Windows

- Descarga el instalador desde [GitHub Releases](https://github.com/Andamio-Ingenieria/warplan/releases/latest):
  - **`*-setup.exe` (NSIS — recomendado):** compatible con actualizaciones automáticas in-app.
  - **`*.msi`:** instalación estándar de Windows.
- Requiere **WebView2 Runtime** (incluido por defecto en Windows 11).

### Linux

- Descarga el paquete desde [GitHub Releases](https://github.com/Andamio-Ingenieria/warplan/releases/latest):
  - **`*.AppImage` (recomendado):** portable y compatible con actualizaciones automáticas in-app.
    ```sh
    chmod +x Warplan_*.AppImage
    ./Warplan_*.AppImage
    ```
  - **`*.deb` (Debian/Ubuntu):**
    ```sh
    sudo apt install ./Warplan_*.deb
    ```
  - **`*.rpm` (Fedora/RHEL):**
    ```sh
    sudo dnf install ./Warplan_*.rpm
    ```

---

## Primeros pasos

1. **Agrega tu primer proyecto:** haz clic en añadir proyecto y selecciona la carpeta local (o ruta WSL en Windows). Warplan detecta automáticamente el stack tecnológico y sugiere el comando de arranque (priorizando `make server`).
2. **Conecta proyectos en grupo (opcional):** arrastra una conexión entre dos tarjetas (por ejemplo, Frontend ↔ API) para iniciarlos o detenerlos juntos con un clic.
3. **Inicia y abre tu app:** pulsa **Start** en la tarjeta y accede mediante la URL local `http://<proyecto>.localhost:8080` o directamente por su puerto.

---

## Persistencia de configuración

Tu configuración de proyectos (`warplan.json`) se guarda en el directorio de configuración del usuario del sistema operativo:

- **macOS:** `~/Library/Application Support/com.warplan.Warplan/warplan.json`
- **Linux:** `~/.config/com.warplan.Warplan/warplan.json`
- **Windows:** `%APPDATA%\com.warplan.Warplan\warplan.json`

Al actualizar o reinstalar Warplan no pierdes tus proyectos ni conexiones.

---

## Actualizaciones

- **In-app (`tauri-plugin-updater`):** al abrir Warplan, la app verifica si hay una versión nueva en GitHub Releases y muestra el botón **`vX.Y.Z disponible`** en la barra superior para descargar, instalar y reiniciar sin perder configuración.
  - Soportado en **macOS**, **Windows (NSIS `.exe`)** y **Linux (`.AppImage`)**.
- **Homebrew (macOS):**
  ```sh
  brew upgrade --cask warplan
  ```
- **Manual (`.deb` / `.rpm` / `.msi` / `.dmg`):** descarga el nuevo instalable desde [GitHub Releases](https://github.com/Andamio-Ingenieria/warplan/releases/latest) y reemplaza la versión instalada.

---

## Troubleshooting

- **macOS dice que Warplan está dañada al abrir el `.dmg`:** ejecuta `xattr -cr /Applications/Warplan.app` o instala mediante Homebrew.
- **Conflicto de puerto al levantar un proyecto Docker Compose:** si `docker-compose.yml` fija un puerto del host (ej. `3000:3000`), parametriza el puerto como `${PORT:-3000}:3000`. Ver [Docker Compose y Windows/WSL](docker-and-wsl.md).
- **Puerto `:8080` ocupado (reverse proxy `*.localhost`):** configura otro puerto de proxy desde la aplicación o libera el proceso que ocupa `:8080`.
- **Proyectos en WSL (Windows):** selecciona la carpeta usando su ruta UNC (`\\wsl.localhost\<distro>\...` o `\\wsl$\<distro>\...`). Ver detalles en [Docker Compose y Windows/WSL](docker-and-wsl.md).
