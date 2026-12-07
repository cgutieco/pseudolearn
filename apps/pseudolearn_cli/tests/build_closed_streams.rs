#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

static COUNTER: AtomicU32 = AtomicU32::new(0);

const PRINT: &str = "Algoritmo P\nEscribir 1;\nFinAlgoritmo\n";
const LOOP: &str = "Algoritmo P\nDefinir i Como Entero;\nPara i <- 1 Hasta 200000 Hacer\nEscribir i;\nFinPara\nFinAlgoritmo\n";
const DIVIDE: &str = "Algoritmo P\nEscribir 1;\nEscribir 1 div 0;\nFinAlgoritmo\n";

#[derive(Clone, Copy)]
enum Closed {
    Output,
    Error,
}

struct Executable {
    root: PathBuf,
}

impl Executable {
    fn built_from(content: &str) -> std::io::Result<Self> {
        let number = COUNTER.fetch_add(1, Ordering::SeqCst);
        let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("closed-{}-{number}", std::process::id()));
        std::fs::create_dir_all(root.join("tmp"))?;
        std::fs::write(root.join("p.pseudo"), content)?;
        let build = Command::new(env!("CARGO_BIN_EXE_pseudo"))
            .args(["compilar", "-o", "salida", "p.pseudo"])
            .current_dir(&root)
            .env("TMPDIR", root.join("tmp"))
            .output()?;
        assert_eq!(build.status.code(), Some(0));
        Ok(Self { root })
    }

    fn run(&self, closed: Closed) -> std::io::Result<Output> {
        let (reader, writer) = std::io::pipe()?;
        drop(reader);
        let mut command = Command::new(self.root.join("salida"));
        command
            .env_clear()
            .current_dir(&self.root)
            .stdin(Stdio::null());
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
fn a_short_output_to_a_closed_reader_exhausts_the_resources_at_the_write() -> std::io::Result<()> {
    let run = Executable::built_from(PRINT)?.run(Closed::Output)?;
    assert_eq!(run.status.code(), Some(3));
    assert!(text(&run.stderr).starts_with("p.pseudo:2:"));
    assert!(text(&run.stderr).contains("[executionResourcesExhausted]"));
    Ok(())
}

#[test]
fn a_long_output_to_a_closed_reader_exits_three_instead_of_a_signal() -> std::io::Result<()> {
    let run = Executable::built_from(LOOP)?.run(Closed::Output)?;
    assert_eq!(run.status.code(), Some(3));
    assert!(text(&run.stderr).contains("[executionResourcesExhausted]"));
    Ok(())
}

#[test]
fn a_closed_error_stream_keeps_the_runtime_fault_code() -> std::io::Result<()> {
    let run = Executable::built_from(DIVIDE)?.run(Closed::Error)?;
    assert_eq!(run.status.code(), Some(3));
    assert_eq!(text(&run.stdout), "1\n");
    Ok(())
}
