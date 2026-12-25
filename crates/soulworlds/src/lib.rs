//! The SoulWorlds plugin: connects commands and rules to a Soulshale server.

#![deny(unsafe_code)]

mod handler;
mod needs;
mod plugin;
mod server;
mod travel;
mod worlds;

soulkit_server::sdk::export_plugin!(concurrent plugin::SoulWorlds);
