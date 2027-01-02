[← Volver al README](../README.md)

# Docker Compose y Windows/WSL

## Proyectos con Docker Compose y puertos alternativos

Cuando usas la opción **Levantar en `:3001`** (siguiente puerto libre), Warplan:

1. Inyecta las variables de entorno `PORT`, `VITE_PORT` y `WEB_PORT`.
2. Adapta comandos locales comunes (`rails s`, `manage.py runserver`, `vite`).
3. Redirige el proxy `*.localhost:8080` al nuevo puerto automáticamente.

### Parametrizar el puerto web en `docker-compose.yml`

Si tu proyecto corre dentro de **Docker Compose** y tiene un puerto fijo del host (por ejemplo `3000:3000`), Docker fallará al intentar reservar `:3000` aunque el servidor interno acepte otro puerto.

Para que funcione sin cambiar el puerto interno de tu aplicación, parametriza el puerto del host usando `PORT` con valor por defecto:

```yaml
services:
  app:
    ports:
      - "${PORT:-3000}:3000"
```

- Al iniciar normalmente (`make server` o `docker compose up`), sigue usando `3000:3000`.
- Al usar **Levantar en `:3001`** desde Warplan, Docker mapea `3001:3000` automáticamente sin conflictos.

### Puertos de servicios auxiliares sin tocar el repo

Si un puerto publicado por un servicio auxiliar (por ejemplo Postgres `5432` o Redis `6379`) ya está ocupado por otro proyecto o proceso del sistema:

- Warplan genera un override propio mediante `COMPOSE_FILE` para remapear ese servicio al siguiente puerto libre sin modificar archivos del repositorio.
- Exporta variables como `PGPORT` y `REDIS_URL` para las aplicaciones que corren fuera de Docker y necesitan conectarse a esos servicios.

### Detención segura y logs por servicio

- Al detener un proyecto Docker Compose, Warplan ejecuta `docker compose stop` (en lugar de `down`) para conservar contenedores y volúmenes.
- Mientras el proyecto corre, cada servicio definido en Compose obtiene su propia pestaña con `docker compose logs -f`.

---

## Compatibilidad con Windows + WSL

- **Detección de rutas UNC:** Warplan reconoce carpetas ubicadas dentro de WSL (`\\wsl.localhost\<distro>\...` y `\\wsl$\<distro>\...`).
- **Ejecución nativa en Linux:** los comandos de servidor, terminales interactivas y Docker Compose se ejecutan directamente vía `wsl.exe` usando el entorno Linux real (`npm`, `nvm`, `make`, `docker`).
- **Abrir en VS Code (solo Windows):**
  - Abre el proyecto mediante **Remote - WSL**, respetando su configuración local (como los colores de `.vscode/settings.json`).
  - Los proyectos conectados entre sí en el mapa se abren juntos en una sola ventana, reutilizando el archivo `.code-workspace` del grupo si existe.
