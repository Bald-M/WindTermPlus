mod ai;
mod connection;
mod input;
mod language;
mod layout;
pub use language::Language;
pub use session::log::{LogExisting, LogMode, LogOptions};
mod mcp;
mod monitor;
mod session;
mod settings;
mod transfer;
mod ui;
mod workspace;

pub use ai::{AiSettings, Service};
pub use connection::{
    KeyAction, ModemOptions, ModemProtocol, Protocol, Server, SessionIcon, SessionOptions, Shell,
    TerminalOptions,
};
pub use mcp::mcp_stdio;
pub use settings::{
    Cursor, Elide, Interface, MarkerStyle, NextTab, RightClick, SearchEngine, SessionDefaults,
    Settings, TabAction, TabNumbers, TerminalFont, Theme, Unknown,
};
pub use ui::TerminalApp;
