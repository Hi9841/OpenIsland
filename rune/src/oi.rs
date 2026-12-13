mod agents;
mod paths;
mod tools;
use paths::storage;
use std::io::{IsTerminal, Read};

const LIST: &str =
    "oi agents [--fields harness,host,state,pid,cpu,processes] | oi agents --fields harness,state";
const TOOL: &str = "oi tools OP [--full] < stdin (UTF-8, max 256 KiB; preview 500 characters) | echo {} | oi tools pretty | oi tools unique --full < lines.txt";
fn quote(value: &str) -> String {
    serde_json::to_string(&value.replace(
        |ch: char| ch.is_control() && !matches!(ch, '\n' | '\r' | '\t'),
        " ",
    ))
    .unwrap()
}
fn usage(message: &str, help: &str) -> u8 {
    println!("error: {}\nhelp: {}", quote(message), quote(help));
    2
}
fn list(args: &[String]) -> u8 {
    let fields = match args {
        [] => "harness,host,state",
        [flag, fields] if flag == "--fields" => fields,
        _ => {
            return usage(
                &format!("Unexpected or incomplete arguments: {}", args.join(" ")),
                LIST,
            );
        }
    };
    let mut keys = Vec::new();
    for field in fields.split(',') {
        if !matches!(
            field,
            "harness" | "host" | "state" | "pid" | "cpu" | "processes"
        ) || keys.contains(&field)
        {
            return usage(&format!("Unknown or repeated field: {field}"), LIST);
        }
        keys.push(field);
    }
    let mut scanner = agents::Scanner::default();
    scanner.scan();
    std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
    let (rows, _) = scanner.scan();
    println!("total: {}", rows.len());
    if rows.is_empty() {
        println!("agents[0]:\nstatus: No local sessions detected");
        return 0;
    }
    println!("agents[{}]{{{fields}}}:", rows.len());
    for row in rows {
        let cells = keys
            .iter()
            .map(|key| match *key {
                "harness" => quote(row.harness()),
                "host" => quote(row.application()),
                "state" => quote(&row.state),
                "cpu" => row.cpu.to_string(),
                "pid" => row.pid.to_string(),
                _ => row.processes.to_string(),
            })
            .collect::<Vec<_>>();
        println!("  {}", cells.join(","));
    }
    0
}
fn transform(args: &[String]) -> u8 {
    let Some((op, rest)) = args.split_first() else {
        return usage("Missing operation", TOOL);
    };
    if !tools::OPS.iter().any(|pair| pair.0 == op) || !(rest.is_empty() || rest == ["--full"]) {
        return usage(
            &format!(
                "Invalid operation or flag: {}. Run oi tools --help",
                args.join(" ")
            ),
            TOOL,
        );
    }
    let mut input = String::new();
    if std::io::stdin().is_terminal() {
        return usage("Pipe text into stdin", TOOL);
    }
    if std::io::stdin()
        .take(262145)
        .read_to_string(&mut input)
        .is_err()
    {
        println!("error: Invalid input\nhelp: Pipe UTF-8 text up to 256 KiB");
        return 1;
    }
    match tools::run(op, &input) {
        Ok(result) => {
            let count = result.chars().count();
            if count > 500 && rest.is_empty() {
                println!(
                    "preview: {}\ncharacters: {count}\nhelp: Repeat with --full for the complete result",
                    quote(&result.chars().take(500).collect::<String>())
                );
            } else {
                println!("result: {}", quote(&result));
            }
            0
        }
        Err(reason) => {
            println!("error: {}\nhelp: {}", quote(reason), quote(TOOL));
            1
        }
    }
}
fn main() -> std::process::ExitCode {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if matches!(args.as_slice(),[flag] if matches!(flag.as_str(),"-v"|"-V"|"--version")) {
        println!("{}", env!("CARGO_PKG_VERSION"));
        return 0.into();
    }
    let command = args.first().map(String::as_str);
    if args.is_empty() || args.iter().any(|arg| arg == "--help") {
        if command == Some("agents") {
            println!("help: {}", quote(LIST));
        } else if command == Some("tools") {
            println!(
                "help: {}\noperations[{}]{{op,title}}:",
                quote(TOOL),
                tools::OPS.len()
            );
            for (op, title) in tools::OPS {
                println!("  {op},{title}");
            }
        } else {
            let path = std::env::current_exe().unwrap_or_default();
            let home = std::env::var_os("USERPROFILE").unwrap_or_default();
            let short = path
                .strip_prefix(home)
                .map(|tail| std::path::Path::new("~").join(tail))
                .unwrap_or(path);
            println!(
                "bin: {}\ndescription: Inspect local OpenIsland sessions and transform text offline\nhelp[2]: oi agents --help,oi tools --help",
                quote(&short.to_string_lossy())
            );
            if args.is_empty() {
                return list(&[]).into();
            }
        }
        return 0.into();
    }
    match command {
        Some("agents") => list(&args[1..]),
        Some("tools") => transform(&args[1..]),
        _ => usage(
            &format!("Unknown command: {}", args[0]),
            "oi agents | oi tools --help",
        ),
    }
    .into()
}
