//! The audit log as an application uses it: what it records, its pages, its commands and its tools.

mod boot;
mod commands;
mod common;
#[cfg(feature = "mcp")]
mod mcp;
mod pages;
mod recording;
