#[path = "cli/admin.rs"]
mod cli_admin;
#[path = "cli/batch.rs"]
mod cli_batch;
#[path = "cli/batch_argv.rs"]
mod cli_batch_argv;
#[path = "cli/batch_argv_records.rs"]
mod cli_batch_argv_records;
#[path = "cli/eval.rs"]
mod cli_eval;
#[path = "cli/run.rs"]
mod cli_run;
#[path = "cli/run_argv.rs"]
mod cli_run_argv;
#[path = "cli/run_features.rs"]
mod cli_run_features;
#[path = "cli/search_tools.rs"]
mod cli_search_tools;
#[path = "cli/support.rs"]
mod cli_support;

#[cfg(windows)]
#[path = "cli/windows.rs"]
mod cli_windows;

#[path = "cli/runtime_profile.rs"]
mod cli_runtime_profile;
