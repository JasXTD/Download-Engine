#[macro_use]
pub mod i18n;
pub mod audio_conversion;
pub mod automation;
pub mod bandwidth;
pub mod bilibili;
pub mod capture;
pub mod categories;
pub mod control;
pub mod crash_reports;
pub mod dash;
pub mod diagnostics;
pub mod disk_space;
pub mod engine;
pub mod extensions;
pub mod external_open;
pub mod ftp;
pub mod grabber_projects;
pub mod grabber_schedule;
pub mod hls;
pub mod mcp;
pub mod mega;
pub mod model;
pub mod native;
pub mod notifications;
pub mod offline_website;
pub mod paths;
pub mod preferences;
pub mod provider;
pub mod proxy;
pub mod quota;
pub mod retry;
pub mod scheduler;
pub mod script_automation;
pub mod store;
pub mod synchronization;
pub mod tiktok;
pub mod torrent;
pub mod torrent_shell;
pub mod twitch;
pub mod updates;
pub mod website_grabber;
pub mod wetransfer;
pub mod window_activation;
pub mod windows_package;

pub mod queue;
pub mod queue_schedule;
mod queue_start;
mod queue_store;

mod download_file;
mod file_relocation;

pub mod browser_batch;
pub mod browser_recovery;
pub mod browser_relay;
pub mod browser_setup;
pub mod browser_video;
#[cfg(windows)]
pub mod store_browser;

pub mod link_fallback;
pub mod link_recovery;

pub mod auth;
mod credential_vault;

pub mod antivirus;
pub mod integrity;
pub mod list_transfer;

pub mod completion;
pub mod connections;
mod server_filename;
mod status_requests;
pub mod table_layout;
pub mod time_format;
pub mod transfer_activity;

pub mod browser_login;
mod protected_data;
#[cfg_attr(windows, path = "windows_crypto.rs")]
#[cfg_attr(unix, path = "unix_crypto.rs")]
mod system_aes;
#[cfg(test)]
#[path = "../tests/support/tls_fixtures.rs"]
mod tls_fixtures;
#[cfg(unix)]
mod unix_files;

mod child_process;
mod html_parser;
mod http_headers;
mod network_scope;
mod site_client;
pub mod youtube;
pub mod zip_preview;

#[cfg(windows)]
mod windows_http;
