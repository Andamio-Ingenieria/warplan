/// `Command` que en Windows no abre ventana de consola (si no, cada sondeo de
/// `wsl.exe`/`docker` en segundo plano hace parpadear una consola)
pub fn hidden_command(program: &str) -> std::process::Command {
    #[allow(unused_mut)]
    let mut cmd = std::process::Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// Representa una ruta de carpeta dentro de Windows Subsystem for Linux (WSL)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WslPath {
    pub distro: String,
    pub linux_path: String,
}

/// Parsea rutas UNC de WSL (`\\wsl.localhost\<distro>\<ruta>` o `\\wsl$\<distro>\<ruta>`)
pub fn parse_wsl_path(raw: &str) -> Option<WslPath> {
    let normalized = raw.trim().replace('/', "\\");
    let lower = normalized.to_lowercase();

    let rest = if lower.starts_with("\\\\wsl.localhost\\") {
        &normalized["\\\\wsl.localhost\\".len()..]
    } else if lower.starts_with("\\\\wsl$\\") {
        &normalized["\\\\wsl$\\".len()..]
    } else {
        return None;
    };

    let mut parts = rest.splitn(2, '\\');
    let distro = parts.next()?.trim();
    if distro.is_empty() {
        return None;
    }

    let sub_path = parts.next().unwrap_or("").trim_matches('\\');
    let linux_path = if sub_path.is_empty() {
        "/".to_string()
    } else {
        format!("/{}", sub_path.replace('\\', "/"))
    };

    Some(WslPath {
        distro: distro.to_string(),
        linux_path,
    })
}

/// Escapa un string para usarlo de forma segura dentro de comillas simples en bash
pub fn shell_single_quote(input: &str) -> String {
    format!("'{}'", input.replace('\'', "'\"'\"'"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parsea_rutas_wsl_localhost_y_wsl_dolar() {
        let p1 = parse_wsl_path(r"\\wsl.localhost\Ubuntu-22.04\home\jpgonzalez\dev\firmapi")
            .unwrap();
        assert_eq!(p1.distro, "Ubuntu-22.04");
        assert_eq!(p1.linux_path, "/home/jpgonzalez/dev/firmapi");

        let p2 = parse_wsl_path(r"\\WSL$\Debian\srv\app\").unwrap();
        assert_eq!(p2.distro, "Debian");
        assert_eq!(p2.linux_path, "/srv/app");
    }

    #[test]
    fn retorna_none_para_rutas_locales_normales() {
        assert!(parse_wsl_path(r"C:\Users\daniel\dev\app").is_none());
        assert!(parse_wsl_path("/Users/daniel/Desktop/Personal/Warplan").is_none());
    }
}
