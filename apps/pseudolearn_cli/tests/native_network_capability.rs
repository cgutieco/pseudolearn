#![forbid(unsafe_code)]

use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener};
use std::path::Path;
use std::process::Command;

fn network_program(url: &str) -> String {
    format!(
        "SubProceso Probe() Como Resultado<Entero, ErrorES>\nDefinir net Como RedCap <- Propagar SolicitarRed();\nDefinir request Como PeticionHttp <- PeticionHttp(MetodoHttp.GET, \"{url}\");\nDefinir response Como RespuestaHttp <- Propagar net.Enviar(request);\nRetornar Exito(response.Estado() * 1000000 + response.Cuerpo().Longitud());\nFinSubProceso\nAlgoritmo Main\nSegun Probe() Hacer\nExito(value): Escribir value;\nError(problem): Escribir problem.Codigo;\nFinSegun\nFinAlgoritmo\n"
    )
}

fn start_loopback_server() -> Result<std::net::SocketAddr, String> {
    let listener =
        TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(|error| error.to_string())?;
    let address = listener.local_addr().map_err(|error| error.to_string())?;
    std::thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let mut received = [0_u8; 2048];
            let _read = stream.read(&mut received);
            let _sent = stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok");
        }
    });
    Ok(address)
}

#[test]
fn compiled_network_program_reaches_loopback_and_links_frameworks() -> Result<(), String> {
    let address = start_loopback_server()?;
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("native-network-{}", std::process::id()));
    std::fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    let source = directory.join("net.pseudo");
    let binary = directory.join("net");
    std::fs::write(&source, network_program(&format!("http://{address}/ok")))
        .map_err(|error| error.to_string())?;
    let build = Command::new(env!("CARGO_BIN_EXE_pseudo"))
        .args(["compilar", "-o"])
        .arg(&binary)
        .arg(&source)
        .output()
        .map_err(|error| error.to_string())?;
    assert_eq!(
        build.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );
    #[cfg(target_os = "macos")]
    {
        let libraries = Command::new("otool")
            .args(["-L"])
            .arg(&binary)
            .output()
            .map_err(|error| error.to_string())?;
        let text = String::from_utf8_lossy(&libraries.stdout);
        assert!(text.contains("Security.framework"), "{text}");
        assert!(text.contains("CoreFoundation.framework"), "{text}");
    }
    let run = Command::new(&binary)
        .output()
        .map_err(|error| error.to_string())?;
    assert_eq!(run.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&run.stdout), "200000002\n");
    Ok(())
}

#[test]
fn compiled_program_without_network_runs_cleanly() -> Result<(), String> {
    let directory =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("native-plain-{}", std::process::id()));
    std::fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    let source = directory.join("plain.pseudo");
    let binary = directory.join("plain");
    std::fs::write(&source, "Algoritmo Main\nEscribir 7;\nFinAlgoritmo\n")
        .map_err(|error| error.to_string())?;
    let build = Command::new(env!("CARGO_BIN_EXE_pseudo"))
        .args(["compilar", "-o"])
        .arg(&binary)
        .arg(&source)
        .output()
        .map_err(|error| error.to_string())?;
    assert_eq!(build.status.code(), Some(0));
    let run = Command::new(&binary)
        .output()
        .map_err(|error| error.to_string())?;
    assert_eq!(run.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&run.stdout), "7\n");
    Ok(())
}
