use crate::storage;
use std::{
    collections::HashMap,
    fs,
    time::{Duration, Instant, UNIX_EPOCH},
};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM},
    UI::WindowsAndMessaging::{
        EnumWindows, GetWindowTextLengthW, GetWindowThreadProcessId, IsWindowVisible,
    },
};

const PROVIDERS: &[(&str, &str, &str)] = &[
    ("claude", "Claude Code", "@anthropic-ai/claude-code"),
    ("codex", "Codex", "@openai/codex"),
    ("grok", "Grok Build", "@xai/grok"),
    ("gemini", "Gemini CLI", "@google/gemini-cli"),
    ("droid", "Factory Droid", "@factory/cli"),
    ("opencode", "OpenCode", "opencode-ai"),
    ("cursor-agent", "Cursor Agent", "cursor-agent"),
    ("copilot", "Copilot CLI", "@github/copilot"),
    ("amp", "Amp", "@sourcegraph/amp"),
    ("qwen", "Qwen Code", "@qwen-code"),
    ("kiro-cli", "Kiro CLI", "kiro-cli"),
    ("goose", "Goose", ""),
    ("crush", "Crush", ""),
    ("aider", "Aider", "/aider/"),
    ("cline", "Cline", "@cline/cli"),
    ("kimi", "Kimi CLI", "kimi_cli"),
    ("auggie", "Auggie", "@augmentcode/auggie"),
];

#[derive(PartialEq, Debug)]
pub struct Agent {
    pub provider: String,
    pub host: String,
    pub state: String,
    pub pid: u32,
    pub host_pid: u32,
    pub cpu: u32,
    pub processes: usize,
    pub tool: String,
}

fn host(name: &str) -> Option<&'static str> {
    Some(match name {
        "t3 code" | "t3-code" | "t3code" | "t3 code (nightly)" | "t3 code (beta)" => "T3 Code",
        "code" | "code - insiders" => "VS Code",
        "cursor" => "Cursor",
        "windsurf" => "Windsurf",
        "zed" => "Zed",
        "warp" => "Warp",
        "windowsterminal" => "Windows Terminal",
        "wezterm-gui" => "WezTerm",
        "alacritty" => "Alacritty",
        "hyper" => "Hyper",
        _ => return None,
    })
}

pub fn open_windows() -> HashMap<u32, HWND> {
    unsafe extern "system" fn visit(window: HWND, data: LPARAM) -> i32 {
        unsafe {
            // Minimized windows stay visible to Windows. Hidden helpers do not.
            if IsWindowVisible(window) != 0 && GetWindowTextLengthW(window) > 0 {
                let mut pid = 0;
                GetWindowThreadProcessId(window, &mut pid);
                let windows = &mut *(data as *mut HashMap<u32, HWND>);
                windows.entry(pid).or_insert(window);
            }
        }
        1
    }
    let mut windows = HashMap::new();
    unsafe {
        EnumWindows(Some(visit), &mut windows as *mut _ as LPARAM);
    }
    windows
}

fn session_window(
    chain: &[(u32, &str)],
    windows: &HashMap<u32, HWND>,
) -> Option<(&'static str, u32)> {
    let mut named = None;
    let mut local = None;
    for &(pid, name) in chain {
        // Explorer can own unrelated folder windows long after a terminal closes.
        if name == "explorer" {
            break;
        }
        if let Some(app) = host(name) {
            if named.is_none() || app == "T3 Code" {
                named = Some(app);
            }
            if named == Some(app) && windows.contains_key(&pid) {
                return Some((app, pid));
            }
        } else if local.is_none() && windows.contains_key(&pid) {
            local = Some(("Local session", pid));
        }
    }
    if named.is_some() { None } else { local }
}

fn script(name: &str) -> bool {
    matches!(
        name,
        "node" | "bun" | "deno" | "python" | "pythonw" | "python3"
    )
}

fn identify(name: &str, entry: &str) -> Option<&'static str> {
    let entry = entry.replace('\\', "/").to_ascii_lowercase();
    PROVIDERS
        .iter()
        .find(|(exe, _, package)| {
            name == *exe
                || (*exe == "grok" && name.starts_with("grok-"))
                || (script(name)
                    && ((!package.is_empty() && entry.contains(package))
                        || (*exe == "aider" && entry == "aider")))
        })
        .map(|item| item.1)
}

#[derive(Default)]
pub struct Scanner {
    system: System,
    active: HashMap<(Pid, u64), Instant>,
}

impl Scanner {
    pub fn scan(&mut self) -> (Vec<Agent>, [Option<u8>; 3]) {
        let system = &mut self.system;
        system.refresh_memory();
        system.refresh_cpu_usage();
        system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing()
                .with_cpu()
                .with_exe(UpdateKind::OnlyIfNotSet),
        );
        let names: HashMap<_, _> = system
            .processes()
            .iter()
            .map(|(pid, process)| {
                (
                    *pid,
                    process
                        .name()
                        .to_string_lossy()
                        .to_ascii_lowercase()
                        .trim_end_matches(".exe")
                        .to_owned(),
                )
            })
            .collect();
        let scripts: Vec<_> = names
            .iter()
            .filter_map(|(pid, name)| (script(name) || name == "codex").then_some(*pid))
            .collect();
        if !scripts.is_empty() {
            system.refresh_processes_specifics(
                ProcessesToUpdate::Some(&scripts),
                false,
                ProcessRefreshKind::nothing().with_cmd(UpdateKind::OnlyIfNotSet),
            );
        }
        let mut found = Vec::<Agent>::new();
        let mut agents = HashMap::new();
        let mut children = HashMap::<Pid, Vec<Pid>>::new();
        for (pid, name) in &names {
            let Some(proc) = system.process(*pid) else {
                continue;
            };
            if let Some(parent) = proc.parent() {
                children.entry(parent).or_default().push(*pid);
            }
            if name == "claude"
                && proc.exe().is_some_and(|path| {
                    let path = path.to_string_lossy().to_ascii_lowercase();
                    path.contains("anthropicclaude") || path.contains("windowsapps")
                })
            {
                continue;
            }
            let mut args = proc.cmd().iter().skip(1);
            let mut entry = args.next();
            if entry.is_some_and(|arg| arg == "-m") {
                entry = args.next();
            }
            if let Some(provider) = identify(
                name,
                &entry.map(|arg| arg.to_string_lossy()).unwrap_or_default(),
            ) {
                agents.insert(*pid, provider);
            }
        }
        self.active
            .retain(|_, last| last.elapsed() < Duration::from_secs(8));
        let windows = open_windows();
        let mut owners = HashMap::new();
        for (&pid, &provider) in &agents {
            let Some(proc) = system.process(pid) else {
                continue;
            };
            let mut parent = proc.parent();
            let mut chain = vec![(pid.as_u32(), names[&pid].as_str())];
            let mut owner = pid;
            let mut started = proc.start_time();
            for _ in 0..24 {
                let Some(id) = parent else { break };
                let Some(ancestor) = system.process(id) else {
                    break;
                };
                if ancestor.start_time() > started {
                    break;
                }
                started = ancestor.start_time();
                if agents.get(&id) == Some(&provider) {
                    owner = id;
                }
                if let Some(name) = names.get(&id) {
                    chain.push((id.as_u32(), name.as_str()));
                }
                parent = ancestor.parent();
            }
            // A hook can report the native CLI under a Node launcher.
            owners.insert(pid.as_u32(), (owner.as_u32(), proc.start_time()));
            if owner != pid {
                continue;
            }
            let Some((source, host_pid)) = session_window(&chain, &windows) else {
                continue;
            };
            if source == "Local session"
                && provider == "Codex"
                && proc.cmd().iter().any(|arg| arg == "app-server")
            {
                continue;
            }
            let key = (pid, proc.start_time());
            let mut pending = vec![pid];
            let mut seen = std::collections::HashSet::new();
            let mut usage = 0.;
            while let Some(id) = pending.pop() {
                if !seen.insert(id) {
                    continue;
                }
                if let Some(process) = system.process(id) {
                    usage += process.cpu_usage();
                }
                if let Some(group) = children.get(&id) {
                    pending.extend(group);
                }
            }
            if usage > 2. {
                self.active.insert(key, Instant::now());
            }
            let state = if self.active.contains_key(&key) {
                "Working"
            } else {
                "Idle"
            };
            found.push(Agent {
                provider: provider.into(),
                host: source.into(),
                state: state.into(),
                pid: pid.as_u32(),
                host_pid,
                cpu: usage.round() as u32,
                processes: seen.len(),
                tool: String::new(),
            });
        }
        merge_hooks(&mut found, &owners);
        found.sort_by(|left, right| {
            let rank = |agent: &Agent| match agent.state.as_str() {
                "Waiting" => 0,
                "Working" => 1,
                _ => 2,
            };
            (rank(left), &left.provider, &left.host, left.pid).cmp(&(
                rank(right),
                &right.provider,
                &right.host,
                right.pid,
            ))
        });
        group_hosts(&mut found);
        let cores = system.cpus().len().max(1) as u32;
        for agent in &mut found {
            agent.cpu = ((agent.cpu + cores / 2) / cores).min(100);
        }
        let ram = system.used_memory() * 100 / system.total_memory().max(1);
        (
            found,
            [
                Some(system.global_cpu_usage().round().min(100.) as u8),
                None,
                Some(ram.min(100) as u8),
            ],
        )
    }
}

impl Agent {
    pub fn harness(&self) -> &str {
        if self.host_pid != 0 {
            &self.host
        } else {
            &self.provider
        }
    }
    pub fn application(&self) -> &str {
        if self.host_pid != 0 {
            &self.provider
        } else {
            &self.host
        }
    }
}

fn group_hosts(rows: &mut Vec<Agent>) {
    let mut groups: HashMap<u32, usize> = HashMap::new();
    let mut visible: Vec<Agent> = Vec::with_capacity(rows.len());
    for mut agent in rows.drain(..) {
        if agent.host_pid != 0 {
            if let Some(&index) = groups.get(&agent.host_pid) {
                visible[index].cpu += agent.cpu;
                visible[index].processes += agent.processes;
                continue;
            }
            groups.insert(agent.host_pid, visible.len());
            std::mem::swap(&mut agent.provider, &mut agent.host);
        }
        visible.push(agent);
    }
    *rows = visible;
}

fn merge_hooks(agents: &mut [Agent], owners: &HashMap<u32, (u32, u64)>) {
    if agents.is_empty() {
        return;
    }
    let Some(dir) = storage().and_then(|path| fs::read_dir(path.join("agents")).ok()) else {
        return;
    };
    let mut files: Vec<_> = dir
        .flatten()
        .filter_map(|file| {
            let meta = file.metadata().ok()?;
            if !meta.is_file() || meta.len() > 2048 || file.path().extension()? != "json" {
                return None;
            }
            let modified = meta.modified().ok()?;
            let age = modified.elapsed().ok()?;
            let timestamp = modified.duration_since(UNIX_EPOCH).ok()?.as_secs();
            (age.as_secs() < 43200).then(|| (age, timestamp, file.path()))
        })
        .collect();
    files.sort();
    let mut matched = std::collections::HashSet::new();
    for (age, timestamp, path) in files.into_iter().take(12) {
        let Some(value) = fs::read(path)
            .ok()
            .and_then(|data| serde_json::from_slice::<serde_json::Value>(&data).ok())
        else {
            continue;
        };
        let (Some(name), Some(state)) = (value["Provider"].as_str(), value["State"].as_str())
        else {
            continue;
        };
        if !matches!(state, "Working" | "Waiting" | "Done")
            || (age.as_secs() >= 1800 && state != "Done")
        {
            continue;
        }
        let Some(parent) = value["Parent"]
            .as_u64()
            .and_then(|pid| u32::try_from(pid).ok())
        else {
            continue;
        };
        let Some(agent) = hook_agent(agents, owners, parent, name, timestamp) else {
            continue;
        };
        if !matched.insert(agent.pid) {
            continue;
        }
        agent.state = state.into();
        agent.tool = value["Tool"]
            .as_str()
            .unwrap_or_default()
            .chars()
            .filter(|ch| ch.is_alphanumeric() || *ch == '_')
            .take(20)
            .collect::<String>();
    }
}

fn hook_agent<'a>(
    agents: &'a mut [Agent],
    owners: &HashMap<u32, (u32, u64)>,
    parent: u32,
    provider: &str,
    timestamp: u64,
) -> Option<&'a mut Agent> {
    // A status file can outlive the process or refer to a reused PID.
    let &(owner, started) = owners.get(&parent)?;
    if timestamp < started {
        return None;
    }
    agents
        .iter_mut()
        .find(|agent| agent.pid == owner && agent.provider == provider)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn closing_the_window_hides_surviving_processes() {
        let chain = [
            (1, "node"),
            (2, "cmd"),
            (3, "t3 code"),
            (4, "t3 code"),
            (5, "explorer"),
        ];
        let mut windows = HashMap::from([(4, std::ptr::null_mut()), (5, std::ptr::null_mut())]);
        assert_eq!(session_window(&chain, &windows), Some(("T3 Code", 4)));
        windows.remove(&4);
        assert_eq!(session_window(&chain, &windows), None);
        assert_eq!(session_window(&chain[..1], &windows), None);
        assert_eq!(
            session_window(&[(1, "node"), (5, "explorer")], &windows),
            None
        );
        windows.insert(2, std::ptr::null_mut());
        assert_eq!(
            session_window(&chain[..2], &windows),
            Some(("Local session", 2))
        );
        assert_eq!(session_window(&chain, &windows), None);
    }
    #[test]
    fn hooks_follow_live_launchers_and_expire_with_the_child() {
        let mut rows = [Agent {
            provider: "Codex".into(),
            host: "Local session".into(),
            state: "Idle".into(),
            pid: 10,
            host_pid: 0,
            cpu: 0,
            processes: 2,
            tool: String::new(),
        }];
        let mut owners = HashMap::from([(10, (10, 40)), (11, (10, 50))]);
        assert!(hook_agent(&mut rows, &owners, 11, "Codex", 49).is_none());
        assert!(hook_agent(&mut rows, &owners, 11, "Claude Code", 51).is_none());
        assert_eq!(
            hook_agent(&mut rows, &owners, 11, "Codex", 51).unwrap().pid,
            10
        );
        owners.remove(&11);
        assert!(hook_agent(&mut rows, &owners, 11, "Codex", 51).is_none());
        assert!(hook_agent(&mut rows, &owners, 10, "Codex", 51).is_some());
    }
    #[test]
    fn hosts_aggregate_children_but_not_unrelated_sessions() {
        let row = |host_pid, state: &str| Agent {
            host: "T3 Code".into(),
            provider: "Codex".into(),
            state: state.into(),
            pid: 2,
            host_pid,
            cpu: 3,
            processes: 1,
            tool: String::new(),
        };
        let mut rows = vec![
            row(8, "Waiting"),
            row(8, "Idle"),
            row(9, "Working"),
            row(0, "Idle"),
            row(0, "Idle"),
        ];
        group_hosts(&mut rows);
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[0].provider, "T3 Code");
        assert_eq!(rows[0].harness(), "Codex");
        assert_eq!(rows[0].application(), "T3 Code");
        assert_eq!(rows[0].state, "Waiting");
        assert_eq!(rows[0].cpu, 6);
    }
    #[test]
    fn detects_cli_and_script_hosts() {
        assert_eq!(
            identify("node", r"C:\bin\@openai\codex\cli.js"),
            Some("Codex")
        );
        assert_eq!(identify("grok-1.0.88", ""), Some("Grok Build"));
        assert_eq!(identify("claude", ""), Some("Claude Code"));
        assert_eq!(identify("other", "@openai/codex"), None);
        assert_eq!(host("t3 code"), Some("T3 Code"));
        assert_eq!(host("t3 code (nightly)"), Some("T3 Code"));
    }
}
