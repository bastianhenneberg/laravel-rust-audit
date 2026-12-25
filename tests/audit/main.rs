//! The audit log as an application uses it: what it records, its pages, its commands and its tools.

#[cfg(feature = "mcp")]
mod agents;
mod boot;
mod commands;
mod common;
mod lost_reply;
mod many;
#[cfg(feature = "mcp")]
mod mcp;
mod pages;
mod recording;
mod switch;
mod transaction;
