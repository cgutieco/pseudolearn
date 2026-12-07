#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

static COUNTER: AtomicU32 = AtomicU32::new(0);

const PRINT: &str = "Algoritmo P\nEscribir 1;\nFinAlgoritmo\n";
const LOOP: &str = "Algoritmo P\nDefinir i Como Entero;\nPara i <- 1 Hasta 200000 Hacer\nEscribir i;\nFinPara\nFinAlgoritmo\n";
const DIVIDE: &str = "Algoritmo P\nEscribir 1;\nEscribir 1 div 0;\nFinAlgoritmo\n";
const INVALID: &str = "Algoritmo P\nEscribir total;\nFinAlgoritmo\n";
const LOST_ES: &str = "p.pseudo: error: La ejecución agotó la memoria o un recurso del anfitrión que necesita [executionResourcesExhausted]\n";
const LOST_EN: &str = "p.pseudo: error: The execution ran out of memory or of a host resource it needs [executionResourcesExhausted]\n";

#[derive(Clone, Copy)]
enum Closed {
    Output,
    Error,
}

struct Workspace {
    root: PathBuf,
}

impl Workspace {
    fn with(content: &str) -> std::io::Result<Self> {
        let number = COUNTER.fetch_add(1, Ordering::SeqCst);
        let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("streams-{}-{number}", std::process::id()));
        std::fs::create_dir_all(root.join("tmp"))?;
        std::fs::write(root.join("p.pseudo"), content)?;
        Ok(Self { root })
    }

    fn pseudo(&self, arguments: &[&str], closed: Closed) -> std::io::Result<Output> {
        self.pseudo_reading(arguments, closed, Stdio::null())
    }

    fn pseudo_reading(
        &self,
        arguments: &[&str],
        closed: Closed,
        input: Stdio,
    ) -> std::io::Result<Output> {
        let (reader, writer) = std::io::pipe()?;
        drop(reader);
        let mut command = Command::new(env!("CARGO_BIN_EXE_pseudo"));
        command
            .args(arguments)
            .current_dir(&self.root)
            .env("TMPDIR", self.root.join("tmp"))
            .stdin(input);
        match closed {
            Closed::Output => command.stdout(Stdio::from(writer)).stderr(Stdio::piped()),
            Closed::Error => command.stdout(Stdio::piped()).stderr(Stdio::from(writer)),
        };
        command.output()
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn a_closed_output_ends_the_execution_with_a_positionless_diagnostic() -> std::io::Result<()> {
    let workspace = Workspace::with(PRINT)?;
    let run = workspace.pseudo(&["ejecutar", "p.pseudo"], Closed::Output)?;
    assert_eq!(run.status.code(), Some(1));
    assert_eq!(text(&run.stderr), LOST_ES);
    Ok(())
}

#[test]
fn the_positionless_diagnostic_follows_the_interface_language() -> std::io::Result<()> {
    let workspace = Workspace::with(PRINT)?;
    let run = workspace.pseudo(
        &["ejecutar", "p.pseudo", "--language", "en"],
        Closed::Output,
    )?;
    assert_eq!(run.status.code(), Some(1));
    assert_eq!(text(&run.stderr), LOST_EN);
    Ok(())
}

#[test]
fn a_long_output_to_a_closed_reader_ends_with_code_one() -> std::io::Result<()> {
    let workspace = Workspace::with(LOOP)?;
    let run = workspace.pseudo(&["ejecutar", "p.pseudo"], Closed::Output)?;
    assert_eq!(run.status.code(), Some(1));
    assert_eq!(text(&run.stderr), LOST_ES);
    Ok(())
}

#[test]
fn help_to_a_closed_reader_keeps_its_code_silently() -> std::io::Result<()> {
    let workspace = Workspace::with(PRINT)?;
    let run = workspace.pseudo(&["--ayuda"], Closed::Output)?;
    assert_eq!(run.status.code(), Some(0));
    assert_eq!(text(&run.stderr), "");
    Ok(())
}

#[test]
fn a_check_with_errors_to_a_closed_reader_keeps_code_one() -> std::io::Result<()> {
    let workspace = Workspace::with(INVALID)?;
    let run = workspace.pseudo(&["comprobar", "p.pseudo"], Closed::Output)?;
    assert_eq!(run.status.code(), Some(1));
    assert_eq!(text(&run.stderr), "");
    Ok(())
}

#[test]
fn a_json_result_to_a_closed_reader_keeps_the_program_code() -> std::io::Result<()> {
    let workspace = Workspace::with(PRINT)?;
    let run = workspace.pseudo(&["ejecutar", "p.pseudo", "--json"], Closed::Output)?;
    assert_eq!(run.status.code(), Some(0));
    assert_eq!(text(&run.stderr), "");
    Ok(())
}

#[test]
fn a_closed_error_stream_discards_the_runtime_diagnostic() -> std::io::Result<()> {
    let workspace = Workspace::with(DIVIDE)?;
    let run = workspace.pseudo(&["ejecutar", "p.pseudo"], Closed::Error)?;
    assert_eq!(run.status.code(), Some(1));
    assert_eq!(text(&run.stdout), "1\n");
    Ok(())
}

#[test]
fn a_closed_error_stream_keeps_the_usage_code() -> std::io::Result<()> {
    let workspace = Workspace::with(PRINT)?;
    let run = workspace.pseudo(&["nope"], Closed::Error)?;
    assert_eq!(run.status.code(), Some(2));
    Ok(())
}

#[test]
fn a_native_execution_to_a_closed_reader_ends_with_code_one() -> std::io::Result<()> {
    let workspace = Workspace::with(PRINT)?;
    let run = workspace.pseudo(&["ejecutar", "--nativo", "p.pseudo"], Closed::Output)?;
    assert_eq!(run.status.code(), Some(1));
    assert_eq!(text(&run.stderr), LOST_ES);
    Ok(())
}

#[test]
fn an_editor_session_whose_peer_left_ends_silently_with_code_one() -> std::io::Result<()> {
    for program in [PRINT, INVALID] {
        let workspace = Workspace::with(program)?;
        let run = workspace.pseudo(&["ejecutar", "--editor", "p.pseudo"], Closed::Output)?;
        assert_eq!(run.status.code(), Some(1));
        assert_eq!(text(&run.stderr), "");
    }
    Ok(())
}

#[test]
fn a_tool_server_whose_peer_left_ends_silently_with_code_one() -> std::io::Result<()> {
    let workspace = Workspace::with(PRINT)?;
    std::fs::write(
        workspace.root.join("requests"),
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}\n",
    )?;
    let requests = std::fs::File::open(workspace.root.join("requests"))?;
    let run = workspace.pseudo_reading(&["mcp"], Closed::Output, Stdio::from(requests))?;
    assert_eq!(run.status.code(), Some(1));
    assert_eq!(text(&run.stderr), "");
    Ok(())
}
