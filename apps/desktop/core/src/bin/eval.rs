//! Checks one text against an engine and prints the suggestions.
//! Usage: eval <base-url> <small|large> <text>

use grammish_core::ai::engines::{openai::OpenAiCompatible, ModelSize};
use grammish_core::ai::Gateway;
use grammish_core::types::{CheckRequest, Lang, Tone};
use std::sync::Arc;
use tokio_util::sync::CancellationToken;

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("usage: eval <base-url> <small|large> <text>");
        std::process::exit(2);
    }
    let size = if args[2] == "large" { ModelSize::Large } else { ModelSize::Small };
    let engine = OpenAiCompatible::new("local", &args[1], None, "local", size);
    let gw = Gateway::new(Some(Arc::new(engine)));
    let req = CheckRequest { text: args[3].clone(), app: "notepad.exe".into(), lang: grammish_core::lang::detect(&args[3]).unwrap_or(Lang::Auto), tone: Tone::Neutral, explain_in: Lang::En };
    match gw.check(&req, &CancellationToken::new()).await {
        Ok(out) => println!("{}", serde_json::to_string_pretty(&out).unwrap()),
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    }
}
