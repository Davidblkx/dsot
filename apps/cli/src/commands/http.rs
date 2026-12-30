use std::io::{IsTerminal, Read};

use anyhow::{Result, bail};
use clap::Subcommand;
use serde_json::json;

use super::print_list;
use crate::context::Context;
use crate::http::auth::AuthState;

#[derive(Debug, Subcommand)]
pub enum HttpCommand {
    /// Set the password of the web interface. Everybody has to log in again.
    SetPassword {
        /// Read the password from standard input instead of asking for it.
        #[arg(long)]
        stdin: bool,
    },
    /// Manage tokens for scripts, sent as `Authorization: Bearer <TOKEN>`.
    #[command(subcommand)]
    Token(TokenCommand),
}

#[derive(Debug, Subcommand)]
pub enum TokenCommand {
    /// Create a token and print it. It cannot be shown again.
    Create { name: String },
    /// List tokens without their secret part.
    List,
    /// Make a token useless.
    Revoke {
        #[arg(value_name = "ID_OR_NAME")]
        target: String,
    },
}

pub fn run(command: HttpCommand, context: &Context) -> Result<()> {
    let auth = AuthState::new(&context.config.data_dir);
    match command {
        HttpCommand::SetPassword { stdin } => {
            auth.set_password(&read_password(stdin)?)?;
            context
                .output
                .emit(&json!({ "password_set": true }), || "password set".into())
        }
        HttpCommand::Token(command) => token(command, &auth, context),
    }
}

fn read_password(from_stdin: bool) -> Result<String> {
    if from_stdin || !std::io::stdin().is_terminal() {
        let mut text = String::new();
        std::io::stdin().read_to_string(&mut text)?;
        return Ok(text.trim_end_matches(['\r', '\n']).to_string());
    }
    let password = rpassword::prompt_password("New password: ")?;
    if rpassword::prompt_password("Repeat it: ")? != password {
        bail!("the passwords are different");
    }
    Ok(password)
}

fn token(command: TokenCommand, auth: &AuthState, context: &Context) -> Result<()> {
    match command {
        TokenCommand::Create { name } => {
            let (summary, token) = auth.create_token(&name)?;
            let report = json!({ "id": summary.id, "name": summary.name, "token": token });
            context.output.emit(&report, || token.clone())
        }
        TokenCommand::List => print_list(context, &auth.list_tokens()?, |token| {
            let used = match token.last_used_ms {
                Some(ms) => format!("last used at {ms}"),
                None => "never used".to_string(),
            };
            format!(
                "{}  {} (created at {}, {used})",
                token.id, token.name, token.created_at_ms
            )
        }),
        TokenCommand::Revoke { target } => {
            if !auth.revoke_token(&target)? {
                bail!("there is no API token \"{target}\"");
            }
            context.output.emit(&json!({ "revoked": target }), || {
                format!("revoked {target}")
            })
        }
    }
}
