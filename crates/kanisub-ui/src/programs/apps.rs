//! What has to be entered in each AI app so that it finds this KaniSub. Where
//! each of these comes from: docs/decisions/ai-programs.md. Only what the
//! makers of an app say themselves is in here, because it changes.

use std::fmt::{self, Display, Formatter};

use nsh_core::prelude::*;
use serde_json::{Value, json};

use super::mcp_word;

/// An app that is known to connect, or any other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum App {
    ClaudeCode,
    ClaudeDesktop,
    Codex,
    GeminiCli,
    Cursor,
    VsCode,
    OpenCode,
    Zed,
    LmStudio,
    Other,
}

/// Something to copy, with what it is if that is not said already.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    pub name: Option<&'static str>,
    pub text: String,
}

impl App {
    /// With the names they are kept under.
    pub const ALL: [(App, &str); 10] = [
        (App::ClaudeCode, "claude-code"),
        (App::ClaudeDesktop, "claude-desktop"),
        (App::Codex, "codex"),
        (App::GeminiCli, "gemini-cli"),
        (App::Cursor, "cursor"),
        (App::VsCode, "vs-code"),
        (App::OpenCode, "opencode"),
        (App::Zed, "zed"),
        (App::LmStudio, "lm-studio"),
        (App::Other, "other"),
    ];

    pub fn name(self) -> String {
        match self {
            App::ClaudeCode => "Claude Code",
            App::ClaudeDesktop => "Claude Desktop",
            App::Codex => "Codex",
            App::GeminiCli => "Gemini CLI",
            App::Cursor => "Cursor",
            App::VsCode => "VS Code",
            App::OpenCode => "OpenCode",
            App::Zed => "Zed",
            App::LmStudio => "LM Studio",
            App::Other => return t!("programs.other"),
        }
        .to_owned()
    }

    /// Where it goes.
    pub fn how(self) -> String {
        match self {
            App::ClaudeCode | App::Codex | App::GeminiCli | App::OpenCode => {
                t!("programs.how_line", app = self.name())
            }
            App::ClaudeDesktop => t!("programs.how_claude_desktop"),
            App::Cursor => t!("programs.how_file", app = self.name(), file = "mcp.json", folder = ".cursor"),
            App::VsCode => t!("programs.how_vs_code", file = "mcp-config.json", folder = ".copilot"),
            App::Zed => t!("programs.how_zed", command = "zed: open settings file"),
            App::LmStudio => t!("programs.how_lm_studio"),
            App::Other => t!("programs.how_other"),
        }
    }

    /// Whether it goes into a file that may have something in it already.
    pub fn has_file(self) -> bool {
        !matches!(self, App::ClaudeCode | App::Codex | App::GeminiCli | App::OpenCode)
    }

    pub fn pieces(self, program: &str) -> Vec<Piece> {
        let one = |text| vec![Piece { name: None, text }];
        let plain = json!({ "command": program, "args": [mcp_word()] });
        match self {
            App::ClaudeCode => one(line("claude mcp add --scope user kanisub", program)),
            App::Codex => one(line("codex mcp add kanisub", program)),
            App::GeminiCli => one(line("gemini mcp add --scope user kanisub", program)),
            App::OpenCode => one(line("opencode mcp add --global kanisub", program)),
            App::ClaudeDesktop | App::LmStudio => one(file("mcpServers", &plain)),
            App::Cursor => {
                one(file("mcpServers", &json!({ "type": "stdio", "command": program, "args": [mcp_word()] })))
            }
            App::VsCode => one(file(
                "mcpServers",
                &json!({ "type": "stdio", "command": program, "args": [mcp_word()], "tools": ["*"] }),
            )),
            App::Zed => one(file("context_servers", &plain)),
            App::Other => vec![
                Piece { name: Some("programs.command"), text: program.to_owned() },
                Piece { name: Some("programs.argument"), text: mcp_word().to_owned() },
                Piece { name: Some("programs.as_json"), text: file("mcpServers", &plain) },
            ],
        }
    }
}

impl Display for App {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(Self::ALL.iter().find(|(app, _)| app == self).map_or("", |(_, name)| name))
    }
}

impl std::str::FromStr for App {
    type Err = ();

    fn from_str(text: &str) -> Result<Self, ()> {
        Self::ALL.iter().find(|(_, name)| *name == text).map(|(app, _)| *app).ok_or(())
    }
}

/// A line for a terminal. The word at its end begins with no dash: PowerShell
/// would keep some of those for itself.
fn line(begin: &str, program: &str) -> String {
    // No path on Windows has a quote in it.
    let program =
        if cfg!(windows) { format!("\"{program}\"") } else { format!("'{}'", program.replace('\'', r"'\''")) };
    format!("{begin} {program} {}", mcp_word())
}

/// The part of a file of settings, laid out as people write it.
fn file(under: &str, server: &Value) -> String {
    let rows: Vec<_> = server.as_object().into_iter().flatten().map(|(k, v)| format!("      \"{k}\": {v}")).collect();
    format!("{{\n  \"{under}\": {{\n    \"kanisub\": {{\n{}\n    }}\n  }}\n}}", rows.join(",\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_to_enter_names_this_program() {
        let path =
            if cfg!(windows) { r"D:\My Files\ซับ\KaniSub.exe" } else { "/home/person/it's ซับ/KaniSub" };
        for (app, name) in App::ALL {
            assert_eq!((app.to_string().as_str(), name.parse()), (name, Ok(app)));
            let pieces = app.pieces(path);
            let text = &pieces.last().unwrap().text;
            if !app.has_file() {
                let quoted = if cfg!(windows) {
                    format!("\"{path}\"")
                } else {
                    r"'/home/person/it'\''s ซับ/KaniSub'".into()
                };
                assert!(text.ends_with(&format!(" kanisub {quoted} mcp")) && !text.contains('\n'), "{text}");
                continue;
            }
            let settings: Value = serde_json::from_str(text).unwrap();
            let server = &settings.as_object().unwrap().values().next().unwrap()["kanisub"];
            assert_eq!((&server["command"], &server["args"]), (&json!(path), &json!(["mcp"])), "{name}");
        }
        assert_eq!(App::Other.pieces(path).iter().map(|piece| &*piece.text).take(2).collect::<Vec<_>>(), [path, "mcp"]);
    }
}
