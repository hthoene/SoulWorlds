//! The SoulWorlds plugin: connects commands and rules to a Soulshale server.

#![deny(unsafe_code)]

mod folders;
mod handler;
mod keep;
mod moving;
mod needs;
mod offer;
mod opened;
mod orders;
mod players;
mod plugin;
mod portals;
mod rest;
mod server;
mod spawns;
mod travel;
#[cfg(feature = "trial")]
mod trial;
mod usage;
mod works;
mod worlds;

soulkit_server::sdk::export_plugin!(concurrent plugin::SoulWorlds);
