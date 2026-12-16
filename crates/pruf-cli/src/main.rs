use clap::Parser;

/// `pruf` — Zero-Node.js, single-binary Rust drop-in LLM evaluation engine
/// for `promptfooconfig.yaml`.
#[derive(Debug, Parser)]
#[command(name = "pruf", version = pruf_core::VERSION, about)]
struct Cli {}

fn main() {
    let _cli = Cli::parse();
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn cli_definition_is_valid() {
        Cli::command().debug_assert();
    }
}
