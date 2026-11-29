use clap::Args;

#[derive(Args, Debug)]
pub struct DiscoverArgs {
    #[arg(long)]
    pub profile: Option<String>,
    #[arg(long, default_value = "us-east-1")]
    pub region: String,
    #[arg(long)]
    pub organization: bool,
    #[arg(long, requires = "organization")]
    pub hierarchy: bool,
    #[arg(long)]
    pub config_aggregators: bool,
    #[arg(long)]
    pub resource_explorer: bool,
    #[arg(long, default_value_t = 10000)]
    pub max_pages: u32,
    #[arg(long, default_value_t = 100)]
    pub page_size: i32,
}
