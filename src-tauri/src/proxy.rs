use std::net::SocketAddr;
use std::sync::{Arc, RwLock};

use bytes::Bytes;
use http_body_util::{combinators::BoxBody, BodyExt, Full};
use hyper::header::{CONNECTION, HOST, UPGRADE};
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper::{Request, Response, StatusCode};
use hyper_util::rt::TokioIo;
use tokio::io::copy_bidirectional;
use tokio::net::{TcpListener, TcpStream};

use crate::models::{ProjectConfig, ProjectRuntime, ProjectStatus};
use crate::process::ProcessManager;

type RespBody = BoxBody<Bytes, hyper::Error>;

/// Estado compartido que permite al reverse proxy resolver <slug>.localhost en vivo
#[derive(Clone)]
pub struct ProxyState {
    pub projects: Arc<RwLock<Vec<ProjectConfig>>>,
    pub process_manager: ProcessManager,
}

/// Inicia el reverse proxy HTTP/WebSocket local en `127.0.0.1:<port>` con apagado limpio
pub async fn bind_proxy_listener(port: u16) -> Result<TcpListener, String> {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    TcpListener::bind(addr)
        .await
        .map_err(|e| format!("No se pudo escuchar en {addr}: {e}"))
}

/// Atiende conexiones entrantes del reverse proxy hasta recibir señal de apagado
pub async fn serve_proxy_listener(
    listener: TcpListener,
    state: ProxyState,
    mut shutdown_rx: tokio::sync::oneshot::Receiver<()>,
) {
    loop {
        tokio::select! {
            _ = &mut shutdown_rx => {
                break;
            }
            accepted = listener.accept() => {
                let Ok((stream, _)) = accepted else {
                    continue;
                };
                let io = TokioIo::new(stream);
                let state_clone = state.clone();

                tokio::spawn(async move {
                    let service = service_fn(move |req| handle_request(req, state_clone.clone()));
                    let _ = http1::Builder::new()
                        .preserve_header_case(true)
                        .title_case_headers(true)
                        .serve_connection(io, service)
                        .with_upgrades()
                        .await;
                });
            }
        }
    }
}

/// Extrae el subdominio `<slug>` desde un header Host tipo `mi-api.localhost:8080`
pub fn extract_slug_from_host(host: &str) -> Option<String> {
    let host_only = host.split(':').next()?.trim().to_lowercase();
    let slug = host_only.strip_suffix(".localhost")?;
    if slug.is_empty() {
        None
    } else {
        Some(slug.to_string())
    }
}

/// Determina el puerto destino de un proyecto (prioriza effective_web_port de la sesión, luego web_port configurado)
pub fn resolve_target_port(project: &ProjectConfig, runtime: &ProjectRuntime) -> Option<u16> {
    if let Some(port) = runtime.effective_web_port {
        return Some(port);
    }
    if let Some(port) = project.web_port {
        return Some(port);
    }
    // Si no hay web_port fijo, preferimos un puerto típico web o el primero disponible
    let preferred = [3000, 5173, 8000, 8080, 4000, 4200];
    for p in preferred {
        if runtime.ports.iter().any(|info| info.port == p) {
            return Some(p);
        }
    }
    runtime.ports.first().map(|info| info.port)
}

async fn handle_request(
    req: Request<hyper::body::Incoming>,
    state: ProxyState,
) -> Result<Response<RespBody>, hyper::Error> {
    let host = req
        .headers()
        .get(HOST)
        .and_then(|h| h.to_str().ok())
        .unwrap_or("");

    let Some(slug) = extract_slug_from_host(host) else {
        return Ok(html_response(
            StatusCode::OK,
            "Warplan Proxy Activo",
            "Accede usando <code>http://&lt;proyecto&gt;.localhost</code>.",
        ));
    };

    let project = {
        let list = state.projects.read().unwrap();
        list.iter()
            .find(|p| p.slug.eq_ignore_ascii_case(&slug))
            .cloned()
    };

    let Some(project) = project else {
        let safe_slug = escape_html(&slug);
        return Ok(html_response(
            StatusCode::NOT_FOUND,
            "Proyecto no encontrado",
            &format!("No existe ningún proyecto en Warplan con el slug <code>{safe_slug}</code>."),
        ));
    };

    let runtime = state.process_manager.get_runtime(&project.id);
    if !matches!(
        runtime.status,
        ProjectStatus::Running | ProjectStatus::Starting
    ) {
        let safe_name = escape_html(&project.name);
        return Ok(html_response(
            StatusCode::SERVICE_UNAVAILABLE,
            &format!("{safe_name} está detenido"),
            "Inicia el servidor desde el Mapa de Guerra de Warplan para acceder a esta URL.",
        ));
    }

    let Some(target_port) = resolve_target_port(&project, &runtime) else {
        let safe_name = escape_html(&project.name);
        return Ok(html_response(
            StatusCode::BAD_GATEWAY,
            &format!("{safe_name} sin puerto web detectado"),
            "Configura un puerto web en la tarjeta del proyecto o espera a que el servidor termine de iniciar.",
        ));
    };

    // Soporte para WebSockets (HMR de Vite, ActionCable, etc.)
    let is_upgrade = req
        .headers()
        .get(CONNECTION)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.to_lowercase().contains("upgrade"))
        .unwrap_or(false)
        && req.headers().contains_key(UPGRADE);

    let Some(upstream_stream) = connect_upstream(target_port).await else {
        return Ok(html_response(
            StatusCode::BAD_GATEWAY,
            "Servidor aún no responde",
            &format!("No se pudo conectar a <code>127.0.0.1:{target_port}</code> ni a <code>[::1]:{target_port}</code>."),
        ));
    };

    let upstream_io = TokioIo::new(upstream_stream);
    let Ok((mut sender, conn)) = hyper::client::conn::http1::Builder::new()
        .preserve_header_case(true)
        .title_case_headers(true)
        .handshake(upstream_io)
        .await
    else {
        return Ok(html_response(
            StatusCode::BAD_GATEWAY,
            "Error de conexión",
            "No se pudo completar el handshake HTTP con el servidor local.",
        ));
    };

    if is_upgrade {
        tokio::spawn(async move {
            let _ = conn.with_upgrades().await;
        });

        let (parts, body) = req.into_parts();
        let client_req_for_upgrade = Request::from_parts(parts.clone(), body);
        let upstream_req = Request::from_parts(parts, empty_body());

        let Ok(upstream_res) = sender.send_request(upstream_req).await else {
            return Ok(html_response(
                StatusCode::BAD_GATEWAY,
                "Error en WebSocket",
                "El servidor rechazó la conexión WebSocket.",
            ));
        };

        if upstream_res.status() == StatusCode::SWITCHING_PROTOCOLS {
            let (res_parts, res_body) = upstream_res.into_parts();
            let upstream_res_for_upgrade = Response::from_parts(res_parts.clone(), res_body);

            tokio::spawn(async move {
                if let (Ok(upgraded_client), Ok(upgraded_upstream)) = (
                    hyper::upgrade::on(client_req_for_upgrade).await,
                    hyper::upgrade::on(upstream_res_for_upgrade).await,
                ) {
                    let mut c = TokioIo::new(upgraded_client);
                    let mut u = TokioIo::new(upgraded_upstream);
                    let _ = copy_bidirectional(&mut c, &mut u).await;
                }
            });

            return Ok(Response::from_parts(res_parts, empty_body()));
        }

        let (res_parts, res_body) = upstream_res.into_parts();
        return Ok(Response::from_parts(res_parts, res_body.boxed()));
    }

    tokio::spawn(async move {
        let _ = conn.await;
    });

    match sender.send_request(req.map(|b| b.boxed())).await {
        Ok(res) => Ok(res.map(|b| b.boxed())),
        Err(_) => Ok(html_response(
            StatusCode::BAD_GATEWAY,
            "Error reenviando petición",
            "El servidor local cerró la conexión inesperadamente.",
        )),
    }
}

/// Intenta conectar al servidor local primero por IPv4 (127.0.0.1) y luego por IPv6 ([::1])
async fn connect_upstream(port: u16) -> Option<TcpStream> {
    let v4 = SocketAddr::from(([127, 0, 0, 1], port));
    if let Ok(stream) = TcpStream::connect(v4).await {
        return Some(stream);
    }
    let v6 = SocketAddr::from(([0, 0, 0, 0, 0, 0, 0, 1], port));
    TcpStream::connect(v6).await.ok()
}

fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

fn empty_body() -> RespBody {
    Full::new(Bytes::new())
        .map_err(|never| match never {})
        .boxed()
}

fn html_response(status: StatusCode, title: &str, message: &str) -> Response<RespBody> {
    let html = format!(
        r#"<!doctype html>
<html lang="es">
<head>
  <meta charset="utf-8" />
  <title>Warplan — {title}</title>
  <style>
    body {{ margin:0; font-family: ui-monospace, SFMono-Regular, Menlo, monospace; background:#020617; color:#e2e8f0; display:grid; place-items:center; min-height:100vh; }}
    .card {{ border:1px solid #1e293b; background:#0f172a; padding:2rem; border-radius:12px; max-width:480px; }}
    h1 {{ margin:0 0 .75rem; font-size:1.1rem; color:#34d399; }}
    p {{ margin:0; font-size:.9rem; line-height:1.5; color:#94a3b8; }}
    code {{ color:#38bdf8; }}
  </style>
</head>
<body>
  <div class="card">
    <h1>[WARPLAN] {title}</h1>
    <p>{message}</p>
  </div>
</body>
</html>"#
    );

    Response::builder()
        .status(status)
        .header("content-type", "text/html; charset=utf-8")
        .body(
            Full::new(Bytes::from(html))
                .map_err(|never| match never {})
                .boxed(),
        )
        .unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{PortInfo, PortSource, Position};

    #[test]
    fn extrae_slug_desde_host_localhost() {
        assert_eq!(
            extract_slug_from_host("mi-api.localhost:8080"),
            Some("mi-api".to_string())
        );
        assert_eq!(
            extract_slug_from_host("WARPLAN.LOCALHOST"),
            Some("warplan".to_string())
        );
        assert_eq!(extract_slug_from_host("localhost:8080"), None);
    }

    #[test]
    fn compara_slug_sin_importar_mayusculas() {
        let stored_slug = "OI";
        let host_slug = extract_slug_from_host("oi.localhost:8080").unwrap();
        assert!(stored_slug.eq_ignore_ascii_case(&host_slug));
    }

    #[test]
    fn resuelve_puerto_web_configurado_o_detectado() {
        let project = ProjectConfig {
            id: "1".into(),
            name: "App".into(),
            slug: "app".into(),
            path: "/tmp".into(),
            command: "npm run dev".into(),
            build_command: None,
            web_port: None,
            stack: vec![],
            position: Position::default(),
            extra_terminals: Vec::new(),
        };
        let runtime = ProjectRuntime {
            project_id: "1".into(),
            status: ProjectStatus::Running,
            pid: Some(123),
            ports: vec![
                PortInfo {
                    port: 5432,
                    service: "postgres".into(),
                    source: PortSource::Docker,
                    conflict: false,
                },
                PortInfo {
                    port: 5173,
                    service: "vite".into(),
                    source: PortSource::Local,
                    conflict: false,
                },
            ],
            effective_web_port: None,
            last_error: None,
        };
        assert_eq!(resolve_target_port(&project, &runtime), Some(5173));
    }

    #[test]
    fn prioriza_effective_web_port_cuando_corre_en_puerto_alternativo() {
        let project = ProjectConfig {
            id: "1".into(),
            name: "App".into(),
            slug: "app".into(),
            path: "/tmp".into(),
            command: "npm run dev".into(),
            build_command: None,
            web_port: Some(3000),
            stack: vec![],
            position: Position::default(),
            extra_terminals: Vec::new(),
        };
        let runtime = ProjectRuntime {
            project_id: "1".into(),
            status: ProjectStatus::Running,
            pid: Some(123),
            ports: vec![],
            effective_web_port: Some(3001),
            last_error: None,
        };
        assert_eq!(resolve_target_port(&project, &runtime), Some(3001));
    }

    #[test]
    fn escapa_html_en_datos_reflejados() {
        assert_eq!(
            escape_html(r#"<script>alert("x&'y")</script>"#),
            "&lt;script&gt;alert(&quot;x&amp;&#39;y&quot;)&lt;/script&gt;"
        );
    }

    #[tokio::test]
    async fn conecta_upstream_en_ipv6_cuando_no_hay_ipv4() {
        let listener = TcpListener::bind("[::1]:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();

        let accept_task = tokio::spawn(async move { listener.accept().await.is_ok() });
        let stream = connect_upstream(port).await;
        assert!(stream.is_some());
        assert!(accept_task.await.unwrap());
    }
}
