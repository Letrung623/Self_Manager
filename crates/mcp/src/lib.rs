//! What Self Manager and its MCP bridge share.
//!
//! The running app opens a named pipe that only the signed-in Windows user may open and writes
//! its name and a random token to `mcp-endpoint.json` in the app's data folder, readable only
//! by that user. The bridge reads the file, connects, sends a [`wire::Hello`] with the token and
//! then relays MCP messages, one JSON line each way.

pub mod bridge;
pub mod endpoint;
pub mod wire;

#[cfg(windows)]
pub mod security;

#[cfg(windows)]
pub mod client;
