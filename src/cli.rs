use clap::{Parser, Subcommand, ValueEnum};

#[derive(Clone, Copy, Debug, PartialEq, ValueEnum)]
pub enum Profile {
    Default,
    Alice,
    Bob,
}
impl Profile {
    pub fn is_dev(self) -> bool {
        matches!(self, Profile::Alice | Profile::Bob)
    }
}

#[derive(Subcommand, Debug)]
pub enum Command {
    Init,
    Version,
}

#[derive(Parser, Debug)]
pub struct Cli {
    #[arg(long, value_enum, default_value_t = Profile::Default)]
    pub profile: Profile,

    #[command(subcommand)]
    pub command: Option<Command>,
}
