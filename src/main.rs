use std::env;
use std::fs;
use std::io::{self, IsTerminal, Read};
use yin::{Engine, Host, VERSION, Value, format_source, run_language_server};

fn main() {
    if let Err((status, message)) = run() {
        eprintln!("{message}");
        std::process::exit(status);
    }
}

fn run() -> Result<(), (i32, String)> {
    let arguments = env::args().skip(1).collect::<Vec<_>>();
    match arguments.first().map(String::as_str) {
        Some("--version") if arguments.len() == 1 => {
            println!("Yin {VERSION}");
            Ok(())
        }
        Some("--lsp") if arguments.len() == 1 => run_language_server(io::stdin(), io::stdout())
            .map_err(|e| (1, format!("language server failed: {e}"))),
        Some("--help" | "-h") => {
            println!(
                "Usage: yin [file.yin [args...]]
       yin --repl
       yin --json file.yin [args...]
       yin --format [--check|--write] file.yin...
       yin --lsp
       yin --version"
            );
            Ok(())
        }
        Some("--format") => format_command(&arguments[1..]),
        Some("--json") => json_command(&arguments[1..]),
        Some("--repl") | None => repl(),
        Some(option) if option.starts_with("--") => {
            Err((2, format!("unknown option {option}, see yin --help")))
        }
        Some(file) => execute(file, &arguments[1..], false),
    }
}

fn execute(file: &str, arguments: &[String], json: bool) -> Result<(), (i32, String)> {
    let mut input = String::new();
    if !io::stdin().is_terminal() {
        io::stdin()
            .read_to_string(&mut input)
            .map_err(|e| (1, format!("failed to read stdin: {e}")))?;
    }
    let mut engine = Engine::new(Host::standard(input, arguments.to_vec()));
    let result = engine.run_file(file).map_err(|e| (1, e.to_string()))?;
    for line in result.output {
        if json {
            eprintln!("{line}")
        } else {
            println!("{line}")
        }
    }
    if json {
        match result.value {
            Value::String(text) => println!("{text}"),
            Value::Result { ok: true, value } => match *value {
                Value::String(text) => println!("{text}"),
                other => return Err((1, format!("--json expects Result String, got: {other}"))),
            },
            Value::Result { ok: false, value } => {
                println!("{}", serde_json::json!({"error":value.to_string()}));
                return Err((1, String::new()));
            }
            other => {
                return Err((
                    1,
                    format!("--json expects String or Result String, got: {other}"),
                ));
            }
        }
    } else {
        println!("{}", result.value);
    }
    Ok(())
}

fn json_command(arguments: &[String]) -> Result<(), (i32, String)> {
    let Some(file) = arguments.first() else {
        return Err((2, "usage: --json <program.yin> [arguments...]".into()));
    };
    execute(file, &arguments[1..], true)
}

fn format_command(arguments: &[String]) -> Result<(), (i32, String)> {
    let mut check = false;
    let mut write = false;
    let mut files = Vec::new();
    for arg in arguments {
        match arg.as_str() {
            "--check" => check = true,
            "--write" => write = true,
            _ => files.push(arg),
        }
    }
    if files.is_empty() || (check && write) {
        return Err((
            2,
            "usage: --format [--check|--write] <program.yin>...".into(),
        ));
    }
    let mut changed = false;
    for file in files {
        let source =
            fs::read_to_string(file).map_err(|e| (1, format!("failed to read {file}: {e}")))?;
        let formatted = format_source(file, &source).map_err(|e| (1, e.to_string()))?;
        if check {
            if source != formatted {
                eprintln!("would reformat {file}");
                changed = true
            }
        } else if write {
            if source != formatted {
                fs::write(file, formatted)
                    .map_err(|e| (1, format!("failed to write {file}: {e}")))?
            }
        } else {
            print!("{formatted}")
        }
    }
    if changed {
        Err((1, "format check failed".into()))
    } else {
        Ok(())
    }
}

fn repl() -> Result<(), (i32, String)> {
    let mut session = yin::ReplSession::new(Host::default());
    let mut source = String::new();
    let mut line = String::new();
    loop {
        line.clear();
        if io::stdin()
            .read_line(&mut line)
            .map_err(|e| (1, e.to_string()))?
            == 0
        {
            if !source.trim().is_empty() {
                if let Err(error) = yin::parse("<repl>", &source) {
                    eprintln!("{error}");
                }
            }
            break;
        }
        if source.is_empty() && line.trim() == ":quit" {
            break;
        }
        source.push_str(&line);
        match yin::parse("<repl>", &source) {
            Ok(_) => {
                match session.evaluate("<repl>", &source) {
                    Ok((result, _)) => {
                        for line in result.output {
                            println!("{line}");
                        }
                        println!("{}", result.value)
                    }
                    Err(error) => eprintln!("{error}"),
                }
                source.clear()
            }
            Err(error) if error.to_string().contains("unclosed delimiter") => {}
            Err(error) => {
                eprintln!("{error}");
                source.clear()
            }
        }
    }
    Ok(())
}
