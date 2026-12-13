pub const OPS: &[(&str, &str)] = &[
    ("pretty", "Format JSON"),
    ("compact", "Minify JSON"),
    ("sort", "Sort lines"),
    ("unique", "Remove dupes"),
    ("trim", "Trim lines"),
    ("join", "Join lines"),
    ("upper", "Uppercase"),
    ("lower", "Lowercase"),
];

pub fn run(op: &str, input: &str) -> Result<String, &'static str> {
    if input.len() > 262144 {
        return Err("Use at most 256 KiB of text");
    }
    let mut lines = input.lines();
    Ok(match op {
        "pretty" | "compact" => {
            serde_json::from_str::<serde_json::Value>(input)
                .map_err(|_| "Invalid JSON. Check quotes and commas.")?;
            format_json(input, op == "pretty")?
        }
        "sort" => {
            let mut values = lines.collect::<Vec<_>>();
            values.sort_unstable();
            values.join("\n")
        }
        "unique" => {
            let mut seen = std::collections::HashSet::new();
            lines
                .filter(|line| seen.insert(*line))
                .collect::<Vec<_>>()
                .join("\n")
        }
        "trim" => lines.map(str::trim).collect::<Vec<_>>().join("\n"),
        "join" => lines
            .by_ref()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .collect::<Vec<_>>()
            .join(" "),
        "upper" => input.to_uppercase(),
        "lower" => input.to_lowercase(),
        _ => return Err("Unknown operation"),
    })
}

fn format_json(input: &str, pretty: bool) -> Result<String, &'static str> {
    let mut out = String::new();
    let mut quoted = false;
    let mut escape = false;
    let mut depth = 0;
    let mut last = ' ';
    for ch in input.chars() {
        if out.len() > 1048576 {
            return Err("Result exceeds 1 MiB");
        }
        if quoted {
            out.push(ch);
            if !escape && ch == '"' {
                quoted = false;
            }
            escape = !escape && ch == '\\';
            continue;
        }
        if ch.is_ascii_whitespace() {
            continue;
        }
        let closing = matches!(ch, ']' | '}');
        if closing {
            depth -= 1;
        }
        if pretty {
            let opening = matches!(last, '[' | '{');
            if last == ',' || opening != closing {
                out.push('\n');
                out.extend(std::iter::repeat_n(' ', depth * 2));
            } else if last == ':' {
                out.push(' ');
            }
        }
        quoted = ch == '"';
        if matches!(ch, '[' | '{') {
            depth += 1;
        }
        last = ch;
        out.push(ch);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserves_json_tokens() {
        let source = r#"{"a":[1e99,{},[]],"a":"a, \" b"}"#;
        let formatted = run("pretty", source).unwrap();
        assert!(formatted.contains("\n  \"a\": ["));
        assert_eq!(run("compact", &formatted).unwrap(), source);
        assert!(run("pretty", "{").is_err());
    }
    #[test]
    fn line_tools() {
        assert_eq!(run("unique", "b\r\na\r\nb").unwrap(), "b\na");
        assert_eq!(run("join", " hi \n\n there ").unwrap(), "hi there");
        for &(op, _) in OPS {
            assert!(run(op, "{}").is_ok());
        }
    }
}
