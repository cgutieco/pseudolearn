#![forbid(unsafe_code)]

use std::process::Command;

#[test]
fn prints_spanish_help_by_default() -> Result<(), Box<dyn std::error::Error>> {
    let output = Command::new(env!("CARGO_BIN_EXE_pseudo"))
        .arg("--ayuda")
        .output()?;
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.starts_with("Uso: pseudo <orden>"));
    Ok(())
}

#[test]
fn prints_english_help_when_requested() -> Result<(), Box<dyn std::error::Error>> {
    let output = Command::new(env!("CARGO_BIN_EXE_pseudo"))
        .args(["--help", "--language", "en"])
        .output()?;
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.starts_with("Usage: pseudo <command>"));
    Ok(())
}

#[test]
fn fails_on_unknown_option_with_usage_error() -> Result<(), Box<dyn std::error::Error>> {
    let output = Command::new(env!("CARGO_BIN_EXE_pseudo"))
        .args(["comprobar", "--desconocida"])
        .output()?;
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("opción desconocida"));
    Ok(())
}

#[test]
fn reports_missing_input_file() -> Result<(), Box<dyn std::error::Error>> {
    let output = Command::new(env!("CARGO_BIN_EXE_pseudo"))
        .arg("comprobar")
        .output()?;
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("falta el archivo de entrada"));
    Ok(())
}

#[test]
fn executes_ri_command_successfully() -> Result<(), Box<dyn std::error::Error>> {
    let unique_directory = std::env::temp_dir().join("pseudo_cli_test_ri");
    std::fs::create_dir_all(&unique_directory)?;
    let source_file_path = unique_directory.join("program.pseudo");
    std::fs::write(
        &source_file_path,
        "Algoritmo P\nEscribir 1;\nFinAlgoritmo\n",
    )?;

    let output = Command::new(env!("CARGO_BIN_EXE_pseudo"))
        .args(["ri", source_file_path.to_str().unwrap_or("")])
        .output()?;
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("module P es"));
    assert!(stdout.contains("func suspendible @main() -> unit"));
    assert!(stdout.contains("out.write"));

    let _removed = std::fs::remove_dir_all(&unique_directory);
    Ok(())
}

#[test]
fn reports_error_on_invalid_program_in_ir_command() -> Result<(), Box<dyn std::error::Error>> {
    let unique_directory = std::env::temp_dir().join("pseudo_cli_test_ir_err");
    std::fs::create_dir_all(&unique_directory)?;
    let source_file_path = unique_directory.join("invalid.pseudo");
    std::fs::write(
        &source_file_path,
        "Algoritmo P\nEscribir total;\nFinAlgoritmo\n",
    )?;

    let output = Command::new(env!("CARGO_BIN_EXE_pseudo"))
        .args(["ir", source_file_path.to_str().unwrap_or("")])
        .output()?;
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("undeclaredVariable"));

    let _removed = std::fs::remove_dir_all(&unique_directory);
    Ok(())
}

fn run_pseudo_with_stdin(
    arguments: &[&str],
    stdin_bytes: &[u8],
) -> Result<std::process::Output, Box<dyn std::error::Error>> {
    use std::io::Write;
    use std::process::Stdio;
    let mut child = Command::new(env!("CARGO_BIN_EXE_pseudo"))
        .args(arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    if let Some(mut pipe) = child.stdin.take() {
        pipe.write_all(stdin_bytes)?;
    }
    Ok(child.wait_with_output()?)
}

fn parse_error_ranges(document: &serde_json::Value) -> Vec<(usize, usize)> {
    document
        .get("error_ranges")
        .and_then(serde_json::Value::as_array)
        .map(|entries| {
            entries
                .iter()
                .filter_map(|pair| {
                    let bounds = pair.as_array()?;
                    Some((
                        usize::try_from(bounds.first()?.as_u64()?).ok()?,
                        usize::try_from(bounds.get(1)?.as_u64()?).ok()?,
                    ))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn split_expected_streams(output: &str, ranges: &[(usize, usize)]) -> (String, String) {
    let mut stdout = String::new();
    let mut stderr = String::new();
    let mut cursor = 0usize;
    for &(start, end) in ranges {
        if let Some(plain) = output.get(cursor..start) {
            stdout.push_str(plain);
        }
        if let Some(failed) = output.get(start..end) {
            stderr.push_str(failed);
        }
        cursor = end;
    }
    if let Some(rest) = output.get(cursor..) {
        stdout.push_str(rest);
    }
    (stdout, stderr)
}

fn assert_typed_matches_json_path(
    directory: &std::path::Path,
    (name, program): (&str, &str),
    extra_arguments: &[&str],
    stdin_bytes: &[u8],
) -> Result<(), Box<dyn std::error::Error>> {
    let source = directory.join(format!("{name}.pseudo"));
    std::fs::write(&source, program)?;
    let source_path = source.to_str().ok_or("non-utf8 path")?;
    let mut typed_arguments = vec!["run", "--seed", "7"];
    typed_arguments.extend_from_slice(extra_arguments);
    typed_arguments.push(source_path);
    let typed = run_pseudo_with_stdin(&typed_arguments, stdin_bytes)?;

    let mut json_arguments = vec!["run", "--json", "--seed", "7"];
    json_arguments.extend_from_slice(extra_arguments);
    json_arguments.push(source_path);
    let json_output = run_pseudo_with_stdin(&json_arguments, stdin_bytes)?;
    assert_eq!(typed.status.code(), json_output.status.code(), "{name}");
    let document: serde_json::Value = serde_json::from_slice(&json_output.stdout)?;
    let expected_output = document
        .get("output")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("");
    let ranges = parse_error_ranges(&document);
    let (expected_stdout, expected_stderr_output) =
        split_expected_streams(expected_output, &ranges);
    assert_eq!(
        String::from_utf8_lossy(&typed.stdout),
        expected_stdout,
        "{name}"
    );
    let typed_stderr = String::from_utf8_lossy(&typed.stderr);
    assert!(typed_stderr.starts_with(&expected_stderr_output), "{name}");
    Ok(())
}

#[test]
fn runs_200_clock_reads_and_program_without_effects() -> Result<(), Box<dyn std::error::Error>> {
    let directory = std::env::temp_dir().join(format!("pseudo-cli-clock-{}", std::process::id()));
    std::fs::create_dir_all(&directory)?;
    let clock_source = directory.join("clock200.pseudo");
    std::fs::write(
        &clock_source,
        "SubProceso Medir() Como Resultado<Entero, ErrorES>\nDefinir reloj Como Reloj <- Propagar SolicitarReloj();\nDefinir i, total Como Entero;\ntotal <- 0;\nPara i <- 1 Hasta 200 Con Paso 1 Hacer\nDefinir t Como Entero <- Propagar reloj.Ahora();\nsi t >= 0 Entonces\ntotal <- total + 1;\nFinSi\nFinPara\nRetornar Exito(total);\nFinSubProceso\nAlgoritmo Reloj\nSegun Medir() Hacer\nExito(total): Escribir total;\nError(problema): Escribir problema.Codigo;\nFinSegun\nFinAlgoritmo\n",
    )?;
    let clock = run_pseudo_with_stdin(&["run", clock_source.to_str().ok_or("path")?], &[])?;
    assert_eq!(clock.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&clock.stdout), "200\n");

    let pure_source = directory.join("pure.pseudo");
    std::fs::write(
        &pure_source,
        "Algoritmo Puro\nDefinir a Como Entero <- 1 + 2;\nFinAlgoritmo\n",
    )?;
    let pure = run_pseudo_with_stdin(&["run", pure_source.to_str().ok_or("path")?], &[])?;
    assert_eq!(pure.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&pure.stdout), "");

    std::fs::remove_dir_all(&directory)?;
    Ok(())
}

#[test]
fn typed_console_path_matches_json_parity_matrix() -> Result<(), Box<dyn std::error::Error>> {
    let directory = std::env::temp_dir().join(format!("pseudo-cli-parity-{}", std::process::id()));
    std::fs::create_dir_all(&directory)?;
    assert_typed_matches_json_path(
        &directory,
        (
            "hello",
            "Algoritmo Hola\nEscribir \"hola\";\nFinAlgoritmo\n",
        ),
        &[],
        &[],
    )?;
    assert_typed_matches_json_path(
        &directory,
        ("empty", "Algoritmo Vacio\nFinAlgoritmo\n"),
        &[],
        &[],
    )?;
    assert_typed_matches_json_path(
        &directory,
        (
            "interleaved",
            "SubProceso Probe() Como Resultado<Entero, ErrorES>\nDefinir con Como Consola <- Propagar SolicitarConsola();\nEscribir \"uno\";\nDefinir n Como Entero <- Propagar con.EscribirError(\"err1\\n\");\nEscribir \"dos\";\nDefinir m Como Entero <- Propagar con.EscribirError(\"err2\\n\");\nRetornar Exito(n + m);\nFinSubProceso\nAlgoritmo Mix\nSegun Probe() Hacer\nExito(total): Escribir total;\nError(problema): Escribir problema.Codigo;\nFinSegun\nFinAlgoritmo\n",
        ),
        &[],
        &[],
    )?;
    assert_typed_matches_json_path(
        &directory,
        (
            "read_ok",
            "Algoritmo Entrada\nDefinir t Como Cadena <- \"\";\nLeer t;\nEscribir \"leido:\", t;\nFinAlgoritmo\n",
        ),
        &[],
        b"hola\n",
    )?;
    assert_typed_matches_json_path(
        &directory,
        (
            "read_eof",
            "Algoritmo EntradaEof\nDefinir t Como Cadena <- \"\";\nLeer t;\nFinAlgoritmo\n",
        ),
        &[],
        &[],
    )?;
    assert_typed_matches_json_path(
        &directory,
        (
            "div_zero",
            "Algoritmo Division\nEscribir 1 div 0;\nFinAlgoritmo\n",
        ),
        &[],
        &[],
    )?;
    assert_typed_matches_json_path(
        &directory,
        (
            "depth_limit",
            "SubProceso f(n Como Entero)\nf(n + 1);\nFinSubProceso\nAlgoritmo Prof\nf(0);\nFinAlgoritmo\n",
        ),
        &["--profundidad", "5"],
        &[],
    )?;
    assert_typed_matches_json_path(
        &directory,
        (
            "statement_limit",
            "Algoritmo Pasos\nDefinir i Como Entero;\nPara i <- 1 Hasta 20 Con Paso 1 Hacer\nEscribir i;\nFinPara\nFinAlgoritmo\n",
        ),
        &["--sentencias", "5"],
        &[],
    )?;
    std::fs::remove_dir_all(&directory)?;
    Ok(())
}
